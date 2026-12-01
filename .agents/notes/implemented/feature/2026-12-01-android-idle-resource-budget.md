# Agent Note: 移动端空闲态资源预算——前台性能优先、待机零轮询、传输期唤醒锁

Status: implemented

## Problem

v0.1.30 已经用双模式解决了"待命期 Wi-Fi 组播锁常持"这个最大耗电项，但仍有三类资源浪费，而且都不会报错、不会崩、UI 照样正常，只能靠体感发现：

1. `engine_host::next_approval` 用 `try_recv + sleep(200ms)` 自旋，服务活着就恒定约 5 次/秒 CPU 唤醒；名册每 5 秒 `new Thread` 且无条件 `removeAllViews()` 重建全部控件；发现过期清理每 5 秒拿一次写锁。
2. 待命判定只看 `Activity.onResume/onPause`。锁屏时 `onPause` 未必立刻回调，用户已经不在看界面，手机却仍持有组播锁整夜。
3. 没有 `PARTIAL_WAKE_LOCK`。锁屏 Doze 会挂起应用，大文件传输可能停在半路——这是性能/可靠性缺口，不是省电问题。

需求边界很硬：**打开软件要能发现新设备、已配对设备挂在后台要随时可收发**；打开和传输时性能优先，只有待机才尽量少占资源。优化不能拿这两条能力换。

## Decision

**状态机是二维的**：`前台 && 屏幕亮` 才算活跃，其余一律待命。`MainActivity` 写 `FeisuoRuntime.appForeground`，`FeisuoDaemonService` 自己注册 `ACTION_SCREEN_ON/OFF`，两者叠加后经 `setForeground()` → `applyDesiredMode()` → `applyStandby()` 下发。引擎晚于 Activity 启动时，boot 完成后补一次 `applyDesiredMode()`，避免"已经灭屏却还在发组播"。

**空闲态零轮询**：审批队列改 `Condvar::wait_timeout`，生产者入队后必须拿同一把锁再 `notify_all()`，否则消费者在 `try_recv` 与 `wait` 之间会丢唤醒；过期清理 5 秒 → 15 秒（30 秒会让离线设备在名册里多挂 30 秒）；名册轮询复用单线程池，直接比较整行 `rows != rosterRows`（data class equals 覆盖 `isPaired/trustLevel/lastIp`），没变化就不重建视图（配对到达检测仍每轮跑，它比较的是基线）。

**前台快扫是性能开关**：`DiscoveryService::request_fast_scan(secs)` 存一个运行时截止时刻，广播循环按 `待命 > 快扫 > 配置值` 的优先级选间隔，快扫为 3 秒，打开 App 给 30 秒、进入配对页给 15 秒。它不写 `config.json`，所以不会同步到桌面端、也不会污染待机节奏；优先级由 `broadcast_interval_secs` 的单元测试锁住。

**传输期唤醒锁由 core 事件驱动**：`boot_engine` 不再丢弃 `handles.progress`，而是装一个转发器按 `transfer_id` 把每块 `Transferring` 去重、在终态移除，只有 0↔1 跳变才 notify。`nativeWaitTransferActivity(timeoutMs, lastActive)` 阻塞等待并返回当前状态；带上调用方上次观察是为了状态已变时立即返回，避免传输开始后白等 30 秒。服务的后台线程比较前后两次来决定拿/放 `PARTIAL_WAKE_LOCK` + Wi-Fi 低延迟锁（API 29+ 用 `WIFI_MODE_FULL_LOW_LATENCY`，老系统回退废弃的 `WIFI_MODE_FULL_HIGH_PERF`）；`onDestroy` 用 `beginStopping()` 先在监视器内置位再释放锁，挡住 watcher 在 `shutdown()` 唤醒后把组播锁重新拿回来；6 小时分支是续期兜底，真正的僵尸 id 由 core 的 300 秒空闲剪枝清掉。传输期（尤其接收文件）还把 `transferActive` 置位并强制 `applyDesiredMode()` 回活跃态：重新拿组播锁、core 恢复全量发现，传输结束才按前台/屏幕状态回待命 —— 这是用户要的"接收文件时再拉满"。监听放在服务里而不是 Activity，因为系统「分享到飞梭」走独立透明 Activity，生命周期不经过 `MainActivity`，挂在界面上必然漏掉发送方向。

**待命仍能收发送请求由端到端测试锁住**：`test_standby_node_still_receives_from_paired_peer` 让接收方进待命后，发送方单播 Probe 仍拿到应答、TCP 投递仍落盘且内容逐字节一致，同时断言 core 的待命标志不被接收擅自改写（模式切换归宿主管）。

**传输状态必须能自愈**：转发器把 `transfer_id -> 最后进度时刻` 存成 map，`Transferring` 刷新、终态移除，超过 300 秒没有新进度就视为已结束。两个现实原因：发送侧原先重试耗尽/本地撤销的终态事件 `transfer_id` 是空串（已改为在重试循环外只算一次并贯穿），而接收侧仍有若干 `?` 在首个 `Transferring` 后直接返回、根本不发终态。只靠"终态必到"会让宿主的唤醒锁挂到 6 小时硬上限。`wait_transfer_activity` 额外接收调用方上一次观察到的状态，状态已变时立即返回，避免"刚处理完返回、状态就跳变"那 30 秒的盲等。

**待命保活刻意保持 10 秒不放宽**：对端默认在线 TTL 是 30 秒、单播兜底也是 30 秒一轮。把本机待命间隔放宽到 20 秒后，一次丢包就让间隔达到 40 秒 > 30 秒，对端名册反复闪离线，直接违反"已配对随时收发"。待机真正该省的是组播 TX 与 CPU 唤醒，不是每 10 秒几十字节的单播包。

**发布包裁剪**：`[profile.release]` 开 `strip = "symbols"` + thin LTO + 单 codegen unit；刻意不开 `panic = "abort"`，那会让 `engine_host::boot` 的 `catch_unwind` 防线失效。release 构建通过 `-PfeisuoReleaseArm64Only` 摘掉 x86_64；CI/release 在 `local.properties` 写 `ndk.version`，让 AGP 真的调用 llvm-strip（缺它时 Gradle 照常成功，只是 .so 多约 1.3 MB）。

**修复审批应答恒失败**：`respond_approval` 原先用 `engine_for_handle(0)`，而 0 是 `INVALID_HANDLE`、该函数直接返回 `None`，导致通知栏「允许/拒绝」永远命中 false，用户只看到"请求已超时"。改用 `current_handle()`。

## Alternatives considered

1. **待机完全静默，靠对端 Probe 唤醒**。最省电，但 DHCP 换 IP 后对端缓存旧端点，手机再也拿不回来；且对端 30 秒 TTL 与 30 秒兜底同频，一包丢失就误判离线。否掉。见 [Android 待命双模式](../architecture/2026-11-30-android-standby-discovery-mode.md)。
2. **待命保活放宽到 20~60 秒**。省下的是极小的单播流量，代价是名册闪烁和"电脑找不到手机"，违反硬需求。否掉，并由 `audit-android-power-budget.py` 钉住 10 秒常量防回退。
3. **唤醒锁挂在 Activity 生命周期上**。代码更短，但系统分享不经过 `MainActivity`，发送方向会漏；改由 core 进度事件驱动，两条方向都覆盖。否掉。
4. **用 `tokio::sync::mpsc::Receiver::blocking_recv` 简化审批等待**。没有超时参数，服务停止时线程会永久卡住；保留 `Condvar::wait_timeout` 以兼顾零轮询与可退出。否掉。
5. **前台也降频省电**。用户明确"打开或传输时性能优先"，且前台本来就是短时场景。否掉；相反还加了快扫窗口。

## Consequences

- 正面：待命期 CPU 唤醒从约 5 次/秒降到 0，组播 TX 为零，Wi-Fi 可深睡；锁屏传输不再被 Doze 挂起；打开 App 后新设备最坏 3 秒一轮即可出现；正式包少一个 ABI 与符号表。
- 负面：`PARTIAL_WAKE_LOCK` 在传输期确实会阻止 CPU 深睡，这是为可靠性付的电；6 小时上限意味着超长传输后段可能失去保护。未申请 Doze 白名单，极端省电策略仍可能打断传输。
- 新增两个 JNI 符号（`nativeRequestFastScan` / `nativeWaitTransferActivity`），`jni_guard` 会同时核对 Kotlin 声明、Rust 导出与已构建的 .so；新增符号后必须重编 `libfeisuo_core.so`，否则该守卫红。
- `scripts/audit-android-power-budget.py` 接入 CI，盯住零轮询、待命节奏、唤醒锁、包体裁剪；这些退化不报错也不崩，只能靠静态取证拦截。
- 本 Note 与 [发现间隔可配置](2026-11-30-configurable-discovery-interval.md) 是不同维度：那篇管"频率档位"，本篇管"运行时状态与资源预算"。
