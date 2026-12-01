//! 移动端宿主的引擎生命周期管理。
//!
//! 与 [`crate::mobile`] 的分工:
//! - **本模块**: 引擎单例、runtime、启动/停止/查询。纯 Rust, **无任何 FFI**,
//!   因此可以在桌面上直接跑单元测试 —— 而 JNI 那一层薄得几乎无法出错,
//!   真正容易错的是这里(端口占用、重复启动、启动失败后的状态)。
//! - [`crate::mobile`]: 只做 JNI 符号导出与字符串编解码, 仅在 Android 构建。
//!
//! 为什么值得单独拆一层:
//! 原先这些逻辑全部写在 `extern "C"` 函数里, 意味着"引擎到底能不能在
//! 一个陌生目录里起来、重复启动会不会炸、停止后能不能重启"这几件事
//! **一次都没被验证过** —— Android 端又没有真机联调, 于是它们处于
//! "看起来对但完全没证据"的状态。拆开后这些性质可以用普通测试锁住。
//!
//! @author xudong.hua,gemini
//! @since 2026-09-30 18:40 星期三

use std::collections::HashMap;
use std::sync::{Arc, Condvar, LazyLock, Mutex, OnceLock};

use crate::error::FeisuoError;
use crate::protocol::{ApprovalAction, ApprovalRequest};
use crate::transport::{TransferProgress, TransferStatus};
use crate::FeisuoEngine;

/// 进程内引擎单例。
///
/// 移动端宿主会在 `Service.onCreate` 与 `MainActivity.onCreate` 两处请求启动,
/// 而 `start()` 绑定的是固定端口 —— 第二次启动必然因端口被自己占住而失败。
/// Kotlin 侧有 `started` 标志做幂等, 但那只是应用层约定; 这里再兜一层底,
/// 保证即使有人漏了那个判断也不会把引擎搞坏。
static ENGINE: Mutex<Option<EngineSlot>> = Mutex::new(None);

/// 最近一次 oot() 的失败原因（成功时清空）。
static LAST_BOOT_ERROR: Mutex<String> = Mutex::new(String::new());

/// 句柄无效时返回给宿主侧的哨兵值。
///
/// 0 明确表示"没起来": 启动失败时必须能被一眼分辨,
/// 否则 0 会被当成合法句柄存进 `FeisuoRuntime.engine`。
pub const INVALID_HANDLE: i64 = 0;

/// 驱动引擎内部 async 任务的 Tokio runtime。
///
/// 移动端没有桌面端那样的 main loop, 必须自建。
/// 用 `OnceLock` 延迟到首次使用: 在静态初始化阶段建 runtime 会与
/// runtime 自身的线程池初始化互相等待, 直接死锁。
static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

/// 取进程内共享 runtime。首次调用时才真正构建。
pub fn runtime() -> &'static tokio::runtime::Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            // 2 个 worker 足够: 网络 IO 为主, 磁盘重活都走 spawn_blocking
            .worker_threads(2)
            .thread_name("feisuo-core")
            .enable_all()
            .build()
            .expect("构建 core tokio runtime 失败")
    })
}

struct EngineSlot {
    engine: Arc<FeisuoEngine>,
}

/// 把不透明句柄还原成引擎引用。
///
/// 句柄就是 `Arc::as_ptr` 的地址。**不能只用裸指针解引用**:
/// 那需要 `unsafe`, 且拿不到 Arc 的引用计数, 句柄一旦过期就是 use-after-free。
/// 这里走 `Weak` 升级, 拿不到就返回 None。
fn engine_for_handle(handle: i64) -> Option<Arc<FeisuoEngine>> {
    if handle == INVALID_HANDLE {
        return None;
    }
    let guard = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    let slot = guard.as_ref()?;
    let ptr = Arc::as_ptr(&slot.engine) as i64;
    if ptr != handle {
        return None;
    }
    Some(slot.engine.clone())
}

/// 在指定数据目录上初始化并启动引擎, 返回不透明句柄; 失败返回
/// [`INVALID_HANDLE`]。
///
/// 幂等: 引擎已在运行时直接返回原句柄, **不会**重复绑定端口。
///
/// **关于事件接收端**（重要，不要照抄到桌面端）:
/// `init_in` 会一并返回设备发现 / 传输进度 / 人工审批三个
/// `broadcast::Receiver`。这里只保留 `engine`，另外两路做内部转发:
/// - 设备发现没有 UI 消费，直接丢弃；
/// - 传输进度交给 [`install_progress_forwarder`]，折算成"是否有活跃传输"
///   供宿主阻塞等待，用来在传输期持有 CPU / Wi-Fi 唤醒锁；
/// - **人工审批通道一旦没有订阅者，服务端会 fail-closed 直接拒绝**
///   （见 `server.rs` 的审批分支）。所以这里把它转进宿主可消费的队列。
pub fn boot(dir: &str) -> i64 {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut guard = ENGINE.lock().unwrap_or_else(|e| e.into_inner());

        // 已启动过就直接返回现有句柄, 绝不重复绑定端口
        if let Some(slot) = guard.as_ref() {
            return Ok(Arc::as_ptr(&slot.engine) as i64);
        }

        let started: std::result::Result<Arc<FeisuoEngine>, FeisuoError> =
            runtime().block_on(boot_engine(dir.to_string()));
        let engine = match started {
            Ok(e) => e,
            Err(e) => return Err(describe(&e)),
        };

        let id = Arc::as_ptr(&engine) as i64;
        *guard = Some(EngineSlot { engine });
        Ok(id)
    }));

    match result {
        Ok(Ok(id)) => {
            if let Ok(mut slot) = LAST_BOOT_ERROR.lock() {
                slot.clear();
            }
            id
        }
        Ok(Err(msg)) => {
            log_error(&format!("引擎启动失败: {}", msg));
            if let Ok(mut slot) = LAST_BOOT_ERROR.lock() {
                *slot = msg;
            }
            INVALID_HANDLE
        }
        Err(_) => {
            log_error("引擎启动时发生 panic, 已在边界拦截");
            if let Ok(mut slot) = LAST_BOOT_ERROR.lock() {
                *slot = "引擎启动时发生 panic, 已在边界拦截".into();
            }
            INVALID_HANDLE
        }
    }
}

/// 真正执行初始化。独立成函数而不是内联 async block: async block 的输出
/// 类型由最后一个表达式决定, 外面再套 `?` 时编译器经常反推不出 error
/// 泛型, 直接报 "cannot infer type of the type parameter `E`"。
async fn boot_engine(dir: String) -> std::result::Result<Arc<FeisuoEngine>, FeisuoError> {
    let handles = FeisuoEngine::init_in(std::path::PathBuf::from(dir)).await?;
    // 设备发现事件在移动端没有 UI 消费, 直接丢弃
    drop(handles.devices);
    // 传输进度不能丢: Android 宿主拿它驱动"传输期唤醒锁"。
    // 转发器在 core 内部把每个 transfer_id 的开始/结束折算成 0/1 状态,
    // 宿主只需要一个阻塞等待接口, 不需要订阅 256 容量的广播流。
    install_progress_forwarder(handles.progress);
    // approval **不能**像设备发现那样直接丢弃。丢弃接收端后
    // `approval_tx.send()` 必然返回 Err, 传输服务端就会 fail-closed
    // 拒绝所有未受信设备 —— 也就是"任何电脑都无法向本机投递文件",
    // 而宿主连"有传输在等你确认"这件事都看不到。
    install_approval_forwarder(handles.approval);
    let engine = Arc::new(handles.engine);
    engine.start().await?;
    Ok(engine)
}

/// 停止引擎。句柄无效 / 不匹配 / 引擎本就未启动时都是安全的空操作。
pub fn shutdown(handle: i64) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut guard = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        // 句柄不匹配说明调用方拿到了过期句柄, 直接忽略而不是停错引擎
        match guard.as_ref() {
            Some(slot) if Arc::as_ptr(&slot.engine) as i64 == handle => {}
            _ => return,
        }
        if let Some(slot) = guard.take() {
            // stop() 只置关闭信号, 不会阻塞, 因此在已关闭的 runtime 上也安全
            slot.engine.stop();
        }
        // 引擎停了但传输状态没清的话，宿主的唤醒锁会一直挂着 ——
        // 那正是"点了停止，手机还在发烫"的来源。
        if let Ok(mut ids) = ACTIVE_TRANSFERS.lock() {
            ids.clear();
        }
        TRANSFER_CV.notify_all();
    }));
}

/// 取当前引擎的真实句柄；未启动时返回 [`INVALID_HANDLE`]。
///
/// 给 JNI 层用。JNI 方法签名里没有句柄参数（Kotlin 侧的 external 声明
/// 只有业务参数），所以必须由核心自己把当前句柄取出来 —— 传字面量 0
/// 会被 [`engine_for_handle`] 判为无效句柄，所有读取接口静默返回空值。
pub fn current_handle() -> i64 {
    let guard = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    match guard.as_ref() {
        Some(slot) => Arc::as_ptr(&slot.engine) as i64,
        None => INVALID_HANDLE,
    }
}

/// 引擎是否已启动。
pub fn is_running() -> bool {
    let guard = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    guard.is_some()
}

/// 取本机设备指纹; 引擎未启动或句柄不匹配时返回空串。
pub fn device_id(handle: i64) -> String {
    match engine_for_handle(handle) {
        Some(e) => e.identity.device_id.clone(),
        None => String::new(),
    }
}

/// 取当前配置的 JSON 快照; 引擎未启动或句柄不匹配时返回空串。
pub fn config_json(handle: i64) -> String {
    let Some(engine) = engine_for_handle(handle) else {
        return String::new();
    };
    // clone 出一份快照再序列化, 不在 await 期间持有读锁。
    // 读锁本身不会失败, 所以这里直接拿快照, 不做多余的 Result 包装。
    let cfg = runtime().block_on(async { engine.config.read().await.clone() });
    match serde_json::to_string(&cfg) {
        Ok(j) => j,
        Err(e) => {
            log_error(&format!("序列化配置失败: {}", e));
            String::new()
        }
    }
}

/// 修改本机设备名（Android 宿主用）。
///
/// ## 为什么逻辑放在这里而不是 Kotlin
///
/// 设备名会写进 `config.json`、广播到整个局域网、并成为对端传输记录里的
/// `peer_name`。消毒规则（控制字符 / 长度上限 / 空串）只允许存在一份，
/// 否则宿主与桌面端会对同一个名字给出两种判断。所以消毒与落盘都走
/// core，Kotlin 只负责把用户敲的字交进来、把中文错误显示出去。
///
/// 返回 `Err(可展示的中文原因)`。写入顺序是"先落盘再换内存"：
/// 落盘失败时运行中的配置保持原样，不会出现"界面上是新的、重启后变回去"。
///
/// 设备名**不是**所有东西都立刻跟着变：发现信标每轮都重新读配置
/// （`discovery::build_beacon`），所以最长一个广播周期内对端就会看到新名字；
/// 而已经写进历史与信任库的旧名字是历史事实，不回写。
pub fn set_device_name(handle: i64, raw: &str) -> std::result::Result<(), String> {
    let Some(engine) = engine_for_handle(handle) else {
        return Err("引擎未启动".to_string());
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("设备名称不能为空".to_string());
    }
    let cleaned = crate::config::sanitize_device_name(trimmed);
    // 输入全是非法字符时, 消毒会退化成默认名 —— 必须报错而不是
    // 静默把用户的设备改名成"飞梭设备"(那种"我明明改了却变回去"最费解)。
    if cleaned == "飞梭设备" && trimmed != "飞梭设备" {
        return Err("设备名称含有无效字符 (控制字符 / 纯空白)".to_string());
    }
    let app_dir = engine.app_dir.clone();
    runtime().block_on(async {
        let mut cfg = engine.config.write().await;
        let mut next = cfg.clone();
        next.device_name = cleaned;
        next.save_in(&app_dir).map_err(|e| format!("保存配置失败: {}", e))?;
        *cfg = next;
        Ok(())
    })
}

/// 切换发现服务的待命模式（Android 宿主用）。
///
/// 待命时只向信任库里的已知端点单播、不发组播/广播；宿主据此释放
/// `MulticastLock` 让 Wi-Fi 深睡。接收循环不变，单播 Probe 仍会应答。
/// 状态存在发现服务里，广播循环每轮读取，下一轮立即生效。
pub fn set_discovery_standby(handle: i64, standby: bool) -> std::result::Result<(), String> {
    let Some(engine) = engine_for_handle(handle) else {
        return Err("引擎未启动".to_string());
    };
    engine.discovery.set_standby(standby);
    Ok(())
}

/// 前台"快扫窗口": 在 `secs` 秒内用最快档发发现信标，之后自动回到配置值。
///
/// 这是性能开关而不是省电开关 —— 用户刚打开 App、或站在配对页上时，
/// "新设备多久能出现"比这几秒的电量重要得多。它只改运行时状态，
/// **不写 config.json**，因此不会污染待机节奏，也不会被同步到桌面端。
pub fn request_fast_scan(handle: i64, secs: u64) -> std::result::Result<(), String> {
    let Some(engine) = engine_for_handle(handle) else {
        return Err("引擎未启动".to_string());
    };
    engine.discovery.request_fast_scan(secs);
    Ok(())
}

/// 强制清空单例, 让同一进程内可以反复测启动/停止。
///
/// **仅供集成测试使用。** 用 `#[doc(hidden)]` 而不是 `#[cfg(test)]`:
/// 后者只在 crate 自身的单元测试里生效, 而 `core/tests/` 下的集成测试
/// 是**外部 crate**, 看不到被 `cfg(test)` 编译掉的符号。
///
/// 生产代码绝不能调用 —— 它绕过了 `shutdown()` 的停机流程。
#[doc(hidden)]
pub fn reset_for_test() {
    let mut guard = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(slot) = guard.take() {
        slot.engine.stop();
    }
    // 与 shutdown 一致：不清的话，来回重启的测试会把残留 id 带到下一个引擎。
    if let Ok(mut ids) = ACTIVE_TRANSFERS.lock() {
        ids.clear();
    }
    TRANSFER_CV.notify_all();
}

/// 写错误日志。
///
/// 故意不依赖 Android 的 `__android_log_write`: 那需要再引一个
/// `ndk-sys` 之类的 crate 才能正确链接。当前只覆盖"启动失败"这种
/// 必须现场可见的错误, 通过返回值 + Kotlin 侧 Log 已经够定位;
/// 完整日志走 core 自己的 logger 落盘。
pub fn log_error(msg: &str) {
    tracing::error!("{}", msg);
}

/// 把引擎错误转成宿主侧能直接展示的中文描述。
pub fn describe(e: &FeisuoError) -> String {
    e.to_string()
}

/// 取最近一次 oot() 失败的原因。诊断用。
///
/// 为什么需要它：oot() 只返回 INVALID_HANDLE（0），而失败原因
/// 只进了 tracing。测试里没有初始化 logger，于是"启动失败"变成一个
/// **无法解释**的红 —— 只能看到 0，不知道是端口被占、目录不可写、
/// 还是别的。断言写不出有用的失败信息。
#[doc(hidden)]
    /// 取最近一次 `boot` 失败的原因；最近一次成功则返回空串。
    ///
    /// ## 为什么需要它
    ///
    /// `boot` 只返回 `INVALID_HANDLE`（0），而失败原因只进了 tracing。
    /// 测试里没有初始化 logger，于是"启动失败"变成一个**无法解释**的红 ——
    /// 只能看到 `0`，不知道是端口被占、目录不可写、还是别的。
    ///
    /// 这个缺口本身就浪费了一轮排查：修端口释放那两处时，我先**猜错了根因**
    /// （以为是传输端口的 bind 竞态，去加了 `bind_with_retry`），
    /// 因为失败信息只有一个 `0`。有了它，第一次跑就直接指出
    /// "无法绑定局域网发现端口 11324"。
    ///
    /// 断言写不出有用的失败信息，就等于没有断言。
pub fn last_boot_error() -> String {
    LAST_BOOT_ERROR
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// 引擎是否**已成功启动**(发现 + 传输服务都起来了)。
///
/// 必须与 `is_running()` 区分: 后者只表示单例存在(进程内构造成功),
/// 而构造成功不代表网络栈起来了 —— 端口被占用时 `boot()` 照样返回有效句柄。
/// 宿主拿这个值来决定"在线"指示灯, 用错了就会在引擎没起来时显示绿灯。
pub fn engine_is_started(handle: i64) -> bool {
    engine_for_handle(handle)
        .map(|e| e.is_started())
        .unwrap_or(false)
}

/// 最近一次启动失败的原因; 正常返回空串。
///
/// 这是**状态查询**而非一次性事件, 因此不存在"事件早于监听器注册被丢弃"
/// 的竞态 —— 宿主页面挂载后再查也一定查得到。
pub fn engine_start_error(handle: i64) -> String {
    engine_for_handle(handle)
        .and_then(|e| e.start_error())
        .unwrap_or_default()
}

/// 列出已配对设备的 JSON 快照; 引擎未启动时返回空数组串。
pub fn trusted_devices_json(handle: i64) -> String {
    let Some(engine) = engine_for_handle(handle) else {
        return "[]".to_string();
    };
    match engine.trust_store.list_devices() {
        Ok(list) => serde_json::to_string(&list).unwrap_or_else(|e| {
            log_error(&format!("序列化受信设备失败: {}", e));
            "[]".to_string()
        }),
        Err(e) => {
            log_error(&format!("读取受信设备失败: {}", e));
            "[]".to_string()
        }
    }
}

/// 设备名册（在线表 ∪ 信任库）的 JSON 快照；引擎未启动时返回 `[]`。
///
/// Android 端此前只能看到「已配对」列表，看不到"对方在不在线"：
/// 发现服务的设备表被丢弃在 `boot_engine` 里（`drop(handles.devices)`），
/// 于是配对完成后手机端**没有任何自动反馈** —— 电脑那头是不是真的连上了，
/// 用户只能靠"能不能发文件"猜。名册把在线状态、IP、端口一并交给宿主，
/// 宿主就能像桌面端一样持续显示「在线 / 5 分钟前」。
pub fn roster_json(handle: i64) -> String {
    let Some(engine) = engine_for_handle(handle) else {
        return "[]".to_string();
    };
    match runtime().block_on(engine.get_roster()) {
        Ok(list) => serde_json::to_string(&list).unwrap_or_else(|e| {
            log_error(&format!("序列化设备名册失败: {}", e));
            "[]".to_string()
        }),
        Err(e) => {
            log_error(&format!("读取设备名册失败: {}", e));
            "[]".to_string()
        }
    }
}

/// 生成一次**本机**配对码，返回 `{"pin": "...", "expires_at": 秒}`。
///
/// Android 端过去只能"输入电脑屏幕上的码"。可方向本该是双向的：
/// 手边有电脑、手机在兜里时，让电脑去连手机才是顺手的那个方向。
/// 服务端校验走的是同一个 `trust_store.verify_pair_pin`，所以这里只要
/// 把码生成出来交给宿主展示即可。
///
/// 返回 JSON 而不是裸码：宿主必须知道**什么时候过期**才能显示倒计时、
/// 到点自动换码，否则界面上会一直挂着一个已经失效的码。
pub fn pair_pin_json(handle: i64) -> String {
    let Some(engine) = engine_for_handle(handle) else {
        return format!(
            "{{\"error\": {}}}",
            serde_json::to_string("引擎未启动").unwrap_or_else(|_| "\"引擎未启动\"".to_string())
        );
    };
    let (pin, expires_at) = engine.trust_store.generate_pair_pin();
    serde_json::json!({
        "pin": pin,
        "expires_at": expires_at,
        "ttl_secs": crate::protocol::PAIR_PIN_TTL_SECS,
    })
    .to_string()
}

/// 彻底删除一条设备记录（界面「删除设备」）。
///
/// 与解除配对的区别：解除配对只降级信任等级并**保留行**，删除会清掉
/// 名册记录、访问授权与已知端点。它是用户二次确认后的纯本地动作，
/// 用于清掉改名 / 换机之后再也上不线的旧条目。
pub fn delete_device(handle: i64, device_id: &str) -> std::result::Result<bool, String> {
    let engine = engine_for_handle(handle).ok_or_else(|| "引擎未启动".to_string())?;
    engine.delete_device(device_id).map_err(|e| describe(&e))
}

/// 向指定设备发送文件。
///
/// 系统"分享到飞梭"的落点: 分享 Activity 只负责把字节流落盘,
/// 真正的推送由这里完成。早期实现把文件暂存完就结束, 结果是
/// 用户看到"正在推送到电脑…"的提示后再无下文, 文件永远躺在暂存目录里 ——
/// 整个分享功能等于没接上。
pub fn send_files(
    handle: i64,
    target_ip: &str,
    target_port: u16,
    target_device_id: &str,
    target_device_name: &str,
    paths: &[String],
) -> std::result::Result<(), String> {
    let engine = engine_for_handle(handle).ok_or_else(|| "引擎未启动".to_string())?;
    if paths.is_empty() {
        return Err("未指定要发送的文件".into());
    }
    let file_paths: Vec<std::path::PathBuf> = paths.iter().map(std::path::PathBuf::from).collect();
    let skipped = runtime()
        .block_on(async {
            engine
                .send_files(
                    target_ip,
                    target_port,
                    target_device_id,
                    target_device_name,
                    file_paths,
                )
                .await
        })
        .map_err(|e| describe(&e))?;
    // JNI 层只要 `()`，跳过信息在这里落日志就够了 ——
    // Android 端的 UI 尚未接入断点续传提示（见 CHANGELOG 已知限制）。
    if skipped > 0 {
        tracing::info!("断点续传跳过 {} 个已存在文件（Android 端暂不提示）", skipped);
    }
    Ok(())
}

/// 用 6 位 PIN 与指定设备完成双向绑定。
///
/// Android 端此前**完全没有**配对入口: 界面写着"输入配对码"、说明里写着
/// "在下方输入桌面端显示的 6 位配对码", 实际只弹一句"配对界面将在后续版本接入"。
/// 而产品核心承诺是"一次配对、终生免密" —— 配不上就等于:
///   * 分享推送永远命中"尚未配对任何电脑";
///   * 未配对电脑无法向本机投递(fail-closed)。
/// 也就是说整条 Android 发送链路在配对能力补齐前是**不可达**的。
///
/// 返回绑定后的设备信息 JSON; 失败返回可展示的中文原因。
pub fn pair_with_device(
    handle: i64,
    target_ip: &str,
    target_port: u16,
    pin: &str,
) -> std::result::Result<String, String> {
    let engine = engine_for_handle(handle).ok_or_else(|| "引擎未启动".to_string())?;
    let pin = pin.trim();
    if pin.len() != 6 || !pin.chars().all(|c| c.is_ascii_digit()) {
        return Err("配对码必须是 6 位数字".into());
    }
    let dev = runtime()
        .block_on(engine.pair_with_device(target_ip, target_port, pin))
        .map_err(|e| describe(&e))?;
    serde_json::to_string(&dev).map_err(|e| format!("序列化配对结果失败: {}", e))
}

/// 审批请求队列: (发送端, 接收端)。
///
/// 发送端必须留在全局 —— 一旦被释放, 转发任务就再也收不到请求,
/// 而宿主侧会一直在 [`next_approval`] 上空等。
static APPROVALS: Mutex<
    Option<(
        tokio::sync::mpsc::Sender<ApprovalRequest>,
        tokio::sync::mpsc::Receiver<ApprovalRequest>,
    )>,
> = Mutex::new(None);

/// 与 [`APPROVALS`] 配套的条件变量。
///
/// 旧实现用 `try_recv + sleep(200ms)` 自旋，服务活着就恒定 ~5 次/秒唤醒。
/// 现在生产者入队后 notify，消费者在同一把锁上 `wait_timeout`，没有请求时
/// **一次唤醒都没有**。
static APPROVAL_CV: Condvar = Condvar::new();

/// 把 broadcast 的审批事件转发到宿主可消费的队列。
fn install_approval_forwarder(mut rx: tokio::sync::broadcast::Receiver<ApprovalRequest>) {
    let (tx, out_rx) = tokio::sync::mpsc::channel::<ApprovalRequest>(16);
    {
        // 中毒时也要装进去：静默跳过会让审批链路永久失效且没有日志。
        let mut slot = APPROVALS.lock().unwrap_or_else(|e| e.into_inner());
        *slot = Some((tx.clone(), out_rx));
    }
    // 上一轮引擎的等待者可能还睡在条件变量上；新队列装好后叫醒它们。
    APPROVAL_CV.notify_all();
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(req) => {
                    // 队列满说明宿主长时间没取。与其丢弃让用户以为没收到,
                    // 不如等它腾出位置 —— 单次审批最多等 60 秒。
                    if tx.send(req).await.is_err() {
                        break;
                    }
                    // 必须拿**同一把锁**再 notify: 消费者在 try_recv 与
                    // wait_timeout 之间持有它，否则会丢唤醒（消息已入队，
                    // 消费者却睡到超时才醒）。
                    let _guard = APPROVALS.lock().unwrap_or_else(|e| e.into_inner());
                    APPROVAL_CV.notify_all();
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    log_error(&format!("审批事件积压 {} 条, 已丢弃最旧数据", n));
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}

/// 取下一个待审批请求 (最多等待 `timeout_ms` 毫秒)。超时返回 None。
///
/// 阻塞在条件变量上，没有请求时零 CPU 唤醒；被生产者唤醒后立刻返回。
pub fn next_approval(timeout_ms: u64) -> Option<String> {
    use std::time::{Duration, Instant};

    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut guard = APPROVALS.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        match guard.as_mut() {
            Some((_, rx)) => match rx.try_recv() {
                Ok(req) => return serde_json::to_string(&req).ok(),
                // 空与断开都继续等剩余时间：引擎重启会重新装队列并 notify。
                // 断开时若立刻返回，Kotlin 侧在 isEngineRunning 仍为 true 的
                // 窗口里会 `?: continue` 空转，把待机 CPU 打满。
                Err(_) => {}
            },
            None => return None,
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return None;
        }
        let (next, _) = APPROVAL_CV
            .wait_timeout(guard, remaining)
            .unwrap_or_else(|e| e.into_inner());
        guard = next;
    }
}

/// 当前正在进行的传输：`transfer_id -> 最后一次事件时刻`。
///
/// 传输进度事件每块都会发一次 `Transferring`，所以必须按 id 去重，
/// 只有 0↔1 的跳变才通知宿主 —— 那是 CPU / Wi-Fi 唤醒锁的开关沿。
///
/// 存时刻而不是只存集合，是为了兜住"终态事件没发出来"的路径：
/// 接收侧有几个 `?` 在首个 `Transferring` 之后直接返回（见 server.rs
/// 的 spawn_blocking / hash_file / regrow_stream），没有终态事件，
/// 只靠集合会永远留着那条 id。超过 [`TRANSFER_IDLE_TIMEOUT`] 没有
/// 新进度就视为已结束。
static ACTIVE_TRANSFERS: LazyLock<Mutex<HashMap<String, std::time::Instant>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static TRANSFER_CV: Condvar = Condvar::new();

/// 一条传输超过这个时长没有任何进度事件，就认为它已经死了。
///
/// 正常传输每个分块（4 MiB）都会刷新一次；300 秒只在"断网但 TCP 还挂着"
/// 或"终态事件丢失"时才会触发。误杀代价最多是一次多余释放，下一次进度
/// 会立刻重新置位，远小于整夜持锁。
const TRANSFER_IDLE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);

/// 把传输进度流折算成"是否有活跃传输"。
///
/// 为什么不在宿主侧直接订阅 progress 广播：JNI 没有 broadcast 语义，
/// 而宿主真正需要的只是一个阻塞等待 + 当前状态，不需要每个分块的字节数。
/// 这样移动端仍然只有一个消费者线程，待命期零轮询。
fn install_progress_forwarder(mut rx: tokio::sync::broadcast::Receiver<TransferProgress>) {
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(p) => {
                    let changed = {
                        let mut ids = ACTIVE_TRANSFERS.lock().unwrap_or_else(|e| e.into_inner());
                        match &p.status {
                            TransferStatus::Transferring => ids
                                .insert(p.transfer_id.clone(), std::time::Instant::now())
                                .is_none(),
                            TransferStatus::Completed
                            | TransferStatus::Failed(_)
                            | TransferStatus::Cancelled => {
                                ids.remove(&p.transfer_id).is_some()
                            }
                            // 当前没有任何生产者发 Queued；将来即便有，排队也
                            // 不该占唤醒锁，等真正开始传再置位。
                            TransferStatus::Queued => false,
                        }
                    };
                    if changed {
                        // 与审批队列同一条同步纪律：先拿锁再 notify。
                        let _guard = ACTIVE_TRANSFERS.lock().unwrap_or_else(|e| e.into_inner());
                        TRANSFER_CV.notify_all();
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    // 广播积压时**无法知道**丢掉的里有没有终态事件。继续沿用
                    // 旧集合会让已经结束的 id 永远留在里面 —— 宿主的唤醒锁
                    // 就一直挂到 6 小时硬上限。清空后下一块进度会重新置位，
                    // 代价最多是一次"释放又拿回"，远小于整夜持锁。
                    let _ = n;
                    if let Ok(mut ids) = ACTIVE_TRANSFERS.lock() {
                        ids.clear();
                    }
                    TRANSFER_CV.notify_all();
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                    if let Ok(mut ids) = ACTIVE_TRANSFERS.lock() {
                        ids.clear();
                    }
                    TRANSFER_CV.notify_all();
                    break;
                }
            }
        }
    });
}

/// 等待传输活跃状态变化，最多 `timeout_ms` 毫秒；返回当前是否有活跃传输。
///
/// `last_active` 是调用方**上一次**观察到的状态。若当前状态已经和它不同，
/// 立即返回 —— 否则"宿主刚处理完一次返回、状态就跳变、再进入等待"这段
/// 窗口里的 notify 会丢失，传输开始后可能白等满 30 秒才拿唤醒锁。
/// 超时返回现状，调用方比较前后两次即可识别跳变，不会永远卡在错误状态。
pub fn wait_transfer_activity(timeout_ms: u64, last_active: bool) -> bool {
    use std::time::Duration;
    let mut guard = ACTIVE_TRANSFERS.lock().unwrap_or_else(|e| e.into_inner());
    // 先清掉长时间没有进度的"僵尸 id"（终态事件可能根本没发出来）。
    let now = std::time::Instant::now();
    guard.retain(|_, last| now.duration_since(*last) < TRANSFER_IDLE_TIMEOUT);
    let current = !guard.is_empty();
    if current != last_active {
        return current;
    }
    let (mut guard, _) = TRANSFER_CV
        .wait_timeout(guard, Duration::from_millis(timeout_ms))
        .unwrap_or_else(|e| e.into_inner());
    // 被唤醒后也要再清理一次：等待期间可能刚好跨过超时点。
    let now = std::time::Instant::now();
    guard.retain(|_, last| now.duration_since(*last) < TRANSFER_IDLE_TIMEOUT);
    !guard.is_empty()
}

/// 回应审批请求。返回是否命中(已过期或已处理过时为 false)。
///
/// ## Android 通知栏现在**可以**支持「每次匹配码」了
///
/// 方向改成"接收方出码、发起方输入"之后，通知栏缺的输入框
/// **不再是问题** —— 因为需要敲码的是**发起方**，不是本机用户。
/// 本机用户要做的只是：看一眼通知，点「允许」，然后把通知里那 6 位码
/// 念给对方（对方敲进自己的界面）。
///
/// 所以本函数不再接收 `grant_code`：码由服务端生成、随
/// `ApprovalRequest.grant_challenge` 送到宿主，宿主负责显示。
/// 早先"通知栏没有输入框所以必然失败"的那个限制，是旧方向
/// （接收方要替对端敲码）独有的问题。
pub fn respond_approval(approval_id: &str, allow: bool) -> bool {
    // 必须用 current_handle(): engine_for_handle(0) 会把 0 当 INVALID_HANDLE
    // 直接返回 None —— 旧实现让通知栏的「允许 / 拒绝」永远命中 false，
    // 用户看到的是"请求已超时"而其实审批还在等。移动端只有一个引擎实例，
    // current_handle() 就是唯一正确的入口。
    let engine = match engine_for_handle(current_handle()) {
        Some(e) => e,
        None => return false,
    };
    // Android 通知只有「允许 / 拒绝」两个动作, 用户并没有"顺便建立长期信任"的意图,
    // 因此 true 必须映射到 AllowOnce 而不是 AllowAndTrust —— 这是最小权限原则。
    // 长期信任只应由配对流程或在明确的信任设置里建立（§2.5）。
    let action = if allow {
        ApprovalAction::AllowOnce
    } else {
        ApprovalAction::Reject
    };
    engine.server.resolve_approval(approval_id, action)
}

/// 主动探测一个 IP, 拿到对端当前的传输端口等信息。
///
/// 信任库里只记了 `last_ip`, **没有记传输端口** —— 而端口是可以在对端
/// 设置里改的。直接拿配置里的默认端口去连会连不上, 所以必须探测一次
/// 拿到对端信标里声明的真实端口。
pub fn probe(handle: i64, ip: &str) -> std::result::Result<crate::discovery::DiscoveredDevice, String> {
    let engine = engine_for_handle(handle).ok_or_else(|| "引擎未启动".to_string())?;
    runtime()
        .block_on(async { engine.probe_device(ip).await })
        .map_err(|e| describe(&e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    use tokio::sync::broadcast;

    fn progress(id: &str, status: TransferStatus) -> TransferProgress {
        TransferProgress {
            transfer_id: id.to_string(),
            direction: crate::transport::TransferDirection::Send,
            peer_device_id: "peer".to_string(),
            peer_device_name: "对端".to_string(),
            current_file: "a.bin".to_string(),
            file_index: 1,
            total_files: 1,
            bytes_transferred: 0,
            total_bytes: 1,
            progress_percent: 0.0,
            speed_bytes_per_sec: 0,
            status,
        }
    }

    fn approval(id: &str) -> ApprovalRequest {
        ApprovalRequest {
            approval_id: id.to_string(),
            sender_id: "sender".to_string(),
            sender_name: "对端".to_string(),
            sender_ip: "127.0.0.1".to_string(),
            file_count: 1,
            total_size: 1,
            total_size_formatted: "1 B".to_string(),
            first_file_name: "a.bin".to_string(),
            created_at: 0,
            requires_grant_code: false,
            grant_challenge: String::new(),
        }
    }

    /// 轮询式等待，避免固定 sleep 在慢 CI 上偶发假红。
    fn eventually(mut predicate: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if predicate() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        predicate()
    }

    /// 两个转发器都必须靠条件变量唤醒，且传输状态按 transfer_id 去重。
    /// 放在同一个用例里跑，避免两个全局状态被并行用例互相踩。
    #[test]
    fn zero_polling_forwarders_wake_consumers() {
        ACTIVE_TRANSFERS.lock().unwrap().clear();
        // broadcast::channel 需要一个活着的 reactor；测试线程直接调用会 panic。
        let ptx = runtime().block_on(async {
            let ch = broadcast::channel::<TransferProgress>(16);
            install_progress_forwarder(ch.1);
            ch.0
        });

        let _ = ptx.send(progress("t1", TransferStatus::Transferring));
        assert!(
            eventually(|| ACTIVE_TRANSFERS.lock().unwrap().len() == 1),
            "Transferring 未把 transfer_id 置为活跃"
        );

        // 同一个传输的后续分块不能制造额外的边沿
        let _ = ptx.send(progress("t1", TransferStatus::Transferring));
        assert_eq!(ACTIVE_TRANSFERS.lock().unwrap().len(), 1);

        let _ = ptx.send(progress("t1", TransferStatus::Completed));
        assert!(
            eventually(|| ACTIVE_TRANSFERS.lock().unwrap().is_empty()),
            "Completed 未清掉活跃状态 —— 宿主的唤醒锁会一直挂着"
        );

        let atx = runtime().block_on(async {
            let ch = broadcast::channel::<ApprovalRequest>(16);
            install_approval_forwarder(ch.1);
            ch.0
        });
        // 先让消费者真正睡到条件变量上，再入队 —— 正好覆盖"丢唤醒"竞态。
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let waiter = std::thread::spawn(move || {
            entered_tx.send(()).expect("通知进入等待失败");
            next_approval(3000)
        });
        entered_rx.recv().expect("审批等待线程没起来");
        std::thread::sleep(Duration::from_millis(50));
        let started = Instant::now();
        let _ = atx.send(approval("a1"));
        let got = waiter.join().expect("等待审批线程 panic").expect("未被唤醒");
        assert!(started.elapsed() < Duration::from_secs(3));
        assert!(got.contains("a1"));

        // 调用方上次观察到的状态与现状不符时必须立即返回，不能白等满超时。
        ACTIVE_TRANSFERS.lock().unwrap().clear();
        // 200ms 只为证明"超时返回现状"；用 30 秒会让单测白睡 30 秒。
        assert!(!wait_transfer_activity(200, false));
        ACTIVE_TRANSFERS
            .lock()
            .unwrap()
            .insert("t2".to_string(), Instant::now());
        let started = Instant::now();
        assert!(wait_transfer_activity(200, false));
        assert!(
            started.elapsed() < Duration::from_millis(100),
            "状态已变化却仍在等待 —— 传输开始时唤醒锁会晚 30 秒才拿"
        );
        ACTIVE_TRANSFERS.lock().unwrap().clear();
        assert!(!wait_transfer_activity(200, true));
    }
}
