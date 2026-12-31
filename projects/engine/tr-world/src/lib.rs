#![warn(missing_docs)]
//! Terraria 世界数据与世界规则。
//!
//! 实体调度使用 Spark ECS。本 crate 不实现绘制列表、窗口、输入或 UI。

/// 地表群系。
pub mod biome;
/// 过渡期水位。
pub mod fluid;
/// 房屋判定。
pub mod housing;
/// 光照数据。
pub mod lightmap;
/// `.plr` 读取。
pub mod plr;
/// 物块帧选择。
pub mod tile_frame;
/// 自然树帧写入。
pub mod tree_frame;
/// `.wld` 解析。
pub mod wld;
/// `.wld` 领域转换。
pub mod wld_load;
/// `.wld` 写回。
pub mod wld_write;
/// 世界格子存储与查询。
pub mod world;
/// 世界生成。
pub mod worldgen;

pub use biome::{BiomeId, biome_at, biome_at_depth, biome_tile_vote};
pub use fluid::FluidLevel;
pub use housing::{HouseFail, HouseReport, HouseSlot, query_near, scan_from, try_register};
pub use lightmap::{LightMap, LightSample};
pub use plr::{
    OptionalFavorite, PlrColors, PlrError, PlrItemSlot, PlrLoadout, PlrSummary, create_plr_file,
    decrypt_plr, encode_plr_loadout, encrypt_plr, load_plr_loadout, load_plr_summary, new_plr_plain, read_plr_loadout,
    read_plr_summary, save_plr_favorite, save_plr_loadout, write_plr_loadout_plain,
};
pub use tile_frame::{
    CELL, STRIDE, WALL_CELL, WALL_STRIDE, frame_to_uv, stamp_region, stamp_terrain_all,
    stamp_terrain_around, stamp_terrain_cell, stamp_wall_cell, stamp_walls_all, stamp_walls_around,
    wall_frame_to_uv, wall_occluded,
};
pub use tree_frame::{TREE_STRIDE, stamp_column, stamp_frames};
pub use wld::{
    WORLD_VERSION_1_4_5, WORLD_VERSION_1_4_5_8, WldCell, WldChest, WldChestItem, WldError,
    WldFileHeader, WldProperties, WldSeedFlags, WldSign, WldSummary, WldTownNpc, day_t_from_wld,
    load_wld_summary, read_chests, read_file_header, read_signs, read_tiles, read_town_npcs,
    read_world_properties, world_properties_time_offsets,
};
pub use wld_load::{LoadedWld, load_world_from_wld};
pub use wld_write::{create_world_file, encode_world_to_wld, save_world_favorite, save_world_to_wld};
pub use world::{
    CHEST_SLOTS, ChestContents, ChestItem, SNAPSHOT_CHUNK_TILES, SPAWN_TX, TILE, WORLD_H, WORLD_W, World, screen_len,
    screen_of, view_extent, world_of_screen, wrap_delta_x,
};
pub use worldgen::generate_into;
