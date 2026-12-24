# 飞梭 (Feisuo) 开发、编译与运维手册

本文档收录从主 `README.md` 拆分出来的交互原型说明、技术选型细节、手动编译步骤、本地检查守卫与发版镜像机制，供贡献者与维护者查阅。

---

## 1. 交互原型演示 (`index.html`)

直接在现代浏览器中双击或打开仓库根目录的 [`index.html`](../index.html) 即可预览多端交互原型。

> **注意**：本节描述的是交互原型，不是已交付产品的功能清单。原型里的设备发现、传输进度、速率数字、接收落盘通知**全部是前端模拟**，不代表 `desktop/` 与 `mobile/` 里的真实实现（例如 "90~110 MB/s" 从未做过端到端实测）。真实实现状态请以 [`FRAMEWORK_DESIGN.md`](../FRAMEWORK_DESIGN.md) 里的"设计 vs 实际实现"对照表为准。

顶部导航栏支持三种视角模式自由切换：
1. **Windows 桌面端模式**：展示 Windows 11 Fluent/Mica 材质、关闭按钮最小化至托盘、文件拖拽直发、双栏目录穿梭与模拟测速曲线。
2. **Android 安卓端模式**：展示 Material 3 卡片、前台守护服务（Foreground Service）状态栏通知与锁屏保活机制（当前实现为前台服务 + `MulticastLock`；`BOOT_COMPLETED` 自启广播与 Doze 白名单申请**尚未实现**，演示页中对应开关仅为设计示意）。
3. **双端联动演示模式 (Twin View)**：同屏并列展示 Windows 与 Android 双端模拟收发联动。

---

## 2. 技术选型与真实实现说明

完整技术方案见 [`FRAMEWORK_DESIGN.md`](../FRAMEWORK_DESIGN.md) 与 [`DESIGN_TRUST_SHUTTLE.md`](../DESIGN_TRUST_SHUTTLE.md)。

- **架构**：Tauri v2 + Rust 核心引擎（`feisuo-core`）+ Vue 3 前端界面（`ui/`）+ Android Kotlin 壳（`mobile/android`）。
- **关于吞吐**：当前数据通道为 `tokio::net::TcpStream` + 4 MiB 分块，无 QUIC、无零拷贝、无多路复用，端到端吞吐尚未做官方基准实测。
- **发现与自连**：基于签名 JSON 信标的组播/广播发现与历史 IP 单播回呼（非 mDNS/DNS-SD），默认发现间隔 10 秒（可设 3~30 秒）。

---

## 3. 手动编译

### 工具链版本（CI 与本机应保持一致）

| 组件 | 版本 | 说明 |
| :--- | :--- | :--- |
| Node.js | **26.14.0**（Active LTS） | Node 20 已被 GitHub Actions 弃用；vite 6 的 `engines` 支持 `>=22` |
| pnpm | **9.15.0** | 与 `ui/pnpm-lock.yaml` 的 `lockfileVersion: 9.0` 配套 |
| Rust | `stable`（CI 用 `dtolnay/rust-toolchain@stable`） | 工作区 `edition = "2021"`，版本号唯一来源为 `Cargo.toml` |
| Android | compileSdk 36 / targetSdk 35 / minSdk 26，NDK 30.0.16248370，JDK 21 | 固定 NDK 版本以确保 `.so` 可复现 |

Node.js 与 pnpm 版本号在 `.github/workflows/ci.yml` 与 `release.yml` 中必须完全一致，`update_guard` 会在测试阶段校验。

### Windows 桌面端（安装版与绿色版）

```powershell
# 0) 依赖（首次）
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android   # 仅 Android 需要
cargo install tauri-cli --version "^2" --no-default-features --features rustls          # 若尚未安装 cargo tauri

# 1) 前端：类型检查 + 打包（产物 ui/dist）
pnpm --dir ui install
pnpm --dir ui build

# 2) 桌面端绿色版单文件 exe（产物 target\release\feisuo-desktop.exe）
cargo tauri build --no-bundle

# 3) 编译 Inno Setup 安装包（产物 publish\Feisuo-Setup-x64.exe，需本机安装 Inno Setup 6）
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" desktop\setup\Feisuo.iss

# 4) 收集绿色版
Copy-Item target\release\feisuo-desktop.exe publish\Feisuo-win-x64.exe
```

### 发布产物三个守卫

1. **版本号一致**：`Cargo.toml` 与 `desktop/src-tauri/tauri.conf.json` 必须一致（否则在线更新失效）。
2. **产物体积下限 1 MB**：低于此说明构建残缺。
3. **产物文件名精确匹配**：`Feisuo-Setup-x64.exe`、`Feisuo-win-x64.exe`、`Feisuo-v<版本>-arm64.apk`（`updater.rs` 按名匹配）。

```powershell
$ct = (Select-String -Path Cargo.toml -Pattern '^(name|version)\s*=' | Where-Object { $_.Line -match 'version' })
$tc = (Get-Content desktop\src-tauri\tauri.conf.json -Raw | ConvertFrom-Json).version
"Cargo.toml      = $ct"
"tauri.conf.json = $tc"
if ($ct -match 'version\s*=\s*"([^"]+)"' -and $Matches[1] -ne $tc) { throw "版本号不一致！" }

$exe = 'target\release\feisuo-desktop.exe'
if (Test-Path $exe) { "{0:N1} MB" -f ((Get-Item $exe).Length/1MB) } else { "还没构建" }
```

### 仅检查（不产出安装包）

```powershell
pnpm --dir ui build
cargo check --workspace --all-targets
cargo test --workspace
```

### Android 原生库交叉编译

`.cargo/config.toml` 含本机 NDK 绝对路径（已在 `.gitignore`），需在本地现场生成（路径请使用 TOML 单引号 literal string，避免反斜杠转义报错）：

```powershell
# 1) 确认 NDK（sdkmanager "ndk;30.0.16248370"）
$ndk = "$env:LOCALAPPDATA\Android\Sdk\ndk\30.0.16248370"
Test-Path "$ndk\source.properties"

# 2) 生成 .cargo/config.toml（arm64-v8a）
$triple = 'aarch64-linux-android'; $api = 21
$bin    = "$ndk\toolchains\llvm\prebuilt\windows-x86_64\bin"
$linker = "$bin\aarch64-linux-android$api-clang.cmd"
$llvmAr = "$bin\llvm-ar.exe"

New-Item -ItemType Directory -Force .cargo | Out-Null
@"
[target.$triple]
linker = '$linker'
ar = '$llvmAr'
rustflags = ["-C", "link-arg=-Wl,-z,max-page-size=16384"]

[env]
CC_$(($triple -replace '-','_').ToUpper()) = '$linker'
AR_$(($triple -replace '-','_').ToUpper()) = '$llvmAr'
"@ | Set-Content .cargo\config.toml -Encoding utf8

# 3) 交叉编译并复制 .so 到 jniLibs
cargo build -p feisuo-core --target $triple --profile release
New-Item -ItemType Directory -Force mobile\android\app\src\main\jniLibs\arm64-v8a | Out-Null
Copy-Item "target\$triple\release\libfeisuo_core.so" "mobile\android\app\src\main\jniLibs\arm64-v8a\"

# 4) 构建 Android APK（签名配置见 docs/ANDROID-SIGNING.md）
cd mobile\android
.\gradlew.bat assembleRelease --console=plain
```

---

## 4. 本地检查清单与工程守卫

```powershell
# 前端类型检查
cd ui; npx vue-tsc --noEmit; cd ..

# 引擎端到端冒烟（自建临时收发两端，不碰生产数据）
cargo run -p feisuo-core --example smoke_transfer

# Tauri invoke 参数签名对齐
python scripts\audit-invoke-args.py --selftest
python scripts\audit-invoke-args.py --strict

# CSS 游离声明检查
python scripts\check-css-stray-declarations.py

# 深浅双主题对比度检查
python scripts\check-contrast.py

# UI 入口行为一致性检查
python scripts\audit-ui-invariant.py --selftest
python scripts\audit-ui-invariant.py

# 脚本 stdout UTF-8 编码加固检查
python scripts\check-ci-encoding.py
```

### 关键守卫背景说明

- **`scripts/migrations/`**：已完成的一次性样式迁移脚本，仅用于留档，**请勿重跑**。`scripts/generate_perfect_icons.py` 为图标生成源脚本，改设计后可重跑。
- **JNI 契约守卫（`desktop/src-tauri/src/jni_guard.rs`）**：随 `cargo test` 运行，比对 Rust `#[no_mangle] extern "system"` 导出与 Kotlin `external fun` 声明的方法名及参数个数，并用 `llvm-nm` 核对 `.so` 实际导出符号。
- **`force_utf8_stdout()`（`scripts/_ci_utf8.py`）**：英文 Windows / GitHub `windows-latest` runner 默认控制台代码页为 `cp1252`，直接打印中文会抛 `UnicodeEncodeError`。所有检查脚本在 import 后、`def main(` 之前均调用 `force_utf8_stdout()`，并由 `check-ci-encoding.py` 守卫。
- **`audit-invoke-args.py`**：Tauri v2 `invoke` 会静默丢弃未声明参数，该脚本对前后端参数名做差集检查，避免"前端传了参数、后端漏声明"的隐形 Bug。

---

## 5. 发布镜像与双源更新机制

- **Gitee 附件配额与 GitHub 降级**：`release.yml` 在 Gitee 侧仅保留当前与上一版附件（受免费仓库 1 GB 配额限制）。当 Gitee 下载返回 404 或失败时，客户端自动降级至 GitHub Release 下载，并将界面版本号同步为实际下载版本（`updater.rs::download_with_fallback` / `UpdateChecker.download`）。
- **仓库地址同步点**：`.github/workflows/sync-gitee.yml`、`.github/workflows/release.yml`、`desktop/src-tauri/src/updater.rs`、`mobile/android/app/src/main/java/net/findfine/feisuo/UpdateChecker.kt` 四处均引用仓库地址，改名需同步修改。
- **Secrets 配置**：GitHub 仓库需配置 `GITEE_TOKEN`，否则 `sync-gitee.yml` 会硬失败以暴露镜像异常；`release.yml` 中的 Gitee 同步采用 `continue-on-error` 降级。
