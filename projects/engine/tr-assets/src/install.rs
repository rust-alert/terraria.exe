//! 安装根路径与用户可见文案的唯一出口。
//!
//! 其它模块禁止再写暗示素材来源的散落措辞。
//! 对外只说「Terraria 安装根」（须含 `Content/`）。

use std::path::Path;

/// CLI / 文档里的路径占位。
pub const PATH_PLACEHOLDER: &str = "<Terraria 安装根>";

/// `--path` 字段说明（短）。
pub const PATH_FIELD_DOC: &str = "Terraria 安装根目录（须含 Content/）";

/// 校验安装根。失败返回可读错误。
pub fn validate(path: &Path) -> Result<(), String> {
    if !path.is_dir() {
        return Err(format!(
            "路径不是目录：{}。请传入 Terraria 安装根（含 Content/）。",
            path.display()
        ));
    }
    let content = path.join("Content");
    if !content.is_dir() {
        return Err(format!(
            "未找到 Content/：{}。须指向 Terraria 安装根。",
            path.display()
        ));
    }
    let images = content.join("Images");
    if !images.is_dir() {
        return Err(format!(
            "未找到 Content/Images/：{}。请确认安装完整。",
            path.display()
        ));
    }
    Ok(())
}

/// 读取安装产品版本号（如 `1.4.5.8`），供主菜单左下角显示。
///
/// 优先 `changelog.txt` 首行 `Version …`；否则尝试解析 `Terraria.exe` 的
/// `ProductVersion` 字符串（PE 资源里的明文）。两者都没有则返回 `None`。
pub fn read_product_version(install: &Path) -> Option<String> {
    if let Some(v) = version_from_changelog(&install.join("changelog.txt")) {
        return Some(v);
    }
    version_from_pe_ascii(&install.join("Terraria.exe"))
        .or_else(|| version_from_pe_ascii(&install.join("TerrariaServer.exe")))
}

fn version_from_changelog(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let first = text.lines().next()?.trim();
    let rest = first.strip_prefix("Version ")?;
    let ver = rest
        .split_whitespace()
        .next()?
        .trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
    if looks_like_version(ver) {
        Some(ver.to_string())
    } else {
        None
    }
}

/// 在 PE 文件字节里找 `Major.Minor.Build.Revision` 形 ASCII/UTF-16LE 串。
fn version_from_pe_ascii(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    if let Some(v) = find_dotted_version_ascii(&bytes) {
        return Some(v);
    }
    find_dotted_version_utf16le(&bytes)
}

fn find_dotted_version_ascii(bytes: &[u8]) -> Option<String> {
    let mut i = 0;
    while i + 7 < bytes.len() {
        if bytes[i].is_ascii_digit() {
            if let Some(end) = scan_version_ascii(bytes, i) {
                let s = std::str::from_utf8(&bytes[i..end]).ok()?;
                if looks_like_version(s) && s.starts_with('1') {
                    return Some(s.to_string());
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    None
}

fn scan_version_ascii(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    let mut dots = 0;
    let mut seg = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_digit() {
            seg += 1;
            if seg > 4 {
                return None;
            }
            i += 1;
        } else if b == b'.' {
            if seg == 0 {
                return None;
            }
            dots += 1;
            if dots > 3 {
                return None;
            }
            seg = 0;
            i += 1;
        } else {
            break;
        }
    }
    if dots == 3 && seg > 0 {
        Some(i)
    } else {
        None
    }
}

fn find_dotted_version_utf16le(bytes: &[u8]) -> Option<String> {
    let mut i = 0;
    while i + 14 < bytes.len() {
        if bytes[i].is_ascii_digit() && bytes[i + 1] == 0 {
            if let Some(s) = try_utf16le_version(bytes, i) {
                if looks_like_version(&s) && s.starts_with('1') {
                    return Some(s);
                }
            }
        }
        i += 2;
    }
    None
}

fn try_utf16le_version(bytes: &[u8], start: usize) -> Option<String> {
    let mut out = String::new();
    let mut i = start;
    let mut dots = 0;
    let mut seg = 0;
    while i + 1 < bytes.len() {
        let lo = bytes[i];
        let hi = bytes[i + 1];
        if hi != 0 {
            break;
        }
        if lo.is_ascii_digit() {
            seg += 1;
            if seg > 4 {
                return None;
            }
            out.push(lo as char);
            i += 2;
        } else if lo == b'.' {
            if seg == 0 {
                return None;
            }
            dots += 1;
            if dots > 3 {
                return None;
            }
            seg = 0;
            out.push('.');
            i += 2;
        } else {
            break;
        }
    }
    if dots == 3 && seg > 0 {
        Some(out)
    } else {
        None
    }
}

fn looks_like_version(s: &str) -> bool {
    let parts: Vec<_> = s.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// `emulate` 启动日志。
pub fn log_path_confirmed(path: &Path) -> String {
    format!("terraria emulate：安装根已确认 {}", path.display())
}

/// 缺 `Content/`（导出管线）。
pub fn err_missing_content(path: &Path) -> String {
    format!(
        "未找到 Content/：{}。须指向 Terraria 安装根。",
        path.display()
    )
}

/// 缺贴图目录。
pub fn err_missing_images(path: &Path) -> String {
    format!(
        "未找到贴图目录：{}。须为安装根下的 Content/Images。",
        path.display()
    )
}

/// 输出目录落在安装根内。
pub fn err_out_inside_install() -> String {
    "输出目录不能放在 Terraria 安装目录里。".into()
}

/// 证明贴图缺失。
pub fn err_missing_proof(kind: &str) -> String {
    format!("缺少 {kind}。无法确认安装 Content 可读。")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_changelog_version_line() {
        let dir = std::env::temp_dir().join(format!("tr-ver-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("changelog.txt"),
            "Version 1.4.5.8 Changes -----\nmore\n",
        )
        .unwrap();
        assert_eq!(
            version_from_changelog(&dir.join("changelog.txt")).as_deref(),
            Some("1.4.5.8")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
