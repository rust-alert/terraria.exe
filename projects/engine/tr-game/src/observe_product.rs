//! 正式产品的纯只读观察面：版本化不可变 [`ProductSnapshot`] 与首差比较。
//!
//! 本模块只依赖正式库类型，不依赖 `sparkle-harness`；Harness 探针安装见测试适配层
//! `product_probes.rs`。探针只读 `TerrariaState`，不获取可变引用、不推进状态、不打开窗口或 GPU。

use spark_ecs::World;

use crate::resources::{Screen, TerrariaState};

/// 产品观察 schema 版本（字段名与含义变更时递增主版本）。
pub const PRODUCT_OBSERVER_SCHEMA: &str = "terraria.product/v2";

/// TR-9E：单个物品槽的可比较内容（空槽用 `item_id=-1,count=0`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotSnapshot {
    /// 稳定槽名，例如 `inventory.slot[0]`、`armor.slot[1]`、`cursor.stack`。
    pub key: String,
    /// 物品 ID；空槽为 -1。
    pub item_id: i64,
    /// 堆叠数量。
    pub count: u32,
    /// 词缀编号。
    pub prefix: u8,
    /// 收藏标记。
    pub favorite: bool,
}

/// TR-9E：实体稳定标识及关键状态。
#[derive(Debug, Clone, PartialEq)]
pub struct EntitySnapshot {
    /// 生成时分配的稳定标识。
    pub uid: u64,
    /// 实体种类（调试名）。
    pub kind: String,
    /// 世界横坐标。
    pub x: f64,
    /// 世界纵坐标。
    pub y: f64,
    /// 横向速度。
    pub vx: f64,
    /// 纵向速度。
    pub vy: f64,
    /// 生命（NPC/敌人；弹幕为 0）。
    pub hp: f64,
    /// 关键行为状态摘要。
    pub state: String,
}

/// TR-9E：已变更世界区块的内容摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkSnapshot {
    /// 区块列。
    pub cx: i32,
    /// 区块行。
    pub cy: i32,
    /// 区块内容异或哈希（同内容同哈希）。
    pub digest: u64,
}

/// TR-9E：小地图探索摘要（数量、包围盒、内容哈希与更新序号）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplorationSnapshot {
    /// 已揭示格数。
    pub revealed_tiles: i64,
    /// 已揭示包围盒 `(min_x, min_y, max_x, max_y)`。
    pub bounds: Option<(i32, i32, i32, i32)>,
    /// 增量内容哈希，等数量换格也会改变。
    pub content_digest: u64,
    /// 小地图更新序号。
    pub revision: i64,
}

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
    /// TR-9E：58 格背包逐槽内容（热栏、口袋、钱币、弹药）。
    pub inventory_slots: Vec<SlotSnapshot>,
    /// TR-9E：护甲 3 槽、饰品、垃圾槽与光标持物逐槽内容。
    pub equipment_slots: Vec<SlotSnapshot>,
    /// TR-9E：敌人稳定标识与关键状态。
    pub enemy_entities: Vec<EntitySnapshot>,
    /// TR-9E：投射物稳定标识与关键状态。
    pub projectile_entities: Vec<EntitySnapshot>,
    /// TR-9E：城镇 NPC 稳定标识与关键状态。
    pub town_npc_entities: Vec<EntitySnapshot>,
    /// TR-9E：相对载入基线仍变更的世界区块及内容哈希。
    pub changed_world_chunks: Vec<ChunkSnapshot>,
    /// TR-9E：探索摘要。
    pub exploration: ExplorationSnapshot,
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

fn slot_snapshot(key: String, stack: Option<&crate::player::ItemStack>) -> SlotSnapshot {
    match stack {
        Some(stack) => SlotSnapshot {
            key,
            item_id: i64::from(stack.id.0),
            count: stack.count,
            prefix: stack.prefix,
            favorite: stack.favorite,
        },
        None => SlotSnapshot { key, item_id: -1, count: 0, prefix: 0, favorite: false },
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

    let mut inventory_slots = Vec::new();
    let mut equipment_slots = Vec::new();
    if let Some(player) = state.play.player.as_ref() {
        for (i, stack) in player.inv.all_slots().enumerate() {
            inventory_slots.push(slot_snapshot(format!("inventory.slot[{i}]"), stack.as_ref()));
        }
        for (i, stack) in player.inv.armor.iter().enumerate() {
            equipment_slots.push(slot_snapshot(format!("armor.slot[{i}]"), stack.as_ref()));
        }
        equipment_slots.push(slot_snapshot("accessory.slot".to_string(), player.inv.accessory.as_ref()));
        equipment_slots.push(slot_snapshot("trash.slot".to_string(), player.inv.trash.as_ref()));
    }
    equipment_slots.push(slot_snapshot("cursor.stack".to_string(), state.play.cursor_stack.as_ref()));

    let enemy_entities = state
        .play
        .enemies
        .iter()
        .map(|enemy| EntitySnapshot {
            uid: enemy.uid,
            kind: format!("{:?}", enemy.kind),
            x: f64::from(enemy.x),
            y: f64::from(enemy.y),
            vx: f64::from(enemy.vx),
            vy: f64::from(enemy.vy),
            hp: f64::from(enemy.hp),
            state: format!("wander={} ground={} facing={}", enemy.wander_state, enemy.on_ground, enemy.facing),
        })
        .collect();
    let projectile_entities = state
        .play
        .projectiles
        .iter()
        .map(|projectile| EntitySnapshot {
            uid: projectile.uid,
            kind: format!("type={} motion={:?}", projectile.type_id, projectile.motion),
            x: f64::from(projectile.x),
            y: f64::from(projectile.y),
            vx: f64::from(projectile.vx),
            vy: f64::from(projectile.vy),
            hp: 0.0,
            state: format!("life={:.4} damage={}", projectile.life, projectile.damage),
        })
        .collect();
    let town_npc_entities = state
        .play
        .town_npcs
        .iter()
        .map(|npc| EntitySnapshot {
            uid: npc.uid,
            kind: format!("{:?}", npc.kind),
            x: f64::from(npc.x),
            y: f64::from(npc.y),
            vx: 0.0,
            vy: 0.0,
            hp: 0.0,
            state: format!("facing={} line={} home={}", npc.facing, npc.line_i, npc.home.is_some()),
        })
        .collect();

    let changed_world_chunks = state
        .play
        .world
        .as_ref()
        .map(|w| {
            w.changed_chunk_digests()
                .into_iter()
                .map(|((cx, cy), digest)| ChunkSnapshot { cx, cy, digest })
                .collect()
        })
        .unwrap_or_default();
    let (revealed_tiles, bounds, content_digest, revision) = state.minimap.exploration_summary();
    let exploration = ExplorationSnapshot {
        revealed_tiles: revealed_tiles as i64,
        bounds,
        content_digest,
        revision: revision as i64,
    };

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
        inventory_slots,
        equipment_slots,
        enemy_entities,
        projectile_entities,
        town_npc_entities,
        changed_world_chunks,
        exploration,
    })
}

fn diff_slots(prefix: &str, expected: &[SlotSnapshot], actual: &[SlotSnapshot]) -> Option<String> {
    if expected.len() != actual.len() {
        return Some(format!("field={prefix}.len expected={} actual={}", expected.len(), actual.len()));
    }
    for (left, right) in expected.iter().zip(actual.iter()) {
        if left.key != right.key {
            return Some(format!("field={prefix}.key expected={} actual={}", left.key, right.key));
        }
        for (field, (a, b)) in [
            ("item_id", (left.item_id, right.item_id)),
            ("count", (left.count as i64, right.count as i64)),
            ("prefix", (left.prefix as i64, right.prefix as i64)),
            ("favorite", (i64::from(left.favorite), i64::from(right.favorite))),
        ] {
            if a != b {
                return Some(format!("field={}.{} expected={} actual={}", left.key, field, a, b));
            }
        }
    }
    None
}

fn diff_entities(prefix: &str, expected: &[EntitySnapshot], actual: &[EntitySnapshot]) -> Option<String> {
    if expected.len() != actual.len() {
        return Some(format!("field={prefix}.len expected={} actual={}", expected.len(), actual.len()));
    }
    for (i, (left, right)) in expected.iter().zip(actual.iter()).enumerate() {
        if left.uid != right.uid {
            return Some(format!("field={prefix}[{i}].uid expected={} actual={}", left.uid, right.uid));
        }
        if left.kind != right.kind {
            return Some(format!("field={prefix}[uid={}].kind expected={} actual={}", left.uid, left.kind, right.kind));
        }
        for (field, a, b) in [
            ("x", left.x, right.x),
            ("y", left.y, right.y),
            ("vx", left.vx, right.vx),
            ("vy", left.vy, right.vy),
            ("hp", left.hp, right.hp),
        ] {
            if a != b {
                return Some(format!("field={prefix}[uid={}].{} expected={} actual={}", left.uid, field, a, b));
            }
        }
        if left.state != right.state {
            return Some(format!("field={prefix}[uid={}].state expected={} actual={}", left.uid, left.state, right.state));
        }
    }
    None
}

fn diff_chunks(expected: &[ChunkSnapshot], actual: &[ChunkSnapshot]) -> Option<String> {
    if expected.len() != actual.len() {
        return Some(format!("field=world.changed_chunks.len expected={} actual={}", expected.len(), actual.len()));
    }
    for (i, (left, right)) in expected.iter().zip(actual.iter()).enumerate() {
        if (left.cx, left.cy) != (right.cx, right.cy) {
            return Some(format!(
                "field=world.changed_chunks[{i}].coord expected=({},{}) actual=({},{})",
                left.cx, left.cy, right.cx, right.cy
            ));
        }
        if left.digest != right.digest {
            return Some(format!(
                "field=world.changed_chunks[{i}].digest@({},{}) expected={:016x} actual={:016x}",
                left.cx, left.cy, left.digest, right.digest
            ));
        }
    }
    None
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
    if let Some(diff) = diff_slots("inventory", &expected.inventory_slots, &actual.inventory_slots) {
        return Some(diff);
    }
    if let Some(diff) = diff_slots("equipment", &expected.equipment_slots, &actual.equipment_slots) {
        return Some(diff);
    }
    if let Some(diff) = diff_entities("scene.enemy", &expected.enemy_entities, &actual.enemy_entities) {
        return Some(diff);
    }
    if let Some(diff) = diff_entities("scene.projectile", &expected.projectile_entities, &actual.projectile_entities) {
        return Some(diff);
    }
    if let Some(diff) = diff_entities("scene.town_npc", &expected.town_npc_entities, &actual.town_npc_entities) {
        return Some(diff);
    }
    if let Some(diff) = diff_chunks(&expected.changed_world_chunks, &actual.changed_world_chunks) {
        return Some(diff);
    }
    cmp!("world.exploration.revealed_tiles", expected.exploration.revealed_tiles, actual.exploration.revealed_tiles);
    cmp!("world.exploration.bounds", expected.exploration.bounds, actual.exploration.bounds);
    cmp!("world.exploration.content_digest", expected.exploration.content_digest, actual.exploration.content_digest);
    cmp!("world.exploration.revision", expected.exploration.revision, actual.exploration.revision);
    None
}
