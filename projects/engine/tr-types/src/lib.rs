#![warn(missing_docs)]
//! Terraria 稳定身份与协议类型。
//!
//! 不放玩法方法、内容表、渲染逻辑。属性查询见 `tr-content`。

mod block;
mod content_path;
mod damage;
mod ids;
mod item;
mod locale_text;
mod overlay;
mod tile_cell;
mod weapon;

pub use block::{BlockTexture, TerrariaBlock};
pub use content_path::{ContentPath, ContentPathError};
pub use damage::{DamageHit, DamageType, ResistProfile, resolve_damage};
pub use ids::{BlockId, ItemId, NpcId, TerrariaError, WallId};
pub use item::{
    ArmorSlot, TerrariaConsumableItem, TerrariaItem, TerrariaPlaceableItem, TerrariaToolItem,
    ToolKind,
};
pub use locale_text::{LocaleSymbol, LocaleText};
pub use overlay::{BlockFieldOverride, ItemFieldOverride, merge_block, merge_placeable_item};
pub use tile_cell::{LiquidKind, SlopeKind, TileCell};
pub use weapon::{WeaponKind, WeaponStats};
