//! 统一游戏文本表：按会话语言身份取用户可见文案，缺失回退英文。
//!
//! 业务分支不得通过中文字符串前缀判断状态，也不得在逻辑里拼用户可见中文；
//! 统一从 [`text`] / [`fmt`] / [`item_name`] 取词。

use tr_content::queries::{BlockQueries, ItemQueries, WallQueries};
use tr_types::{BlockId, DamageType, ItemId, WallId, WeaponKind};

/// 会话语言身份（由安装本地化结果归一化）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
}

/// 查一条固定文案；未知键返回键本身，便于测试发现漏配。
pub fn text(lang: GameLang, key: &str) -> &str {
    match lang {
        GameLang::ZhHans => match key {
            "not_armor" => "不是护甲",
            "not_accessory" => "不是饰品",
            "missing_item" => "没有{0}",
            "missing_ammo" => "缺少{0}",
            "mana_low" => "魔力不足（需 {0}）",
            "attack_report" => "{0}·{1} −{2}",
            "enemy_killed" => "{0}碎裂（{1} −{2}）",
            "enemy_hit" => "{0} −{1}",
            "enemy_killed_weapon" => "击杀（{0} −{1}）",
            "equip_armor_full" => "背包已满，无法替换护甲",
            "equip_accessory_full" => "背包已满，无法替换饰品",
            "equipped" => "已装备 {0}",
            "unequip_armor_full" => "背包已满，无法卸下护甲",
            "unequip_accessory_full" => "背包已满，无法卸下饰品",
            "unequip_armor" => "已卸下护甲",
            "unequip_accessory" => "已卸下饰品",
            "too_far" => "太远了",
            "bag_full" => "背包已满",
            "potion_cd" => "药水冷却中（{0} 秒）",
            "hp_full" => "生命已满",
            "mp_full" => "魔力已满",
            "no_heal_item" => "没有治疗物品",
            "no_mana_potion" => "没有魔力药水",
            "no_buff_item" => "没有增益物品",
            "quick_heal" => "快速治疗 {0} +{1} HP",
            "quick_mana" => "快速魔力 {0} +{1} MP",
            "not_edible" => "不可食用",
            "drink_hp" => "饮用{0} +{1} HP",
            "not_mana_potion" => "不是魔力药水",
            "drink_mp" => "饮用{0} +{1} MP",
            "need_workbench" => "需要靠近工作台",
            "need_furnace" => "需要靠近熔炉",
            "need_anvil" => "需要靠近铁砧",
            "missing_materials_item" => "材料不足：{0}",
            "missing_materials" => "材料不足",
            "crafted" => "制成 {0}",
            "pickup" => "拾取 {0}",
            "pickup_heart" => "心 +{0} 生命",
            "pickup_star" => "星星 +{0} 魔力",
            "tree_felled" => "树被砍倒了，掉落{0}×{1}",
            "branch_dropped" => "树枝掉落了",
            "dropped" => "{0} 掉落了",
            "broke" => "{0} 碎了",
            "need_pick" => "{0} 需要更强的镐（需 {1}，现有 {2}）",
            "place_sapling" => "种下树苗",
            "sapling_missing" => "没有树苗",
            "sapling_ground" => "需种在草皮/泥土上且上方净空",
            "stump_self" => "占着自己",
            "no_block" => "没有方块",
            "cannot_place" => "不可放置",
            "no_wall_material" => "没有材料",
            "wall_help" => "手持木墙/石墙，或泥土/石头/木材右键铺墙",
            "wall_exists" => "已有同款墙",
            "wall_bg" => "{0}（背景墙）",
            "bed_home" => "床（已设为家园重生点）",
            "eat_self" => "食用{0} 回复{1} HP",
            "night_hint" => "夜幕降临……点亮火把，靠近床按 E 可过夜。",
            "wake_bed" => "你在床边醒来……",
            "wake_spawn" => "你在出生点醒来……",
            "sleep_day" => "白日无法入睡，入夜再按 E 休息。",
            "sleep_home" => "在床上睡过一夜……家园已确认。",
            "sleep_dawn" => "睡过一夜……天已破晓。",
            "shop_open" => "商人商店 · 点击购买 · Esc 关闭",
            "shop_close" => "已关闭商店",
            "shop_no_item" => "没有这件货",
            "shop_not_enough" => "钱币不足（需要 {0}，现有 {1}）",
            "shop_pay_failed" => "扣款失败",
            "shop_bag_full" => "背包已满，买不下这件货",
            "shop_bought" => "购入 {0}（−{1}）",
            "shop_subtitle" => "持有 {0} · 点击购买 · Esc",
            "bag_title" => "物品栏",
            "bag_craft" => "制作",
            "bag_coins" => "钱币",
            "bag_ammo" => "弹药",
            "shop_title" => "商店",
            "npc_line" => "{0}：{1}",
            "npc_moved_in" => "{0} 搬进了新房子",
            "merchant_moved_in" => "商人听说有空房，搬来了",
            "chest_hint" => "木箱 · 拖放物品，Shift 快移",
            "sign_empty" => "（空白告示牌）",
            "sign_text" => "告示牌：{0}",
            "door_open" => "门已打开",
            "door_close" => "门已关上",
            "craft_open" => "制作台已打开",
            "craft_close" => "已关闭制作",
            "no_facility" => "附近没有可交互的设施",
            "grapple_retract" => "收回钩爪",
            "grapple_throw" => "抛出钩爪",
            "grapple_none" => "没有钩爪",
            "place_item" => "放置 {0}",
            "place_result" => "放置 {0}",
            "snapshot_saved" => "已写入开发会话快照 {0}",
            "snapshot_failed" => "会话快照失败：{0}",
            "snapshot_loaded" => "已读取开发会话快照",
            "snapshot_load_failed" => "读取会话快照失败：{0}",
            "choose_character" => "请先选择角色",
            "choose_world" => "请先选择世界",
            "world_load_failed" => "读取世界失败：{0}",
            "weapon_no_projectile" => "该武器未配置原版投射物",
            "teleport_home" => "已用魔镜传回家园",
            "stub_multiplayer" => "多人模式尚未实装",
            "stub_achievements" => "成就尚未实装",
            "stub_workshop" => "创意工坊尚未实装",
            "stub_settings" => "设置尚未实装",
            "stub_credits" => "制作人员尚未实装",
            "enemy_blue_slime" => "蓝史莱姆",
            "enemy_green_slime" => "绿史莱姆",
            "enemy_purple_slime" => "紫史莱姆",
            "enemy_zombie" => "僵尸",
            "enemy_demon_eye" => "恶魔眼",
            "npc_guide" => "向导",
            "npc_merchant" => "商人",
            "npc_dye_trader" => "染料商",
            "npc_guide_0" => "欢迎来到这个世界。砍树、造工作台，先把住处搭起来。",
            "npc_guide_1" => "工作台把木材做成木墙。左键铺墙，封闭房间再放火把和床。",
            "npc_guide_2" => "站在房间里按 H 查询是否合格。合格后由住房分配入住。",
            "npc_guide_3" => "第二间空房会引来商人。",
            "npc_merchant_0" => "有空房我就来。靠近我按 E 打开商店。",
            "npc_merchant_1" => "铜币不够？去打史莱姆。",
            "npc_merchant_2" => "火把、绳索、木墙这里都有。",
            "npc_dye_trader_0" => "染料能把衣装染成想要的颜色。",
            "title_diag_title" => "标题资源诊断",
            "title_diag_required" => "必需槽：Logo、任一层 Background、Cloud、Cursor。失败时不伪装成品菜单。",
            "title_diag_more" => "…（其余见日志 tr.title.asset_failed）",
            "title_diag_footer" => "检查 Content/Images 与 XNB SurfaceFormat。键盘仍可操作下方菜单退出。",
            _ => key,
        },
        GameLang::EnUs => match key {
            "not_armor" => "Not armor",
            "not_accessory" => "Not an accessory",
            "missing_item" => "Missing {0}",
            "missing_ammo" => "Missing ammo: {0}",
            "mana_low" => "Not enough mana (need {0})",
            "attack_report" => "{0} - {1} -{2}",
            "enemy_killed" => "{0} shattered ({1} -{2})",
            "enemy_hit" => "{0} -{1}",
            "enemy_killed_weapon" => "Killed ({0} -{1})",
            "equip_armor_full" => "Inventory full; cannot swap armor",
            "equip_accessory_full" => "Inventory full; cannot swap accessory",
            "equipped" => "Equipped {0}",
            "unequip_armor_full" => "Inventory full; cannot unequip armor",
            "unequip_accessory_full" => "Inventory full; cannot unequip accessory",
            "unequip_armor" => "Armor unequipped",
            "unequip_accessory" => "Accessory unequipped",
            "too_far" => "Too far away",
            "bag_full" => "Inventory full",
            "potion_cd" => "Potion sick ({0}s)",
            "hp_full" => "Health is full",
            "mp_full" => "Mana is full",
            "no_heal_item" => "No healing item",
            "no_mana_potion" => "No mana potion",
            "no_buff_item" => "No buff item",
            "quick_heal" => "Quick heal {0} +{1} HP",
            "quick_mana" => "Quick mana {0} +{1} MP",
            "not_edible" => "Not edible",
            "drink_hp" => "Drank {0} +{1} HP",
            "not_mana_potion" => "Not a mana potion",
            "drink_mp" => "Drank {0} +{1} MP",
            "need_workbench" => "Requires a nearby workbench",
            "need_furnace" => "Requires a nearby furnace",
            "need_anvil" => "Requires a nearby anvil",
            "missing_materials_item" => "Missing materials: {0}",
            "missing_materials" => "Missing materials",
            "crafted" => "Crafted {0}",
            "pickup" => "Picked up {0}",
            "pickup_heart" => "Heart +{0} life",
            "pickup_star" => "Star +{0} mana",
            "tree_felled" => "Tree felled: {0} x{1}",
            "branch_dropped" => "A branch dropped",
            "dropped" => "{0} dropped",
            "broke" => "{0} broke",
            "need_pick" => "{0} needs a stronger pickaxe (need {1}, have {2})",
            "place_sapling" => "Sapling planted",
            "sapling_missing" => "No sapling",
            "sapling_ground" => "Must be planted on grass/dirt with clear space above",
            "stump_self" => "Occupied",
            "no_block" => "No block",
            "cannot_place" => "Cannot place",
            "no_wall_material" => "No materials",
            "wall_help" => "Hold a wall or right-click dirt/stone/wood to place walls",
            "wall_exists" => "Wall already present",
            "wall_bg" => "{0} (background wall)",
            "bed_home" => "Bed (home spawn set)",
            "eat_self" => "Ate {0} +{1} HP",
            "night_hint" => "Night falls... light a torch and press E near a bed to sleep.",
            "wake_bed" => "You wake beside your bed...",
            "wake_spawn" => "You wake at the spawn point...",
            "sleep_day" => "Cannot sleep during the day; press E at night.",
            "sleep_home" => "You slept through the night... Home confirmed.",
            "sleep_dawn" => "You slept through the night... Dawn breaks.",
            "shop_open" => "Merchant shop - click to buy - Esc to close",
            "shop_close" => "Shop closed",
            "shop_no_item" => "No such offer",
            "shop_not_enough" => "Not enough coins (need {0}, have {1})",
            "shop_pay_failed" => "Payment failed",
            "shop_bag_full" => "Inventory full; cannot buy this",
            "shop_bought" => "Bought {0} (-{1})",
            "shop_subtitle" => "Holding {0} - click to buy - Esc",
            "bag_title" => "Inventory",
            "bag_craft" => "Crafting",
            "bag_coins" => "Coins",
            "bag_ammo" => "Ammo",
            "shop_title" => "Shop",
            "npc_line" => "{0}: {1}",
            "npc_moved_in" => "{0} moved into a new house",
            "merchant_moved_in" => "The Merchant heard about the free room and moved in",
            "chest_hint" => "Chest - drag items, Shift to quick-move",
            "sign_empty" => "(Blank sign)",
            "sign_text" => "Sign: {0}",
            "door_open" => "Door opened",
            "door_close" => "Door closed",
            "craft_open" => "Crafting open",
            "craft_close" => "Crafting closed",
            "no_facility" => "Nothing to interact with nearby",
            "grapple_retract" => "Grapple retracted",
            "grapple_throw" => "Grapple thrown",
            "grapple_none" => "No grappling hook",
            "place_item" => "Placed {0}",
            "place_result" => "Placed {0}",
            "snapshot_saved" => "Dev session snapshot saved to {0}",
            "snapshot_failed" => "Session snapshot failed: {0}",
            "snapshot_loaded" => "Dev session snapshot loaded",
            "snapshot_load_failed" => "Loading session snapshot failed: {0}",
            "choose_character" => "Select a character first",
            "choose_world" => "Select a world first",
            "world_load_failed" => "Failed to load world: {0}",
            "weapon_no_projectile" => "This weapon has no vanilla projectile configured",
            "teleport_home" => "Returned home with Magic Mirror",
            "stub_multiplayer" => "Multiplayer is not implemented yet",
            "stub_achievements" => "Achievements are not implemented yet",
            "stub_workshop" => "Workshop is not implemented yet",
            "stub_settings" => "Settings are not implemented yet",
            "stub_credits" => "Credits are not implemented yet",
            "enemy_blue_slime" => "Blue Slime",
            "enemy_green_slime" => "Green Slime",
            "enemy_purple_slime" => "Purple Slime",
            "enemy_zombie" => "Zombie",
            "enemy_demon_eye" => "Demon Eye",
            "npc_guide" => "Guide",
            "npc_merchant" => "Merchant",
            "npc_dye_trader" => "Dye Trader",
            "npc_guide_0" => "Welcome to this world. Chop trees, build a workbench, and put up shelter first.",
            "npc_guide_1" => "A workbench turns wood into walls. Place walls, then close the room and add a torch and bed.",
            "npc_guide_2" => "Stand inside a room and press H to check whether it qualifies.",
            "npc_guide_3" => "A second empty room will attract the Merchant.",
            "npc_merchant_0" => "I move in when there is a free room. Press E near me to open my shop.",
            "npc_merchant_1" => "Short on copper? Go hunt slimes.",
            "npc_merchant_2" => "Torches, rope and wood walls are all right here.",
            "npc_dye_trader_0" => "Dyes can tint your clothes any color you like.",
            "title_diag_title" => "Title asset diagnostics",
            "title_diag_required" => "Required slots: Logo, a Background layer, Cloud, Cursor. Failures are not disguised as a finished menu.",
            "title_diag_more" => "... (see log tr.title.asset_failed for the rest)",
            "title_diag_footer" => "Check Content/Images and XNB SurfaceFormat. The keyboard can still use the menu below to exit.",
            _ => key,
        },
        GameLang::DeDe => match key {
            "not_armor" => "Keine Rüstung",
            "not_accessory" => "Kein Accessoire",
            "missing_item" => "{0} fehlt",
            "missing_ammo" => "Munition fehlt: {0}",
            "mana_low" => "Nicht genug Mana (benötigt {0})",
            "attack_report" => "{0} - {1} -{2}",
            "enemy_killed" => "{0} zerschellt ({1} -{2})",
            "enemy_hit" => "{0} -{1}",
            "enemy_killed_weapon" => "Getötet ({0} -{1})",
            "equip_armor_full" => "Inventar voll; Rüstung kann nicht getauscht werden",
            "equip_accessory_full" => "Inventar voll; Accessoire kann nicht getauscht werden",
            "equipped" => "{0} ausgerüstet",
            "unequip_armor_full" => "Inventar voll; Rüstung kann nicht abgelegt werden",
            "unequip_accessory_full" => "Inventar voll; Accessoire kann nicht abgelegt werden",
            "unequip_armor" => "Rüstung abgelegt",
            "unequip_accessory" => "Accessoire abgelegt",
            "too_far" => "Zu weit entfernt",
            "bag_full" => "Inventar voll",
            "potion_cd" => "Trankkrankheit ({0}s)",
            "hp_full" => "Leben ist voll",
            "mp_full" => "Mana ist voll",
            "no_heal_item" => "Kein Heiltrank",
            "no_mana_potion" => "Kein Manatrank",
            "no_buff_item" => "Kein Buff-Gegenstand",
            "quick_heal" => "Schnellheilung {0} +{1} HP",
            "quick_mana" => "Schnellmana {0} +{1} MP",
            "not_edible" => "Nicht essbar",
            "drink_hp" => "{0} getrunken +{1} HP",
            "not_mana_potion" => "Kein Manatrank",
            "drink_mp" => "{0} getrunken +{1} MP",
            "need_workbench" => "Werkbank in der Nähe erforderlich",
            "need_furnace" => "Schmelzofen in der Nähe erforderlich",
            "need_anvil" => "Amboss in der Nähe erforderlich",
            "missing_materials_item" => "Material fehlt: {0}",
            "missing_materials" => "Material fehlt",
            "crafted" => "{0} hergestellt",
            "pickup" => "{0} aufgenommen",
            "pickup_heart" => "Herz +{0} Leben",
            "pickup_star" => "Stern +{0} Mana",
            "tree_felled" => "Baum gefällt: {0} x{1}",
            "branch_dropped" => "Ein Ast ist heruntergefallen",
            "dropped" => "{0} heruntergefallen",
            "broke" => "{0} zerbrochen",
            "need_pick" => "{0} braucht eine stärkere Spitzhacke (benötigt {1}, vorhanden {2})",
            "place_sapling" => "Setzling gepflanzt",
            "sapling_missing" => "Kein Setzling",
            "sapling_ground" => "Muss auf Gras/Erde mit freiem Platz darüber gepflanzt werden",
            "stump_self" => "Besetzt",
            "no_block" => "Kein Block",
            "cannot_place" => "Kann nicht platziert werden",
            "no_wall_material" => "Kein Material",
            "wall_help" => "Wand halten oder Erde/Stein/Holz rechtsklicken",
            "wall_exists" => "Wand bereits vorhanden",
            "wall_bg" => "{0} (Hintergrundwand)",
            "bed_home" => "Bett (Heimat-Spawnpunkt gesetzt)",
            "eat_self" => "{0} gegessen +{1} HP",
            "night_hint" => "Die Nacht bricht an... Fackel anzünden und bei einem Bett E drücken.",
            "wake_bed" => "Du erwachst neben deinem Bett...",
            "wake_spawn" => "Du erwachst am Spawnpunkt...",
            "sleep_day" => "Tagsüber kann man nicht schlafen; nachts E drücken.",
            "sleep_home" => "Die Nacht verschlafen... Zuhause bestätigt.",
            "sleep_dawn" => "Die Nacht verschlafen... Der Morgen bricht an.",
            "shop_open" => "Händlerladen - klicken zum Kaufen - Esc schließt",
            "shop_close" => "Laden geschlossen",
            "shop_no_item" => "Kein solches Angebot",
            "shop_not_enough" => "Nicht genug Münzen (benötigt {0}, vorhanden {1})",
            "shop_pay_failed" => "Zahlung fehlgeschlagen",
            "shop_bag_full" => "Inventar voll; Kauf nicht möglich",
            "shop_bought" => "{0} gekauft (-{1})",
            "shop_subtitle" => "Besitz {0} - klicken zum Kaufen - Esc",
            "bag_title" => "Inventar",
            "bag_craft" => "Herstellen",
            "bag_coins" => "Münzen",
            "bag_ammo" => "Munition",
            "shop_title" => "Laden",
            "npc_line" => "{0}: {1}",
            "npc_moved_in" => "{0} ist in ein neues Haus gezogen",
            "merchant_moved_in" => "Der Händler hat vom freien Zimmer gehört und ist eingezogen",
            "chest_hint" => "Truhe - ziehen, Umschalttaste für Schnellverschieben",
            "sign_empty" => "(Leeres Schild)",
            "sign_text" => "Schild: {0}",
            "door_open" => "Tür geöffnet",
            "door_close" => "Tür geschlossen",
            "craft_open" => "Herstellen geöffnet",
            "craft_close" => "Herstellen geschlossen",
            "no_facility" => "Nichts in der Nähe zum Interagieren",
            "grapple_retract" => "Enterhaken eingezogen",
            "grapple_throw" => "Enterhaken geworfen",
            "grapple_none" => "Kein Enterhaken",
            "place_item" => "{0} platziert",
            "place_result" => "{0} platziert",
            "snapshot_saved" => "Entwickler-Sitzung in {0} gespeichert",
            "snapshot_failed" => "Sitzung speichern fehlgeschlagen: {0}",
            "snapshot_loaded" => "Entwickler-Sitzung geladen",
            "snapshot_load_failed" => "Sitzung laden fehlgeschlagen: {0}",
            "choose_character" => "Bitte zuerst einen Charakter wählen",
            "choose_world" => "Bitte zuerst eine Welt wählen",
            "world_load_failed" => "Welt konnte nicht geladen werden: {0}",
            "weapon_no_projectile" => "Für diese Waffe ist kein Vanilla-Projektil konfiguriert",
            "teleport_home" => "Mit dem Zauberspiegel nach Hause zurückgekehrt",
            "stub_multiplayer" => "Mehrspieler ist noch nicht umgesetzt",
            "stub_achievements" => "Erfolge sind noch nicht umgesetzt",
            "stub_workshop" => "Workshop ist noch nicht umgesetzt",
            "stub_settings" => "Einstellungen sind noch nicht umgesetzt",
            "stub_credits" => "Mitwirkende sind noch nicht umgesetzt",
            "enemy_blue_slime" => "Blauer Schleim",
            "enemy_green_slime" => "Grüner Schleim",
            "enemy_purple_slime" => "Violetter Schleim",
            "enemy_zombie" => "Zombie",
            "enemy_demon_eye" => "Dämonenauge",
            "npc_guide" => "Führer",
            "npc_merchant" => "Händler",
            "npc_dye_trader" => "Färber",
            "npc_guide_0" => "Willkommen in dieser Welt. Fälle Bäume, baue eine Werkbank und errichte zuerst ein Obdach.",
            "npc_guide_1" => "Eine Werkbank macht aus Holz Wände. Platziere Wände, schließe den Raum und füge Fackel und Bett hinzu.",
            "npc_guide_2" => "Stelle dich in einen Raum und drücke H, um ihn zu prüfen.",
            "npc_guide_3" => "Ein zweiter leerer Raum lockt den Händler an.",
            "npc_merchant_0" => "Ich ziehe ein, sobald ein Raum frei ist. Drücke E in meiner Nähe für den Laden.",
            "npc_merchant_1" => "Zu wenig Kupfer? Jage Schleime.",
            "npc_merchant_2" => "Fackeln, Seil und Holzwände gibt es hier.",
            "npc_dye_trader_0" => "Farbstoffe färben deine Kleidung nach Wunsch.",
            "title_diag_title" => "Titel-Asset-Diagnose",
            "title_diag_required" => "Erforderliche Slots: Logo, eine Background-Ebene, Cloud, Cursor. Fehler werden nicht als fertiges Menü kaschiert.",
            "title_diag_more" => "... (weitere siehe Log tr.title.asset_failed)",
            "title_diag_footer" => "Prüfe Content/Images und XNB-SurfaceFormat. Die Tastatur kann das Menü unten weiterhin zum Beenden nutzen.",
            _ => key,
        },
    }
}

/// 取文案并替换 `{0}`、`{1}`、`{2}` 占位符。
pub fn fmt(lang: GameLang, key: &str, args: &[&str]) -> String {
    let mut out = text(lang, key).to_string();
    for (index, value) in args.iter().enumerate() {
        out = out.replace(&format!("{{{index}}}"), value);
    }
    out
}

/// 物品标签：中文交给内容表，英/德使用游戏文本表，未知物品不泄漏中文。
pub fn item_name(lang: GameLang, id: ItemId) -> String {
    if lang == GameLang::ZhHans {
        return id.label();
    }
    let name = match id {
        ItemId::DIRT => ("Dirt Block", "Erdeblock"),
        ItemId::STONE => ("Stone Block", "Steinblock"),
        ItemId::WOOD => ("Wood", "Holz"),
        ItemId::WORKBENCH => ("Work Bench", "Werkbank"),
        ItemId::IRON_ANVIL => ("Iron Anvil", "Eisenamboss"),
        ItemId::SAPLING => ("Acorn", "Eichel"),
        ItemId::WOOD_SWORD => ("Wooden Sword", "Holzschwert"),
        ItemId::COPPER_SWORD => ("Copper Shortsword", "Kupferkurzschwert"),
        ItemId::IRON_PICK => ("Iron Pickaxe", "Eisenspitzhacke"),
        ItemId::IRON_SWORD => ("Iron Shortsword", "Eisenkurzschwert"),
        ItemId::IRON_HAMMER => ("Iron Hammer", "Eisenhammer"),
        ItemId::COPPER_HAMMER => ("Copper Hammer", "Kupferhammer"),
        ItemId::COPPER_AXE => ("Copper Axe", "Kupferaxt"),
        ItemId::IRON_AXE => ("Iron Axe", "Eisenaxt"),
        ItemId::TORCH => ("Torch", "Fackel"),
        ItemId::GEL => ("Gel", "Gel"),
        ItemId::LESSER_HEALING_POTION => ("Lesser Healing Potion", "Kleiner Heiltrank"),
        ItemId::LESSER_MANA_POTION => ("Lesser Mana Potion", "Kleiner Manatrank"),
        ItemId::PLATFORM => ("Wood Platform", "Holzplattform"),
        ItemId::CHEST => ("Chest", "Truhe"),
        ItemId::WOOD_BOW => ("Wooden Bow", "Holzbogen"),
        ItemId::WOOD_ARROW => ("Wooden Arrow", "Holzpfeil"),
        ItemId::SAND => ("Sand Block", "Sandblock"),
        ItemId::SNOW => ("Snow Block", "Schneeblock"),
        ItemId::COPPER_ORE => ("Copper Ore", "Kupfererz"),
        ItemId::IRON_ORE => ("Iron Ore", "Eisenerz"),
        ItemId::COPPER_BAR => ("Copper Bar", "Kupferbarren"),
        ItemId::IRON_BAR => ("Iron Bar", "Eisenbarren"),
        ItemId::FURNACE => ("Furnace", "Schmelzofen"),
        ItemId::TABLE => ("Table", "Tisch"),
        ItemId::CHAIR => ("Chair", "Stuhl"),
        ItemId::BED => ("Bed", "Bett"),
        ItemId::LIFE_CRYSTAL => ("Life Crystal", "Lebenskristall"),
        ItemId::MANA_CRYSTAL => ("Mana Crystal", "Manakristall"),
        ItemId::COPPER_PICK => ("Copper Pickaxe", "Kupferspitzhacke"),
        ItemId::GRAPPLE => ("Grappling Hook", "Enterhaken"),
        ItemId::CLOUD_BOTTLE => ("Cloud in a Bottle", "Wolke in einer Flasche"),
        ItemId::ROPE => ("Rope", "Seil"),
        ItemId::WOOD_HAMMER => ("Wooden Hammer", "Holzhammer"),
        ItemId::WOOD_WALL => ("Wood Wall", "Holzwand"),
        ItemId::STONE_WALL => ("Stone Wall", "Steinwand"),
        ItemId::COPPER_COIN => ("Copper Coin", "Kupfermünze"),
        ItemId::SILVER_COIN => ("Silver Coin", "Silbermünze"),
        ItemId::GOLD_COIN => ("Gold Coin", "Goldmünze"),
        ItemId::PLATINUM_COIN => ("Platinum Coin", "Platinmünze"),
        ItemId::LENS => ("Lens", "Linse"),
        ItemId::BLACK_LENS => ("Black Lens", "Schwarze Linse"),
        ItemId::SUSPICIOUS_LOOKING_EYE => ("Suspicious Looking Eye", "Verdächtiges Auge"),
        ItemId::HEART => ("Heart", "Herz"),
        ItemId::STAR => ("Star", "Stern"),
        ItemId::SHACKLE => ("Shackle", "Fußkette"),
        ItemId::ZOMBIE_ARM => ("Zombie Arm", "Zombiearm"),
        ItemId::SLIME_STAFF => ("Slime Staff", "Schleimstab"),
        ItemId::SPIFFO_PLUSH => ("Spiffo Plush", "Spiffo Plüschtier"),
        ItemId::MAGIC_MIRROR => ("Magic Mirror", "Zauberspiegel"),
        ItemId::COPPER_HELMET => ("Copper Helmet", "Kupferhelm"),
        ItemId::COPPER_CHAINMAIL => ("Copper Chainmail", "Kupferkettenhemd"),
        ItemId::COPPER_GREAVES => ("Copper Greaves", "Kupferbeinschienen"),
        ItemId::PIGGY_BANK => ("Piggy Bank", "Sparschwein"),
        ItemId::MINING_HELMET => ("Mining Helmet", "Bergbauhelm"),
        ItemId::BUG_NET => ("Bug Net", "Insektennetz"),
        ItemId::SHURIKEN => ("Shuriken", "Shuriken"),
        ItemId::SICKLE => ("Sickle", "Sichel"),
        _ => {
            return match lang {
                GameLang::DeDe => format!("Gegenstand #{}", id.0),
                _ => format!("Item #{}", id.0),
            };
        }
    };
    match lang {
        GameLang::DeDe => name.1.to_string(),
        _ => name.0.to_string(),
    }
}

/// 方块标签（中文沿用内容表，其他语言使用文本表）。
pub fn block_name(lang: GameLang, id: BlockId) -> String {
    if lang == GameLang::ZhHans {
        return id.label();
    }
    let english = match id {
        BlockId::DIRT => ("Dirt Block", "Erdeblock"),
        BlockId::STONE => ("Stone Block", "Steinblock"),
        BlockId::GRASS => ("Grass", "Gras"),
        BlockId::TORCH => ("Torch", "Fackel"),
        BlockId::TREES => ("Tree", "Baum"),
        BlockId::IRON_ORE => ("Iron Ore", "Eisenerz"),
        BlockId::COPPER_ORE => ("Copper Ore", "Kupfererz"),
        BlockId::FURNACE => ("Furnace", "Schmelzofen"),
        BlockId::CLAY => ("Clay Block", "Tonblock"),
        BlockId::CLOSED_DOOR => ("Closed Door", "Geschlossene Tür"),
        BlockId::OPEN_DOOR => ("Open Door", "Offene Tür"),
        BlockId::LIFE_CRYSTAL => ("Life Crystal", "Lebenskristall"),
        BlockId::TABLE => ("Table", "Tisch"),
        BlockId::CHAIR => ("Chair", "Stuhl"),
        BlockId::ANVIL => ("Iron Anvil", "Eisenamboss"),
        BlockId::WORKBENCH => ("Work Bench", "Werkbank"),
        BlockId::PLATFORM => ("Platform", "Plattform"),
        BlockId::SAPLING => ("Sapling", "Setzling"),
        BlockId::CHEST => ("Chest", "Truhe"),
        BlockId::WOOD => ("Wood Block", "Holzblock"),
        BlockId::SIGN => ("Sign", "Schild"),
        BlockId::SAND => ("Sand Block", "Sandblock"),
        BlockId::BED => ("Bed", "Bett"),
        BlockId::SNOW => ("Snow Block", "Schneeblock"),
        BlockId::LEAF => ("Leaf Block", "Laubblock"),
        BlockId::ROPE => ("Rope", "Seil"),
        BlockId::WATER => ("Water", "Wasser"),
        BlockId::LAVA => ("Lava", "Lava"),
        BlockId::AIR => ("Air", "Luft"),
        _ => ("Block", "Block"),
    };
    match lang {
        GameLang::DeDe => english.1.to_string(),
        _ => english.0.to_string(),
    }
}

/// 伤害类型名称。
pub fn damage_name(lang: GameLang, damage: DamageType) -> &'static str {
    match (lang, damage) {
        (GameLang::ZhHans, d) => d.name(),
        (GameLang::EnUs, DamageType::True) => "True",
        (GameLang::EnUs, DamageType::Kinetic) => "Kinetic",
        (GameLang::EnUs, DamageType::Elemental) => "Elemental",
        (GameLang::EnUs, DamageType::Thermal) => "Thermal",
        (GameLang::EnUs, DamageType::Energy) => "Energy",
        (GameLang::EnUs, DamageType::Toxin) => "Toxin",
        (GameLang::EnUs, DamageType::Gravity) => "Gravity",
        (GameLang::DeDe, DamageType::True) => "Wahr",
        (GameLang::DeDe, DamageType::Kinetic) => "Kinetisch",
        (GameLang::DeDe, DamageType::Elemental) => "Elementar",
        (GameLang::DeDe, DamageType::Thermal) => "Thermal",
        (GameLang::DeDe, DamageType::Energy) => "Energie",
        (GameLang::DeDe, DamageType::Toxin) => "Toxin",
        (GameLang::DeDe, DamageType::Gravity) => "Schwerkraft",
    }
}

/// 武器类型名称。
pub fn weapon_kind_name(lang: GameLang, kind: WeaponKind) -> &'static str {
    match (lang, kind) {
        (GameLang::ZhHans, k) => k.name(),
        (_, WeaponKind::Melee) => "Melee",
        (_, WeaponKind::Ranged) => "Ranged",
        (_, WeaponKind::Magic) => "Magic",
    }
}

/// 背景墙标签。
pub fn wall_name(lang: GameLang, id: WallId) -> String {
    if lang == GameLang::ZhHans {
        return id.label();
    }
    let english = match id {
        WallId::STONE => ("Stone Wall", "Steinwand"),
        WallId::DIRT => ("Dirt Wall", "Erdwand"),
        WallId::WOOD => ("Wood Wall", "Holzwand"),
        WallId::NONE => ("None", "Keine"),
        _ => ("Wall", "Wand"),
    };
    match lang {
        GameLang::DeDe => english.1.to_string(),
        _ => english.0.to_string(),
    }
}

/// 钱币面额文本。
pub fn coin_unit(lang: GameLang, unit: u64) -> &'static str {
    match (lang, unit) {
        (GameLang::ZhHans, 1_000_000) => "铂金币",
        (GameLang::ZhHans, 10_000) => "金币",
        (GameLang::ZhHans, 100) => "银币",
        (GameLang::ZhHans, 1) => "铜币",
        (GameLang::EnUs, 1_000_000) => "platinum",
        (GameLang::EnUs, 10_000) => "gold",
        (GameLang::EnUs, 100) => "silver",
        (GameLang::EnUs, 1) => "copper",
        (GameLang::DeDe, 1_000_000) => "Platinmünzen",
        (GameLang::DeDe, 10_000) => "Goldmünzen",
        (GameLang::DeDe, 100) => "Silbermünzen",
        (GameLang::DeDe, 1) => "Kupfermünzen",
        _ => "",
    }
}

/// 填充 Cargo 对 `ItemQueries` 导入的使用，避免条件编译告警。
const _: fn(ItemId) -> String = <ItemId as ItemQueries>::label;

#[cfg(test)]
mod tests {
    use super::*;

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

    /// 从源码提取三种语言各自的键表与占位符，确保键集合完整、无重复、占位符一致。
    #[test]
    fn text_tables_have_identical_keys_and_placeholders() {
        use std::collections::BTreeMap;
        let src = include_str!("text.rs");
        let start = src.find("pub fn text(lang: GameLang").unwrap();
        let end = src[start..]
            .find("/// 取文案并替换")
            .map(|i| start + i)
            .unwrap();
        let block = &src[start..end];
        let parts: Vec<&str> = block.split("=> match key {").collect();
        assert_eq!(parts.len(), 4, "应有三种语言的键表");
        let mut tables = Vec::new();
        for part in &parts[1..] {
            let mut map = BTreeMap::new();
            for line in part.lines() {
                let t = line.trim_start();
                if !t.starts_with('"') {
                    continue;
                }
                let Some(arrow) = t.find("\" =>") else {
                    continue;
                };
                let key = &t[1..arrow];
                let value = &t[arrow + 4..];
                let prev = map.insert(key.to_string(), value.to_string());
                assert!(prev.is_none(), "重复键: {key}");
            }
            assert!(map.len() > 60, "键表过少: {}", map.len());
            tables.push(map);
        }
        for (label, table) in [("en", &tables[1]), ("de", &tables[2])] {
            for (key, zh) in &tables[0] {
                let other = table
                    .get(key)
                    .unwrap_or_else(|| panic!("{label} 缺键 {key}"));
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
            assert_eq!(table.len(), tables[0].len(), "{label} 多出键");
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