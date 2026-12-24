# 飞梭 (Feisuo)

面向 **Windows 与 Android** 的局域网多端文件互传工具：首次 6 位配对码互信后，同一局域网自动发现直连，支持拖拽直发与双栏文件穿梭。

[![Release](https://img.shields.io/github/v/release/soldier-cv/feisuo)](https://github.com/soldier-cv/feisuo/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20%7C%20Android%208.0%2B-informational)
[![CI](https://github.com/soldier-cv/feisuo/actions/workflows/ci.yml/badge.svg)](https://github.com/soldier-cv/feisuo/actions/workflows/ci.yml)

### 下载安装

- **GitHub 官方下载**：[GitHub Releases](https://github.com/soldier-cv/feisuo/releases)
- **国内高速镜像**：[Gitee Releases](https://gitee.com/huaxudong/feisuo/releases)

| 安装包 | 适用人群 | 说明 |
| :--- | :--- | :--- |
| `Feisuo-Setup-x64.exe` | **Windows 绝大多数用户（推荐）** | 标准安装版，自动放行局域网防火墙、创建快捷方式、支持静默升级 |
| `Feisuo-win-x64.exe` | Windows 免安装用户 | 绿色便携单文件，双击即用 |
| `Feisuo-v<版本>-arm64.apk` | Android 手机用户 | 适用于 Android 8.0+（arm64-v8a 架构） |

![飞梭桌面端主界面（深色模式 · 实时传输）](docs/screenshots/desktop-send-dark.png)

| 双栏文件穿梭（双向浏览、直发与取回） | 6 位配对码安全互信（一次性 PIN + Ed25519） |
| :---: | :---: |
| ![双栏文件穿梭](docs/screenshots/desktop-shuttle-dark.png) | ![设备配对](docs/screenshots/desktop-pairing-dark.png) |

> 以上截图取自真实桌面端界面源码（演示数据，含虚构设备名与路径）；软件同时提供浅色日间主题与传输记录视图（见 [`docs/screenshots/`](docs/screenshots/)）。

---

## 核心特性

- **一次配对，免确认互传**：首次通过 6 位一次性 PIN 交换 Ed25519 公钥，之后在同局域网相遇自动静默放行，文件直接落盘到指定收件目录。
- **双栏文件穿梭**：不仅能拖拽发文件，还能像双栏文件管理器一样直接浏览对方收件目录、双向直发与取回。
- **轻量常驻体验**：基于 Tauri v2 + Rust 核心引擎，桌面端支持关闭窗口最小化到托盘与 Windows 开机自启（Android 端采用前台服务保持传输连接）。
- **落盘完整性校验**：关键控制帧带签名，文件落盘后执行整文件 BLAKE3 校验，并内置一键导出诊断报告。
- **双源自动更新**：应用内置在线更新，优先从 Gitee 拉取、失败时自动降级回 GitHub，并对照 `SHA256SUMS` 校验。

---

## 是什么

飞梭是一款追求「少操作、低打扰」的局域网直连传输工具，适合个人在 Windows 电脑与 Android 手机之间高频互传照片、文档与安装包。

**明确不做什么（能力边界）**：
- **不做中继服务器、不做云端账号注册**：所有传输都在设备间直连完成。

| 使用场景 | 能否使用 | 说明 |
| :--- | :---: | :--- |
| 同一局域网 / 同一个 Wi-Fi | ✅ | 局域网组播/广播自动发现 + 直连，**无需额外工具** |
| 跨网络（如家里 ↔ 公司） | ✅ | 两端同时接入 **ZeroTier** 等覆盖网后，走覆盖网 IP 直连 |
| 跨网络且双方都在对称型 NAT 后 | ❌ | 无覆盖网时无法直连（因明确不做自建中继），请使用 ZeroTier |

- **严格的收件落点保护**：对方发送或双栏穿梭写入的文件**永远限制在收件目录内**，无法写入收件目录之外；系统与程序目录（如 `C:\Windows`、`C:\Program Files`）永远不可浏览或取回。

---

## 快速开始（3 步上手）

### 第 1 步：安装双端应用
- **Windows**：从 [GitHub Releases](https://github.com/soldier-cv/feisuo/releases) 或 [Gitee Releases](https://gitee.com/huaxudong/feisuo/releases) 下载并安装 `Feisuo-Setup-x64.exe`（系统要求 Windows 10 1809+ / Windows 11，需内置 WebView2 Runtime）。
- **Android**：下载安装 `Feisuo-v<版本>-arm64.apk`（Android 8.0+，arm64-v8a），打开后按界面引导授予「所有文件访问权限」（以便将收件写入 `/sdcard/Download/feisuo`）。

### 第 2 步：首次 6 位配对码互信
- 确保电脑与手机连入**同一个局域网 / Wi-Fi**。
- 在两端打开飞梭，等待自动发现对方设备后点击「配对」，输入对方显示的 **6 位一次性配对码**完成信任绑定。

### 第 3 步：开始传文件
- 在 Windows 端直接将文件/文件夹拖入主界面发送，或切换到「双栏文件穿梭」双向浏览与取回。
- 看到对端状态为在线且接收端收件目录出现文件，即表示配置成功。

---

## 部署（安装与更新）

- **Windows 安装版 vs 绿色版**：日常使用推荐 `Feisuo-Setup-x64.exe`，安装包会自动添加防火墙规则并支持托盘常驻与开机自启；临时使用或 U 盘携带可选 `Feisuo-win-x64.exe`。
- **在线更新**：
  - 桌面端启动后自动检查更新（也可在托盘右键「检查更新…」或「系统设置 → 关于与更新」手动触发）。
  - Android 端支持应用内拉起系统安装器更新（需在系统设置中为飞梭开启「安装未知应用」权限）。
  - 每次发版附带 `SHA256SUMS` 摘要文件用于完整性核验。

---

## 配置与排障入口

常见设置均可在应用界面中直接调整，无需手写配置文件：

| 项目 | 默认值 / 路径 | 说明 |
| :--- | :--- | :--- |
| 设备发现间隔 | `10 秒`（可设 `3~30 秒`） | 影响入网后自动发现对端的等待时间 |
| Windows 开机自启 | 可在设置中开关 | 通过注册表/任务计划以 `--daemon` 启动并驻留系统托盘 |
| Android 收件目录 | `/sdcard/Download/feisuo` | 需授予所有文件访问权限，否则无法在系统文件管理器中直接看到 |
| 传输诊断报告 | 界面「传输记录 → 导出诊断报告」 | 含版本号、成败统计、逐条归因、链路画像与安全事件 |
| 桌面端日志与指标 | `%LOCALAPPDATA%\feisuo\logs\feisuo.log` | 搜不出设备时可查 `[发现] 发送计划`；指标位于同级 `metrics.prom` |

---

## 已知限制

- **数据体不加密（重要安全边界）**：仅允许已配对设备建立传输，关键帧带签名且落盘做 BLAKE3 复核，但**文件数据体本身不走 TLS 加密**——同一局域网内的被动嗅探者可能读取文件内容，请仅在可信局域网或 ZeroTier 等加密覆盖网内使用。
- **Android 端不支持开机自启**：Android 端**未实现** `BOOT_COMPLETED` 开机自启广播与 Doze 省电白名单申请；当前机制为打开应用时启动前台服务（Foreground Service + `MulticastLock`），从系统后台划掉应用卡片即停止服务。
- **对称型 NAT 硬边界**：不提供中继服务器，跨公网且双端位于对称型 NAT 后时必须借助 ZeroTier 等覆盖网。
- **传输吞吐说明**：数据通道基于 TCP + 4 MiB 分块，暂未支持 QUIC / 多路复用，也未提供官方实测速率承诺。

---

## 文档与开发

想从源码构建、运行本地检查守卫或了解架构与发版镜像细节，请查阅：

- [`docs/development.md`](docs/development.md)：交互原型（`index.html`）、工具链版本、Windows/Android 手动编译、本地检查清单与双源更新机制

Windows 桌面端本地构建与发版使用同一条命令 `cargo tauri build`（绿色版加 `--no-bundle`），完整步骤见 [`docs/development.md`](docs/development.md) 的「手动编译」一节。
- [`FRAMEWORK_DESIGN.md`](FRAMEWORK_DESIGN.md)：技术方案白皮书与「设计 vs 实际实现」对照表
- [`DESIGN_TRUST_SHUTTLE.md`](DESIGN_TRUST_SHUTTLE.md)：互信模型与双栏文件穿梭设计文档
- [`docs/ANDROID-SIGNING.md`](docs/ANDROID-SIGNING.md)：Android 正式包签名说明
- [`CHANGELOG.md`](CHANGELOG.md)：版本变更记录

---

## 许可与致谢

本项目采用 [MIT License](LICENSE) 开源。
