//! 托盘形态守卫（关窗最小化到托盘）。
//!
//! 这里钉死"关窗 = 隐藏到托盘、进程与引擎继续运行"的不变量：
//! - 托盘必须提供「打开面板」入口（菜单 + 左键），否则用户关窗后无法回来；
//! - 托盘本身不得再"切换"窗口显隐 —— 左键点击只做纯显示，历史上"点一下
//!   闪一下、只有右键菜单能打开"就是切换语义 + Windows 重复事件造成的；
//! - 「退出飞梭」仍是唯一彻底退出入口。

use std::path::Path;

/// 把 CRLF 统一成 LF。
///
/// 守卫测试是**读源码做文本匹配**，而源码在工作区里的换行符取决于 checkout
/// 时的 `core.autocrlf` —— 同一份提交，本机可能是 LF、GitHub 的
/// windows runner 是 CRLF。断言只描述代码本身，不描述谁在哪个平台 clone 的。
fn normalize_newlines(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "")
}

fn tray_src() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("tray.rs");
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("读取 {} 失败: {}", path.display(), e));
    normalize_newlines(&raw)
}

#[test]
fn tray_must_expose_a_show_panel_entry() {
    let src = tray_src();
    for needed in ["\"show\"", "打开面板", "fn show_main", "on_tray_icon_event"] {
        assert!(
            src.contains(needed),
            "托盘缺少 {needed}：关窗后窗口隐藏，用户必须能从托盘把面板叫回来"
        );
    }
}

#[test]
fn tray_must_never_toggle_or_hide_the_main_window() {
    let src = tray_src();
    for banned in [".hide()", "fn toggle_main"] {
        assert!(
            !src.contains(banned),
            "托盘路径不得出现 `{banned}`：左键与菜单都只做纯显示，\
              隐藏只由主窗口自己的关闭按钮触发"
        );
    }
}

#[test]
fn tray_must_expose_quit_and_update_entries() {
    let src = tray_src();
    for needed in ["\"quit\"", "app.exit(0)", "\"check_update\""] {
        assert!(
            src.contains(needed),
            "托盘菜单缺少 {needed}：退出和检查更新必须仍可从托盘触达"
        );
    }
}

/// 回归测试：v0.1.24 的 CI 在 windows runner 上挂掉，本机全绿，差别只是
/// checkout 出来的换行符（CRLF vs LF）。断言必须对两者给出**同一个**结论。
#[test]
fn line_endings_must_not_change_the_verdict() {
    let lf = tray_src();
    let crlf = lf.replace('\n', "\r\n");
    assert_ne!(lf, crlf, "构造 CRLF 样本失败");

    // 先证明归一化本身真的生效（否则下面的"结论一致"是恒真的空壳断言）
    assert_eq!(normalize_newlines("a\r\nb\r\nc\nd"), "a\nb\nc\nd");
    assert_eq!(normalize_newlines(&lf), normalize_newlines(&crlf));

    // 关键：无论 LF 还是 CRLF，对"是否含被禁模式"必须给出同一结论。
    let banned_in_lf = lf.contains(".hide()") || lf.contains("fn toggle_main");
    let banned_in_crlf = normalize_newlines(&crlf).contains(".hide()")
        || normalize_newlines(&crlf).contains("fn toggle_main");
    assert_eq!(banned_in_lf, banned_in_crlf);
}
