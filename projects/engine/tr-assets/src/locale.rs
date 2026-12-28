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

    /// 遍历全部已装载条目，供上层语言资源覆盖层复用原版键值。
    pub fn entries(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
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

/// 受支持的 12 种原版语言（规范标签，顺序与原版一致）。
pub const SUPPORTED_LANGUAGES: [&str; 12] = [
    "de-DE", "en-US", "es-ES", "fr-FR", "it-IT", "pl-PL", "pt-BR", "ru-RU", "zh-Hans",
    "ja-JP", "ko-KR", "zh-Hant",
];

/// 把 BCP47 / POSIX locale 标签规范到受支持语言；`C`/`POSIX`/空值/不支持返回 `None`。
pub fn normalize_ui_language(tag: &str) -> Option<&'static str> {
    let raw = tag.trim();
    if raw.is_empty() {
        return None;
    }
    // 去掉 `.UTF-8` 等编码和 `@modifier` 后缀；`C.UTF-8` 仍按 `C` 拒绝。
    let base = raw.split(['.', '@']).next().unwrap_or("").trim();
    if base.is_empty() || base.eq_ignore_ascii_case("C") || base.eq_ignore_ascii_case("POSIX") {
        return None;
    }
    let norm = base.replace('_', "-").to_ascii_lowercase();
    let mut parts = norm.split('-');
    let lang = parts.next().unwrap_or("");
    let rest: Vec<&str> = parts.collect();
    let has = |needle: &str| rest.iter().any(|p| *p == needle);
    match lang {
        "zh" => {
            if has("hant") || has("tw") || has("hk") || has("mo") {
                Some("zh-Hant")
            } else {
                Some("zh-Hans")
            }
        }
        "en" => Some("en-US"),
        "de" => Some("de-DE"),
        "es" => Some("es-ES"),
        "fr" => Some("fr-FR"),
        "it" => Some("it-IT"),
        "pl" => Some("pl-PL"),
        "pt" => Some("pt-BR"),
        "ru" => Some("ru-RU"),
        "ja" => Some("ja-JP"),
        "ko" => Some("ko-KR"),
        _ => None,
    }
}

fn locale_candidates(preferred: &str) -> Vec<String> {
    match normalize_ui_language(preferred) {
        Some(norm) => {
            if norm == "en-US" {
                vec![norm.to_string()]
            } else {
                vec![norm.to_string(), "en-US".to_string()]
            }
        }
        // 非法标签不得作为候选；只回退到受支持的 en-US。
        None => vec!["en-US".to_string()],
    }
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
    }
    // 原版物品/首领/NPC 名称与 UI 一起嵌在资源 JSON 中；按语言身份切出类别后
    // 并入同一张 `Category.Entry` 表，避免在游戏源码里另维护翻译副本。
    if let Some((item_marker, npc_marker)) = category_language_markers(lang) {
        if let Some(items) = extract_marked_category(bytes, b"\"ItemName\":", item_marker) {
            merge_flat_category(&mut entries, "ItemName", &items);
        }
        if let Some(npcs) = extract_marked_category(bytes, b"\"NPCName\":", npc_marker) {
            merge_flat_category(&mut entries, "NPCName", &npcs);
        }
    }
    // 不再接受任意语言的第一组 Credits/Workshop 兜底：资源块没有语言身份时宁可缺项。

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
    // 只按该语言在原版资源中的确定特征接受；未知/不支持语言不得拿任意一块凑数。
    let marker = match lang {
        "zh-Hans" => "单人模式",
        "zh-Hant" => "單人",
        "en-US" => "Single Player",
        "de-DE" => "Einzelspieler",
        "es-ES" => "Un jugador",
        "fr-FR" => "Un joueur",
        "it-IT" => "Giocatore singolo",
        "pl-PL" => "Jeden gracz",
        "pt-BR" => "Um Jogador",
        "ru-RU" => "Одиночная",
        "ja-JP" => "シングル",
        "ko-KR" => "싱글",
        _ => return 0,
    };
    if s.contains(marker) { 100 } else { 0 }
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
    let marker = match lang {
        "zh-Hans" => "选择玩家",
        "zh-Hant" => "選擇玩家",
        "en-US" => "Select Player",
        "de-DE" => "Spieler auswählen",
        "es-ES" => "Seleccionar jugador",
        "fr-FR" => "Sélectionnez un joueur",
        "it-IT" => "Seleziona giocatore",
        "pl-PL" => "Wybierz gracza",
        "pt-BR" => "Selecionar Personagem",
        "ru-RU" => "Выберите игрока",
        "ja-JP" => "プレイヤー選択",
        "ko-KR" => "플레이어 선택",
        _ => return 0,
    };
    if s.contains(marker) { 100 } else { 0 }
}

/// 从 `"LegacyMenu": { ... }` 切出对象正文（含花括号）。保留供测试。
#[allow(dead_code)]
fn extract_category_object(bytes: &[u8], _marker: &[u8]) -> Option<String> {
    extract_legacy_menu(bytes, "en-US")
}

/// 每个受支持语言在 `ItemName` / `NPCName` 类目中的确定性身份样本。
/// 这些值只用于从 12 份同构资源块中挑出目标语言，不参与显示。
fn category_language_markers(lang: &str) -> Option<(&'static str, &'static str)> {
    Some(match lang {
        "zh-Hans" => ("铁短剑", "向导"),
        "zh-Hant" => ("鐵短劍", "嚮導"),
        "en-US" => ("Iron Shortsword", "Merchant"),
        "de-DE" => ("Eisenkurzschwert", "Fremdenführer"),
        "es-ES" => ("Espada corta de hierro", "Mercader"),
        "fr-FR" => ("Épée courte en fer", "Marchand"),
        "it-IT" => ("Spada corta di ferro", "Mercante"),
        "pl-PL" => ("Żelazny krótki miecz", "Kupiec"),
        "pt-BR" => ("Espada Curta de Ferro", "Comerciante"),
        "ru-RU" => ("Железный короткий меч", "Торговец"),
        "ja-JP" => ("てつのショートソード", "しょうにん"),
        "ko-KR" => ("철 단검", "상인"),
        _ => return None,
    })
}

/// 从某个类目标记（如 `"ItemName":`）的多个对象中，按语言身份样本挑选目标块。
fn extract_marked_category(bytes: &[u8], marker: &[u8], identity: &str) -> Option<String> {
    let mut start = 0usize;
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
            if s.contains(identity) {
                return Some(s.to_string());
            }
        }
        start = end;
        if start >= bytes.len() {
            break;
        }
    }
    None
}

/// 去掉原版 JSON 在尾项后遗留的逗号（Terraria 自带解析器容忍，serde_json 不容忍）。
fn strip_trailing_commas(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut in_str = false;
    let mut escape = false;
    for (i, &c) in chars.iter().enumerate() {
        if in_str {
            out.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        if c == '"' {
            in_str = true;
            out.push(c);
            continue;
        }
        if c == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && matches!(chars[j], '}' | ']') {
                continue;
            }
        }
        out.push(c);
    }
    out
}

fn merge_flat_category(out: &mut HashMap<String, String>, category: &str, obj_json: &str) {
    let cleaned = strip_trailing_commas(obj_json);
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&cleaned) else {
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

#[allow(dead_code)]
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

/// 猜测用户界面语言：显式 `TERRARIA_LANG` → Windows 用户 UI 语言 → POSIX `LANG` → `en-US`。
/// 空值/`C`/`POSIX`/`C.UTF-8`/不支持语言都不作为候选；显式设置了不支持的语言时回退 `en-US`。
pub fn detect_ui_language() -> String {
    let explicit = std::env::var("TERRARIA_LANG").ok();
    #[cfg(windows)]
    let os_ui = windows_ui_lang();
    #[cfg(not(windows))]
    let os_ui: Option<String> = None;
    let posix = std::env::var("LC_ALL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var("LC_MESSAGES").ok())
        .or_else(|| std::env::var("LANG").ok());
    detect_language_from(explicit.as_deref(), os_ui.as_deref(), posix.as_deref())
}

fn detect_language_from(
    explicit: Option<&str>,
    os_ui: Option<&str>,
    posix: Option<&str>,
) -> String {
    if let Some(v) = explicit {
        if !v.trim().is_empty() {
            return normalize_ui_language(v).unwrap_or("en-US").to_string();
        }
    }
    if let Some(v) = os_ui {
        if let Some(n) = normalize_ui_language(v) {
            return n.to_string();
        }
    }
    if let Some(v) = posix {
        if let Some(n) = normalize_ui_language(v) {
            return n.to_string();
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

    #[test]
    fn locale_normalization_rejects_placeholder_locales() {
        assert_eq!(normalize_ui_language("C"), None);
        assert_eq!(normalize_ui_language("C.UTF-8"), None);
        assert_eq!(normalize_ui_language("POSIX"), None);
        assert_eq!(normalize_ui_language(""), None);
        assert_eq!(normalize_ui_language("zh-CN"), Some("zh-Hans"));
        assert_eq!(normalize_ui_language("zh_TW.UTF-8"), Some("zh-Hant"));
        assert_eq!(normalize_ui_language("de_DE.UTF-8"), Some("de-DE"));
        assert_eq!(normalize_ui_language("ja"), Some("ja-JP"));
        assert_eq!(normalize_ui_language("xx-YY"), None);
    }

    #[test]
    fn detection_priority_and_fallbacks_are_deterministic() {
        assert_eq!(detect_language_from(Some("zh-Hans"), Some("de-DE"), Some("C.UTF-8")), "zh-Hans");
        assert_eq!(detect_language_from(Some("C.UTF-8"), Some("zh-CN"), Some("en_US.UTF-8")), "en-US");
        assert_eq!(detect_language_from(None, Some("zh-CN"), Some("C.UTF-8")), "zh-Hans");
        assert_eq!(detect_language_from(None, Some("en-US"), Some("de_DE.UTF-8")), "en-US");
        assert_eq!(detect_language_from(None, None, Some("C.UTF-8")), "en-US");
        assert_eq!(detect_language_from(None, None, Some("de_DE.UTF-8")), "de-DE");
        assert_eq!(detect_language_from(None, None, Some("POSIX")), "en-US");
        assert_eq!(detect_language_from(None, None, None), "en-US");
        assert_eq!(locale_candidates("C"), vec!["en-US".to_string()]);
        assert_eq!(locale_candidates("zh-CN"), vec!["zh-Hans".to_string(), "en-US".to_string()]);
    }

    #[test]
    fn language_blocks_are_selected_by_identity_not_first_match() {
        let bytes = concat!(
            r#"{"LegacyMenu":{"12":"Einzelspieler"},"UI":{"SelectPlayer":"Spieler auswählen","SelectWorld":"Welt auswählen","Back":"Zurück"}}"#,
            r#"{"LegacyMenu":{"12":"Single Player"},"UI":{"SelectPlayer":"Select Player","SelectWorld":"Select World","Back":"Back"}}"#,
            r#"{"LegacyMenu":{"12":"单人模式"},"UI":{"SelectPlayer":"选择玩家","SelectWorld":"选择世界","Back":"返回"}}"#
        )
        .as_bytes();
        let zh = try_extract_locale(bytes, "zh-Hans").expect("zh block");
        assert_eq!(zh.language, "zh-Hans");
        assert_eq!(zh.get("LegacyMenu.12"), Some("单人模式"));
        assert_eq!(zh.get("UI.SelectPlayer"), Some("选择玩家"));
        let en = try_extract_locale(bytes, "en-US").expect("en block");
        assert_eq!(en.get("UI.SelectPlayer"), Some("Select Player"));
        // 非法标签与没有匹配块的语言都不能拿第一个块凑数。
        assert!(try_extract_locale(bytes, "C").is_none());
        assert!(try_extract_locale(bytes, "fr-FR").is_none());
    }

    #[test]
    fn item_name_category_handles_vanilla_trailing_commas_and_tracks_language_identity() {
        let bytes = concat!(
            r#"{"ItemName":{"Torch":"Fackel","WoodenTable":"Holztisch","IronShortsword":"Eisenkurzschwert",},"NPCName":{"Guide":"Fremdenführer",},"LegacyMenu":{"12":"Einzelspieler"},"UI":{"SelectPlayer":"Spieler auswählen"}}"#,
            r#"{"ItemName":{"Torch":"Torch","WoodenTable":"Wooden Table","IronShortsword":"Iron Shortsword",},"NPCName":{"Guide":"Merchant",},"LegacyMenu":{"12":"Single Player"},"UI":{"SelectPlayer":"Select Player"}}"#,
            r#"{"ItemName":{"Torch":"火把","WoodenTable":"木桌","IronShortsword":"铁短剑",},"NPCName":{"Guide":"向导",},"LegacyMenu":{"12":"单人模式"},"UI":{"SelectPlayer":"选择玩家"}}"#
        )
        .as_bytes();
        let zh = try_extract_locale(bytes, "zh-Hans").expect("zh block");
        assert_eq!(zh.get("ItemName.Torch"), Some("火把"));
        assert_eq!(zh.get("ItemName.WoodenTable"), Some("木桌"));
        assert_eq!(zh.get("NPCName.Guide"), Some("向导"));
        let en = try_extract_locale(bytes, "en-US").expect("en block");
        assert_eq!(en.get("ItemName.Torch"), Some("Torch"));
        assert_eq!(en.get("NPCName.Guide"), Some("Merchant"));
        let de = try_extract_locale(bytes, "de-DE").expect("de block");
        assert_eq!(de.get("ItemName.Torch"), Some("Fackel"));
        assert_eq!(de.get("ItemName.WoodenTable"), Some("Holztisch"));
    }

    #[test]
    fn real_install_locale_exposes_item_and_npc_names() {
        let Some(root) = std::env::var_os("TR_ORIGINAL") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        for (lang, torch) in [("zh-Hans", "火把"), ("en-US", "Torch"), ("de-DE", "Fackel")] {
            let locale = load_install_locale(&root, lang);
            assert_eq!(locale.language, lang);
            assert_eq!(locale.get("ItemName.Torch"), Some(torch), "{lang} ItemName.Torch");
            assert!(locale.entries().count() > 2000, "{lang} entries too few");
        }
    }
}
