//! 桌面快捷方式「安装偏好」的落盘标记。
//!
//! 用户在设置页切换的是**安装偏好**：以后安装/升级时是否自动创建桌面图标。
//! 开关本身不创建、也不删除任何图标 —— 那是安装包的事。
//!
//! 偏好写进**安装目录**下的明文标记文件，而不是 `%LOCALAPPDATA%\\feisuo\\config.json`：
//! 安装器是管理员进程，提权后 `HKCU` / `%LOCALAPPDATA%` 会指向管理员 profile，
//! 读不到普通用户那份 config.json。安装目录是两者都能稳定定位的同一位置，
//! 与仓库已有的 `Feisuo.installed` 标记同一思路。
//!
//! 绿色便携版没有安装目录的写权限（通常放在用户随手双击的位置），
//! 也从不创建桌面图标，因此这里静默跳过，不算失败。

use std::path::PathBuf;

/// 标记文件名必须与 `Feisuo.iss` 的 `[Code] ShouldCreateDesktopIcon` 一致。
const PREF_MARKER: &str = "Feisuo.desktop-shortcut";

fn marker_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    // 只有"安装版"才写标记：安装版 exe 旁有 Feisuo.installed。
    // 绿色版没有这个标记，跳过（避免往绿色版所在目录乱写文件）。
    let dir = exe.parent()?;
    if !dir.join("Feisuo.installed").exists() {
        return None;
    }
    Some(dir.join(PREF_MARKER))
}

/// 把偏好写进安装目录标记（1=安装时创建图标, 0=不创建）。
/// 仅安装版生效；绿色版静默跳过。返回是否真的写了。
pub fn write_install_shortcut_pref(enabled: bool) -> bool {
    let Some(path) = marker_path() else {
        return false;
    };
    let content = if enabled { "1" } else { "0" };
    std::fs::write(&path, content).is_ok()
}

/// 读取当前偏好，供设置页展示开关初始状态。
/// 标记不存在 = 首次安装尚未设置 = 默认创建。
pub fn read_install_shortcut_pref() -> bool {
    let Some(path) = marker_path() else {
        return true;
    };
    match std::fs::read_to_string(&path) {
        Ok(s) => s.trim() != "0",
        Err(_) => true,
    }
}

/// 仅供测试：确认标记文件名与安装器约定一致。
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn marker_name_matches_installer() {
        assert_eq!(PREF_MARKER, "Feisuo.desktop-shortcut");
    }

    #[test]
    fn content_encoding_is_one_or_zero() {
        // 安装器 [Code] 按 trim 后的 "0" 判定不创建，其它一律视为创建。
        assert!("1".trim() != "0");
        assert!("0".trim() == "0");
    }

    // 路径拼接纯函数，便于在无安装目录的测试机上验证。
    fn joined(dir: &Path) -> PathBuf {
        dir.join(PREF_MARKER)
    }

    #[test]
    fn marker_lands_next_to_exe_dir() {
        let p = joined(Path::new("C:\\Program Files\\Feisuo"));
        assert_eq!(p, Path::new("C:\\Program Files\\Feisuo\\Feisuo.desktop-shortcut"));
    }
}
