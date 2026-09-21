//! 自然树帧写入（世界规则，不是绘制）。

use tr_content::queries::BlockQueries;
use tr_types::BlockId;

use crate::world::World;

struct Trunk {
    top: i32,
    soil: i32,
}

fn trunk_at(world: &World, tx: i32) -> Option<Trunk> {
    let h = world.height();
    let mut soil = None;
    for y in 1..h {
        let b = world.get(tx, y);
        if b.solid() && !b.is_tree() {
            soil = Some(y);
            break;
        }
    }
    let soil = soil?;
    if !world.get(tx, soil - 1).is_tree() {
        return None;
    }
    let mut top = soil - 1;
    while top > 1 && world.get(tx, top - 1).is_tree() {
        top -= 1;
    }
    Some(Trunk { top, soil })
}

/// 给世界上每一列自然树写入帧。
pub fn stamp_frames(world: &mut World) {
    for x in 0..world.width() {
        stamp_column(world, x);
    }
}

/// 给一列树写入 `frame_x` / `frame_y`。
pub fn stamp_column(world: &mut World, tx: i32) {
    let Some(trunk) = trunk_at(world, tx) else {
        return;
    };
    if world.type_frame_important(BlockId::TREES) {
        if world.frame(tx, trunk.top).is_some() {
            return;
        }
    }
    let style = tree_style(world.seed, tx) as i16 * TREE_STRIDE as i16;
    for y in trunk.top..trunk.soil {
        let row = if y + 1 == trunk.soil {
            2
        } else if y == trunk.top {
            0
        } else {
            1
        };
        let mut fy = row * TREE_STRIDE as i16;
        if y > trunk.top && y + 1 < trunk.soil && branch_at(world.seed, tx, y) {
            let side: i16 = if (world.seed ^ tx as u64).wrapping_mul(0x9e37) & 1 == 0 {
                0
            } else {
                1
            };
            let brow = ((world.seed as i32)
                .wrapping_add(tx.wrapping_mul(3))
                .wrapping_add(y)
                .rem_euclid(3)) as i16;
            fy |= BRANCH_BIT;
            fy |= side << 9;
            fy |= brow << 10;
        }
        world.set_frame(tx, y, style, fy);
    }
}

fn tree_style(seed: u64, tx: i32) -> u32 {
    let h = seed
        .wrapping_mul(0x9e3779b97f4a7c15)
        .wrapping_add(tx as u64)
        .wrapping_mul(0xc2b2ae3d27d4eb4f);
    (h % 3) as u32
}

fn branch_at(seed: u64, tx: i32, y: i32) -> bool {
    let h = seed
        .wrapping_add((tx as u64).wrapping_mul(131))
        .wrapping_add((y as u64).wrapping_mul(17));
    h % 5 == 0
}

const BRANCH_BIT: i16 = 256;
/// 与绘制侧 `TREE_STRIDE` 一致。
pub const TREE_STRIDE: u32 = 22;
