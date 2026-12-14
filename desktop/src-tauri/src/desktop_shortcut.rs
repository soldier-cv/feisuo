//! 应用内管理当前用户的桌面快捷方式。
//!
//! 安装包只在首次安装时询问是否创建桌面图标（`Feisuo.iss` 的 `checkedonce`），
//! 后续覆盖安装/静默升级都不再碰桌面。这里给升级后的用户一个显式开关。
//!
//! ⚠️ 飞梭是**非提权**进程：创建快捷方式只写当前用户自己的桌面，
//! 绝不能用 `runas` 提权 —— 提权后资源管理器拖来的文件会被 UIPI 拦掉，
//! 而拖放正是本程序的主要入口（`Feisuo.iss` 里已有同一条教训）。

use std::ffi::c_void;
use std::path::{Path, PathBuf};

/// 快捷方式文件名必须与 `Feisuo.iss` 的 `[Icons] {autodesktop}\飞梭` 一致。
const SHORTCUT_NAME: &str = "飞梭.lnk";

#[cfg(windows)]
fn desktop_dir() -> Result<PathBuf, String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, FOLDERID_Desktop};

    unsafe {
        let wide = SHGetKnownFolderPath(&FOLDERID_Desktop, Default::default(), None)
            .map_err(|e| format!("获取桌面目录失败: {e}"))?;
        // SHGetKnownFolderPath 走的是 OneDrive 重定向后的真实桌面路径。
        let text = wide
            .to_string()
            .map_err(|e| format!("读取桌面目录失败: {e}"))?;
        CoTaskMemFree(Some(wide.as_ptr() as *const c_void));
        Ok(PathBuf::from(text))
    }
}

#[cfg(not(windows))]
fn desktop_dir() -> Result<PathBuf, String> {
    Err("桌面快捷方式仅支持 Windows".to_string())
}

fn shortcut_path() -> Result<PathBuf, String> {
    Ok(desktop_dir()?.join(SHORTCUT_NAME))
}

/// 快捷方式是否指向当前程序。
///
/// `.lnk` 里的目标路径以 UTF-16LE 存储，直接查字节即可判断，
/// 不必为了读取目标额外去碰 COM。这样"移除"只删飞梭自己建的图标，
/// 绝不误删用户同名但指向别处的快捷方式。
fn points_to_this_app(lnk: &Path) -> bool {
    let Ok(bytes) = std::fs::read(lnk) else {
        return false;
    };
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let needle: Vec<u8> = exe
        .to_string_lossy()
        .encode_utf16()
        .flat_map(|unit| unit.to_le_bytes())
        .collect();
    !needle.is_empty() && bytes.windows(needle.len()).any(|w| w == needle.as_slice())
}

/// 当前是否存在由飞梭创建的桌面快捷方式。
pub fn is_desktop_shortcut_present() -> Result<bool, String> {
    let lnk = shortcut_path()?;
    Ok(lnk.exists() && points_to_this_app(&lnk))
}

/// 创建或移除桌面快捷方式，返回操作后的状态。
pub fn set_desktop_shortcut(enabled: bool) -> Result<bool, String> {
    if !enabled {
        remove_shortcut()?;
        return Ok(false);
    }
    create_shortcut()?;
    Ok(true)
}

#[cfg(windows)]
fn create_shortcut() -> Result<(), String> {
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    let exe = std::env::current_exe().map_err(|e| format!("获取程序路径失败: {e}"))?;
    let work_dir = exe.parent().unwrap_or_else(|| Path::new(""));
    let lnk = shortcut_path()?;

    // PCWSTR 就是 *const u16，自己转 UTF-16 并补结尾 0，不依赖 HSTRING 版本差异。
    fn wide(s: &str) -> Vec<u16> {
        let mut v: Vec<u16> = s.encode_utf16().collect();
        v.push(0);
        v
    }
    let exe_buf = wide(&exe.to_string_lossy());
    let dir_buf = wide(&work_dir.to_string_lossy());
    let lnk_buf = wide(&lnk.to_string_lossy());
    let desc_buf = wide("飞梭");

    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| format!("初始化 COM 失败: {e}"))?;
    }
    // COM 必须在本线程用完后反初始化；即使中途报错也要执行。
    struct ComGuard;
    impl Drop for ComGuard {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    let _com = ComGuard;

    // 四个缓冲区在整段 COM 调用期间都活着，指针有效。
    let exe_w = PCWSTR(exe_buf.as_ptr());
    let dir_w = PCWSTR(dir_buf.as_ptr());
    let lnk_w = PCWSTR(lnk_buf.as_ptr());
    let desc_w = PCWSTR(desc_buf.as_ptr());

    let link: IShellLinkW = unsafe {
        CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("创建快捷方式对象失败: {e}"))?
    };
    unsafe {
        link.SetPath(exe_w)
            .map_err(|e| format!("设置快捷方式目标失败: {e}"))?;
        link.SetWorkingDirectory(dir_w)
            .map_err(|e| format!("设置起始位置失败: {e}"))?;
        let _ = link.SetDescription(desc_w);
        let persist: IPersistFile = link
            .cast()
            .map_err(|e| format!("读取快捷方式存储接口失败: {e}"))?;
        persist
            .Save(lnk_w, true)
            .map_err(|e| format!("保存桌面快捷方式失败: {e}"))?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn create_shortcut() -> Result<(), String> {
    Err("桌面快捷方式仅支持 Windows".to_string())
}

fn remove_shortcut() -> Result<(), String> {
    let lnk = shortcut_path()?;
    if !lnk.exists() {
        return Ok(());
    }
    if !points_to_this_app(&lnk) {
        return Err("桌面存在同名但不是飞梭创建的快捷方式，未做改动".to_string());
    }
    std::fs::remove_file(&lnk).map_err(|e| format!("删除桌面快捷方式失败: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_name_matches_installer() {
        assert_eq!(SHORTCUT_NAME, "飞梭.lnk");
    }
}
