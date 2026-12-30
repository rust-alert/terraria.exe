//! TR-3B：Terraria 对 Boost Sparkle Harness 的产品只读观察适配器。
//!
//! 探针只读 `TerrariaState`，不获取可变引用、不推进状态、不打开窗口或 GPU。

use spark_ecs::World;
use spark_harness::{Inspectors, ProbeValue};

use crate::resources::{Screen, TerrariaState};

/// 产品观察 schema 版本（字段名与含义变更时递增主版本）。
pub const PRODUCT_OBSERVER_SCHEMA: &str = "terraria.product/v1";

/// 版本化不可变产品快照（由只读探针和调试/重放共用）。
#[derive(Debug, Clone, PartialEq)]
pub struct ProductSnapshot {
    /// 观察 schema。
    pub schema: String,
    /// 当前界面流。
    pub screen: String,
    /// 权威世界时间相位（游戏内 0..180）。
    pub day_t: f64,
    /// 鼠标横坐标。
    pub mouse_x: f64,
    /// 鼠标纵坐标。
    pub mouse_y: f64,
    /// 世界宽（格）。
    pub world_width: i64,
    /// 世界高（格）。
    pub world_height: i64,
    /// 玩家横坐标。
    pub player_x: f64,
    /// 玩家纵坐标。
    pub player_y: f64,
    /// 玩家横向速度。
    pub player_vx: f64,
    /// 玩家纵向速度。
    pub player_vy: f64,
    /// 玩家生命。
    pub player_hp: f64,
    /// 玩家魔力。
    pub player_mp: f64,
    /// 当前选中快捷栏。
    pub hotbar_sel: i64,
    /// 已占用物品槽总数。
    pub inventory_filled: i64,
    /// 光标持物 ID（无则 -1）。
    pub cursor_item_id: i64,
    /// 光标持物数量。
    pub cursor_item_count: i64,
    /// 敌人数量。
    pub enemies: i64,
    /// 投射物数量。
    pub projectiles: i64,
    /// 城镇 NPC 数量。
    pub town_npcs: i64,
    /// 背包是否打开。
    pub bag_open: bool,
    /// 制作界面是否打开。
    pub craft_open: bool,
    /// 商店是否打开。
    pub shop_open: bool,
    /// 小地图已揭示内容版本。
    pub minimap_revision: i64,
    /// 会话当前选中角色名（无则空串）。
    pub session_character: String,
    /// 会话当前选中世界名（无则空串）。
    pub session_world: String,
    /// 自动保存计时（秒）。
    pub save_autosave_t: f64,
    /// 当前是否绑定正式存档路径（可正式保存）。
    pub save_formal: bool,
}

fn screen_name(screen: Screen) -> &'static str {
    match screen {
        Screen::Title => "Title",
        Screen::CharacterSelect => "CharacterSelect",
        Screen::CharacterCreate => "CharacterCreate",
        Screen::WorldSelect => "WorldSelect",
        Screen::WorldCreate => "WorldCreate",
        Screen::Playing => "Playing",
    }
}

/// 从权威 `World` 只读捕获产品快照；未安装 Terraria 状态时返回 `None`。
pub fn product_snapshot(world: &World) -> Option<ProductSnapshot> {
    let state = world.resources.get::<TerrariaState>()?;
    let (world_width, world_height) =
        state.play.world.as_ref().map(|world| (world.width() as i64, world.height() as i64)).unwrap_or((0, 0));
    let (
        player_x,
        player_y,
        player_vx,
        player_vy,
        player_hp,
        player_mp,
        hotbar_sel,
        inventory_filled,
    ) = state
        .play
        .player
        .as_ref()
        .map(|player| {
            (
                f64::from(player.x),
                f64::from(player.y),
                f64::from(player.vx),
                f64::from(player.vy),
                f64::from(player.hp),
                f64::from(player.mp),
                player.inv.hotbar_sel as i64,
                player.inv.all_slots().flatten().count() as i64,
            )
        })
        .unwrap_or((0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0, 0));
    let (cursor_item_id, cursor_item_count) = state
        .play
        .cursor_stack
        .as_ref()
        .map(|stack| (i64::from(stack.id.0), i64::from(stack.count)))
        .unwrap_or((-1, 0));
    Some(ProductSnapshot {
        schema: PRODUCT_OBSERVER_SCHEMA.to_string(),
        screen: screen_name(state.ui.screen).to_string(),
        day_t: f64::from(state.play.day_t),
        mouse_x: f64::from(state.view.mouse.0),
        mouse_y: f64::from(state.view.mouse.1),
        world_width,
        world_height,
        player_x,
        player_y,
        player_vx,
        player_vy,
        player_hp,
        player_mp,
        hotbar_sel,
        inventory_filled,
        cursor_item_id,
        cursor_item_count,
        enemies: state.play.enemies.len() as i64,
        projectiles: state.play.projectiles.len() as i64,
        town_npcs: state.play.town_npcs.len() as i64,
        bag_open: state.play.bag_open,
        craft_open: state.play.craft_open,
        shop_open: state.play.shop_open,
        minimap_revision: state.minimap.revision() as i64,
        session_character: state
            .session
            .selected_character
            .and_then(|i| state.session.characters.get(i))
            .map(|c| c.name.clone())
            .unwrap_or_default(),
        session_world: state
            .session
            .selected_world
            .and_then(|i| state.session.worlds.get(i))
            .map(|w| w.name.clone())
            .unwrap_or_default(),
        save_autosave_t: f64::from(state.play.autosave_t),
        save_formal: state.play.world_path.is_some() && state.play.character_path.is_some(),
    })
}

fn probe_f64(world: &World, field: fn(&ProductSnapshot) -> f64) -> ProbeValue {
    match product_snapshot(world) {
        Some(snapshot) => ProbeValue::Float(field(&snapshot)),
        None => ProbeValue::Absent,
    }
}

fn probe_i64(world: &World, field: fn(&ProductSnapshot) -> i64) -> ProbeValue {
    match product_snapshot(world) {
        Some(snapshot) => ProbeValue::Int(field(&snapshot)),
        None => ProbeValue::Absent,
    }
}

fn probe_bool(world: &World, field: fn(&ProductSnapshot) -> bool) -> ProbeValue {
    match product_snapshot(world) {
        Some(snapshot) => ProbeValue::Bool(field(&snapshot)),
        None => ProbeValue::Absent,
    }
}

/// 按稳定字段名比较两个产品权威快照；返回首个差异，供逐逻辑步首差报告使用。
pub fn first_snapshot_diff(expected: &ProductSnapshot, actual: &ProductSnapshot) -> Option<String> {
    macro_rules! cmp {
        ($name:literal, $left:expr, $right:expr) => {
            if $left != $right {
                return Some(format!("field={} expected={:?} actual={:?}", $name, $left, $right));
            }
        };
    }
    cmp!("observer.schema", expected.schema, actual.schema);
    cmp!("scene.screen", expected.screen, actual.screen);
    cmp!("clock.day_t", expected.day_t, actual.day_t);
    cmp!("input.mouse_x", expected.mouse_x, actual.mouse_x);
    cmp!("input.mouse_y", expected.mouse_y, actual.mouse_y);
    cmp!("world.width", expected.world_width, actual.world_width);
    cmp!("world.height", expected.world_height, actual.world_height);
    cmp!("actor.x", expected.player_x, actual.player_x);
    cmp!("actor.y", expected.player_y, actual.player_y);
    cmp!("actor.vx", expected.player_vx, actual.player_vx);
    cmp!("actor.vy", expected.player_vy, actual.player_vy);
    cmp!("actor.hp", expected.player_hp, actual.player_hp);
    cmp!("actor.mp", expected.player_mp, actual.player_mp);
    cmp!("inventory.hotbar_sel", expected.hotbar_sel, actual.hotbar_sel);
    cmp!("inventory.filled", expected.inventory_filled, actual.inventory_filled);
    cmp!("inventory.cursor_id", expected.cursor_item_id, actual.cursor_item_id);
    cmp!("inventory.cursor_count", expected.cursor_item_count, actual.cursor_item_count);
    cmp!("scene.enemies", expected.enemies, actual.enemies);
    cmp!("scene.projectiles", expected.projectiles, actual.projectiles);
    cmp!("scene.town_npcs", expected.town_npcs, actual.town_npcs);
    cmp!("ui.bag_open", expected.bag_open, actual.bag_open);
    cmp!("ui.craft_open", expected.craft_open, actual.craft_open);
    cmp!("ui.shop_open", expected.shop_open, actual.shop_open);
    cmp!("render.minimap_revision", expected.minimap_revision, actual.minimap_revision);
    cmp!("session.character", expected.session_character, actual.session_character);
    cmp!("session.world", expected.session_world, actual.session_world);
    cmp!("save.autosave_t", expected.save_autosave_t, actual.save_autosave_t);
    cmp!("save.formal", expected.save_formal, actual.save_formal);
    None
}

/// 向 Boost Harness 探针集合安装产品只读字段。
///
/// 字段全部来自 [`product_snapshot`]；探针只读 `World`，因此可安全用于
/// 相位观测、首差定位和回放比较。
pub fn install_product_probes(inspectors: &mut Inspectors) {
    inspectors.insert("observer.schema", |world| {
        match world.resources.get::<TerrariaState>() {
            Some(_) => ProbeValue::Text(PRODUCT_OBSERVER_SCHEMA.to_string()),
            None => ProbeValue::Absent,
        }
    });
    inspectors.insert("scene.screen", |world| match product_snapshot(world) {
        Some(snapshot) => ProbeValue::Text(snapshot.screen),
        None => ProbeValue::Absent,
    });
    inspectors.insert("clock.day_t", |world| probe_f64(world, |s| s.day_t));
    inspectors.insert("input.mouse_x", |world| probe_f64(world, |s| s.mouse_x));
    inspectors.insert("input.mouse_y", |world| probe_f64(world, |s| s.mouse_y));
    inspectors.insert("world.width", |world| probe_i64(world, |s| s.world_width));
    inspectors.insert("world.height", |world| probe_i64(world, |s| s.world_height));
    inspectors.insert("actor.x", |world| probe_f64(world, |s| s.player_x));
    inspectors.insert("actor.y", |world| probe_f64(world, |s| s.player_y));
    inspectors.insert("actor.vx", |world| probe_f64(world, |s| s.player_vx));
    inspectors.insert("actor.vy", |world| probe_f64(world, |s| s.player_vy));
    inspectors.insert("actor.hp", |world| probe_f64(world, |s| s.player_hp));
    inspectors.insert("actor.mp", |world| probe_f64(world, |s| s.player_mp));
    inspectors.insert("inventory.hotbar_sel", |world| probe_i64(world, |s| s.hotbar_sel));
    inspectors.insert("inventory.filled", |world| probe_i64(world, |s| s.inventory_filled));
    inspectors.insert("inventory.cursor_id", |world| probe_i64(world, |s| s.cursor_item_id));
    inspectors.insert("inventory.cursor_count", |world| probe_i64(world, |s| s.cursor_item_count));
    inspectors.insert("scene.enemies", |world| probe_i64(world, |s| s.enemies));
    inspectors.insert("scene.projectiles", |world| probe_i64(world, |s| s.projectiles));
    inspectors.insert("scene.town_npcs", |world| probe_i64(world, |s| s.town_npcs));
    inspectors.insert("ui.bag_open", |world| probe_bool(world, |s| s.bag_open));
    inspectors.insert("ui.craft_open", |world| probe_bool(world, |s| s.craft_open));
    inspectors.insert("ui.shop_open", |world| probe_bool(world, |s| s.shop_open));
    inspectors.insert("render.minimap_revision", |world| probe_i64(world, |s| s.minimap_revision));
    inspectors.insert("session.character", |world| match product_snapshot(world) {
        Some(snapshot) => ProbeValue::Text(snapshot.session_character),
        None => ProbeValue::Absent,
    });
    inspectors.insert("session.world", |world| match product_snapshot(world) {
        Some(snapshot) => ProbeValue::Text(snapshot.session_world),
        None => ProbeValue::Absent,
    });
    inspectors.insert("save.autosave_t", |world| probe_f64(world, |s| s.save_autosave_t));
    inspectors.insert("save.formal", |world| probe_bool(world, |s| s.save_formal));
}