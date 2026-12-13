//! 更新包真实性校验：发布摘要（SHA256SUMS / GitHub digest）优先，
//! 摘要缺失时（旧 Release）退回长度检查，兼容尚未认识摘要的旧客户端。

use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub fn is_sha256sums_name(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    n == "sha256sums" || n == "sha256sums.txt"
}

pub fn digest_field_to_sha256(digest: &str) -> Option<String> {
    let d = digest.trim();
    let hex = d
        .strip_prefix("sha256:")
        .or_else(|| d.strip_prefix("SHA256:"))?;
    let hex = hex.trim().to_ascii_lowercase();
    if hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(hex)
    } else {
        None
    }
}

pub fn parse_sha256sums(text: &str, asset_name: &str) -> Option<String> {
    let want = asset_name.trim();
    if want.is_empty() {
        return None;
    }
    let clean = text.trim_start_matches('\u{FEFF}');
    for raw in clean.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((hash_part, rest)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        let hash = hash_part.trim().to_ascii_lowercase();
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let mut name = rest.trim();
        if name.is_empty() {
            continue;
        }
        if let Some(s) = name.strip_prefix('*') {
            name = s.trim();
        }
        let base = name
            .rsplit('/')
            .next()
            .and_then(|p| p.rsplit('\\').next())
            .unwrap_or(name);
        if base.eq_ignore_ascii_case(want) || name.eq_ignore_ascii_case(want) {
            return Some(hash);
        }
    }
    None
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("打开更新包失败: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("读取更新包失败: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub fn looks_like_windows_package(path: &Path) -> bool {
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };
    let mut magic = [0u8; 2];
    matches!(file.read_exact(&mut magic), Ok(())) && magic == *b"MZ"
}

pub fn verify_update_package(path: &Path, expected_sha256: Option<&str>) -> Result<(), String> {
    if !path.is_file() {
        return Err("更新包不存在".into());
    }
    if !looks_like_windows_package(path) {
        return Err("更新包不是有效的 Windows 可执行文件（缺少 MZ 头）".into());
    }
    let Some(expected) = expected_sha256.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    let actual = sha256_file(path)?;
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(format!(
            "更新包摘要不匹配（期望 {expected}，实际 {actual}）。已拒绝安装。"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_path(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "feisuo-update-verify-{}-{}-{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ))
    }

    #[test]
    fn parse_sums_text_and_binary_modes() {
        let text = concat!(
            "aaaabbbbccccddddeeeeffff0000111122223333444455556666777788889999  Feisuo-win-x64.exe\n",
            "bbbbccccddddeeeeffff0000111122223333444455556666777788889999aaaa *Feisuo-Setup-x64.exe\n",
        );
        assert_eq!(
            parse_sha256sums(text, "Feisuo-win-x64.exe").as_deref(),
            Some("aaaabbbbccccddddeeeeffff0000111122223333444455556666777788889999")
        );
        assert_eq!(
            parse_sha256sums(text, "Feisuo-Setup-x64.exe").as_deref(),
            Some("bbbbccccddddeeeeffff0000111122223333444455556666777788889999aaaa")
        );
        assert!(parse_sha256sums(text, "other.exe").is_none());
    }

    #[test]
    fn digest_field_ok() {
        assert_eq!(
            digest_field_to_sha256(
                "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            )
            .as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
        assert!(digest_field_to_sha256("md5:deadbeef").is_none());
    }

    #[test]
    fn mismatch_is_rejected() {
        let path = temp_path("mismatch");
        {
            let mut f = File::create(&path).unwrap();
            f.write_all(b"MZ fake pe").unwrap();
        }
        let err = verify_update_package(
            &path,
            Some("0000000000000000000000000000000000000000000000000000000000000000"),
        )
        .unwrap_err();
        let _ = std::fs::remove_file(&path);
        assert!(err.contains("摘要不匹配"), "{err}");
    }

    #[test]
    fn matching_digest_passes() {
        let path = temp_path("match");
        {
            let mut f = File::create(&path).unwrap();
            f.write_all(b"MZ fake pe").unwrap();
        }
        let hex = sha256_file(&path).unwrap();
        verify_update_package(&path, Some(&hex)).unwrap();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn parse_sums_handles_bom_crlf_orphan_hash_and_prefixes() {
        let text = concat!(
            "\u{FEFF}1111111111111111111111111111111111111111111111111111111111111111  ./Feisuo-Setup-x64.exe\r\n",
            "2222222222222222222222222222222222222222222222222222222222222222\r\n",
            "3333333333333333333333333333333333333333333333333333333333333333  publish\\Feisuo-win-x64.exe\r\n",
        );
        assert_eq!(
            parse_sha256sums(text, "Feisuo-Setup-x64.exe").as_deref(),
            Some("1111111111111111111111111111111111111111111111111111111111111111")
        );
        assert_eq!(
            parse_sha256sums(text, "Feisuo-win-x64.exe").as_deref(),
            Some("3333333333333333333333333333333333333333333333333333333333333333")
        );
    }

    #[test]
    fn missing_digest_still_requires_mz() {
        let path = temp_path("html");
        {
            let mut f = File::create(&path).unwrap();
            f.write_all(b"<!doctype html>").unwrap();
        }
        let err = verify_update_package(&path, None).unwrap_err();
        let _ = std::fs::remove_file(&path);
        assert!(err.contains("MZ"), "{err}");
    }
}
