//! 启动时登记 vanilla 内容模块。

use crate::content_items::{BootstrapItems, VanillaWalls};
use crate::content_npcs::VanillaNpcs;
use crate::content_recipes::BootstrapRecipes;
use crate::content_tiles::VanillaTiles;
use crate::module::boot_content_modules;

/// 只登记玩法模块，不读安装目录。
pub fn register_play_content() {
    boot_content_modules(&[
        &BootstrapRecipes,
        &VanillaNpcs,
        &BootstrapItems,
        &VanillaTiles,
        &VanillaWalls,
    ])
    .expect("内容图启动");
}
