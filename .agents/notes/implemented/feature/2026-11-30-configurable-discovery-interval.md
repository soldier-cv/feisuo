# Agent Note: 发现间隔可配置并联动单播与在线 TTL

Status: implemented

## Problem

发现信标硬编码每 3 秒一轮，是常驻进程里最耗电的部分：虚拟网卡多的机器每轮发 80+ 包，接收端每包做一次 Ed25519 验签与 SQLite 写入，Wi-Fi 与 CPU 都睡不下去。同时单播兜底写死 `% 10` 轮、在线 TTL 写死 20 秒 —— 一旦间隔可调而这两处不联动，就会出现“30 秒一跳、20 秒判离线”的自相矛盾配置。Android 侧设计稿当时还写着未实现的 `PARTIAL_WAKE_LOCK` 与 Doze 白名单（唤醒锁已在 2026-12-01 补齐，见 [空闲态资源预算](./2026-12-01-android-idle-resource-budget.md)；Doze 白名单仍未实现）。

## Decision

发现间隔由 `AppConfig.discovery_interval_secs` 控制，默认 10 秒，设置页可选 3 / 10 / 20 / 30 秒；修改后下一轮立即生效，无需重启。

- 广播循环每轮读取配置并用 `tokio::time::sleep` 计时，不再用创建时固定周期的 `tokio::time::interval`；首轮仍立即发一次。
- 单播兜底保持约 30 秒一轮（发现延迟验收线），按 `max(1, 30 / interval)` 换算轮数。
- 在线 TTL 改为 `max(30s, interval × 3)`：下限从 20 提到 30，容忍"本机 3 秒 / 对端待命 10 秒"的混合节奏，否则对端每 10 秒一包也会在 20 秒 TTL 下反复闪烁。
- 配置读取与 `update_app_config` 写回共用 `effective_discovery_interval()`（3..=30）收敛，避免界面与实际不一致。
- 文档（FRAMEWORK_DESIGN / README / DESIGN_TRUST_SHUTTLE）同步为真实实现，并明确标注 `PARTIAL_WAKE_LOCK`、`BOOT_COMPLETED`、Doze 白名单尚未实现。

## Alternatives considered

1. **完整自适应：界面打开/传输中 3 秒、空闲 10~30 秒**。体验最好，但要从 UI、引擎、Android 前台状态往 core 里接一路活动信号，跨端 plumbing 大且容易漏（窗口隐藏后 WebView 定时器被节流，不能作为可靠信号）。本轮先交付可配置档位；后续用 [Android 待命双模式](../architecture/2026-11-30-android-standby-discovery-mode.md) 以 App 前台/后台为信号实现了"活跃/待命"版本的自适应，不走 WebView 定时器；再后来 [空闲态资源预算](./2026-12-01-android-idle-resource-budget.md) 补上了前台快扫窗口（打开/配对页临时 3 秒）。
2. **保持 3 秒硬编码，只在文档里说明耗电**。零风险但用户没有节电手段，没有解决实际问题。否掉。
3. **补 `PARTIAL_WAKE_LOCK` 与 Doze 白名单**。当时能提升锁屏传输可靠性，但会引入持续 CPU 唤醒锁，与节电目标冲突，且电池优化白名单要弹系统权限。本轮不做，只在设计稿里标为待改进。后来把唤醒锁收敛为**只在传输期间持有**并接到 core 的进度事件上，冲突消失，见 [空闲态资源预算](./2026-12-01-android-idle-resource-budget.md)；Doze 白名单仍未实现。

## Consequences

- 正面：默认流量与验签/写库次数降到约 1/3；用户可按场景选档；设备在线判定不会因慢档而闪烁。
- 负面：默认发现延迟从约 3 秒变成约 10 秒（仍低于设计允许的 30 秒）；需要唤窗的场景仍走 `ensure_window_visible`，不等发现信标。
- 配置格式新增字段：旧 `config.json` 缺字段时 serde 用默认值 10 秒，越界手工值收敛后落盘。
