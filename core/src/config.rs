use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use crate::error::Result;

pub const DEFAULT_TRANSFER_PORT: u16 = 42100;
pub const DEFAULT_DISCOVERY_PORT: u16 = 42101;
pub const DISCOVERY_MULTICAST_ADDR: &str = "239.255.42.100";

fn default_log_level() -> String { "INFO".to_string() }
fn default_max_log_size_mb() -> u32 { 5 }
fn default_max_records() -> u32 { 500 }
fn default_retention_days() -> u32 { 30 }
fn default_theme() -> String { "dark".to_string() }
fn default_discovery_bind() -> String { "0.0.0.0".to_string() }
fn default_transfer_bind() -> String { "0.0.0.0".to_string() }
fn default_approval_timeout() -> u64 { 60 }
fn default_auto_check_update() -> bool { true }
/// 安装/升级时是否自动创建桌面图标。默认创建（保持既有安装体验）。
/// 该字段由桌面端宿主读写, core 本身不消费它。
fn default_create_desktop_shortcut() -> bool { true }
fn default_max_concurrent_transfers() -> u32 { 3 }
/// 发现信标默认间隔（秒）。
///
/// 原实现硬编码 3 秒，对局域网工具过于激进：虚拟网卡多的机器每个周期能发
/// 80+ 包，对端跟着做同样次数的 Ed25519 验签与 SQLite 写入，Wi-Fi 与 CPU
/// 都睡不下去。默认放到 10 秒（发现延迟仍远低于设计允许的 30 秒），需要
/// 更快发现的用户可在设置页调回 3 秒。
fn default_discovery_interval() -> u64 { 10 }

/// 发现间隔允许范围（秒）。下限 3 秒保留"快速发现"档，上限 30 秒对齐
/// 设计文档里"最坏发现延迟 30 秒"的验收线。
pub const DISCOVERY_INTERVAL_MIN_SECS: u64 = 3;
pub const DISCOVERY_INTERVAL_MAX_SECS: u64 = 30;

/// 把配置里的发现间隔收敛到合法范围（配置可被手工编辑，不能信原值）。
pub fn effective_discovery_interval(configured: u64) -> u64 {
    configured.clamp(DISCOVERY_INTERVAL_MIN_SECS, DISCOVERY_INTERVAL_MAX_SECS)
}

/// 「同类操作短期授权」的默认秒数（§2.3.1）：5 分钟。
fn default_session_grant_ttl() -> u64 { SESSION_GRANT_DEFAULT_SECS }

/// 「同类操作短期授权」的**硬上限**（§2.3.1）。
///
/// 刻意是常量而非配置项：它守的是安全属性而不是偏好。
/// 配成 1 小时的话，这张授权在用户心智里就等于 `permanent`，
/// 而 `session` 这一档的全部价值就是"每次都要确认"。
pub const SESSION_GRANT_MAX_SECS: u64 = 600;
pub const SESSION_GRANT_DEFAULT_SECS: u64 = 300;

/// 把配置里的秒数收敛成实际生效的秒数（§2.3.1）。
///
/// 返回 `None` = 功能关闭（配 0）。**上界在这里强制**，
/// 不依赖调用方记得检查 —— 安全边界应该由一个函数说了算。
pub fn effective_session_grant_ttl(configured: u64) -> Option<u64> {
    if configured == 0 {
        None
    } else {
        Some(configured.min(SESSION_GRANT_MAX_SECS))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub device_name: String,
    pub transfer_port: u16,
    pub discovery_port: u16,
    pub auto_receive: bool,
    pub autostart: bool,
    pub receive_dir: PathBuf,

    /// **来源网段白名单**：只接受来自这些网段的连接（CIDR 列表）。
    ///
    /// 空列表 = **不限制**（保持既有行为）。设了之后，配对与传输都必须来自
    /// 白名单里的网段，见 `auth_policy::subnet_verdict`。
    ///
    /// ## 为什么需要它
    ///
    /// 实测：传输端口绑在 `0.0.0.0`（所有网卡），而 Windows 防火墙的放行
    /// 规则作用域是 `Private, Public` —— **包含公用网络**。用户在首次运行的
    /// 弹窗上点一次「允许」，公网那道门就也开了。此后只要路由器做了端口转发、
    /// 或机器拿到公网 IPv4、或有全局可路由 IPv6，应用层**不会有任何东西
    /// 拒绝**。
    ///
    /// 防火墙是第一道，它挡不住"用户点了允许"这件事；这道是第二道。
    ///
    /// 常用写法：`192.168.31.0/24`（家里 Wi-Fi）、`100.64.0.0/10`（ZeroTier）。
    /// 无 `/` 时按 `/24` 处理。
    #[serde(default)]
    pub allowed_peer_subnets: Vec<String>,

    #[serde(default = "default_log_level")]
    pub log_level: String,
    #[serde(default = "default_max_log_size_mb")]
    pub max_log_size_mb: u32,
    #[serde(default = "default_max_records")]
    pub max_history_records: u32,
    #[serde(default = "default_retention_days")]
    pub record_retention_days: u32,
    /// 发现服务绑定的地址。默认 0.0.0.0 (监听所有网卡)。
    /// 单机多实例 / 集成测试时可以改绑到指定回环地址, 避免互相抢占端口。
    #[serde(default = "default_discovery_bind")]
    pub discovery_bind: String,
    /// 传输服务绑定的地址。默认 0.0.0.0 (监听所有网卡)。
    /// 单机测试时可以改绑到 127.0.0.1 回环地址, 避免触发系统防火墙弹窗。
    #[serde(default = "default_transfer_bind")]
    pub transfer_bind: String,
    /// 界面主题: dark | light
    #[serde(default = "default_theme")]
    pub theme: String,
    /// 人工审批等待秒数（§9.8.3）。
    ///
    /// 旧实现硬编码 60s。跨地域场景（§9.8）下对方可能在路上 / 无网，
    /// 60s 大概率不够，而**超时即直接拒绝**（fail-closed）⇒ 用户会频繁
    /// 遇到"明明想收却被拒"。改为可配，默认仍为 60s 以保持既有行为。
    #[serde(default = "default_approval_timeout")]
    pub approval_timeout_secs: u64,
    /// 「同类操作短期授权」的有效秒数（§2.3.1）。
    ///
    /// 用户在审批弹窗里点「允许本次，并在 X 分钟内免重复确认」时，
    /// 写入 `session_grants` 的那张授权按这个秒数过期。
    ///
    /// ## 为什么必须有上界
    ///
    /// 这张授权的安全前提是"短"。一旦允许配成几小时，
    /// 它在用户心智里就等于 `permanent` —— 而那正是
    /// `session` 这一档**存在的理由**（每次都要确认）。
    /// 所以：
    ///
    /// - **默认 300s（5 分钟）** —— 够"连着发几个文件"用完；
    /// - **硬上限 [`SESSION_GRANT_MAX_SECS`]（10 分钟）** ——
    ///   读取时 `min(配置, 上限)`，配大了也只生效 10 分钟。
    ///   这条上界是**代码里的常量**而不是配置项，
    ///   因为它守的是安全属性，不是偏好。
    ///
    /// 配 0 = 关闭这个功能（弹窗里不出现第三个按钮）。
    #[serde(default = "default_session_grant_ttl")]
    pub session_grant_ttl_secs: u64,
    /// 是否后台静默检查更新 (桌面端)。
    ///
    /// 默认开启: 飞梭是托盘常驻应用, 用户可能几周不开一次主界面,
    /// 关掉这个开关意味着新版本要靠用户自己想起来才拿得到。
    /// 该字段由桌面端宿主读写, core 本身不消费它。
    #[serde(default = "default_auto_check_update")]
    pub auto_check_update: bool,
    /// 安装/升级时是否自动创建桌面图标（桌面端偏好）。
    /// 仅供安装器读取，程序运行时不创建也不删除任何图标。
    #[serde(default = "default_create_desktop_shortcut")]
    pub create_desktop_shortcut: bool,
    /// 最大并发传输任务数，默认 3，取值范围 1..=10
    #[serde(default = "default_max_concurrent_transfers")]
    pub max_concurrent_transfers: u32,
    /// 发现信标发送间隔（秒）。越大越省电，发现延迟也越大。
    ///
    /// 单播兜底与设备在线 TTL 都按这个值联动，避免出现"信标 30 秒一次、
    /// 20 秒就把设备判离线"这种自相矛盾的配置。
    #[serde(default = "default_discovery_interval")]
    pub discovery_interval_secs: u64,
    /// 最近一次**检查更新跑完**的时刻（RFC3339 UTC；空 = 从未检查过）。
    ///
    /// 为什么必须落盘而不是只放内存：飞梭是托盘常驻应用，用户可能几周不
    /// 打开一次设置页。只看一眼却显示"尚未检查"会让人以为检查功能没在跑，
    /// 或者以为自己在开机后已经点过了 —— 两种猜测都是错的。
    /// 该字段由桌面端宿主读写，core 本身不消费它。
    #[serde(default)]
    pub last_update_check_utc: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let default_name = device_display_name();

        Self {
            device_name: default_name,
            transfer_port: DEFAULT_TRANSFER_PORT,
            discovery_port: DEFAULT_DISCOVERY_PORT,
            auto_receive: true,
            autostart: true,
            receive_dir: default_receive_dir(),
            log_level: default_log_level(),
            max_log_size_mb: default_max_log_size_mb(),
            max_history_records: default_max_records(),
            record_retention_days: default_retention_days(),
            discovery_bind: default_discovery_bind(),
            transfer_bind: default_transfer_bind(),
            theme: "dark".to_string(),
            auto_check_update: default_auto_check_update(),
            create_desktop_shortcut: default_create_desktop_shortcut(),
            max_concurrent_transfers: default_max_concurrent_transfers(),
            discovery_interval_secs: default_discovery_interval(),
            approval_timeout_secs: default_approval_timeout(),
            session_grant_ttl_secs: default_session_grant_ttl(),
            // 空 = 不限制来源网段。见 `allowed_peer_subnets` 的注释：
            // 不默认收紧是为了不改变既有行为，但界面上必须能看出"当前未设置"。
            allowed_peer_subnets: Vec::new(),
            // 从未检查过 —— 界面上会显示"尚未检查"，第一次检查完成后写入。
            last_update_check_utc: None,
        }
    }
}

/// 应用私有数据目录 (存放配置 / 信任库 / 私钥)。
///
/// 显式设置 `FEISUO_APP_DIR` 可覆盖 —— Android 宿主需要在启动时把它
/// 指向 app 私有目录, 而不是让 core 去猜平台约定。
pub fn resolve_app_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("FEISUO_APP_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    #[cfg(target_os = "android")]
    {
        // Android 的 XDG 变量基本都不存在, dirs::data_local_dir() 会返回 None,
        // 旧代码因此退化成相对路径 "./.feisuo" —— CWD 不可持久化, 每次启动都是新目录。
        PathBuf::from("/data/data/net.findfine.feisuo/files")
    }

    #[cfg(not(target_os = "android"))]
    {
        dirs::data_local_dir()
            .map(|d| d.join("feisuo"))
            .unwrap_or_else(|| PathBuf::from(".feisuo"))
    }
}

impl AppConfig {
    pub fn get_app_dir() -> PathBuf {
        resolve_app_dir()
    }

    pub fn get_log_dir() -> PathBuf {
        Self::get_app_dir().join("logs")
    }

    pub fn get_log_file_path() -> PathBuf {
        Self::get_log_dir().join("feisuo.log")
    }

    pub fn config_path() -> PathBuf {
        Self::get_app_dir().join("config.json")
    }

    /// 读取配置。文件缺失或内容损坏时回落到默认值并重写配置文件。
    /// 平台约定目录下的入口 (桌面端用)。
    pub fn load_or_default() -> Self {
        Self::load_or_default_in(&Self::get_app_dir())
    }

    /// 在指定目录下读取配置。
    ///
    /// 沙箱平台 (Android / iOS) 必须走这个入口: 平台目录只能由宿主
    /// 通过 `context.filesDir` 得知, core 猜不到, 猜错会导致配置与
    /// 设备指纹每次冷启动都落到不同位置。
    pub fn load_or_default_in(app_dir: &Path) -> Self {
        let path = app_dir.join("config.json");
        if path.exists() {
            if let Ok(content) = std::fs::read_to_string(&path) {
                match serde_json::from_str::<AppConfig>(&content) {
                    Ok(mut cfg) => {
                        // 枚举字段越界时归位, 避免脏数据把 UI 卡死
                        if !matches!(cfg.theme.as_str(), "dark" | "light") {
                            cfg.theme = default_theme();
                        }
                        if !matches!(cfg.log_level.as_str(), "INFO" | "DEBUG" | "WARN" | "ERROR") {
                            cfg.log_level = default_log_level();
                        }
                        // 发现间隔越界时收敛。0 不是"关闭发现"——历史配置里
                        // 根本没这个字段，0 只可能来自手工误改，按 3 秒处理。
                        let effective = effective_discovery_interval(cfg.discovery_interval_secs);
                        if effective != cfg.discovery_interval_secs {
                            tracing::warn!(
                                "发现间隔 {} 秒越界, 已收敛到 {} 秒",
                                cfg.discovery_interval_secs,
                                effective
                            );
                            cfg.discovery_interval_secs = effective;
                        }
                        // 设备名无条件消毒, 不只是判空:
                        // 配置文件是可以被手工改的, 里面塞一个带 `\n` 的名字
                        // 会让广播出去的信标污染对端 UI 与日志。存回消毒后的值,
                        // 保证"本机看到的"与"对端看到的"始终是同一个名字。
                        cfg.device_name = sanitize_device_name(&cfg.device_name);
                        if cfg.discovery_bind.trim().is_empty()
                            || cfg.discovery_bind.parse::<std::net::IpAddr>().is_err()
                        {
                            tracing::warn!(
                                "发现服务绑定地址 {:?} 非法, 已重置为 0.0.0.0",
                                cfg.discovery_bind
                            );
                            cfg.discovery_bind = default_discovery_bind();
                        }
                        if cfg.transfer_bind.trim().is_empty()
                            || cfg.transfer_bind.parse::<std::net::IpAddr>().is_err()
                        {
                            tracing::warn!(
                                "传输服务绑定地址 {:?} 非法, 已重置为 0.0.0.0",
                                cfg.transfer_bind
                            );
                            cfg.transfer_bind = default_transfer_bind();
                        }
                        // Android: 收件目录若落在应用私有目录里，说明当初没拿到
                        // 存储权限。那种目录文件管理器进不去，用户看到的是
                        // "打开文件夹，文件无法访问"。现在有权限了就迁回公共目录，
                        // 并立刻落盘 —— 只在真的迁移时写一次配置。
                        #[cfg(target_os = "android")]
                        {
                            if let Some(fixed) = migrate_private_receive_dir(
                                &cfg.receive_dir,
                                app_dir,
                                Path::new(ANDROID_PUBLIC_RECEIVE_DIR),
                            ) {
                                tracing::info!(
                                    "收件目录已从应用私有空间迁回公共目录: {} -> {}",
                                    cfg.receive_dir.display(),
                                    fixed.display()
                                );
                                cfg.receive_dir = fixed;
                                let _ = cfg.save_in(app_dir);
                            }
                        }
                        return cfg;
                    }
                    Err(e) => {
                        // 配置损坏时不能让整个应用起不来: 备份后重建默认配置
                        tracing::warn!("配置文件解析失败({}), 已备份并重建默认配置: {}", e, path.display());
                        let _ = std::fs::rename(&path, path.with_extension("json.corrupt"));
                    }
                }
            }
        }
        let default_cfg = Self::default();
        let _ = default_cfg.save_in(app_dir);
        default_cfg
    }

    /// 原子保存: 先写临时文件再 rename, 避免写一半掉电导致配置损坏。
    pub fn save(&self) -> Result<()> {
        self.save_in(&Self::get_app_dir())
    }

    /// 保存到指定目录 (沙箱平台入口)。
    pub fn save_in(&self, app_dir: &Path) -> Result<()> {
        if !app_dir.exists() {
            std::fs::create_dir_all(app_dir)?;
        }
        let content = serde_json::to_string_pretty(self)?;
        let target = app_dir.join("config.json");
        let tmp = target.with_extension("json.tmp");
        std::fs::write(&tmp, content)?;
        // 某些文件系统上 rename 覆盖已存在文件会失败, 先移除旧文件再重命名
        if target.exists() {
            let _ = std::fs::remove_file(&target);
        }
        std::fs::rename(&tmp, &target)?;
        Ok(())
    }
}

/// 设备在局域网上显示的名字。
///
/// 旧实现只读 `COMPUTERNAME` / `HOSTNAME` 两个 Windows 环境变量,
/// 在 Linux / macOS / Android 上恒定拿不到, 全部设备都会显示成同一个
/// "我的设备" —— 局域网上出现多个同名设备, 用户根本分不清谁是谁。
fn device_display_name() -> String {
    // 1. 显式配置过就用配置
    if let Ok(name) = std::env::var("FEISUO_DEVICE_NAME") {
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            return sanitize_device_name(trimmed);
        }
    }
    // 2. 平台原生方式
    #[cfg(target_os = "windows")]
    {
        if let Ok(host) = std::env::var("COMPUTERNAME") {
            if !host.trim().is_empty() {
                return sanitize_device_name(&host);
            }
        }
    }
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        // Android 没有 hostname 环境变量, 读系统属性 android.os.Build.MODEL
        let model = android_build_model();
        if let Some(m) = model {
            if !m.trim().is_empty() {
                return sanitize_device_name(&m);
            }
        }
    }
    // 3. 通用兜底: 主机名
    for key in ["HOSTNAME", "HOST"] {
        if let Ok(host) = std::env::var(key) {
            if !host.trim().is_empty() {
                return sanitize_device_name(&host);
            }
        }
    }
    // 4. 与身份指纹关联, 保证同一台设备每次启动名字稳定
    if let Some(id) = crate::security::DeviceIdentity::current_device_id_hint() {
        // 取指纹尾部 6 位: 头部对所有设备都是 "feisuo-", 没有区分度
        let tail: String = id.chars().skip(id.len().saturating_sub(6)).collect();
        return format!("飞梭-{}", tail);
    }
    DEFAULT_DEVICE_NAME.to_string()
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn android_build_model() -> Option<String> {
    // Android 上没有 getprop 命令, 直接读系统属性文件
    let props = [
        "/system/build.prop",
        "/vendor/build.prop",
        "/default.prop",
    ];
    for p in props {
        if let Ok(content) = std::fs::read_to_string(p) {
            for line in content.lines() {
                if let Some(rest) = line.strip_prefix("ro.product.model=") {
                    let v = rest.trim();
                    if !v.is_empty() {
                        return Some(v.to_string());
                    }
                }
            }
        }
    }
    None
}

/// 设备名消毒后为空时的兜底名。改它（含做多语言）只改这一处。
pub const DEFAULT_DEVICE_NAME: &str = "飞梭设备";

/// 去控制字符、trim、截 32 字符；结果可能为空。
fn clean_device_name(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(32)
        .collect()
}

/// 设备名会直接广播给局域网内其他设备, 必须消毒:
/// 空串、控制字符、超长、纯空白都会让对端 UI 排版错乱。
pub fn sanitize_device_name(raw: &str) -> String {
    let cleaned = clean_device_name(raw);
    if cleaned.is_empty() {
        DEFAULT_DEVICE_NAME.to_string()
    } else {
        cleaned
    }
}

/// 用户改名入口用：消毒后为空就报错，不静默退回默认名。
/// 判据是「消毒后是否为空」，不能拿结果去比默认名的文字——默认名一改或翻译就会失效。
pub fn validate_device_name(raw: &str) -> std::result::Result<String, &'static str> {
    if raw.trim().is_empty() {
        return Err("设备名称不能为空");
    }
    let cleaned = clean_device_name(raw);
    if cleaned.is_empty() {
        return Err("设备名称含有无效字符 (控制字符 / 纯空白)");
    }
    Ok(cleaned)
}

/// 各平台默认的收件落盘目录。
///
/// 旧实现无条件用 `dirs::home_dir()/feisuo`:
/// 在 Android 上 home_dir 往往是 `None`(拿到就退化成相对路径 `./feisuo`),
/// 而 Android 应用的 CWD 不是可持久化位置, 配置重启后即失效。
fn default_receive_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        // Android 公共下载目录: 用户能在文件管理器里直接找到。
        //
        // 判断用 `directory_is_writable` 而不是 `create_dir_all` 的返回值:
        // 目录已存在时后者直接返回 Ok, 哪怕我们一点写权限都没有 —— 那样
        // 收件目录会指向一个"看起来存在、写进去全失败"的地方。
        let dir = PathBuf::from(ANDROID_PUBLIC_RECEIVE_DIR);
        if directory_is_writable(&dir) {
            return dir;
        }
        // 无外部存储权限时退回应用私有目录(一定能建)。
        // 见 `migrate_private_receive_dir`: 拿到权限后会自动迁回去。
        return PathBuf::from(ANDROID_PRIVATE_RECEIVE_DIR);
    }

    #[cfg(not(target_os = "android"))]
    {
        dirs::home_dir()
            .map(|h| h.join("feisuo"))
            .unwrap_or_else(|| PathBuf::from("./feisuo"))
    }
}

/// Android 公共下载目录 —— 文件管理器能直接打开的那个。
pub const ANDROID_PUBLIC_RECEIVE_DIR: &str = "/sdcard/Download/feisuo";

/// Android 兜底用的应用私有目录。
///
/// ⚠️ 这个目录**任何第三方文件管理器都进不去**（Android 11+ 连
/// `/sdcard/Android/data` 都不许浏览）。它只适合"暂时先收下来别丢"，
/// 不能当成正常落盘位置 —— 见 [`migrate_private_receive_dir`]。
pub const ANDROID_PRIVATE_RECEIVE_DIR: &str = "/data/data/net.findfine.feisuo/files/feisuo";

/// 把"落在应用私有目录里"的收件目录迁回公共目录。
///
/// ## 这条修复回答的是"安卓端打开文件夹，文件无法访问"
///
/// `default_receive_dir()` 在**没有存储权限**时会静默退回应用私有目录。
/// 那是应用沙箱内部，文件管理器根本进不去 —— 用户点「打开接收目录」，
/// 要么只看到一句"打不开"，要么打开一个空目录。更糟的是这个路径会
/// **落盘**：等用户后来授予了「所有文件访问权限」，配置里的旧路径不会
/// 自己变回来，于是"权限给了，文件还是找不到"。
///
/// 所以每次加载配置都校正一次（只在 Android 上调用）。三条约束：
/// - `current` 必须确实在 `app_dir` 之内 —— 用户显式指定的其他目录
///   （外置 SD 卡等）不能被覆盖；
/// - `public_default` 必须**真的可写** —— 没权限时硬搬过去等于把文件
///   写丢，宁可继续用私有目录；
/// - 纯函数 + 参数化，桌面端也能跑它的单测。
pub fn migrate_private_receive_dir(
    current: &Path,
    app_dir: &Path,
    public_default: &Path,
) -> Option<PathBuf> {
    if !is_app_private_dir(current, app_dir) {
        return None;
    }
    if current == public_default {
        return None;
    }
    if !directory_is_writable(public_default) {
        return None;
    }
    Some(public_default.to_path_buf())
}

/// `current` 是否就是（或位于）应用的私有数据目录。
///
/// 只写 `is_within(current, app_dir)` 是不够的，原因是 Android 上一个目录
/// 有两个名字：`/data/data/<pkg>/...` 与 `/data/user/0/<pkg>/...`。而
/// `is_within` 依赖 `canonicalize`，**目录还不存在时会失败** ——
/// 恰恰是"全新安装、还没收到过任何文件"的一刻才会走到私有兜底，那一刻
/// 这个私有目录往往真的还不存在。于是 `is_within` 返回 false，迁移永远
/// 不发生，而症状仍是"权限给了，文件还是找不到"。
///
/// 所以再按路径别名比一次：把 `/data/data/` 视同 `/data/user/0/`。
/// `cfg(test)` 也编译这一段，好让桌面端能直接测这条判据。
fn is_app_private_dir(current: &Path, app_dir: &Path) -> bool {
    if crate::storage::is_within(current, app_dir) {
        return true;
    }
    if crate::storage::is_within(&android_path_alias(current), &android_path_alias(app_dir)) {
        return true;
    }
    false
}

/// 把 `/data/data/<pkg>/...` 换成 `/data/user/0/<pkg>/...`（两者是同一处）。
///
/// 非该前缀的路径原样返回。
fn android_path_alias(path: &Path) -> PathBuf {
    const LEGACY: &str = "/data/data/";
    const MODERN: &str = "/data/user/0/";
    let s = path.to_string_lossy();
    match s.strip_prefix(LEGACY) {
        Some(rest) => PathBuf::from(format!("{}{}", MODERN, rest)),
        None => path.to_path_buf(),
    }
}

/// 目录是否真的能写。
///
/// ⚠️ `create_dir_all` 成功**不等于**能写：目录已存在时它直接返回 Ok，
/// 哪怕我们对它一点写权限都没有。真正可信的判据是写一个探针文件再删掉 ——
/// 迁移目录是"把收件位置换个地方"，判断错了会让之后收到的文件全部写失败。
fn directory_is_writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".feisuo-write-probe");
    match std::fs::write(&probe, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn validate_device_name_rejects_empty_and_control_only() {
        assert!(validate_device_name("   ").is_err());
        assert!(validate_device_name("\u{1}\u{7}\n").is_err());
        // 用户就想叫默认名时必须放行（旧实现靠比较默认名文字，这里是回归点）
        assert_eq!(validate_device_name(DEFAULT_DEVICE_NAME).unwrap(), DEFAULT_DEVICE_NAME);
        assert_eq!(validate_device_name(" 书房\n电脑 ").unwrap(), "书房电脑");
    }

    #[test]
    fn sanitize_device_name_falls_back_to_default() {
        assert_eq!(sanitize_device_name("\u{1}"), DEFAULT_DEVICE_NAME);
        assert_eq!(sanitize_device_name(&"长".repeat(40)).chars().count(), 32);
    }

    use super::*;
    use std::fs;

    /// 私有目录里那条收件路径必须能迁回公共目录。
    ///
    /// 真实故障链：Android 11+ 没有「所有文件访问权限」→ 公共目录建不出来
    /// → 退回 `/data/data/<pkg>/files/feisuo`（文件管理器进不去）→ 用户
    /// 后来授予权限，配置里那条私有路径**不会自己变回来**。这条测试钉住
    /// "再次加载配置时会迁回去"。
    #[test]
    fn private_receive_dir_is_migrated_to_public() {
        let base = std::env::temp_dir().join(format!("feisuo-cfg-migrate-{}", std::process::id()));
        let app_dir = base.join("app");
        let public = base.join("public-download");
        let private = app_dir.clone();
        fs::create_dir_all(&app_dir).unwrap();

        assert_eq!(
            migrate_private_receive_dir(&private, &app_dir, &public),
            Some(public.clone()),
            "私有目录里的收件路径在有写权限时必须迁回公共目录"
        );
        let _ = fs::remove_dir_all(&base);
    }

    /// 用户自己指定的、不在应用私有目录里的收件路径不能被改写。
    ///
    /// 迁移的判据是"这条路径当初是不是被逼到私有目录的"，而不是
    /// "界面想不想用默认值"。拿走用户选的外置 SD 卡路径会直接改变落盘位置。
    #[test]
    fn user_chosen_receive_dir_is_left_alone() {
        let base = std::env::temp_dir().join(format!("feisuo-cfg-keep-{}", std::process::id()));
        let app_dir = base.join("app");
        let public = base.join("public-download");
        let chosen = base.join("sdcard-2").join("feisuo");
        fs::create_dir_all(&app_dir).unwrap();

        assert_eq!(
            migrate_private_receive_dir(&chosen, &app_dir, &public),
            None,
            "不在应用私有目录里的路径绝不能迁移"
        );
        let _ = fs::remove_dir_all(&base);
    }

    /// 公共目录不可写时必须保持原样。
    ///
    /// 硬搬到一个写不进去的目录，结果是**之后收到的文件全部失败** ——
    /// 比"文件在私有目录里"更糟：至少后者还能从应用内拿到。
    #[test]
    fn unwritable_public_dir_is_not_adopted() {
        let base = std::env::temp_dir().join(format!("feisuo-cfg-unwritable-{}", std::process::id()));
        let app_dir = base.join("app");
        // 用一个**普通文件**占据目标路径：create_dir_all 必然失败。
        let blocker = base.join("not-a-dir");
        fs::create_dir_all(&app_dir).unwrap();
        fs::create_dir_all(&base).unwrap();
        fs::write(&blocker, b"x").unwrap();

        assert_eq!(
            migrate_private_receive_dir(&app_dir, &app_dir, &blocker),
            None,
            "目标目录建不出来时不能迁过去"
        );
        let _ = fs::remove_dir_all(&base);
    }

    /// `/data/data/<pkg>` 与 `/data/user/0/<pkg>` 必须被认成同一处。
    ///
    /// 这条不是理论推演：Android 上这两个前缀指向同一个目录，而
    /// `is_within` 依赖 `canonicalize`，**目录还不存在时会失败** —— 恰恰
    /// 是全新安装、还没收到过任何文件的一刻才会走到私有兜底，那一刻这个
    /// 目录往往真的不存在。漏掉别名比较的后果是迁移永远不发生，症状仍是
    /// "权限给了，文件还是找不到"。
    #[test]
    fn private_dir_is_recognized_through_the_data_data_alias() {
        let base = std::env::temp_dir().join(format!("feisuo-cfg-alias-{}", std::process::id()));
        let public = base.join("public-download");
        fs::create_dir_all(&base).unwrap();

        // 两个都不在磁盘上：真实场景就是"还没收到过文件"。
        let legacy = Path::new("/data/data/net.findfine.feisuo/files/feisuo");
        let modern = Path::new("/data/user/0/net.findfine.feisuo/files/feisuo");

        assert_eq!(
            migrate_private_receive_dir(legacy, modern, &public),
            Some(public.clone()),
            "旧前缀写下的私有收件路径必须仍能被认出并迁回公共目录"
        );
        let _ = fs::remove_dir_all(&base);
    }
}
