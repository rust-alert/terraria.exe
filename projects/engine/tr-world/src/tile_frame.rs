//! 地形 / 墙邻接分帧：把公开的 TerraFirma base-zone 规则写成持久 `frameX` / `frameY`。
//!
//! 正版 `Tiles_N` 画面 16、步长 18。规则来源：https://seancode.com/terrafirma/uvs.html
//! （与 TerraFirma `uvRules`、TEdit `BlendRules` base 区一致）。绘制只消费已写入的帧。


use tr_content::queries::{BlockQueries, ItemQueries, WallQueries};

use spark_core::Rect;
use tr_content::{try_content, try_tile_sets};
use tr_types::{BlockId, WallId};

use crate::world::World;

/// 常见方块图集的像素步长。
pub const STRIDE: u32 = 18;
/// 方块一格画面边长。
pub const CELL: u32 = 16;
/// 墙图集画面边长（正版 Wall_* 为 32，步长 36）。
pub const WALL_CELL: u32 = 32;
/// 墙图集像素步长。
pub const WALL_STRIDE: u32 = 36;

/// TerraFirma `uvRules`：`(mask, val, u0,v0, u1,v1, u2,v2)`。
/// `mask`/`val` 编码四边是否同型（见 `neighbor_mask`）。
const UV_RULES: &[(u16, u16, [u16; 6])] = &[
    (0x50ff, 0x00ff, [108, 18, 126, 18, 144, 18]),
    (0x05ff, 0x00ff, [108, 36, 126, 36, 144, 36]),
    (0x44ff, 0x00ff, [180, 0, 180, 18, 180, 36]),
    (0x11ff, 0x00ff, [198, 0, 198, 18, 198, 36]),
    (0x00ff, 0x00ff, [18, 18, 36, 18, 54, 18]),
    (0x007f, 0x003f, [18, 0, 36, 0, 54, 0]),
    (0x00df, 0x00cf, [18, 36, 36, 36, 54, 36]),
    (0x00f7, 0x00f3, [0, 0, 0, 18, 0, 36]),
    (0x00fd, 0x00fc, [72, 0, 72, 18, 72, 36]),
    (0x0077, 0x0033, [0, 54, 36, 54, 72, 54]),
    (0x007d, 0x003c, [18, 54, 54, 54, 90, 54]),
    (0x00d7, 0x00c3, [0, 72, 36, 72, 72, 72]),
    (0x00dd, 0x00cc, [18, 72, 54, 72, 90, 72]),
    (0x00f5, 0x00f0, [90, 0, 90, 18, 90, 36]),
    (0x005f, 0x000f, [108, 72, 126, 72, 144, 72]),
    (0x0075, 0x0030, [108, 0, 126, 0, 144, 0]),
    (0x00d5, 0x00c0, [108, 54, 126, 54, 144, 54]),
    (0x0057, 0x0003, [162, 0, 162, 18, 162, 36]),
    (0x005d, 0x000c, [216, 0, 216, 18, 216, 36]),
    (0x0055, 0x0000, [162, 54, 180, 54, 198, 54]),
    (0x0000, 0x0000, [18, 18, 36, 18, 54, 18]),
];

/// 墙四邻遮罩 → 三组 `(u,v)` 变体（TerraFirma `walluvs` 简化：只取同型四边）。
const WALL_UV: &[[u16; 8]] = &[
    [324, 108, 360, 108, 396, 108, 216, 216], // 0
    [216, 108, 252, 108, 288, 108, 144, 216],
    [432, 0, 432, 36, 432, 72, 432, 180],
    [36, 144, 108, 144, 180, 144, 108, 216],
    [324, 0, 324, 36, 324, 72, 324, 180],
    [0, 144, 72, 144, 144, 144, 72, 216],
    [216, 144, 252, 144, 288, 144, 180, 216],
    [36, 72, 72, 72, 108, 72, 108, 180],
    [216, 0, 252, 0, 288, 0, 216, 180],
    [180, 0, 180, 36, 180, 72, 180, 180],
    [36, 108, 108, 108, 180, 108, 36, 216],
    [144, 0, 144, 36, 144, 72, 144, 180],
    [0, 108, 72, 108, 144, 108, 0, 216],
    [0, 0, 0, 36, 0, 72, 0, 180],
    [36, 0, 72, 0, 108, 0, 36, 216],
    [36, 36, 72, 36, 108, 36, 72, 180], // 15 满连接
];

/// 把像素帧换成归一化 UV。越界则没有可采样的格。
pub fn frame_to_uv(u: u16, v: u16, sheet_w: u32, sheet_h: u32) -> Option<Rect> {
    frame_to_uv_cell(u, v, sheet_w, sheet_h, CELL)
}

/// 墙图集采样（32×32）。
pub fn wall_frame_to_uv(u: u16, v: u16, sheet_w: u32, sheet_h: u32) -> Option<Rect> {
    frame_to_uv_cell(u, v, sheet_w, sheet_h, WALL_CELL)
}

fn frame_to_uv_cell(u: u16, v: u16, sheet_w: u32, sheet_h: u32, cell: u32) -> Option<Rect> {
    if sheet_w < cell || sheet_h < cell {
        return None;
    }
    let ux = u as u32;
    let uy = v as u32;
    if ux + cell > sheet_w || uy + cell > sheet_h {
        return None;
    }
    Some(Rect::new(
        ux as f32 / sheet_w as f32,
        uy as f32 / sheet_h as f32,
        cell as f32 / sheet_w as f32,
        cell as f32 / sheet_h as f32,
    ))
}

/// 查询已写入地形帧的像素坐标。
pub fn frame_uv_px(world: &World, tx: i32, ty: i32) -> Option<(u16, u16)> {
    let (fx, fy) = world.frame(tx, ty)?;
    if fx < 0 || fy < 0 {
        return None;
    }
    Some((fx as u16, fy as u16))
}

/// 查询已写入墙帧的像素坐标。
pub fn wall_frame_uv_px(world: &World, tx: i32, ty: i32) -> Option<(u16, u16)> {
    let (fx, fy) = world.wall_frame(tx, ty)?;
    if fx < 0 || fy < 0 {
        return None;
    }
    Some((fx as u16, fy as u16))
}

fn uses_terrain_frame(world: &World, id: BlockId) -> bool {
    if id == BlockId::AIR || id.is_fluid() || id.is_tree() {
        return false;
    }
    // 家具 / 树等 frameImportant：保留 .wld 或专用 stamp 写入的帧。
    if world.type_frame_important(id) {
        return false;
    }
    if let Some(sets) = try_tile_sets() {
        if sets.merge_dirt(id.0) == Some(true) {
            return true;
        }
    }
    if try_content()
        .and_then(|c| c.block(id))
        .is_some_and(|d| d.framed_terrain)
    {
        return true;
    }
    // .wld 里未登记的实心地形（丛林草等）：按邻接补帧，避免停在缺帧品红。
    try_content()
        .and_then(|c| c.block(id))
        .map(|d| d.solid && !d.frame_important)
        .unwrap_or(true)
}

fn same_terrain(a: BlockId, b: BlockId) -> bool {
    if a == BlockId::AIR || b == BlockId::AIR {
        return false;
    }
    if a == b {
        return true;
    }
    // mergeDirt 族彼此按同型邻接（公开的泥土混接语义）。
    let am = try_tile_sets()
        .and_then(|s| s.merge_dirt(a.0))
        .unwrap_or(false);
    let bm = try_tile_sets()
        .and_then(|s| s.merge_dirt(b.0))
        .unwrap_or(false);
    am && bm
}

/// TerraFirma 边编码：同型写满两位，否则 0。含四角。
fn neighbor_mask(world: &World, tx: i32, ty: i32, center: BlockId) -> u16 {
    let t = same_terrain(center, world.get(tx, ty - 1));
    let b = same_terrain(center, world.get(tx, ty + 1));
    let l = same_terrain(center, world.get(tx - 1, ty));
    let r = same_terrain(center, world.get(tx + 1, ty));
    let tl = same_terrain(center, world.get(tx - 1, ty - 1));
    let tr = same_terrain(center, world.get(tx + 1, ty - 1));
    let bl = same_terrain(center, world.get(tx - 1, ty + 1));
    let br = same_terrain(center, world.get(tx + 1, ty + 1));
    let mut mask = 0u16;
    if t {
        mask |= 0xc0;
    }
    if b {
        mask |= 0x30;
    }
    if l {
        mask |= 0x0c;
    }
    if r {
        mask |= 0x03;
    }
    if tl {
        mask |= 0xc000;
    }
    if tr {
        mask |= 0x3000;
    }
    if bl {
        mask |= 0x0c00;
    }
    if br {
        mask |= 0x0300;
    }
    mask
}

fn pick_uv(mask: u16, variant: usize) -> (u16, u16) {
    let v = (variant % 3) * 2;
    for &(rule_mask, rule_val, uvs) in UV_RULES {
        if (mask & rule_mask) == rule_val {
            return (uvs[v], uvs[v + 1]);
        }
    }
    (18, 18)
}

fn variant_at(tx: i32, ty: i32) -> usize {
    ((tx.wrapping_mul(3).wrapping_add(ty.wrapping_mul(7)) as u32) % 3) as usize
}

/// 给一格地形写入邻接帧。
pub fn stamp_terrain_cell(world: &mut World, tx: i32, ty: i32) {
    if tx < 0 || ty < 0 || tx >= world.width() || ty >= world.height() {
        return;
    }
    let id = world.get(tx, ty);
    if !uses_terrain_frame(world, id) {
        // 树 / 家具等自有 `frameX/Y`；地形 stamp 不得清掉。
        return;
    }
    let mask = neighbor_mask(world, tx, ty, id);
    let (u, v) = pick_uv(mask, variant_at(tx, ty));
    world.set_frame(tx, ty, u as i16, v as i16);
}

/// 刷新一格及其四邻的地形帧。
pub fn stamp_terrain_around(world: &mut World, tx: i32, ty: i32) {
    for dy in -1..=1 {
        for dx in -1..=1 {
            stamp_terrain_cell(world, tx + dx, ty + dy);
        }
    }
}

/// 只给矩形区域补地形 / 墙帧（进游戏与镜头移动时用，禁止全图扫）。
pub fn stamp_region(world: &mut World, x0: i32, y0: i32, x1: i32, y1: i32) {
    let x0 = x0.max(0);
    let y0 = y0.max(0);
    let x1 = x1.min(world.width() - 1);
    let y1 = y1.min(world.height() - 1);
    if x0 > x1 || y0 > y1 {
        return;
    }
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            stamp_terrain_cell(world, tx, ty);
            stamp_wall_cell(world, tx, ty);
        }
    }
}

/// 全图地形分帧（仅小世界生成 / 测试；大 `.wld` 禁止调用）。
pub fn stamp_terrain_all(world: &mut World) {
    stamp_region(world, 0, 0, world.width() - 1, world.height() - 1);
}

fn wall_neighbor_index(world: &World, tx: i32, ty: i32, center: WallId) -> usize {
    let t = world.get_wall(tx, ty - 1) == center;
    let b = world.get_wall(tx, ty + 1) == center;
    let l = world.get_wall(tx - 1, ty) == center;
    let r = world.get_wall(tx + 1, ty) == center;
    (usize::from(t) << 3) | (usize::from(b) << 2) | (usize::from(l) << 1) | usize::from(r)
}

/// 给一格墙写入邻接帧。
pub fn stamp_wall_cell(world: &mut World, tx: i32, ty: i32) {
    if tx < 0 || ty < 0 || tx >= world.width() || ty >= world.height() {
        return;
    }
    let id = world.get_wall(tx, ty);
    if id == WallId::NONE {
        world.clear_wall_frame(tx, ty);
        return;
    }
    let idx = wall_neighbor_index(world, tx, ty, id).min(WALL_UV.len() - 1);
    let v = (variant_at(tx, ty) % 3) * 2;
    let row = WALL_UV[idx];
    world.set_wall_frame(tx, ty, row[v] as i16, row[v + 1] as i16);
}

/// 刷新一格及其四邻的墙帧。
pub fn stamp_walls_around(world: &mut World, tx: i32, ty: i32) {
    for dy in -1..=1 {
        for dx in -1..=1 {
            stamp_wall_cell(world, tx + dx, ty + dy);
        }
    }
}

/// 全图墙分帧（仅小世界生成 / 测试；大 `.wld` 禁止调用）。
pub fn stamp_walls_all(world: &mut World) {
    for ty in 0..world.height() {
        for tx in 0..world.width() {
            stamp_wall_cell(world, tx, ty);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{WORLD_H, WORLD_W, World};

    #[test]
    fn converter_rejects_cells_outside_the_sheet() {
        assert!(super::frame_to_uv(0, 0, 16, 16).is_some());
        assert!(super::frame_to_uv(2, 0, 16, 16).is_none());
    }

    #[test]
    fn fully_surrounded_dirt_gets_center_variant() {
        tr_content::register_play_content();
        let mut world = World::generate(4);
        // 找一块四周都是泥土族的格。
        let mut found = false;
        for y in 1..WORLD_H - 1 {
            for x in 1..WORLD_W - 1 {
                let id = world.get(x, y);
                if !uses_terrain_frame(&world, id) {
                    continue;
                }
                if neighbor_mask(&world, x, y, id) == 0xffff {
                    let (fx, fy) = world.frame(x, y).expect("应写入帧");
                    assert!(
                        matches!((fx, fy), (18, 18) | (36, 18) | (54, 18)),
                        "满连接应落在 base 中心变体，得到 ({fx},{fy})"
                    );
                    found = true;
                    break;
                }
            }
            if found {
                break;
            }
        }
        assert!(found, "世界应有满连接地形格");
    }
}
