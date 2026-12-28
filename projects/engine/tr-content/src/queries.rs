//! 身份类型在内容表上的查询。
//!
//! `BlockId` / `ItemId` 本身不带玩法方法。调用方 `use tr_content::queries::*`。

use tr_types::{BlockId, ItemId, NpcId, WallId, WeaponKind, WeaponStats};

use crate::registry::{DoorRole, InteractKind, try_content};

/// `BlockId` 内容查询。
pub trait BlockQueries: Copy {
    fn is_registered(self) -> bool;
    fn solid(self) -> bool;
    fn blocks_motion(self) -> bool;
    fn is_fluid(self) -> bool;
    fn is_tree(self) -> bool;
    fn is_ladder(self) -> bool;
    fn is_platform(self) -> bool;
    fn replaceable(self) -> bool;
    fn mineable(self) -> bool;
    fn mine_power_need(self) -> Option<u16>;
    fn emits_light(self) -> bool;
    fn light_radius(self) -> i32;
    fn blocks_light(self) -> bool;
    fn frame_important(self) -> bool;
    fn texture_file(self) -> Option<u32>;
    fn max_hp(self) -> u16;
    fn color(self) -> [f32; 4];
    fn interact(self) -> Option<InteractKind>;
    fn door_role(self) -> Option<DoorRole>;
    fn name(self) -> &'static str;
    fn label(self) -> String;
    fn drop_item(self) -> Option<ItemId>;
    fn house_space(self) -> bool;
    fn house_furniture(self) -> bool;
}

impl BlockQueries for BlockId {
    fn is_registered(self) -> bool {
        self == BlockId::AIR
            || self.is_fluid()
            || try_content().and_then(|c| c.block(self)).is_some()
    }

    fn solid(self) -> bool {
        if self == BlockId::AIR || self.is_fluid() {
            return false;
        }
        if let Some(d) = try_content().and_then(|c| c.block(self)) {
            return d.solid;
        }
        crate::vanilla_tile_sets::vanilla_tile_solid(self.0)
    }

    fn blocks_motion(self) -> bool {
        if self == BlockId::AIR || self.is_fluid() {
            return false;
        }
        if let Some(d) = try_content().and_then(|c| c.block(self)) {
            return d.blocks_motion;
        }
        crate::vanilla_tile_sets::vanilla_tile_solid(self.0)
    }

    fn is_fluid(self) -> bool {
        self == BlockId::WATER
            || self == BlockId::LAVA
            || try_content()
                .and_then(|c| c.block(self))
                .is_some_and(|d| d.is_fluid)
    }

    fn is_tree(self) -> bool {
        try_content()
            .and_then(|c| c.block(self))
            .is_some_and(|d| d.is_tree)
    }

    fn is_ladder(self) -> bool {
        try_content()
            .and_then(|c| c.block(self))
            .is_some_and(|d| d.ladder)
    }

    fn is_platform(self) -> bool {
        if let Some(d) = try_content().and_then(|c| c.block(self)) {
            return d.is_platform;
        }
        crate::vanilla_tile_sets::vanilla_tile_solid_top(self.0)
    }

    fn replaceable(self) -> bool {
        try_content()
            .and_then(|c| c.block(self))
            .is_some_and(|d| d.replaceable)
    }

    fn mineable(self) -> bool {
        if self == BlockId::AIR || self.is_fluid() {
            return false;
        }
        try_content()
            .and_then(|c| c.block(self))
            .is_some_and(|d| d.mineable())
    }

    fn mine_power_need(self) -> Option<u16> {
        try_content()
            .and_then(|c| c.block(self))
            .and_then(|d| d.mine_power_need)
    }

    fn emits_light(self) -> bool {
        self.light_radius() > 0
    }

    fn light_radius(self) -> i32 {
        try_content()
            .and_then(|c| c.block(self))
            .map(|d| d.light_radius)
            .unwrap_or(0)
    }

    fn blocks_light(self) -> bool {
        self.solid() && !self.is_platform()
    }

    fn frame_important(self) -> bool {
        try_content()
            .and_then(|c| c.block(self))
            .is_some_and(|d| d.frame_important)
    }

    fn texture_file(self) -> Option<u32> {
        try_content()
            .and_then(|c| c.block(self))
            .and_then(|d| d.texture_file)
    }

    fn max_hp(self) -> u16 {
        if self == BlockId::AIR || self.is_fluid() {
            return 0;
        }
        try_content()
            .and_then(|c| c.block(self))
            .map(|d| d.max_hp)
            .unwrap_or(0)
    }

    fn color(self) -> [f32; 4] {
        if self == BlockId::AIR {
            return [0.0, 0.0, 0.0, 0.0];
        }
        if self == BlockId::WATER {
            return [0.2, 0.45, 0.85, 0.55];
        }
        if self == BlockId::LAVA {
            return [0.95, 0.35, 0.1, 0.85];
        }
        try_content()
            .and_then(|c| c.block(self))
            .map(|d| d.color)
            .unwrap_or([1.0, 0.0, 1.0, 1.0])
    }

    fn interact(self) -> Option<InteractKind> {
        try_content()
            .and_then(|c| c.block(self))
            .and_then(|d| d.interact)
    }

    fn door_role(self) -> Option<DoorRole> {
        try_content()
            .and_then(|c| c.block(self))
            .and_then(|d| d.door_role)
    }

    fn name(self) -> &'static str {
        match self {
            BlockId::AIR => "空气",
            BlockId::WATER => "水",
            BlockId::LAVA => "熔岩",
            _ => "未知",
        }
    }

    fn label(self) -> String {
        if let Some(c) = try_content() {
            if let Some(d) = c.block(self) {
                return d.name.clone();
            }
        }
        self.name().to_string()
    }

    fn drop_item(self) -> Option<ItemId> {
        try_content()
            .and_then(|c| c.block(self))
            .and_then(|d| d.drop)
    }

    fn house_space(self) -> bool {
        if self == BlockId::AIR || self.is_fluid() {
            return true;
        }
        try_content()
            .and_then(|c| c.block(self))
            .is_some_and(|d| d.house_space || d.is_tree)
    }

    fn house_furniture(self) -> bool {
        try_content()
            .and_then(|c| c.block(self))
            .is_some_and(|d| d.house_furniture)
    }
}

/// `WallId` 内容查询。
pub trait WallQueries: Copy {
    fn texture_file(self) -> Option<u32>;
    fn color(self) -> Option<(f32, f32, f32)>;
    fn name(self) -> &'static str;
    fn label(self) -> String;
    fn max_hp(self) -> u16;
    fn drop_item(self) -> Option<ItemId>;
    fn mineable(self) -> bool;
}

impl WallQueries for WallId {
    fn texture_file(self) -> Option<u32> {
        try_content()
            .and_then(|c| c.wall(self))
            .and_then(|d| d.texture_file)
    }

    fn color(self) -> Option<(f32, f32, f32)> {
        if self == WallId::NONE {
            return None;
        }
        match self {
            WallId::DIRT => Some((0.28, 0.18, 0.12)),
            WallId::STONE => Some((0.22, 0.24, 0.28)),
            WallId::WOOD => Some((0.32, 0.22, 0.12)),
            _ => Some((0.30, 0.30, 0.34)),
        }
    }

    fn name(self) -> &'static str {
        if self == WallId::NONE {
            "无墙"
        } else {
            "未知"
        }
    }

    fn label(self) -> String {
        if let Some(c) = try_content() {
            if let Some(d) = c.wall(self) {
                return d.name.clone();
            }
        }
        self.name().to_string()
    }

    fn max_hp(self) -> u16 {
        if self == WallId::NONE {
            return 0;
        }
        try_content()
            .and_then(|c| c.wall(self))
            .map(|d| d.max_hp)
            .unwrap_or(50)
    }

    fn drop_item(self) -> Option<ItemId> {
        try_content()
            .and_then(|c| c.wall(self))
            .and_then(|d| d.drop)
    }

    fn mineable(self) -> bool {
        self != WallId::NONE && self.max_hp() > 0
    }
}

/// `NpcId` 内容查询。
pub trait NpcQueries: Copy {
    fn texture_file(self) -> Option<u32>;
    fn label(self) -> String;
}

impl NpcQueries for NpcId {
    fn texture_file(self) -> Option<u32> {
        try_content()
            .and_then(|c| c.npc(self))
            .and_then(|d| d.texture_file)
    }

    fn label(self) -> String {
        if let Some(c) = try_content() {
            if let Some(d) = c.npc(self) {
                return d.name.clone();
            }
        }
        "未知".to_string()
    }
}

/// `ItemId` 内容查询。
pub trait ItemQueries: Copy {
    fn texture_file(self) -> Option<u32>;
    fn color(self) -> [f32; 3];
    fn is_grapple(self) -> bool;
    fn is_hammer(self) -> bool;
    fn hammer_power(self) -> Option<u16>;
    fn axe_power(self) -> Option<u16>;
    fn is_accessory(self) -> bool;
    fn bag_bonus_slots(self) -> u32;
    fn as_block(self) -> Option<BlockId>;
    fn as_wall(self) -> Option<WallId>;
    fn heal_amount(self) -> Option<f32>;
    fn mana_amount(self) -> Option<f32>;
    fn mine_power(self) -> Option<u16>;
    fn melee_damage(self) -> Option<u16>;
    fn is_tool(self) -> bool;
    /// 护甲部位；非护甲返回 `None`。
    fn armor_slot(self) -> Option<tr_types::ArmorSlot>;
    /// 原版 `Item.defense`；非护甲为 0。
    fn defense_value(self) -> u16;
    fn weapon(self) -> Option<WeaponStats>;
    fn is_weapon(self) -> bool;
    fn label(self) -> String;
}

impl ItemQueries for ItemId {
    fn texture_file(self) -> Option<u32> {
        try_content()
            .and_then(|c| c.item(self))
            .and_then(|d| d.texture_file)
    }

    fn color(self) -> [f32; 3] {
        try_content()
            .and_then(|c| c.item(self))
            .map(|d| d.color)
            .unwrap_or([0.5, 0.55, 0.6])
    }

    fn is_grapple(self) -> bool {
        try_content()
            .and_then(|c| c.item(self))
            .is_some_and(|d| d.is_grapple)
    }

    fn is_hammer(self) -> bool {
        try_content()
            .and_then(|c| c.item(self))
            .is_some_and(|d| d.is_hammer)
    }

    fn hammer_power(self) -> Option<u16> {
        try_content()
            .and_then(|c| c.item(self))
            .map(|d| d.hammer_power)
            .filter(|&power| power > 0)
    }

    fn axe_power(self) -> Option<u16> {
        try_content()
            .and_then(|c| c.item(self))
            .map(|d| d.axe_power)
            .filter(|&power| power > 0)
    }

    fn is_accessory(self) -> bool {
        try_content()
            .and_then(|c| c.item(self))
            .is_some_and(|d| d.is_accessory)
    }

    fn bag_bonus_slots(self) -> u32 {
        try_content()
            .and_then(|c| c.item(self))
            .map(|d| d.bag_bonus_slots)
            .unwrap_or(0)
    }

    fn as_block(self) -> Option<BlockId> {
        try_content()
            .and_then(|c| c.item(self))
            .and_then(|d| d.places)
    }

    fn as_wall(self) -> Option<WallId> {
        try_content()
            .and_then(|c| c.item(self))
            .and_then(|d| d.wall)
    }

    fn heal_amount(self) -> Option<f32> {
        try_content()
            .and_then(|c| c.item(self))
            .and_then(|d| d.heal)
    }

    fn mana_amount(self) -> Option<f32> {
        try_content()
            .and_then(|c| c.item(self))
            .and_then(|d| d.mana)
    }

    fn mine_power(self) -> Option<u16> {
        try_content()
            .and_then(|c| c.item(self))
            .and_then(|d| d.mine_power)
    }

    fn melee_damage(self) -> Option<u16> {
        self.weapon().and_then(|w| {
            if w.kind == WeaponKind::Melee {
                Some(w.damage as u16)
            } else {
                None
            }
        })
    }

    fn is_tool(self) -> bool {
        try_content()
            .and_then(|c| c.item(self))
            .is_some_and(|d| d.mine_power.is_some() || d.weapon.is_some())
    }

    fn armor_slot(self) -> Option<tr_types::ArmorSlot> {
        try_content()
            .and_then(|c| c.item(self))
            .and_then(|d| d.armor_slot)
    }

    fn defense_value(self) -> u16 {
        try_content()
            .and_then(|c| c.item(self))
            .map(|d| d.defense)
            .unwrap_or(0)
    }

    fn weapon(self) -> Option<WeaponStats> {
        try_content()
            .and_then(|c| c.item(self))
            .and_then(|d| d.weapon)
    }

    fn is_weapon(self) -> bool {
        self.weapon().is_some()
    }

    fn label(self) -> String {
        if let Some(c) = try_content() {
            if let Some(d) = c.item(self) {
                return d.name.clone();
            }
        }
        "未知".to_string()
    }
}

/// `Item.netID` → 已认识或已登记的物品。
pub fn item_from_net_id(net_id: i32) -> Option<ItemId> {
    if net_id <= 0 {
        return None;
    }
    let id = ItemId(net_id as u32);
    if ItemId::ALL.iter().any(|x| *x == id) {
        return Some(id);
    }
    if try_content().and_then(|c| c.item(id)).is_some() {
        return Some(id);
    }
    None
}
