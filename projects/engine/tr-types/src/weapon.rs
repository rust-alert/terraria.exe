//! 武器参数类型。具体数值由内容模块登记到物品上。

use crate::{DamageType, ItemId};

/// 武器使用方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WeaponKind {
    Melee,
    Ranged,
    Magic,
}

impl WeaponKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Melee => "近战",
            Self::Ranged => "远程",
            Self::Magic => "魔力",
        }
    }
}

/// 一把武器的战斗参数。
#[derive(Debug, Clone, Copy)]
pub struct WeaponStats {
    pub kind: WeaponKind,
    pub damage: f32,
    pub dtype: DamageType,
    /// 挥击 / 射击间隔（秒）。
    pub interval: f32,
    /// 近战触及（格）；远程 / 魔力为弹速（格/秒）。
    pub reach_or_speed: f32,
    /// 击退（相对 `TILE` 的倍数，由调用方换算）。
    pub knockback: f32,
    /// 魔力消耗；非魔力武器为 0。
    pub mana_cost: f32,
    /// 远程弹药；无则为每次不耗弹。
    pub ammo: Option<ItemId>,
    /// 原版 `Item.shoot` 投射物类型号；无投射物为 `None`。
    pub projectile: Option<u16>,
}

