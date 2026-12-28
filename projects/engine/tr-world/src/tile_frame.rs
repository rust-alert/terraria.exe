//! 地形 / 墙邻接分帧：按原版 `WorldGen.TileFrame` 与 `Framing.WallFrame` 规则写入持久 `frameX` / `frameY`。
//!
//! `Tiles_N` 画面 16、步长 18；`Wall_*` 画面 32、步长 36。绘制侧只消费这里写出的帧与原版 `.wld` 帧。

use tr_content::queries::BlockQueries;

use spark_types::Rect;
use tr_content::{try_content, try_tile_sets};
use tr_types::{BlockId, SlopeKind, WallId};

use crate::world::World;

/// 常见方块图集的像素步长。
pub const STRIDE: u32 = 18;
/// 方块一格画面边长。
pub const CELL: u32 = 16;
/// 墙图集画面边长（`Wall_*` 为 32，步长 36）。
pub const WALL_CELL: u32 = 32;
/// 墙图集像素步长。
pub const WALL_STRIDE: u32 = 36;

/// TerraFirma `uvRules`：`(mask, val, u0,v0, u1,v1, u2,v2)`，对应原版通用 4+4 邻接表。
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

/// 原版 `Framing.wallFrameLookup` 前三列变体（像素坐标，已乘 36）。位序：上=1、左=2、右=4、下=8。
const WALL_FRAME_LOOKUP: [[(u16, u16); 3]; 20] = [
    [(324, 108), (360, 108), (396, 108)],
    [(216, 108), (252, 108), (288, 108)],
    [(432, 0), (432, 36), (432, 72)],
    [(36, 144), (108, 144), (180, 144)],
    [(324, 0), (324, 36), (324, 72)],
    [(0, 144), (72, 144), (144, 144)],
    [(216, 144), (252, 144), (288, 144)],
    [(36, 72), (72, 72), (108, 72)],
    [(216, 0), (252, 0), (288, 0)],
    [(180, 0), (180, 36), (180, 72)],
    [(36, 108), (108, 108), (180, 108)],
    [(144, 0), (144, 36), (144, 72)],
    [(0, 108), (72, 108), (144, 108)],
    [(0, 0), (0, 36), (0, 72)],
    [(36, 0), (72, 0), (108, 0)],
    [(36, 36), (72, 36), (108, 36)],
    [(216, 36), (252, 36), (288, 36)],
    [(216, 72), (252, 72), (288, 72)],
    [(360, 0), (360, 36), (360, 72)],
    [(396, 0), (396, 36), (396, 72)],
];

/// 原版 `Framing.centerWallFrameLookup`（`num == 15` 时按 `(i % 3, j % 3)` 加偏移得到 15..19）。
const CENTER_WALL_LOOKUP: [[i32; 3]; 3] = [[2, 0, 0], [0, 1, 4], [0, 3, 0]];

/// 原版 `Framing.blockStyleLookup`：`(up, down, left, right)` 平坦边标志。
fn block_style_flat_edges(block_type: u8) -> (bool, bool, bool, bool) {
    match block_type {
        1 => (false, true, true, true),
        2 => (false, true, true, false),
        3 => (false, true, false, true),
        4 => (true, false, true, false),
        5 => (true, false, false, true),
        _ => (true, true, true, true),
    }
}

/// 原版 `Tile.blockType()`：半砖为 1，斜坡为 2..=5，普通格为 0。
fn cell_block_type(slope: SlopeKind, half: bool) -> u8 {
    if half {
        return 1;
    }
    match slope {
        SlopeKind::None => 0,
        SlopeKind::TopRight => 2,
        SlopeKind::TopLeft => 3,
        SlopeKind::BottomRight => 4,
        SlopeKind::BottomLeft => 5,
    }
}

fn cell_block_type_at(world: &World, tx: i32, ty: i32) -> u8 {
    let (slope, half) = world.shape(tx, ty);
    cell_block_type(slope, half)
}

/// 原版 `WallDrawing.FullTile` 遮挡判定：实心满格且左右邻格也非半砖/斜坡时不画墙。
pub fn wall_occluded(world: &World, tx: i32, ty: i32) -> bool {
    let id = world.get(tx, ty);
    if id == BlockId::AIR || id.is_fluid() || id.is_tree() || world.type_frame_important(id) {
        return false;
    }
    let (slope, half) = world.shape(tx, ty);
    if half || slope != SlopeKind::None {
        return false;
    }
    let solid = try_tile_sets()
        .and_then(|s| s.solid(id.0))
        .or_else(|| try_content().and_then(|c| c.block(id)).map(|d| d.solid))
        .unwrap_or(false);
    if !solid {
        return false;
    }
    cell_block_type_at(world, tx - 1, ty) == 0 && cell_block_type_at(world, tx + 1, ty) == 0
        && {
            // 原版 `WallDrawing.FullTile` 还要求该格地形帧是“满格帧”。
            // 边缘/拐角帧四角带透明像素，必须保留后面的墙，否则会漏出远景。
            let (fx, fy) = match world.frame(tx, ty) {
                Some((x, y)) if x >= 0 && y >= 0 => (x as u16, y as u16),
                _ => terrain_frame_px(world, tx, ty, id),
            };
            is_full_tile_frame(fx, fy)
        }
}

/// 原版 `TileID.Sets.HasSlopeFrames = Factory.CreateBoolSet(421, 422)`。
fn has_slope_frames(id: BlockId) -> bool {
    matches!(id.0, 421 | 422)
}

/// 原版 `WallDrawing.FullTile` 的 `tileLargeFrames == 0` 分支：判断地形帧是否为
/// 四边填满、四角不透明的满格帧（`frameX/frameY` 为像素坐标）。
fn is_full_tile_frame(fx: u16, fy: u16) -> bool {
    let x_range = |a: u16, b: u16| fx >= a && fx <= b;
    match fy {
        0 => x_range(180, 198),
        18 => x_range(18, 54) || x_range(108, 144) || x_range(180, 198),
        36 => x_range(108, 144) || x_range(180, 198),
        90..=180 => fx <= 54 || x_range(144, 216),
        198 => x_range(108, 144),
        _ => false,
    }
}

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
    let am = try_tile_sets()
        .and_then(|s| s.merge_dirt(a.0))
        .unwrap_or(false);
    let bm = try_tile_sets()
        .and_then(|s| s.merge_dirt(b.0))
        .unwrap_or(false);
    if a == BlockId::DIRT {
        return am;
    }
    if b == BlockId::DIRT {
        return bm;
    }
    am && bm
}

fn merges_with_neighbor(world: &World, center: BlockId, nx: i32, ny: i32) -> bool {
    let other = world.get(nx, ny);
    other != BlockId::AIR && same_terrain(center, other)
}

#[allow(clippy::too_many_arguments)]
fn encode_neighbor_mask(
    u: bool,
    d: bool,
    l: bool,
    r: bool,
    tl: bool,
    tr: bool,
    bl: bool,
    br: bool,
) -> u16 {
    let mut mask = 0u16;
    if u { mask |= 0xc0; }
    if d { mask |= 0x30; }
    if l { mask |= 0x0c; }
    if r { mask |= 0x03; }
    if tl { mask |= 0xc000; }
    if tr { mask |= 0x3000; }
    if bl { mask |= 0x0c00; }
    if br { mask |= 0x0300; }
    mask
}

fn neighbor_mask_from(world: &World, tx: i32, ty: i32, center: BlockId) -> u16 {
    encode_neighbor_mask(
        merges_with_neighbor(world, center, tx, ty - 1),
        merges_with_neighbor(world, center, tx, ty + 1),
        merges_with_neighbor(world, center, tx - 1, ty),
        merges_with_neighbor(world, center, tx + 1, ty),
        merges_with_neighbor(world, center, tx - 1, ty - 1),
        merges_with_neighbor(world, center, tx + 1, ty - 1),
        merges_with_neighbor(world, center, tx - 1, ty + 1),
        merges_with_neighbor(world, center, tx + 1, ty + 1),
    )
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

/// 原版 `WorldGen.TileFrame` 通用邻接 + 斜坡 / 半砖分帧（返回像素 `frameX/frameY`）。
pub fn terrain_frame_px(world: &World, tx: i32, ty: i32, id: BlockId) -> (u16, u16) {
    let bt = cell_block_type_at(world, tx, ty);
    let (cu, cd, cl, cr) = (
        merges_with_neighbor(world, id, tx, ty - 1),
        merges_with_neighbor(world, id, tx, ty + 1),
        merges_with_neighbor(world, id, tx - 1, ty),
        merges_with_neighbor(world, id, tx + 1, ty),
    );
    let (ctl, ctr, cbl, cbr) = (
        merges_with_neighbor(world, id, tx - 1, ty - 1),
        merges_with_neighbor(world, id, tx + 1, ty - 1),
        merges_with_neighbor(world, id, tx - 1, ty + 1),
        merges_with_neighbor(world, id, tx + 1, ty + 1),
    );

    // 邻格斜坡 / 半砖斜边方向阻断对应方向的合并（原版 82712-82758）。
    let up_down = block_style_flat_edges(cell_block_type_at(world, tx, ty - 1)).1;
    let (su, sd, sl, sr) = block_style_flat_edges(bt);
    let dn_up = block_style_flat_edges(cell_block_type_at(world, tx, ty + 1)).0;
    let l_right = block_style_flat_edges(cell_block_type_at(world, tx - 1, ty)).3;
    let r_left = block_style_flat_edges(cell_block_type_at(world, tx + 1, ty)).2;

    let u = cu && su && up_down;
    let d = cd && sd && dn_up;
    let l = cl && sl && l_right;
    let r = cr && sr && r_left;

    // 斜接对角格需要自身与该对角边平坦侧均连通。
    let tl = ctl && su && sl && block_style_flat_edges(cell_block_type_at(world, tx - 1, ty - 1)).2;
    let tr = ctr && su && sr && block_style_flat_edges(cell_block_type_at(world, tx + 1, ty - 1)).3;
    let bl = cbl && sd && sl && block_style_flat_edges(cell_block_type_at(world, tx - 1, ty + 1)).3;
    let br = cbr && sd && sr && block_style_flat_edges(cell_block_type_at(world, tx + 1, ty + 1)).2;

    // 原版 `TileID.Sets.HasSlopeFrames = Factory.CreateBoolSet(421, 422)`：
    // 只有这两类方块有斜坡专用图集帧；其余方块即使 `blockType()` 为斜坡，也走
    // 通用 4+4 邻接表（Tiles_0 仅 16 列，324 等斜坡帧坐标越界会导致整格不画）。
    // 普通方块的斜坡在绘制侧按几何裁边，不伪造越界 frameX。
    if has_slope_frames(id) && bt >= 2 {
        // 原版 HasSlopeFrames 分支（`num12 = blockType >= 2`）。
        let (n1, n2, n3, mut nx, mut ny) = match bt {
            2 => (l, d, bl, 1i32, 0i32),
            3 => (r, d, br, 0i32, 0i32),
            4 => (l, u, tl, 1i32, 1i32),
            _ => (r, u, tr, 0i32, 1i32),
        };
        if !(n1 && n2 && n3) {
            if n1 && n2 {
                nx += 2;
            } else if n1 {
                nx += 4;
            } else if n2 {
                nx += 4;
                ny += 2;
            } else {
                nx += 2;
                ny += 2;
            }
        }
        return (((18 + nx) * 18) as u16, (ny * 18) as u16);
    }

    let mask = encode_neighbor_mask(u, d, l, r, tl, tr, bl, br);
    pick_uv(mask, variant_at(tx, ty))
}

/// 给一格地形写入邻接帧。
pub fn stamp_terrain_cell(world: &mut World, tx: i32, ty: i32) {
    if tx < 0 || ty < 0 || tx >= world.width() || ty >= world.height() {
        return;
    }
    let id = world.get(tx, ty);
    if !uses_terrain_frame(world, id) {
        return;
    }
    let (fx, fy) = terrain_frame_px(world, tx, ty, id);
    world.set_frame(tx, ty, fx as i16, fy as i16);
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

/// 原版 `Framing.WallFrame` 四邻掩码：上=1、左=2、右=4、下=8，邻格只要 `wall > 0` 即连通。
pub fn wall_neighbor_mask(world: &World, tx: i32, ty: i32) -> u32 {
    let mut num = 0u32;
    if world.get_wall(tx, ty - 1) != WallId::NONE { num |= 1; }
    if world.get_wall(tx - 1, ty) != WallId::NONE { num |= 2; }
    if world.get_wall(tx + 1, ty) != WallId::NONE { num |= 4; }
    if world.get_wall(tx, ty + 1) != WallId::NONE { num |= 8; }
    num
}

fn wall_frame_px(world: &World, tx: i32, ty: i32) -> Option<(u16, u16)> {
    let mut num = wall_neighbor_mask(world, tx, ty) as usize;
    if num == 15 {
        num += CENTER_WALL_LOOKUP[tx.rem_euclid(3) as usize][ty.rem_euclid(3) as usize] as usize;
    }
    let v = variant_at(tx, ty);
    WALL_FRAME_LOOKUP.get(num).map(|row| row[v])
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
    if let Some((fx, fy)) = wall_frame_px(world, tx, ty) {
        world.set_wall_frame(tx, ty, fx as i16, fy as i16);
    }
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

    #[test]
    fn wall_lookup_matches_vanilla_bits_and_center_variants() {
        assert_eq!(WALL_FRAME_LOOKUP[0][0], (324, 108));
        assert_eq!(WALL_FRAME_LOOKUP[1][0], (216, 108));
        assert_eq!(WALL_FRAME_LOOKUP[15][0], (36, 36));
        assert_eq!(WALL_FRAME_LOOKUP[19][2], (396, 72));
        // 第 15 项加 centerWallFrameLookup 最大 4，不越界。
        assert!(15 + 4 < WALL_FRAME_LOOKUP.len());
    }

    #[test]
    fn flat_block_center_picks_inner_center_cell() {
        let mask = encode_neighbor_mask(true, true, true, true, true, true, true, true);
        assert_eq!(pick_uv(mask, 0), (18, 18));
        assert_eq!(pick_uv(mask, 1), (36, 18));
        assert_eq!(pick_uv(mask, 2), (54, 18));
    }

    #[test]
    fn slope_and_half_brick_block_types_match_world_collision() {
        assert_eq!(cell_block_type(SlopeKind::None, true), 1);
        assert_eq!(cell_block_type(SlopeKind::TopRight, false), 2);
        assert_eq!(cell_block_type(SlopeKind::BottomLeft, false), 5);
    }

    #[test]
    fn only_slope_frame_tiles_use_slope_atlas_branch() {
        assert!(!has_slope_frames(BlockId::DIRT));
        assert!(!has_slope_frames(BlockId::STONE));
        assert!(has_slope_frames(BlockId(421)));
        assert!(has_slope_frames(BlockId(422)));
    }

    #[test]
    fn wall_occlusion_requires_full_opaque_frame() {
        // `WallDrawing.FullTile`：满格中心帧遮墙；边缘/拐角帧四角透明，必须保留墙。
        assert!(is_full_tile_frame(18, 18));
        assert!(is_full_tile_frame(36, 18));
        assert!(!is_full_tile_frame(0, 18));
        assert!(!is_full_tile_frame(72, 36));
        assert!(!is_full_tile_frame(0, 0));
        assert!(!is_full_tile_frame(234, 0));
    }
}
