# 飞梭升级待办

基于 `ac3ccef` 的静态核查，并在本轮落地 Windows 摘要校验。保留安装版、单文件版与 Android 现有发布方式。

## 优先核实 Windows 更新包校验

- [x] 对照[发布流程](../.github/workflows/release.yml)和[桌面升级器](../desktop/src-tauri/src/updater.rs)，分别追踪安装版和单文件版从发布到执行的验证步骤。**结论（2026-12-13）：** 原先新下载、镜像回退与缓存复用只做体积/Content-Length 与域名白名单，**没有**可信摘要或发布者签名校验。长度检查 ≠ 真实性验证。
- [x] 缺口已补：发布侧生成并上传 LF 编码的 `SHA256SUMS`；客户端在主缓存复用、下载 `.part` 落盘前及 `apply_pending` 安装执行前统一校验 SHA-256（及 MZ 头），Release 已声明 `SHA256SUMS` 时拉取超时/失败/缺条目严格拒绝（Fail-Closed，触发 Gitee→GitHub 回退）；无摘要的旧 Release 仍走长度检查 + MZ 头（兼容旧包）。旧客户端不认识 `SHA256SUMS` 附件，`pick_asset` 只认 `.exe`，升级不受影响。未做 Authenticode：当前流水线无代码签名证书/指纹可钉扎。

### 本轮自动化验收

| 项 | 结果 |
|---|---|
| `update_verify` 单测（摘要匹配/不匹配、缺摘要要 MZ、BOM/CRLF/孤立行解析 SHA256SUMS） | 通过（6） |
| `cargo test`（`update_guard` / `updater` / `theme_guard`） | 通过 |
| 同长度但内容不符的缓存 | 主缓存复用与下载复用路径均在 `spawn_blocking` 调用 `verify_update_package` 拦截 |
| 真实 Windows 上一公开版直升 / 安装版与便携版互换附件 | **未测**：待正式发版后在真机验收 |

## 保持 Android 旧版可升级

- [x] 正式构建当前限定 `arm64-v8a`，最低 API 26。[旧版检查器](../mobile/android/app/src/main/java/net/findfine/feisuo/UpdateChecker.kt)依赖 `Feisuo-v<版本>-arm64.apk`。**结论：本轮无改名需求，保持现有附件名与检查器逻辑。** `SHA256SUMS` 新增不影响 APK 选名。
- [x] **结论：当前没有新增 32 位设备支持需求，保留单架构发布，不承诺 32 位兼容。**
