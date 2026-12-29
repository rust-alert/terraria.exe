//! 自然树帧写入（世界规则，不是绘制）。
//!
//! 帧号与邻接结构按原版 `WorldGen.GrowTree`：单列树干使用 `Tiles_5` 的 22px 图集帧，
//! 顶端为 `frameX=22, frameY=198/220/242`，侧枝为相邻列的 `frameX=44/66, frameY>=198`
//! 或普通 `frameX=66/88` 帧。没有写入帧的树格不参与绘制，不临场猜帧。

use tr_content::queries::BlockQueries;
use tr_types::BlockId;

use crate::world::World;

/// `Tiles_5` 每帧 22×22 像素。
pub const TREE_STRIDE: u32 = 22;

/// 原版 `GrowTree` 使用的树相关随机序列。按世界种子与位置稳定采样，重复 stamp 幂等。
struct TreeRng(u64);

impl TreeRng {
    fn new(seed: u64, x: i32, y: i32, salt: u64) -> Self {
        let mut z = seed
            ^ (x as i64 as u64).wrapping_mul(0x9e3779b97f4a7c15)
            ^ (y as i64 as u64).wrapping_mul(0xc2b2ae3d27d4eb4f)
            ^ salt.wrapping_mul(0x165667b19e3779f9);
        z = z.wrapping_add(0x9e3779b97f4a7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        Self(z ^ (z >> 31))
    }

    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((z ^ (z >> 31)) >> 32) as u32
    }

    fn range(&mut self, n: u32) -> u32 {
        self.next() % n.max(1)
    }
}

/// 给世界上每一列自然树写入帧。
pub fn stamp_frames(world: &mut World) {
    for x in 0..world.width() {
        stamp_column(world, x);
    }
}

/// 原版 `GrowTree` 在树干中段生成侧枝的位置（`num5 ∈ {5,6,7}`）。
/// 调用方负责把这些位置写成 `BlockId::TREE`；`stamp_column` 再写入对应帧。
pub fn branch_cells(seed: u64, tx: i32, run_top: i32, run_bottom: i32) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    let mut rng = TreeRng::new(seed, tx, run_top, 0x4252_414e);
    let (mut left_flag, mut right_flag) = (false, false);
    for cy in run_top + 1..run_bottom {
        let mut num5 = rng.range(10);
        while ((num5 == 5 || num5 == 7) && left_flag) || ((num5 == 6 || num5 == 7) && right_flag) {
            num5 = rng.range(10);
        }
        left_flag = num5 == 5 || num5 == 7;
        right_flag = num5 == 6 || num5 == 7;
        if left_flag {
            out.push((tx - 1, cy));
        }
        if right_flag {
            out.push((tx + 1, cy));
        }
    }
    out
}

/// 修复读档时发现的全列无效树帧。
///
/// 原版 `.wld` 的 `Tile` 只给 `frameImportant` 块保存帧；本仓早期写出的世界与
/// 未落帧的存档里树列所有格都是 `(0,0)`，而 `(0,0)` 本身是合法的普通树干帧，
/// 不能按单格判坏。按整列检查：树干顶格必须是原版特殊冠帧
/// `fx=22, fy∈{198,220,242}`，否则清掉整列及其孤立侧枝的帧后按世界规则重写。
/// 原版存档的有效树列保持原帧不变。
pub fn repair_invalid_tree_frames(world: &mut World) {
    let mut repaired = false;
    let mut x = 0;
    while x < world.width() {
        let mut y = 0;
        while y < world.height() {
            if !world.get(x, y).is_tree() {
                y += 1;
                continue;
            }
            let top = y;
            while y < world.height() && world.get(x, y).is_tree() {
                y += 1;
            }
            let bottom = y - 1;
            if top == bottom {
                continue;
            }
            let top_valid = world.frame(x, top).is_some_and(|(fx, fy)| {
                fx == 22 && matches!(fy, 198 | 220 | 242)
            });
            if top_valid {
                continue;
            }
            for cy in top..=bottom {
                world.clear_frame(x, cy);
                for sx in [x - 1, x + 1] {
                    if is_side_branch(world, sx, cy) {
                        world.clear_frame(sx, cy);
                    }
                }
            }
            repaired = true;
        }
        x += 1;
    }
    if repaired {
        stamp_frames(world);
    }
}

/// 给一列树写入 `frame_x` / `frame_y`，并给紧邻树干的侧枝格写帧。
///
/// 只有连续 >= 2 格的树列才是树干；孤立单格是侧枝，由相邻树干列负责写帧。
pub fn stamp_column(world: &mut World, tx: i32) {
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
        if run_top == run_bottom {
            continue;
        }
        let preserve = |world: &World, x: i32, cy: i32| {
            world.type_frame_important(BlockId::TREES) && world.frame(x, cy).is_some()
        };
        let mut rng = TreeRng::new(world.seed, tx, run_top, 0x5452_4545);
        for cy in run_top..=run_bottom {
            if !preserve(world, tx, cy) {
                let (fx, fy) = if cy == run_top {
                    // GrowTree 顶端：frameX=22，frameY=198/220/242 三选一。
                    let row = 198 + 22 * rng.range(3);
                    (22, row as i16)
                } else if cy == run_bottom {
                    bottom_frame(world, tx, cy, &mut rng)
                } else {
                    let left = is_side_branch(world, tx - 1, cy);
                    let right = is_side_branch(world, tx + 1, cy);
                    middle_frame(&mut rng, left, right)
                };
                world.set_frame(tx, cy, fx, fy);
            }

            for (sx, is_left) in [(tx - 1, true), (tx + 1, false)] {
                if !is_side_branch(world, sx, cy) || preserve(world, sx, cy) {
                    continue;
                }
                let mut branch_rng = TreeRng::new(world.seed, sx, cy, 0x4252_414e);
                let variant = branch_rng.range(3);
                let special = branch_rng.range(3) < 2;
                let (fx, fy) = if special {
                    if is_left {
                        (44, 198 + 22 * variant)
                    } else {
                        (66, 198 + 22 * variant)
                    }
                } else if is_left {
                    (66, 22 * variant)
                } else {
                    (88, 66 + 22 * variant)
                };
                world.set_frame(sx, cy, fx as i16, fy as i16);
            }
        }
    }
}

/// 树干中段的原版帧表（`GrowTree` 的 `switch (num5)` 与 `num4` 三变体）。
fn middle_frame(rng: &mut TreeRng, left: bool, right: bool) -> (i16, i16) {
    let variant = rng.range(3) as i16;
    match (left, right) {
        // num5=7：左右都有枝（中央 110，行 66/88/110）。
        (true, true) => (110, 66 + 22 * variant),
        // num5=5：左枝（中央 88，行 0/22/44）。
        (true, false) => (88, 22 * variant),
        // num5=6：右枝（中央 66，行 66/88/110）。
        (false, true) => (66, 66 + 22 * variant),
        // num5 ∈ {0,1,2,3,4,8,9}：无枝的普通树干帧。
        (false, false) => match rng.range(5) {
            0 => (0, 22 * variant),
            1 => (0, 66 + 22 * variant),
            2 => (22, 22 * variant),
            3 => (44, 66 + 22 * variant),
            _ => (22, 66 + 22 * variant),
        },
    }
}

/// 树干底段：按左右邻格是否适合长树选择接地帧。
fn bottom_frame(world: &World, tx: i32, bottom: i32, rng: &mut TreeRng) -> (i16, i16) {
    let left = tree_soil(world.get(tx - 1, bottom + 1));
    let right = tree_soil(world.get(tx + 1, bottom + 1));
    let variant = rng.range(3) as i16;
    let mut num6 = rng.range(3);
    if !left {
        if num6 == 0 {
            num6 = 2;
        }
        if num6 == 1 {
            num6 = 3;
        }
    }
    if !right {
        if num6 == 0 {
            num6 = 1;
        }
        if num6 == 2 {
            num6 = 3;
        }
    }
    if left && !right {
        num6 = 2;
    }
    if right && !left {
        num6 = 1;
    }
    match num6 {
        0 => (88, 132 + 22 * variant),
        1 => (0, 132 + 22 * variant),
        2 => (66, 132 + 22 * variant),
        // 两侧都没有可长树的邻格时保持原版行为：不写底段专用帧。
        _ => middle_frame(rng, false, false),
    }
}

fn tree_soil(id: BlockId) -> bool {
    matches!(id, BlockId::GRASS | BlockId::DIRT | BlockId::SNOW)
}

/// 孤立、上下无树的树格且横向紧邻一根有上下延续的树干。
pub fn is_side_branch(world: &World, tx: i32, ty: i32) -> bool {
    if !world.get(tx, ty).is_tree() {
        return false;
    }
    if world.get(tx, ty - 1).is_tree() || world.get(tx, ty + 1).is_tree() {
        return false;
    }
    [-1, 1].iter().any(|dx| {
        world.get(tx + dx, ty).is_tree()
            && world.get(tx + dx, ty - 1).is_tree()
            && world.get(tx + dx, ty + 1).is_tree()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world_with_broken_tree() -> World {
        let mut w = World::blank_sized(7, String::from("t"), 7, 12);
        let mut important = vec![false; 754];
        important[BlockId::TREES.0 as usize] = true;
        w.set_frame_important_table(important);
        for y in 3..=6 {
            w.set_raw(3, y, BlockId::TREES);
            w.set_frame(3, y, 0, 0);
        }
        w.set_raw(3, 7, BlockId::GRASS);
        w
    }

    #[test]
    fn repair_restamps_legacy_zero_tree_frames_and_preserves_valid_frames() {
        let mut w = world_with_broken_tree();
        repair_invalid_tree_frames(&mut w);
        let (fx, fy) = w.frame(3, 3).expect("修复后顶格应有冠帧");
        assert_eq!(fx, 22);
        assert!(matches!(fy, 198 | 220 | 242));
        let frames: Vec<(i16, i16)> = (3..=6).map(|y| w.frame(3, y).unwrap()).collect();
        assert!(
            frames.iter().any(|&(a, b)| (a, b) != (0, 0)),
            "整列不应仍全是 (0,0)：{frames:?}"
        );
        // 幂等：再次读档/修复不能改写已经有效的树列。
        repair_invalid_tree_frames(&mut w);
        let again: Vec<(i16, i16)> = (3..=6).map(|y| w.frame(3, y).unwrap()).collect();
        assert_eq!(frames, again);
    }
}