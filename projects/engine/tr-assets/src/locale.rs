//! 从用户 Terraria 安装可执行文件中读取嵌入的本地化 JSON。
//!
//! 原版把 `Terraria.Localization.Content.*.json` 嵌在 `Terraria.exe` 里；
//! 本模块按类别键（如 `LegacyMenu` / `UI`）切出对象，供菜单等查表。
//! 不入库、不缓存到仓库。

use std::collections::HashMap;
use std::path::Path;

/// 安装内本地化查表：`Category.Entry` → 译文。
#[derive(Debug, Clone, Default)]
pub struct InstallLocale {
    /// 例如 `LegacyMenu.12` → `单人模式`。
    entries: HashMap<String, String>,
    /// 实际命中的语言标签（如 `zh-Hans` / `en-US`）。
    pub language: String,
}

impl InstallLocale {
    /// 查 `Category.Entry`；缺失时返回 `None`。
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    /// 查表，缺失则回退到 `fallback`。
    pub fn get_or<'a>(&'a self, key: &str, fallback: &'a str) -> &'a str {
        self.get(key).unwrap_or(fallback)
    }
}

/// 从安装根装载本地化。优先 `preferred`（BCP47 或短码），再回退 `en-US`。
pub fn load_install_locale(install: &Path, preferred: &str) -> InstallLocale {
    let exe = install.join("Terraria.exe");
    let Ok(bytes) = std::fs::read(&exe) else {
        tracing::warn!(path = %exe.display(), "无法读取 Terraria.exe 以装载本地化");
        return InstallLocale::default();
    };

    let order = locale_candidates(preferred);
    for lang in &order {
        if let Some(loc) = try_extract_locale(&bytes, lang) {
            tracing::info!(
                language = %loc.language,
                entries = loc.entries.len(),
                "已从安装装载本地化"
            );
            return loc;
        }
    }
    tracing::warn!(preferred, "安装本地化提取失败");
    InstallLocale::default()
}

fn locale_candidates(preferred: &str) -> Vec<String> {
    let p = preferred.trim();
    let mut out = Vec::new();
    let push = |v: &mut Vec<String>, s: &str| {
        if !s.is_empty() && !v.iter().any(|x| x == s) {
            v.push(s.to_string());
        }
    };
    push(&mut out, p);
    let lower = p.to_ascii_lowercase();
    if lower.starts_with("zh") {
        push(&mut out, "zh-Hans");
        push(&mut out, "zh-Hant");
    } else if lower.starts_with("en") {
        push(&mut out, "en-US");
    } else if lower.starts_with("de") {
        push(&mut out, "de-DE");
    } else if lower.starts_with("es") {
        push(&mut out, "es-ES");
    } else if lower.starts_with("fr") {
        push(&mut out, "fr-FR");
    } else if lower.starts_with("it") {
        push(&mut out, "it-IT");
    } else if lower.starts_with("pl") {
        push(&mut out, "pl-PL");
    } else if lower.starts_with("pt") {
        push(&mut out, "pt-BR");
    } else if lower.starts_with("ru") {
        push(&mut out, "ru-RU");
    } else if lower.starts_with("ja") {
        push(&mut out, "ja-JP");
    } else if lower.starts_with("ko") {
        push(&mut out, "ko-KR");
    }
    push(&mut out, "en-US");
    out
}

fn try_extract_locale(bytes: &[u8], lang: &str) -> Option<InstallLocale> {
    let mut entries = HashMap::new();
    let legacy = extract_legacy_menu(bytes, lang)?;
    merge_flat_category(&mut entries, "LegacyMenu", &legacy);

    if let Some(ui) = extract_ui_category(bytes, lang) {
        merge_flat_category(&mut entries, "UI", &ui);
    } else if let Some(pair) = extract_ui_menu_pair(bytes, lang) {
        for (k, v) in pair {
            entries.insert(k, v);
        }
    } else if let Some((credits, workshop)) = find_credits_workshop_pair(bytes) {
        entries.insert("UI.Credits".into(), credits);
        entries.insert("UI.Workshop".into(), workshop);
    }

    if entries.len() < 4 {
        return None;
    }
    Some(InstallLocale {
        entries,
        language: lang.to_string(),
    })
}

/// 按语言特征挑选 `LegacyMenu` 对象。
fn extract_legacy_menu(bytes: &[u8], lang: &str) -> Option<String> {
    let marker = b"\"LegacyMenu\":";
    let mut start = 0usize;
    let mut best: Option<(i32, String)> = None;
    while let Some(rel) = find_slice(bytes, marker, start) {
        let brace_at = match find_byte(bytes, b'{', rel) {
            Some(i) => i,
            None => break,
        };
        let end = match match_brace(bytes, brace_at) {
            Some(e) => e,
            None => {
                start = rel + marker.len();
                continue;
            }
        };
        if let Ok(s) = std::str::from_utf8(&bytes[brace_at..end]) {
            let score = score_legacy_for_lang(s, lang);
            if score > 0 {
                match &best {
                    Some((b, _)) if *b >= score => {}
                    _ => best = Some((score, s.to_string())),
                }
            }
        }
        start = end;
        if start >= bytes.len() {
            break;
        }
    }
    best.map(|(_, s)| s)
}

fn score_legacy_for_lang(s: &str, lang: &str) -> i32 {
    if !s.contains("\"12\"") {
        return 0;
    }
    let lower = lang.to_ascii_lowercase();
    if lower.starts_with("zh") {
        if s.contains("单人模式") {
            return 100;
        }
        return 0;
    }
    if lower.starts_with("en") {
        if s.contains("Single Player") {
            return 100;
        }
        return 0;
    }
    if lower.starts_with("de") && s.contains("Einzelspieler") {
        return 100;
    }
    if lower.starts_with("es") && s.contains("Un jugador") {
        return 100;
    }
    if lower.starts_with("fr") && s.contains("Un joueur") {
        return 100;
    }
    if lower.starts_with("it") && s.contains("Giocatore singolo") {
        return 100;
    }
    if lower.starts_with("pl") && s.contains("Jeden gracz") {
        return 100;
    }
    if lower.starts_with("pt") && s.contains("Um Jogador") {
        return 100;
    }
    if lower.starts_with("ru") && s.contains("Одиночная") {
        return 100;
    }
    if lower.starts_with("ja") && s.contains("シングル") {
        return 100;
    }
    if lower.starts_with("ko") && s.contains("싱글") {
        return 100;
    }
    // 未知语言：接受任意含 12 的块，分较低。
    1
}

/// 按语言特征挑选完整 `UI` 对象（选角 / 选世界等键）。
fn extract_ui_category(bytes: &[u8], lang: &str) -> Option<String> {
    let marker = b"\"UI\":";
    let mut start = 0usize;
    let mut best: Option<(i32, String)> = None;
    while let Some(rel) = find_slice(bytes, marker, start) {
        let brace_at = match find_byte(bytes, b'{', rel) {
            Some(i) => i,
            None => break,
        };
        let end = match match_brace(bytes, brace_at) {
            Some(e) => e,
            None => {
                start = rel + marker.len();
                continue;
            }
        };
        if let Ok(s) = std::str::from_utf8(&bytes[brace_at..end]) {
            let score = score_ui_for_lang(s, lang);
            if score > 0 {
                match &best {
                    Some((b, _)) if *b >= score => {}
                    _ => best = Some((score, s.to_string())),
                }
            }
        }
        start = end;
        if start >= bytes.len() {
            break;
        }
    }
    best.map(|(_, s)| s)
}

fn score_ui_for_lang(s: &str, lang: &str) -> i32 {
    if !s.contains("\"SelectPlayer\"") {
        return 0;
    }
    let lower = lang.to_ascii_lowercase();
    if lower.starts_with("zh") {
        return if s.contains("选择玩家") { 100 } else { 0 };
    }
    if lower.starts_with("en") {
        return if s.contains("Select Player") { 100 } else { 0 };
    }
    // 其它语言：有 SelectPlayer 即接受，分较低。
    if s.contains("\"SelectWorld\"") && s.contains("\"Back\"") {
        40
    } else {
        1
    }
}

/// 从 `"LegacyMenu": { ... }` 切出对象正文（含花括号）。保留供测试。
#[allow(dead_code)]
fn extract_category_object(bytes: &[u8], _marker: &[u8]) -> Option<String> {
    extract_legacy_menu(bytes, "en-US")
}

fn merge_flat_category(out: &mut HashMap<String, String>, category: &str, obj_json: &str) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(obj_json) else {
        return;
    };
    let Some(map) = v.as_object() else {
        return;
    };
    for (k, val) in map {
        if let Some(s) = val.as_str() {
            out.insert(format!("{category}.{k}"), s.to_string());
        }
    }
}

fn extract_ui_menu_pair(bytes: &[u8], lang: &str) -> Option<Vec<(String, String)>> {
    // 用语言特征缩小搜索：zh 用中文 Credits 值附近。
    let anchor: &[u8] = if lang.starts_with("zh") {
        "\"Credits\": \"制作人员\"".as_bytes()
    } else if lang.starts_with("en") {
        b"\"Credits\": \"Credits\""
    } else {
        b"\"Credits\":"
    };
    let i = find_slice(bytes, anchor, 0)?;
    let window = &bytes[i.saturating_sub(200)..(i + 400).min(bytes.len())];
    let text = std::str::from_utf8(window).ok()?;
    let credits = capture_json_string(text, "Credits")?;
    let workshop = capture_json_string(text, "Workshop")?;
    Some(vec![
        ("UI.Credits".into(), credits),
        ("UI.Workshop".into(), workshop),
    ])
}

fn find_credits_workshop_pair(bytes: &[u8]) -> Option<(String, String)> {
    let i = find_slice(bytes, b"\"Credits\":", 0)?;
    let window = &bytes[i..(i + 500).min(bytes.len())];
    let text = std::str::from_utf8(window).ok()?;
    let credits = capture_json_string(text, "Credits")?;
    let workshop = capture_json_string(text, "Workshop")?;
    Some((credits, workshop))
}

fn capture_json_string(text: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let idx = text.find(&pat)?;
    let after = &text[idx + pat.len()..];
    let colon = after.find(':')?;
    let rest = after[colon + 1..].trim_start();
    if !rest.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = rest[1..].chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(n) = chars.next() {
                out.push(match n {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    '"' => '"',
                    '\\' => '\\',
                    other => other,
                });
            }
        } else if c == '"' {
            break;
        } else {
            out.push(c);
        }
    }
    Some(out)
}

fn find_slice(hay: &[u8], needle: &[u8], start: usize) -> Option<usize> {
    hay[start..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| start + p)
}

fn find_byte(hay: &[u8], b: u8, start: usize) -> Option<usize> {
    hay[start..].iter().position(|&c| c == b).map(|p| start + p)
}

fn match_brace(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escape = false;
    for (i, &c) in bytes[open..].iter().enumerate() {
        if in_str {
            if escape {
                escape = false;
            } else if c == b'\\' {
                escape = true;
            } else if c == b'"' {
                in_str = false;
            }
            continue;
        }
        match c {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// 猜测用户界面语言：环境变量 → Windows UI 语言 → `zh-Hans` 回退。
pub fn detect_ui_language() -> String {
    if let Ok(v) = std::env::var("TERRARIA_LANG") {
        if !v.trim().is_empty() {
            return v;
        }
    }
    if let Ok(v) = std::env::var("LANG") {
        if v.to_ascii_lowercase().starts_with("zh") {
            return "zh-Hans".into();
        }
        if let Some(short) = v.split('.').next() {
            return short.replace('_', "-");
        }
    }
    // Windows：优先用户 UI 语言。
    #[cfg(windows)]
    {
        if let Some(l) = windows_ui_lang() {
            return l;
        }
    }
    "en-US".into()
}

#[cfg(windows)]
fn windows_ui_lang() -> Option<String> {
    // GetUserDefaultLocaleName
    use std::os::windows::ffi::OsStringExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultLocaleName(lpLocaleName: *mut u16, cchLocaleName: i32) -> i32;
    }
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if n <= 1 {
        return None;
    }
    let s = std::ffi::OsString::from_wide(&buf[..(n as usize - 1)]);
    let s = s.to_string_lossy().into_owned();
    if s.to_ascii_lowercase().starts_with("zh") {
        Some("zh-Hans".into())
    } else {
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_string_basic() {
        let t = r#" "Credits": "制作人员", "Workshop": "创意工坊" "#;
        assert_eq!(capture_json_string(t, "Credits").as_deref(), Some("制作人员"));
        assert_eq!(capture_json_string(t, "Workshop").as_deref(), Some("创意工坊"));
    }
}
