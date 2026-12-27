//! 自然树帧写入（世界规则，不是绘制）。

use tr_content::queries::BlockQueries;
use tr_types::BlockId;

use crate::world::World;

struct Trunk {
    top: i32,
    soil: i32,
}

/// 给世界上每一列自然树写入帧。
pub fn stamp_frames(world: &mut World) {
    for x in 0..world.width() {
        stamp_column(world, x);
    }
}

/// 给一列树写入 `frame_x` / `frame_y`。
pub fn stamp_column(world: &mut World, tx: i32) {
    let style = tree_style(world.seed, tx);
    // `Tiles_5` 每树种组约 16 列 22x22 帧，帧坐标须对齐到 22 的倍数像素（非 0..2 索引或自造位标志）。
    let fx = ((style as i32 % 3) * 352) as i16;
    let mut y = 0;
    while y < world.height() {
        if !world.get(tx, y).is_tree() {
            y += 1;
            continue;
        }
        let run_top = y;
        while y < world.height() && world.get(tx, y).is_tree() {
            y += 1;
        }
        let run_bottom = y - 1;
        for cy in run_top..=run_bottom {
            if world.type_frame_important(BlockId::TREES) && world.frame(tx, cy).is_some() {
                continue;
            }
            let row = if cy == run_top {
                0
            } else if cy == run_bottom {
                44
            } else {
                22
            };
            world.set_frame(tx, cy, fx, row as i16);
        }
    }
}

fn tree_style(seed: u64, tx: i32) -> u32 {
    let h = seed
        .wrapping_mul(0x9e3779b97f4a7c15)
        .wrapping_add(tx as u64)
        .wrapping_mul(0xc2b2ae3d27d4eb4f);
    (h % 3) as u32
}

pub const TREE_STRIDE: u32 = 22;
