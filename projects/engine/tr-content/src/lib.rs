#![warn(missing_docs)]
//! Terraria 内容注册表。
//!
//! 世界存储、物理、绘制和主循环不在本 crate。

/// 启动登记。
pub mod boot;
/// 从内容表编译出的查询缓存。
pub mod compiled;
/// 物品内容登记。
pub mod content_items;
/// NPC 内容登记。
pub mod content_npcs;
/// 配方内容登记。
pub mod content_recipes;
/// 物块内容登记。
pub mod content_tiles;
/// 内容模块装载。
pub mod module;
/// 身份查询扩展。
pub mod queries;
/// 配方定义。
pub mod recipes;
/// 内容注册表。
pub mod registry;
/// 内容 schema 到定义的转换。
pub mod schema;
/// 原版瓦片实心/可站立表（未登记类型的权威默认值）。
pub mod vanilla_tile_sets;

pub use boot::register_play_content;
pub use compiled::{TileSets, install_tile_sets, try_tile_sets};
pub use module::{
    ContentModule, ItemRegistration, NpcRegistration, TileRegistration, WallRegistration,
    boot_content_modules, register_content_modules, tile_sets_from_registry,
};
pub use queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries, item_from_net_id};
pub use recipes::{RecipeDef, RecipeRegistration, RecipeStation};
pub use registry::{
    BlockDef, BlockFaceKind, ContentRegistry, DoorRole, InteractKind, ItemDef, ItemOverlay, NpcDef,
    TileOverlay, WallDef, block_def, content, install, install_builtin_fixture, is_installed,
    item_def, try_content,
};
pub use schema::{
    SchemaToolKind, block_def_from_schema, consumable_item_from_schema, example_dirt_block,
    placeable_item_from_schema, tool_item_from_schema,
};
