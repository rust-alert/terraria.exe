//! 统一游戏文本资源：按会话语言身份取用户可见文案。
//!
//! 文案正文不是 Rust 源码里的 match 表，而是标准本地化资源：
//! - 原版安装 `Terraria.exe` 内嵌的 `ItemName` / `NPCName` / `UI` / `LegacyMenu`
//!   JSON 由 [`tr_assets::locale::load_install_locale`] 抽出，经
//!   [`register_install_locale`] 注入；
//! - 本客户端新增的 UI/toast/商店文案放在 `assets/locales/<tag>.json` 资源文件；
//! - 两层的公共键空间都是 `Category.Entry`，查找顺序为原版安装资源 → 语言资源
//!   文件 → 英文资源 → 键本身。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use tr_assets::locale::InstallLocale;
use tr_content::queries::{BlockQueries, ItemQueries, WallQueries};
use tr_types::{BlockId, DamageType, ItemId, WallId, WeaponKind};

/// 会话语言身份（由安装本地化结果归一化）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameLang {
    /// 简体中文。
    #[default]
    ZhHans,
    /// 英文（其他未单列语言也回退到此）。
    EnUs,
    /// 德语。
    DeDe,
}

impl GameLang {
    /// 从本地化标签归一化；空值或未知语言回退英文，旧测试夹具空语言保留中文默认。
    pub fn from_tag(tag: &str) -> Self {
        match tag {
            "de-DE" => Self::DeDe,
            "zh-Hans" | "zh-Hant" | "zh-CN" | "zh-TW" => Self::ZhHans,
            "" => Self::ZhHans,
            _ => Self::EnUs,
        }
    }

    /// 规范语言标签（与 `assets/locales/<tag>.json` 对齐）。
    pub const fn tag(self) -> &'static str {
        match self {
            Self::ZhHans => "zh-Hans",
            Self::EnUs => "en-US",
            Self::DeDe => "de-DE",
        }
    }
}

struct LocaleTables {
    zh_hans: HashMap<String, String>,
    en_us: HashMap<String, String>,
    de_de: HashMap<String, String>,
}

fn locale_tables() -> &'static LocaleTables {
    static TABLES: OnceLock<LocaleTables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let load = |json: &str| -> HashMap<String, String> {
            serde_json::from_str::<HashMap<String, String>>(json).expect("locale resource must be a string map")
        };
        LocaleTables {
            zh_hans: load(include_str!("../assets/locales/zh-Hans.json")),
            en_us: load(include_str!("../assets/locales/en-US.json")),
            de_de: load(include_str!("../assets/locales/de-DE.json")),
        }
    })
}

fn overlay_table(lang: GameLang) -> &'static HashMap<String, String> {
    let tables = locale_tables();
    match lang {
        GameLang::ZhHans => &tables.zh_hans,
        GameLang::EnUs => &tables.en_us,
        GameLang::DeDe => &tables.de_de,
    }
}

fn overlay(lang: GameLang, key: &str) -> Option<&'static str> {
    overlay_table(lang)
        .get(key)
        .or_else(|| locale_tables().en_us.get(key))
        .map(String::as_str)
}

/// 已注册的原版安装本地化层；按语言保存指向稳定堆内存的完整 `Category.Entry` 表。
static INSTALL_LOCALES: OnceLock<Mutex<HashMap<GameLang, &'static HashMap<String, String>>>> = OnceLock::new();

/// 注册从安装 `Terraria.exe` 抽出的原版本地化资源，供物品/NPC 等原版键查找。
pub fn register_install_locale(locale: &InstallLocale) {
    if locale.language.is_empty() {
        return;
    }
    let lang = GameLang::from_tag(&locale.language);
    let map: HashMap<String, String> = locale
        .entries()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    let leaked: &'static HashMap<String, String> = Box::leak(Box::new(map));
    if let Ok(mut guard) = INSTALL_LOCALES.get_or_init(|| Mutex::new(HashMap::new())).lock() {
        guard.insert(lang, leaked);
    }
}

fn installed_text(lang: GameLang, key: &str) -> Option<&'static str> {
    let guard = INSTALL_LOCALES.get()?.lock().ok()?;
    guard.get(&lang)?.get(key).map(String::as_str)
}

/// 查一条固定文案；按原版安装资源 → 语言资源文件 → 英文资源 → 键本身回退。
pub fn text(lang: GameLang, key: &str) -> &str {
    if let Some(value) = installed_text(lang, key) {
        return value;
    }
    overlay(lang, key).unwrap_or(key)
}

/// 取文案并替换 `{0}`、`{1}`、`{2}` 占位符。
pub fn fmt(lang: GameLang, key: &str, args: &[&str]) -> String {
    let mut out = text(lang, key).to_string();
    for (index, value) in args.iter().enumerate() {
        out = out.replace(&format!("{{{index}}}"), value);
    }
    out
}

macro_rules! item_variants {
    ($id:expr; $($konst:ident => $vanilla:literal),+ $(,)?) => {
        match $id {
            $(ItemId::$konst => Some((stringify!($konst), $vanilla)),)+
            _ => None,
        }
    };
}

/// 物品常量 → 原版 `ItemName` 内部键（身份映射，不含译文）。
fn item_identity(id: ItemId) -> Option<(&'static str, &'static str)> {
    item_variants!(id;
        DIRT => "DirtBlock",
        STONE => "StoneBlock",
        WOOD => "Wood",
        WORKBENCH => "WorkBench",
        IRON_ANVIL => "IronAnvil",
        SAPLING => "Acorn",
        WOOD_SWORD => "WoodenSword",
        COPPER_SWORD => "CopperShortsword",
        IRON_PICK => "IronPickaxe",
        IRON_SWORD => "IronShortsword",
        IRON_HAMMER => "IronHammer",
        COPPER_HAMMER => "CopperHammer",
        COPPER_AXE => "CopperAxe",
        IRON_AXE => "IronAxe",
        TORCH => "Torch",
        GEL => "Gel",
        LESSER_HEALING_POTION => "LesserHealingPotion",
        LESSER_MANA_POTION => "LesserManaPotion",
        PLATFORM => "WoodPlatform",
        CHEST => "Chest",
        WOOD_BOW => "WoodenBow",
        WOOD_ARROW => "WoodenArrow",
        SAND => "SandBlock",
        SNOW => "SnowBlock",
        COPPER_ORE => "CopperOre",
        IRON_ORE => "IronOre",
        COPPER_BAR => "CopperBar",
        IRON_BAR => "IronBar",
        FURNACE => "Furnace",
        TABLE => "WoodenTable",
        CHAIR => "WoodenChair",
        BED => "Bed",
        LIFE_CRYSTAL => "LifeCrystal",
        MANA_CRYSTAL => "ManaCrystal",
        COPPER_PICK => "CopperPickaxe",
        GRAPPLE => "GrapplingHook",
        CLOUD_BOTTLE => "CloudinaBottle",
        ROPE => "Rope",
        WOOD_HAMMER => "WoodenHammer",
        WOOD_WALL => "WoodWall",
        STONE_WALL => "StoneWall",
        COPPER_COIN => "CopperCoin",
        SILVER_COIN => "SilverCoin",
        GOLD_COIN => "GoldCoin",
        PLATINUM_COIN => "PlatinumCoin",
        LENS => "Lens",
        BLACK_LENS => "BlackLens",
        SUSPICIOUS_LOOKING_EYE => "SuspiciousLookingEye",
        HEART => "Heart",
        STAR => "Star",
        SHACKLE => "Shackle",
        ZOMBIE_ARM => "ZombieArm",
        SLIME_STAFF => "SlimeStaff",
        SPIFFO_PLUSH => "SpiffoPlush",
        MAGIC_MIRROR => "MagicMirror",
        COPPER_HELMET => "CopperHelmet",
        COPPER_CHAINMAIL => "CopperChainmail",
        COPPER_GREAVES => "CopperGreaves",
        PIGGY_BANK => "PiggyBank",
        MINING_HELMET => "MiningHelmet",
        BUG_NET => "BugNet",
        SHURIKEN => "Shuriken",
        SICKLE => "Sickle",
    )
}

/// 物品标签：优先使用安装内原版 `ItemName.<内部名>`；安装层未提供时回退
/// 资源叠加层（中文再回退到内容表的原版基础译名）。
pub fn item_name(lang: GameLang, id: ItemId) -> String {
    let identity = item_identity(id);
    if let Some((_, vanilla)) = identity {
        if let Some(name) = installed_text(lang, &format!("ItemName.{vanilla}")) {
            return name.to_string();
        }
    }
    if lang == GameLang::ZhHans {
        return id.label();
    }
    if let Some((konst, _)) = identity {
        let key = format!("item.{konst}");
        if let Some(name) = overlay(lang, &key) {
            return name.to_string();
        }
    }
    fmt(lang, "item.unknown", &[&id.0.to_string()])
}

macro_rules! block_variants {
    ($id:expr; $($konst:ident),+ $(,)?) => {
        match $id {
            $(BlockId::$konst => Some(stringify!($konst)),)+
            _ => None,
        }
    };
}

/// 方块标签（中文沿用内容表的原版基础名，其他语言走语言资源文件）。
pub fn block_name(lang: GameLang, id: BlockId) -> String {
    if lang == GameLang::ZhHans {
        return id.label();
    }
    match block_variants!(id;
        DIRT, STONE, GRASS, TORCH, TREES, IRON_ORE, COPPER_ORE, FURNACE, CLAY, CLOSED_DOOR,
        OPEN_DOOR, LIFE_CRYSTAL, TABLE, CHAIR, ANVIL, WORKBENCH, PLATFORM, SAPLING, CHEST, WOOD,
        SIGN, SAND, BED, SNOW, LEAF, ROPE, WATER, LAVA, AIR,
    ) {
        Some(konst) => overlay(lang, &format!("block.{konst}"))
            .unwrap_or_else(|| text(lang, "block.unknown"))
            .to_string(),
        None => text(lang, "block.unknown").to_string(),
    }
}

/// 伤害类型名称。
pub fn damage_name(lang: GameLang, damage: DamageType) -> &'static str {
    let key = match damage {
        DamageType::True => "damage.true",
        DamageType::Kinetic => "damage.kinetic",
        DamageType::Elemental => "damage.elemental",
        DamageType::Thermal => "damage.thermal",
        DamageType::Energy => "damage.energy",
        DamageType::Toxin => "damage.toxin",
        DamageType::Gravity => "damage.gravity",
    };
    overlay(lang, key).unwrap_or("")
}

/// 武器类型名称。
pub fn weapon_kind_name(lang: GameLang, kind: WeaponKind) -> &'static str {
    let key = match kind {
        WeaponKind::Melee => "weapon.melee",
        WeaponKind::Ranged => "weapon.ranged",
        WeaponKind::Magic => "weapon.magic",
    };
    overlay(lang, key).unwrap_or("")
}

macro_rules! wall_variants {
    ($id:expr; $($konst:ident),+ $(,)?) => {
        match $id {
            $(WallId::$konst => Some(stringify!($konst)),)+
            _ => None,
        }
    };
}

/// 背景墙标签（中文沿用内容表，其他语言走语言资源文件）。
pub fn wall_name(lang: GameLang, id: WallId) -> String {
    if lang == GameLang::ZhHans {
        return id.label();
    }
    match wall_variants!(id; STONE, DIRT, WOOD, NONE) {
        Some(konst) => overlay(lang, &format!("wall.{konst}"))
            .unwrap_or_else(|| text(lang, "wall.unknown"))
            .to_string(),
        None => text(lang, "wall.unknown").to_string(),
    }
}

/// 钱币面额文本。
pub fn coin_unit(lang: GameLang, unit: u64) -> &'static str {
    let key = match unit {
        1_000_000 => "coin.1000000",
        10_000 => "coin.10000",
        100 => "coin.100",
        1 => "coin.1",
        _ => return "",
    };
    overlay(lang, key).unwrap_or("")
}

const _: fn(ItemId) -> String = <ItemId as ItemQueries>::label;

#[cfg(test)]
mod tests {
    use super::*;

    fn generic_tables() -> [HashMap<String, String>; 3] {
        let t = locale_tables();
        [t.zh_hans.clone(), t.en_us.clone(), t.de_de.clone()]
    }

    #[test]
    fn language_tag_normalization_rejects_c_locale() {
        assert_eq!(GameLang::from_tag("zh-Hans"), GameLang::ZhHans);
        assert_eq!(GameLang::from_tag("de-DE"), GameLang::DeDe);
        assert_eq!(GameLang::from_tag("C"), GameLang::EnUs);
        assert_eq!(GameLang::from_tag("C.UTF-8"), GameLang::EnUs);
        assert_eq!(GameLang::from_tag("en-US"), GameLang::EnUs);
    }

    #[test]
    fn item_and_recipe_text_follow_language() {
        assert_eq!(item_name(GameLang::EnUs, ItemId::TORCH), "Torch");
        assert_eq!(item_name(GameLang::DeDe, ItemId::TORCH), "Fackel");
        assert_eq!(
            fmt(GameLang::EnUs, "crafted", &[&item_name(GameLang::EnUs, ItemId::WORKBENCH)]),
            "Crafted Work Bench"
        );
        assert_eq!(
            fmt(GameLang::DeDe, "equipped", &[&item_name(GameLang::DeDe, ItemId::COPPER_HELMET)]),
            "Kupferhelm ausgerüstet"
        );
        assert!(!item_name(GameLang::EnUs, ItemId(999_999)).contains('物'));
    }

    #[test]
    fn coins_and_shop_follow_language() {
        assert_eq!(crate::coin::format_coins_lang(0, GameLang::EnUs), "0 copper");
        assert_eq!(
            crate::coin::format_coins_lang(1_234_567, GameLang::EnUs),
            "1 platinum 23 gold 45 silver 67 copper"
        );
        let mut inv = crate::player::Inventory::default();
        inv.hotbar[8] = Some(crate::player::ItemStack::new(ItemId::SILVER_COIN, 1));
        let msg = crate::shop::try_buy_lang(&mut inv, 6, GameLang::EnUs).unwrap();
        assert!(msg.starts_with("Bought Torch"));
        assert!(msg.contains("50 copper"));
    }

    /// 校验三种语言资源文件的公共文案键、占位符一致，且英德资源不含汉字。
    #[test]
    fn locale_resources_have_identical_keys_and_placeholders() {
        let tables = generic_tables();
        let is_generic = |key: &str| {
            !key.starts_with("item.") && !key.starts_with("block.") && !key.starts_with("wall.")
        };
        let mut base = HashMap::new();
        for (key, value) in &tables[0] {
            if is_generic(key) {
                base.insert(key.clone(), value.clone());
            }
        }
        assert!(base.len() > 120, "资源文案过少: {}", base.len());
        for (label, table) in [("en", &tables[1]), ("de", &tables[2])] {
            for (key, zh) in &base {
                let other = table.get(key).unwrap_or_else(|| panic!("{label} 缺键 {key}"));
                let ph = |v: &str| {
                    let mut out: Vec<String> = Vec::new();
                    for i in 0..4 {
                        if v.contains(&format!("{{{i}}}")) {
                            out.push(format!("{{{i}}}"));
                        }
                    }
                    out
                };
                assert_eq!(ph(zh), ph(other), "{label} 键 {key} 占位符不一致");
                assert!(
                    !other.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
                    "{label} 键 {key} 含中文: {other}"
                );
            }
        }
        // 英德物品/方块/墙覆盖层键集一致。
        for prefix in ["item.", "block.", "wall."] {
            let en: Vec<_> = tables[1].keys().filter(|k| k.starts_with(prefix)).collect();
            let de: Vec<_> = tables[2].keys().filter(|k| k.starts_with(prefix)).collect();
            assert_eq!(en.len(), de.len(), "{prefix} 键数不一致");
            assert!(en.len() > 0, "{prefix} 缺少资源键");
        }
        assert_eq!(text(GameLang::EnUs, "enemy_green_slime"), "Green Slime");
        assert_eq!(text(GameLang::DeDe, "npc_merchant"), "Händler");
        assert_eq!(text(GameLang::EnUs, "title_diag_title"), "Title asset diagnostics");
        assert_eq!(text(GameLang::DeDe, "title_diag_title"), "Titel-Asset-Diagnose");
        assert_eq!(text(GameLang::ZhHans, "title_diag_title"), "标题资源诊断");
        // 未知键返回键本身，不返回 "?"。
        assert_eq!(text(GameLang::EnUs, "no_such_key"), "no_such_key");
        assert_eq!(text(GameLang::ZhHans, "stub_multiplayer"), "多人模式尚未实装");
        assert_eq!(text(GameLang::EnUs, "stub_multiplayer"), "Multiplayer is not implemented yet");
        assert_eq!(text(GameLang::DeDe, "stub_multiplayer"), "Mehrspieler ist noch nicht umgesetzt");
    }
}