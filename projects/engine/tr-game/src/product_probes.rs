//! 测试适配层：把正式库的只读 [`ProductSnapshot`] 安装为 Boost Harness 探针。
//!
//! 仅测试目标编译（`#[cfg(test)]`）；正式库不依赖 `sparkle-harness`，测试适配器单向依赖正式库。

use spark_ecs::World;
use spark_harness::{Inspectors, ProbeValue};

use crate::observe_product::{PRODUCT_OBSERVER_SCHEMA, ProductSnapshot, product_snapshot};
use crate::resources::TerrariaState;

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
