//! Android 宿主的 JNI 绑定层 (纯 FFI 薄壳)。
//!
//! **所有实质逻辑都在 [`crate::engine_host`] 里并有宿主单元测试覆盖。**
//! 本文件只做三件事:
//! 1. 导出符号名 `Java_net_findfine_feisuo_NativeBridge_nativeXxx`;
//! 2. Java 字符串 <-> Rust 字符串编解码;
//! 3. 在 FFI 边界上兜住 panic。
//!
//! 这样切分的原因: JNI 符号名必须与 `package + 类名 + 方法名` 严格对应,
//! 改名 Package 或类名而不同步这里, 表现是运行期 `UnsatisfiedLinkError`,
//! **编译期完全看不出来**。把这类无逻辑的样板与业务逻辑分开后,
//! 真正需要验证的部分就能用普通测试覆盖, 不必依赖真机。
//!
//! @author xudong.hua,gemini
//! @since 2026-09-30 17:30 星期三

use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::engine_host as host;

use jni::objects::{JClass, JObjectArray, JString};
use jni::sys::{jboolean, jint, jlong, jobjectArray, jstring};
use jni::{Env, EnvUnowned, Outcome};

/// 启动引擎。返回不透明句柄, 0 表示失败 (原因已写入日志)。
///
/// 对应 Kotlin: `NativeBridge.nativeInitEngine(appDir: String): Long`
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeInitEngine<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    app_dir: JString<'local>,
) -> jlong {
    with_jni_env(&mut env, host::INVALID_HANDLE as jlong, |env| {
        // extern "C" 里绝不能让 panic 逃出去: 跨 FFI 的 panic 是未定义行为,
        // 在 Android 上表现为整个进程 abort, 且没有任何 Java 侧堆栈。
        let result = catch_unwind(AssertUnwindSafe(|| {
            let dir: String = app_dir
                .try_to_string(env)
                .map_err(|e| format!("读取数据目录参数失败: {}", e))?;
            Ok::<jlong, String>(host::boot(&dir))
        }));

        match result {
            Ok(Ok(handle)) => handle,
            Ok(Err(msg)) => {
                host::log_error(&format!("引擎启动失败: {}", msg));
                host::INVALID_HANDLE as jlong
            }
            Err(_) => {
                host::log_error("引擎启动时发生 panic, 已在 FFI 边界拦截");
                host::INVALID_HANDLE as jlong
            }
        }
    })
}

/// 停止引擎并释放资源。句柄为 0 时是空操作。
///
/// 对应 Kotlin: `NativeBridge.nativeShutdownEngine(handle: Long)`
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeShutdownEngine(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    handle: jlong,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        host::shutdown(handle as i64);
    }));
}

/// 引擎是否已启动。
///
/// 对应 Kotlin: `NativeBridge.nativeIsEngineRunning(): Int`
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeIsEngineRunning(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
) -> jboolean {
    let result = catch_unwind(AssertUnwindSafe(|| {
        host::is_running()
    }));
    result.unwrap_or(false)
}

/// 取本机设备 ID。引擎未启动时返回空串。
///
/// 对应 Kotlin: `NativeBridge.nativeGetDeviceId(): String?`
///
/// 直接返回 `jstring` 而不是 C 字符串指针: 那样就不需要 `nativeFreeString`
/// 与"谁负责释放"这层约定, 也不可能泄漏。
///
/// ## 为什么不能传 0
///
/// `0` 是 `INVALID_HANDLE`，`engine_for_handle(0)` 会**立即返回 None**，
/// 于是这里永久返回空串 —— 界面上的「设备指纹」永远是「—」。
/// 句柄必须从 [`host::current_handle`] 取真实值。
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeGetDeviceId<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jstring {
    with_jni_env(&mut env, std::ptr::null_mut(), |mut env| {
        let value = catch_unwind(AssertUnwindSafe(|| host::device_id(host::current_handle())))
            .unwrap_or_default();
        new_jstring(&mut env, &value)
    })
}

/// 取当前配置的 JSON 快照。引擎未启动时返回空串。
///
/// 对应 Kotlin: `NativeBridge.nativeGetConfigJson(): String?`
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeGetConfigJson<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jstring {
    with_jni_env(&mut env, std::ptr::null_mut(), |mut env| {
        let value = catch_unwind(AssertUnwindSafe(|| {
            host::config_json(host::current_handle())
        }))
        .unwrap_or_default();
        new_jstring(&mut env, &value)
    })
}

/// 修改本机设备名。
///
/// 对应 Kotlin: `NativeBridge.nativeSetDeviceName(name: String): String?`
///
/// 返回 `null` 表示成功; 非 null 是可展示的中文失败原因。
/// 与 `nativePairWithDevice` 一样统一成"成功 null / 失败文案"，
/// 宿主不需要靠返回值形状去猜结果。
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeSetDeviceName<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
) -> jstring {
    with_jni_env(&mut env, std::ptr::null_mut(), |mut env| {
        let result = catch_unwind(AssertUnwindSafe(|| {
            let raw: String = name
                .try_to_string(env)
                .map_err(|e| format!("读取设备名参数失败: {}", e))?;
            host::set_device_name(host::current_handle(), &raw)
        }));
        match result {
            Ok(Ok(())) => std::ptr::null_mut(),
            Ok(Err(msg)) => new_jstring(&mut env, &msg),
            Err(_) => {
                host::log_error("修改设备名时发生 panic, 已在 FFI 边界拦截");
                new_jstring(&mut env, "修改设备名时发生内部错误")
            }
        }
    })
}

/// 切换发现服务的待命模式（Android App 退到后台 / 回前台时调用）。
///
/// 对应 Kotlin: `NativeBridge.nativeSetDiscoveryStandby(standby: Boolean): Boolean`
/// 返回 true 表示切换成功。
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeSetDiscoveryStandby<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    standby: jboolean,
) -> jboolean {
    let result = catch_unwind(AssertUnwindSafe(|| {
        host::set_discovery_standby(host::current_handle(), standby)
    }));
    match result {
        Ok(Ok(())) => true,
        Ok(Err(e)) => {
            host::log_error(&format!("切换待命模式失败: {e}"));
            false
        }
        Err(_) => {
            host::log_error("切换待命模式时发生 panic, 已在 FFI 边界拦截");
            false
        }
    }
}

/// 请求一个前台快扫窗口（性能开关，不写配置、不影响待命节奏）。
///
/// 对应 Kotlin: `NativeBridge.nativeRequestFastScan(secs: Int): Boolean`
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeRequestFastScan<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    secs: jint,
) -> jboolean {
    let secs = if secs < 0 { 0 } else { secs as u64 };
    let result = catch_unwind(AssertUnwindSafe(|| {
        host::request_fast_scan(host::current_handle(), secs)
    }));
    match result {
        Ok(Ok(())) => true,
        Ok(Err(e)) => {
            host::log_error(&format!("请求快扫失败: {e}"));
            false
        }
        Err(_) => {
            host::log_error("请求快扫时发生 panic, 已在 FFI 边界拦截");
            false
        }
    }
}

/// 等待传输活跃状态变化（最多 timeoutMs 毫秒），返回当前是否有活跃传输。
///
/// 对应 Kotlin: `NativeBridge.nativeWaitTransferActivity(timeoutMs: Int, lastActive: Boolean): Boolean`
/// 这是阻塞调用，宿主必须放在后台线程。
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeWaitTransferActivity<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    timeout_ms: jint,
    last_active: jboolean,
) -> jboolean {
    let ms = if timeout_ms < 0 { 0 } else { timeout_ms as u64 };
    let result = catch_unwind(AssertUnwindSafe(|| {
        host::wait_transfer_activity(ms, last_active)
    }));
    match result {
        Ok(active) => {
            active
        }
        Err(_) => {
            host::log_error("等待传输状态时发生 panic, 已在 FFI 边界拦截");
            false
        }
    }
}

/// 取下一个待审批请求 (最多等待 timeoutMs 毫秒); 没有则返回 null。
///
/// 对应 Kotlin: `NativeBridge.nativeNextApproval(timeoutMs: Int): String?`
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeNextApproval<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    timeout_ms: jint,
) -> jstring {
    with_jni_env(&mut env, std::ptr::null_mut(), |mut env| {
        let ms = if timeout_ms < 0 { 0 } else { timeout_ms as u64 };
        let result = catch_unwind(AssertUnwindSafe(|| host::next_approval(ms)));
        match result {
            Ok(Some(json)) => new_jstring(&mut env, &json),
            Ok(None) => std::ptr::null_mut(),
            Err(_) => {
                host::log_error("读取审批请求时发生 panic, 已在 FFI 边界拦截");
                std::ptr::null_mut()
            }
        }
    })
}

/// 回应一个审批请求。
///
/// 对应 Kotlin: `NativeBridge.nativeRespondApproval(id: String, allow: Boolean): Boolean`
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeRespondApproval<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    approval_id: JString<'local>,
    allow: jboolean,
) -> jboolean {
    with_jni_env(&mut env, false, |env| {
        let result = catch_unwind(AssertUnwindSafe(|| {
            let id: String = match approval_id.try_to_string(env) {
                Ok(v) => v,
                Err(e) => {
                    host::log_error(&format!("读取审批 ID 参数失败: {}", e));
                    return false;
                }
            };
            host::respond_approval(&id, allow)
        }));
        match result {
            Ok(v) => {
                if v {
                    true
                } else {
                    false
                }
            }
            Err(_) => {
                host::log_error("回应审批时发生 panic, 已在 FFI 边界拦截");
                false
            }
        }
    })
}

/// 在原生方法入口把 EnvUnowned 升级为可用的 Env 再执行 f。
///
/// jni 0.22 起原生方法收到的是 FFI 安全的 EnvUnowned，字符串/数组操作都在 Env 上。
/// with_env 自身会拦截 panic；若升级失败或发生 panic，返回与原有 panic 兜底一致的 fallback。
fn with_jni_env<'local, T>(
    env: &mut EnvUnowned<'local>,
    fallback: T,
    f: impl FnOnce(&mut Env<'local>) -> T,
) -> T {
    match env
        .with_env(|env| Ok::<T, jni::errors::Error>(f(env)))
        .into_outcome()
    {
        Outcome::Ok(value) => value,
        Outcome::Err(_) | Outcome::Panic(_) => fallback,
    }
}

/// 把 Rust 字符串变成 Java `String`。
///
/// 失败时返回 null (`null` 在 Kotlin 侧对应可空类型), 而不是空串 ——
/// 空串会把"引擎未启动"伪装成"设备指纹是空的"。
fn new_jstring<'local>(env: &mut Env<'local>, s: &str) -> jstring {
    match env.new_string(s) {
        Ok(js) => js.into_raw(),
        Err(e) => {
            host::log_error(&format!("构造 Java String 失败: {}", e));
            std::ptr::null_mut()
        }
    }
}

/// 取已配对设备的 JSON 数组快照, 供宿主挑选推送目标。
///
/// 对应 Kotlin: `NativeBridge.nativeGetTrustedDevicesJson(): String?`
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeGetTrustedDevicesJson<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jstring {
    with_jni_env(&mut env, std::ptr::null_mut(), |mut env| {
        let value = catch_unwind(AssertUnwindSafe(|| {
            host::trusted_devices_json(host::current_handle())
        }))
        .unwrap_or_default();
        new_jstring(&mut env, &value)
    })
}

/// 取设备名册（在线表 ∪ 信任库）的 JSON 数组快照。
///
/// 对应 Kotlin: `NativeBridge.nativeGetRosterJson(): String?`
///
/// 与 `nativeGetTrustedDevicesJson` 的区别：名册带 `presence`（在线/离线）、
/// 实时 IP 与传输端口。宿主靠它做"配对完成后自动出现、自动变在线"，
/// 不必让用户再点一次"刷新设备"。
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeGetRosterJson<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jstring {
    with_jni_env(&mut env, std::ptr::null_mut(), |mut env| {
        let value = catch_unwind(AssertUnwindSafe(|| host::roster_json(host::current_handle())))
            .unwrap_or_else(|_| "[]".to_string());
        new_jstring(&mut env, &value)
    })
}

/// 生成一次本机配对码，返回 `{"pin": "...", "expires_at": ...}`。
///
/// 对应 Kotlin: `NativeBridge.nativeGeneratePairPin(): String?`
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeGeneratePairPin<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jstring {
    with_jni_env(&mut env, std::ptr::null_mut(), |mut env| {
        let value = catch_unwind(AssertUnwindSafe(|| host::pair_pin_json(host::current_handle())))
            .unwrap_or_else(|_| "{}".to_string());
        new_jstring(&mut env, &value)
    })
}

/// 彻底删除一条设备记录。
///
/// 对应 Kotlin: `NativeBridge.nativeDeleteDevice(deviceId: String): String?`
///
/// 成功返回 `null`；失败返回可展示的中文原因。与 `nativePairWithDevice`
/// 一样统一成"成功 null / 失败文案"，宿主不需要靠返回值形状去猜结果。
/// 删除只作用于本机名册，不通知对端（界面已就此二次确认）。
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeDeleteDevice<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    device_id: JString<'local>,
) -> jstring {
    with_jni_env(&mut env, std::ptr::null_mut(), |mut env| {
        let result = catch_unwind(AssertUnwindSafe(|| {
            let id: String = device_id
                .try_to_string(env)
                .map_err(|e| format!("读取设备 ID 参数失败: {}", e))?;
            host::delete_device(host::current_handle(), &id).map(|_| ())
        }));
        match result {
            Ok(Ok(())) => std::ptr::null_mut(),
            Ok(Err(msg)) => new_jstring(&mut env, &msg),
            Err(_) => {
                host::log_error("删除设备记录时发生 panic, 已在 FFI 边界拦截");
                new_jstring(&mut env, "删除设备记录时发生内部错误")
            }
        }
    })
}

/// 用 6 位 PIN 与指定设备完成双向绑定。
///
/// 对应 Kotlin: `NativeBridge.nativePairWithDevice(ip, port, pin): String?`
///
/// 成功返回绑定后设备信息的 JSON; 失败返回 `{"error": "原因"}`。
/// 刻意不用"错误串 / JSON 串"混在一个返回值里 —— 那样宿主得靠前缀猜,
/// 一旦 JSON 形状变化就会误判。这里统一成 JSON, 解析方式只有一种。
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativePairWithDevice<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    target_ip: JString<'local>,
    target_port: jint,
    pin: JString<'local>,
) -> jstring {
    with_jni_env(&mut env, std::ptr::null_mut(), |mut env| {
        let result = catch_unwind(AssertUnwindSafe(|| {
            let ip: String = match target_ip.try_to_string(env) {
                Ok(v) => v,
                Err(e) => {
                    host::log_error(&format!("读取配对 IP 参数失败: {}", e));
                    return Err("读取 IP 参数失败".to_string());
                }
            };
            let pin: String = match pin.try_to_string(env) {
                Ok(v) => v,
                Err(e) => {
                    host::log_error(&format!("读取配对码参数失败: {}", e));
                    return Err("读取配对码参数失败".to_string());
                }
            };
            if target_port <= 0 || target_port > 65535 {
                return Err("目标端口非法".to_string());
            }
            host::pair_with_device(host::current_handle(), &ip, target_port as u16, &pin)
        }));

        let payload = match result {
            Ok(Ok(json)) => json,
            Ok(Err(e)) => format!("{{\"error\": {}}}", json_quote(&e)),
            Err(_) => {
                host::log_error("配对时发生 panic, 已在 FFI 边界拦截");
                "{\"error\": \"配对时发生内部错误\"}".to_string()
            }
        };
        new_jstring(&mut env, &payload)
    })
}

/// 把字符串安全地编码成 JSON 字符串字面量(含引号转义)。
fn json_quote(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"未知错误\"".to_string())
}

/// 主动探测对端 IP, 拿到它当前声明的传输端口。
///
/// 对应 Kotlin: `NativeBridge.nativeProbeDevice(ip: String): String?`
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeProbeDevice<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    ip: JString<'local>,
) -> jstring {
    with_jni_env(&mut env, std::ptr::null_mut(), |mut env| {
        let result = catch_unwind(AssertUnwindSafe(|| {
            let ip: String = match ip.try_to_string(env) {
                Ok(s) => s,
                Err(e) => {
                    host::log_error(&format!("读取探测 IP 参数失败: {}", e));
                    return String::new();
                }
            };
            match host::probe(host::current_handle(), &ip) {
                Ok(dev) => serde_json::to_string(&dev).unwrap_or_default(),
                Err(e) => {
                    host::log_error(&format!("探测 {} 失败: {}", ip, e));
                    String::new()
                }
            }
        }))
        .unwrap_or_default();
        new_jstring(&mut env, &result)
    })
}

/// 向指定设备发送一批本地文件。
///
/// 对应 Kotlin:
/// `NativeBridge.nativeSendFiles(ip, port, deviceId, deviceName, paths: Array<String>): String?`
///
/// 失败时返回**错误描述字符串**, 成功返回空串 —— 不能用 boolean,
/// 因为宿主需要把"为什么失败"展示给用户(未配对 / 对方拒绝 / 端口不通),
/// 一个 false 只会让用户看到一句"发送失败"。
#[no_mangle]
pub extern "system" fn Java_net_findfine_feisuo_NativeBridge_nativeSendFiles<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    target_ip: JString<'local>,
    target_port: jint,
    target_device_id: JString<'local>,
    target_device_name: JString<'local>,
    paths: jobjectArray,
) -> jstring {
    with_jni_env(&mut env, std::ptr::null_mut(), |mut env| {
        let result = catch_unwind(AssertUnwindSafe(|| {
            // 不用闭包统一读取: 闭包捕获 &mut env 会在循环里造成借用冲突,
            // 而且每个 JString 借用的生命周期都绑在 env 上, 闭包返回的
            // String 反而更容易踩到 "does not live long enough"。直接展开最省心。
            let ip: String = target_ip
                .try_to_string(env)
                .map_err(|e| format!("读取 IP 参数失败: {}", e))?;
            let device_id: String = target_device_id
                .try_to_string(env)
                .map_err(|e| format!("读取设备 ID 参数失败: {}", e))?;
            let device_name: String = target_device_name
                .try_to_string(env)
                .map_err(|e| format!("读取设备名参数失败: {}", e))?;

            let mut list: Vec<String> = Vec::new();
            if !paths.is_null() {
                // 用 JNIEnv 提供的封装而不是裸 JObjectArray: 后者只能从
                // as_raw() 构造, 直接 from(raw ptr) 不满足 trait bound。
                let arr = unsafe { JObjectArray::<JString>::from_raw(env, paths) };
                let len = arr.len(env).unwrap_or(0);
                for i in 0..len {
                    if let Ok(obj) = arr.get_element(env, i) {
                        // JString::from 是 infallible 的(只是重新包装 JObject)
                        let jstr = JString::from(obj);
                        let v: String = match jstr.try_to_string(env) {
                            Ok(v) => v,
                            Err(e) => {
                                host::log_error(&format!("读取路径参数失败: {}", e));
                                continue;
                            }
                        };
                        list.push(v);
                    }
                }
            }
            if target_port <= 0 || target_port > 65535 {
                return Err("目标端口非法".to_string());
            }
            host::send_files(
                host::current_handle(),
                &ip,
                target_port as u16,
                &device_id,
                &device_name,
                &list,
            )
        }));

        let msg = match result {
            Ok(Ok(())) => String::new(),
            Ok(Err(e)) => e,
            Err(_) => {
                host::log_error("发送文件时发生 panic, 已在 FFI 边界拦截");
                "发送时发生内部错误".to_string()
            }
        };
        new_jstring(&mut env, &msg)
    })
}
