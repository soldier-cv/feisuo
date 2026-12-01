# Agent Note: Android 待命节电采用活跃/待命双模式发现

Status: implemented

## Problem

Android 端必须常驻前台服务才能被局域网对端发现，但 `FeisuoDaemonService` 从 `onCreate` 到 `onDestroy` **全程持有 `WifiManager.MulticastLock`**，Wi-Fi 网卡整晚不能过滤组播、无法深睡。这是待命期最大的结构性耗电项，跟信标频率无关：单纯把信标从 3 秒降到 10 秒，锁还在，电照样费。

用户明确：传输时不考虑节电，要优化的是"挂着待命、随时能被发现"的空闲态。

## Decision

引入活跃 / 待命双模式发现，以 **App 前台 && 屏幕点亮**为切换信号（屏幕维度是后来补上的，见 [空闲态资源预算](../feature/2026-12-01-android-idle-resource-budget.md)）：

- **活跃**（App 前台**且**屏幕点亮，或传输进行中）：持有 `MulticastLock`，core 发全量组播/广播信标，新设备也能互相发现。
- **待命**（App 退到后台**或**屏幕熄灭，且无传输）：释放 `MulticastLock`，core 的广播循环跳过组播 `239.255.42.100`、全局广播、各网卡定向广播，只向 `TrustStore::all_endpoints()` 里的已知端点每 10 秒单播一次（`STANDBY_INTERVAL_SECS`，与默认活跃档一致，避免节奏不匹配导致对端误判离线）。省电来自释放锁 + 砍掉组播 TX，不是把频率压低。

必须保留、不因节电而关闭的部分：UDP 42101 绑定 `0.0.0.0` 的接收循环、TCP 42100、前台通知、`ConnectivityManager.NetworkCallback`。`Probe → Announce` 是单播路径，**不需要 MulticastLock**，所以已配对电脑仍可随时主动发现并发文件。待命期新设备无法靠广播发现你，这是明确的代价。

链路：`MainActivity.onResume/onPause` 写 `FeisuoRuntime.appForeground` → `FeisuoDaemonService.setForeground()`；服务自身注册 `ACTION_SCREEN_ON/OFF` 维护屏幕状态 → `applyDesiredMode()`（`前台 && 屏幕亮` 两个维度）→ `applyStandby()`（切 JNI + 拿/放锁）→ `nativeSetDiscoveryStandby` → `engine_host::set_discovery_standby` → `DiscoveryService::set_standby`。`DiscoveryService::set_standby()` 用 Notify 唤醒正在 sleep 的广播循环，模式切换立即生效（不睡满旧间隔）；引擎在后台线程晚于 Activity 生命周期起来时，boot 完成后补一次同步，避免"已退后台却仍发组播"。用户点通知栏「停止」后会先判引擎是否还在跑，防止 `startService` 把刚停掉的服务和引擎复活。

审批等待**已不再轮询**：原先 `try_recv + sleep` 从 50ms 放宽到 200ms 仍意味着 ~5 次/秒唤醒；现在 `engine_host::next_approval` 阻塞在条件变量上，没有请求时零唤醒。详见 [空闲态资源预算](../feature/2026-12-01-android-idle-resource-budget.md)。

## Alternatives considered

1. **只降频、不释放 MulticastLock**。改动最小，但 Wi-Fi 仍为组播保持唤醒，省电收益有限 —— 没有解决根因。否掉。
2. **待命完全静默，只被动应答 Probe**。最省电，但对端名册靠 `mark_seen` 判在线，本机会显示离线，用户以为程序关了；DHCP 换 IP 后对端缓存旧端点，手机永远拿不回来。否掉。同样理由否掉"把保活间隔放宽到 20 秒"：对端默认 30 秒 TTL 只剩一次丢包容错，名册会闪。
3. **加「搜索附近设备」按钮，点一下才开窗**。需要新按钮 + 新 JNI（现有 `probe_ip` 只支持单 IP），而且解决不了"用户不在手机旁时电脑想发文件"的场景。与"进前台自动开窗"组合更好，本轮先做后者。
4. **JobScheduler / WorkManager 定时唤醒短窗口并启停引擎**。周期下限 15 分钟远大于 30 秒发现窗口，Doze 下精度无保证；`DiscoveryService::stop()` 有 2 秒 join 上限与端口释放竞态的一整套防御，反复 boot/shutdown 风险最高。前台服务已经保活进程，该门控的是无线电活动而不是引擎生命周期。否掉。

## Consequences

- 正面：待命期 Wi-Fi 可以过滤组播并深睡；组播/广播 TX 与对端验签/写库流量归零；只保留每 10 秒一次、每配对设备一包的单播。
- 负面：待命期未配对的新设备发现不了本机，需 App 回前台开窗；单播保活依赖 `TrustStore` 里已有对端 IP（只有已验签设备才会 `remember_endpoint`）。
- `jni_guard::built_so_exports_the_declared_symbols` 会核对交叉编译产物，新增 JNI 后必须重编 `target/aarch64-linux-android/release/libfeisuo_core.so`，否则测试红。
- 参见 [发现间隔可配置](../feature/2026-11-30-configurable-discovery-interval.md)：那是"频率"维度，本 Note 是"模式"维度，两者独立生效。
