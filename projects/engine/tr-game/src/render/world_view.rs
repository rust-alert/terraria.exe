//! 世界与角色绘制（含遮挡光照）。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use spark_types::{Color, Rect};
use spark_renderer::{DrawList, TextureId};
use tr_types::{BlockId, ItemId, WallId};

use crate::render::liquid::{LiquidDraw, LiquidTile, prepare_liquid_frames};
use crate::resources::TerrariaState;
use crate::tiles::liquid_frame_uv;
use tr_world::{LightMap, LightSample};
use tr_world::{
    TILE, World, screen_len, screen_of, view_extent, wrap_delta_x,
};

/// 原版 `Lighting.GetColor` 只把材质颜色按通道乘光照，不另加自造色偏。
fn shade(c: Color, light: LightSample) -> Color {
    Color::rgba(
        (c.r * light.r).clamp(0.0, 1.0),
        (c.g * light.g).clamp(0.0, 1.0),
        (c.b * light.b).clamp(0.0, 1.0),
        c.a,
    )
}

fn lerp_light(a: LightSample, b: LightSample, t: f32) -> LightSample {
    LightSample {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
    }
}

/// 在原版四角平均光照上做双线性插值，对应 GPU 对顶点色四边形的逐像素插值。
fn sample_corner_light(corners: [LightSample; 4], u: f32, v: f32) -> LightSample {
    let top = lerp_light(corners[0], corners[1], u);
    let bottom = lerp_light(corners[2], corners[3], u);
    lerp_light(top, bottom, v)
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Spark 以 sRGB 贴图和 sRGB 目标渲染，顶点色在线性空间相乘；原版 SpriteBatch 在
/// sRGB 字节空间做 `贴图色 * 光照色`。对主体为单一底色的水体，把目标 sRGB 光强反解成
/// 线性顶点色，避免水下逐格衰减被 gamma 压平。
fn srgb_space_light(light: LightSample, base_srgb: [f32; 3]) -> LightSample {
    let fix = |c: f32, base: f32| -> f32 {
        let b = srgb_to_linear(base);
        if b <= 1e-4 {
            c
        } else {
            srgb_to_linear((base * c).clamp(0.0, 1.0)) / b
        }
    };
    LightSample {
        r: fix(light.r, base_srgb[0]),
        g: fix(light.g, base_srgb[1]),
        b: fix(light.b, base_srgb[2]),
    }
}

/// 绘制一块受四角光照影响的贴图子矩形。
///
/// Spark `DrawList` 的纹理四边形只有单顶点色；光照平坦时直接一图，跨明暗边界时
/// 把该子矩形切成 `4×4` 小片，每片取原版双线性角点光照的平均值，逼近顶色渐变。
/// `tile_u0/v0..tile_u1/v1` 是目标子矩形在所在格 `[0,1]²` 中的范围。
#[allow(clippy::too_many_arguments)]
fn draw_lit_rect(
    draw: &mut DrawList,
    lmap: &LightMap,
    tx: i32,
    ty: i32,
    tex: TextureId,
    dest: Rect,
    uv: Rect,
    base: Color,
    tile_u0: f32,
    tile_v0: f32,
    tile_u1: f32,
    tile_v1: f32,
) {
    draw_lit_rect_inner(
        draw, lmap, tx, ty, tex, dest, uv, base, tile_u0, tile_v0, tile_u1, tile_v1, None,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_lit_rect_inner(
    draw: &mut DrawList,
    lmap: &LightMap,
    tx: i32,
    ty: i32,
    tex: TextureId,
    dest: Rect,
    uv: Rect,
    base: Color,
    tile_u0: f32,
    tile_v0: f32,
    tile_u1: f32,
    tile_v1: f32,
    base_srgb: Option<[f32; 3]>,
) {
    const SUBDIV: usize = 4;
    let corners = lmap.corners(tx, ty);
    let transform = |c: LightSample| match base_srgb {
        Some(b) => srgb_space_light(c, b),
        None => c,
    };
    // 所有分片共享同一组整数屏幕边。浮点矩形各自计算宽高时，0.25 分片与相邻瓦片
    // 会在边界留下 1px 漏底或重叠；原版 `TileBatch` 按像素栅格绘制，这里同样先对齐
    // 到整数边，再由相邻分片共用该边。
    let x_edge = |k: usize| -> i32 {
        let f = k as f32 / SUBDIV as f32;
        (dest.x + dest.w * f).round() as i32
    };
    let y_edge = |k: usize| -> i32 {
        let f = k as f32 / SUBDIV as f32;
        (dest.y + dest.h * f).round() as i32
    };
    let min_r = corners.iter().map(|c| c.r).fold(f32::INFINITY, f32::min);
    let max_r = corners.iter().map(|c| c.r).fold(f32::NEG_INFINITY, f32::max);
    let min_g = corners.iter().map(|c| c.g).fold(f32::INFINITY, f32::min);
    let max_g = corners.iter().map(|c| c.g).fold(f32::NEG_INFINITY, f32::max);
    let min_b = corners.iter().map(|c| c.b).fold(f32::INFINITY, f32::min);
    let max_b = corners.iter().map(|c| c.b).fold(f32::NEG_INFINITY, f32::max);
    let spread = (max_r - min_r).max(max_g - min_g).max(max_b - min_b);
    if spread <= 0.02 {
        let light = transform(sample_corner_light(
            corners,
            (tile_u0 + tile_u1) * 0.5,
            (tile_v0 + tile_v1) * 0.5,
        ));
        let snapped = Rect::new(
            x_edge(0) as f32,
            y_edge(0) as f32,
            (x_edge(SUBDIV) - x_edge(0)) as f32,
            (y_edge(SUBDIV) - y_edge(0)) as f32,
        );
        draw.tex_rect(tex, snapped, uv, shade(base, light));
        return;
    }
    let inv = 1.0 / SUBDIV as f32;
    for gy in 0..SUBDIV {
        for gx in 0..SUBDIV {
            let fu0 = gx as f32 * inv;
            let fu1 = (gx + 1) as f32 * inv;
            let fv0 = gy as f32 * inv;
            let fv1 = (gy + 1) as f32 * inv;
            let sub_dest = Rect::new(
                x_edge(gx) as f32,
                y_edge(gy) as f32,
                (x_edge(gx + 1) - x_edge(gx)) as f32,
                (y_edge(gy + 1) - y_edge(gy)) as f32,
            );
            if sub_dest.w <= 0.0 || sub_dest.h <= 0.0 {
                continue;
            }
            let sub_uv = Rect::new(
                uv.x + uv.w * fu0,
                uv.y + uv.h * fv0,
                uv.w * inv,
                uv.h * inv,
            );
            let uc = (fu0 + fu1) * 0.5;
            let vc = (fv0 + fv1) * 0.5;
            let tu = tile_u0 + (tile_u1 - tile_u0) * uc;
            let tv = tile_v0 + (tile_v1 - tile_v0) * vc;
            let light = transform(sample_corner_light(corners, tu, tv));
            draw.tex_rect(tex, sub_dest, sub_uv, shade(base, light));
        }
    }
}

/// 原版 `TileDrawing.DrawTile` 普通斜坡切片渲染（`TileDrawing.cs:1571–1604`）。
///
/// 斜坡按 2px 源宽切成 8 条竖片并逐片缩短，再加一条 16×2 的底边/顶边；
/// 这等价原版对 `Tiles_*` 图集做的 8 次 `TileBatch.Draw`，不改贴图内容。
/// `slope` 必须是原版 `Tile.slope()` 编号（1..4，见 `SlopeKind::vanilla_slope`），
/// 不能直接传内部紧凑枚举判别值。
#[allow(clippy::too_many_arguments)]
fn draw_slope_block(
    draw: &mut DrawList,
    lmap: &LightMap,
    tx: i32,
    ty: i32,
    tex: TextureId,
    uv: Rect,
    sx: f32,
    sy: f32,
    tile_px: f32,
    slope: u8,
) {
    let pps = tile_px / 16.0;
    for i in 0..8i32 {
        let (num3, num6, num4, num5) = match slope {
            1 => (0, i * 2, 14 - i * 2, 0),
            2 => (0, 16 - i * 2 - 2, 14 - i * 2, 0),
            3 => (i * -2, i * 2, 16 - i * 2, i * 2),
            _ => (i * -2, 16 - i * 2 - 2, 16 - i * 2, i * 2),
        };
        if num4 <= 0 {
            continue;
        }
        let dy = i * 2 + num3;
        draw_lit_rect(
            draw,
            lmap,
            tx,
            ty,
            tex,
            Rect::new(sx + num6 as f32 * pps, sy + dy as f32 * pps, 2.0 * pps, num4 as f32 * pps),
            Rect::new(
                uv.x + num6 as f32 / 16.0 * uv.w,
                uv.y + num5 as f32 / 16.0 * uv.h,
                2.0 / 16.0 * uv.w,
                num4 as f32 / 16.0 * uv.h,
            ),
            Color::rgb(1.0, 1.0, 1.0),
            num6 as f32 / 16.0,
            dy as f32 / 16.0,
            (num6 + 2) as f32 / 16.0,
            (dy + num4) as f32 / 16.0,
        );
    }
    let num7: i32 = if slope <= 2 { 14 } else { 0 };
    draw_lit_rect(
        draw,
        lmap,
        tx,
        ty,
        tex,
        Rect::new(sx, sy + num7 as f32 * pps, tile_px, 2.0 * pps),
        Rect::new(uv.x, uv.y + num7 as f32 / 16.0 * uv.h, uv.w, 2.0 / 16.0 * uv.h),
        Color::rgb(1.0, 1.0, 1.0),
        0.0,
        num7 as f32 / 16.0,
        1.0,
        (num7 + 2) as f32 / 16.0,
    );
}

/// 原版 `Main.tileSolid`：能支撑半砖/液体的实心普通块（排除平台与液体）。
fn vanilla_tile_solid(id: BlockId) -> bool {
    id != BlockId::AIR
        && id.blocks_motion()
        && !id.is_platform()
        && id != BlockId::WATER
        && id != BlockId::LAVA
}

/// 原版 `TileID.Sets.AllBlocksWithSmoothBordersToResolveHalfBlockIssue`。
fn smooth_border_half_brick_tile(id: BlockId) -> bool {
    matches!(
        id.0,
        321 | 157 | 208 | 159 | 190 | 80 | 251 | 202 | 229 | 56 | 38 | 39 | 152 | 118 | 151
            | 148 | 206 | 119 | 175 | 46 | 176 | 45 | 140 | 347 | 370 | 121 | 122 | 680 | 681
            | 682 | 685 | 686 | 346 | 687 | 688 | 689 | 690 | 691 | 692 | 160 | 226 | 54 | 156
            | 155 | 153 | 154 | 150 | 250 | 198 | 273 | 274 | 325 | 284 | 348 | 385 | 327 | 326
            | 345 | 328 | 329 | 357 | 369 | 268 | 261 | 262 | 255 | 267 | 260 | 265 | 258 | 266
            | 259 | 264 | 257 | 263 | 256 | 311 | 426 | 430 | 431 | 432 | 433 | 434 | 727 | 728
            | 729 | 730 | 731 | 732 | 272 | 145 | 146 | 350 | 127 | 472 | 473 | 477 | 478 | 479
            | 492 | 496 | 507 | 508 | 563 | 618 | 708 | 722 | 735 | 748
    )
}

/// 绘制格内一个 16 源像素坐标系中的子块（`view.uv` 对应 `w×h` 源像素）。
#[allow(clippy::too_many_arguments)]
fn draw_block_piece(
    draw: &mut DrawList,
    lmap: &LightMap,
    tx: i32,
    ty: i32,
    view: crate::tiles::TileView,
    sx: f32,
    sy: f32,
    tile_px: f32,
    dx: f32,
    dy: f32,
    w: f32,
    h: f32,
) {
    let pps = tile_px / 16.0;
    draw_lit_rect(
        draw,
        lmap,
        tx,
        ty,
        view.tex,
        Rect::new(sx + dx * pps, sy + dy * pps, w * pps, h * pps),
        view.uv,
        Color::rgb(1.0, 1.0, 1.0),
        dx / 16.0,
        dy / 16.0,
        (dx + w) / 16.0,
        (dy + h) / 16.0,
    );
}

/// 原版 `TileDrawing.DrawBasicTile` 的普通块 / 半砖与半砖邻格补边绘制。
///
/// 对应 `TileDrawing.cs:1528–1675`：普通斜坡走 2px 切片；半砖自身按下半格绘制，
/// 下方无实心支撑时叠原版底沿帧 `(144,66,16,4)`；完整实心块左右邻格为半砖时，
/// 按 2/4px 内缩绘制主体并用图集 `(90/126/144/148/156,0)` 补边。
#[allow(clippy::too_many_arguments)]
fn draw_block_tile(
    draw: &mut DrawList,
    lmap: &LightMap,
    tile_atlas: &crate::tiles::TileAtlas,
    world: &World,
    tx: i32,
    ty: i32,
    id: BlockId,
    view: crate::tiles::TileView,
    sx: f32,
    sy: f32,
    tile_px: f32,
) {
    let (slope, half) = world.shape(tx, ty);
    if slope != tr_types::SlopeKind::None && !matches!(id.0, 421 | 422) {
        draw_slope_block(
            draw,
            lmap,
            tx,
            ty,
            view.tex,
            view.uv,
            sx,
            sy,
            tile_px,
            slope.vanilla_slope(),
        );
        return;
    }
    if half {
        let below_id = world.get(tx, ty + 1);
        let below_half = world.shape(tx, ty + 1).1;
        let below_support = vanilla_tile_solid(below_id) && !below_half;
        if below_support {
            if let Some(v) = tile_atlas.block_uv_rect(world, tx, ty, 0, 0, 16, 8) {
                draw_block_piece(draw, lmap, tx, ty, v, sx, sy, tile_px, 0.0, 8.0, 16.0, 8.0);
            }
        } else {
            if let Some(v) = tile_atlas.block_uv_rect(world, tx, ty, 0, 0, 16, 4) {
                draw_block_piece(draw, lmap, tx, ty, v, sx, sy, tile_px, 0.0, 8.0, 16.0, 4.0);
            }
            if let Some(v) = tile_atlas.block_sheet_rect(id, 144, 66, 16, 4) {
                draw_block_piece(draw, lmap, tx, ty, v, sx, sy, tile_px, 0.0, 12.0, 16.0, 4.0);
            }
        }
        return;
    }
    if vanilla_tile_solid(id) {
        let left_half = world.shape(tx - 1, ty).1;
        let right_half = world.shape(tx + 1, ty).1;
        if left_half || right_half {
            if let Some(v) = tile_atlas.block_uv_rect(world, tx, ty, 0, 8, 16, 8) {
                draw_block_piece(draw, lmap, tx, ty, v, sx, sy, tile_px, 0.0, 8.0, 16.0, 8.0);
            }
            if left_half && right_half {
                let up_id = world.get(tx, ty - 1);
                let up_slope = world.shape(tx, ty - 1).0;
                let up_bottom_slope = matches!(
                    up_slope,
                    tr_types::SlopeKind::TopRight | tr_types::SlopeKind::TopLeft
                );
                let cap_sx = if up_id == id && !up_bottom_slope { 90 } else { 126 };
                if let Some(v) = tile_atlas.block_sheet_rect(id, cap_sx, 0, 16, 8) {
                    draw_block_piece(draw, lmap, tx, ty, v, sx, sy, tile_px, 0.0, 0.0, 16.0, 8.0);
                }
            } else if left_half {
                let inset = if smooth_border_half_brick_tile(id) { 2.0 } else { 4.0 };
                let inset_u = inset as u32;
                if let Some(v) = tile_atlas.block_uv_rect(world, tx, ty, inset_u, 0, 16 - inset_u, 16) {
                    draw_block_piece(draw, lmap, tx, ty, v, sx, sy, tile_px, inset, 0.0, 16.0 - inset, 16.0);
                }
                if let Some(v) = tile_atlas.block_sheet_rect(id, 144, 0, inset_u, 8) {
                    draw_block_piece(draw, lmap, tx, ty, v, sx, sy, tile_px, 0.0, 0.0, inset, 8.0);
                }
                if inset == 2.0 {
                    if let Some(v) = tile_atlas.block_sheet_rect(id, 148, 0, 2, 2) {
                        draw_block_piece(draw, lmap, tx, ty, v, sx, sy, tile_px, 0.0, 0.0, 2.0, 2.0);
                    }
                }
            } else {
                let inset = if smooth_border_half_brick_tile(id) { 2.0 } else { 4.0 };
                let inset_u = inset as u32;
                if let Some(v) = tile_atlas.block_uv_rect(world, tx, ty, 0, 0, 16 - inset_u, 16) {
                    draw_block_piece(draw, lmap, tx, ty, v, sx, sy, tile_px, 0.0, 0.0, 16.0 - inset, 16.0);
                }
                let x0 = 16.0 - inset;
                if let Some(v) = tile_atlas.block_sheet_rect(id, (144.0 + x0) as u32, 0, inset_u, 8) {
                    draw_block_piece(draw, lmap, tx, ty, v, sx, sy, tile_px, x0, 0.0, inset, 8.0);
                }
                if inset == 2.0 {
                    if let Some(v) = tile_atlas.block_sheet_rect(id, 156, 0, 2, 2) {
                        draw_block_piece(draw, lmap, tx, ty, v, sx, sy, tile_px, 14.0, 0.0, 2.0, 2.0);
                    }
                }
            }
            return;
        }
    }
    draw_block_piece(draw, lmap, tx, ty, view, sx, sy, tile_px, 0.0, 0.0, 16.0, 16.0);
}
fn entity_light(lmap: &LightMap, x: f32, y: f32) -> LightSample {
    lmap.sample((x / TILE).floor() as i32, (y / TILE).floor() as i32)
}


/// 天空环境光（地表开敞处）。保留足够夜暗，让局部光源能塑形。
fn sky_ambient(dayness: f32) -> f32 {
    (0.30 + 0.70 * dayness).clamp(0.30, 1.0)
}


pub(crate) fn dayness_for_phase(phase: f32) -> f32 {
    let phase = phase.rem_euclid(1.0);
    // 04:30..06:00 日出 (0.1875..0.25)，06:00..18:00 白昼，18:00..19:30 日落 (0.75..0.8125)。
    if phase < 0.1875 {
        0.0
    } else if phase < 0.25 {
        (phase - 0.1875) / 0.0625
    } else if phase < 0.75 {
        1.0
    } else if phase < 0.8125 {
        1.0 - (phase - 0.75) / 0.0625
    } else {
        0.0
    }
}

/// 画一段原版地下背景（`OldDrawBackground`）：整张 128 宽图集按 16px 源格拆成屏幕瓦片，
/// 每格以对应世界格光照着色（未受光 → 纯黑，遮挡后方地表森林远景）。
#[allow(clippy::too_many_arguments)]
fn paint_cave_band(
    draw: &mut DrawList,
    layer: crate::render::sky::SkyLayer,
    start_x: f32,
    start_y: f32,
    end_y: f32,
    clip_top: f32,
    sw: f32,
    sh: f32,
    tile_px: f32,
    scale: f32,
    cam_x: f32,
    cam_y: f32,
    lmap: &LightMap,
    fixed_light_ty: Option<i32>,
) {
    if layer.w < 16 || layer.h < 16 {
        return;
    }
    let cols = layer.w / 16;
    let rows = layer.h / 16;
    let block_w = layer.w as f32 * scale;
    let block_h = layer.h as f32 * scale;
    let mut y0 = start_y;
    while y0 < end_y {
        let mut x0 = start_x;
        while x0 < sw {
            for row in 0..rows {
                for col in 0..cols {
                    // 每块背景图集格与相邻格共享同一条整数屏幕边（原版 `TileBatch`
                    // 像素栅格对齐）。不使用 +0.5px 叠画：重叠会在放大/线性采样时把
                    // 邻格边缘多画一遍，形成亮暗接缝。
                    let left = (x0 + col as f32 * tile_px).round();
                    let right = (x0 + (col + 1) as f32 * tile_px).round();
                    let top = (y0 + row as f32 * tile_px).round();
                    let bottom = (y0 + (row + 1) as f32 * tile_px).round();
                    if right <= 0.0 || left >= sw || top >= sh || bottom <= clip_top {
                        continue;
                    }
                    let dx = left;
                    let dy = top;
                    let tx = ((dx + cam_x * scale) / tile_px).floor() as i32;
                    let ty = fixed_light_ty
                        .unwrap_or_else(|| ((dy + cam_y * scale) / tile_px).floor() as i32);
                    let tint = shade(Color::rgb(1.0, 1.0, 1.0), lmap.sample(tx, ty));
                    let uv = Rect::new(
                        col as f32 / cols as f32,
                        row as f32 / rows as f32,
                        1.0 / cols as f32,
                        1.0 / rows as f32,
                    );
                    let w = right - left;
                    let h = bottom - top;
                    if w <= 0.0 || h <= 0.0 {
                        continue;
                    }
                    draw.tex_rect(layer.tex, Rect::new(left, top, w, h), uv, tint);
                }
            }
            x0 += block_w;
        }
        y0 += block_h;
    }
}

/// 原版森林地下背景（`OldDrawBackground` case 0，`OldUndergroundBackground` 的
/// `Background_1` 唇边 + `Background_2` 洞穴土壁）。`caveParallax = 0.88`。
#[allow(clippy::too_many_arguments)]
fn paint_cave_backdrop(
    draw: &mut DrawList,
    lip: Option<crate::render::sky::SkyLayer>,
    fill: Option<crate::render::sky::SkyLayer>,
    world: &World,
    lmap: &LightMap,
    cam_x: f32,
    cam_y: f32,
    sw: f32,
    sh: f32,
) {
    const CAVE_PARALLAX: f32 = 0.88;
    let scale = screen_len(1.0);
    let tile_px = screen_len(TILE);
    let top_y = screen_of(world.surface_level as f32 * TILE, cam_y);
    if top_y >= sh {
        return;
    }
    let start_x_for = |tex_w: u32| {
        let block_w = tex_w as f32 * scale;
        let phase = (cam_x * scale * CAVE_PARALLAX).rem_euclid(block_w);
        -phase - block_w * 0.5
    };
    if let Some(lip) = lip {
        if top_y + tile_px > 0.0 {
            paint_cave_band(
                draw,
                lip,
                start_x_for(lip.w),
                top_y,
                top_y + tile_px,
                f32::NEG_INFINITY,
                sw,
                sh,
                tile_px,
                scale,
                cam_x,
                cam_y,
                lmap,
                Some(world.surface_level),
            );
        }
    }
    if let Some(fill) = fill {
        let fill_top = top_y + tile_px;
        if fill_top < sh {
            let block_h = fill.h as f32 * scale;
            // 以地表以下一格为周期锚点，保证地下背景图案与世界中轴固定。
            let start_y = fill_top.rem_euclid(block_h) - block_h;
            paint_cave_band(
                draw,
                fill,
                start_x_for(fill.w),
                start_y,
                sh,
                fill_top,
                sw,
                sh,
                tile_px,
                scale,
                cam_x,
                cam_y,
                lmap,
                None,
            );
        }
    }
}

fn dayness_from_phase(phase: f32) -> f32 {
    dayness_for_phase(phase)
}

impl TerrariaState {
    /// 固定模拟步内的探索记录更新：只依赖游戏状态与模拟视口，不依赖是否/何时绘制。
    pub(crate) fn update_exploration(&mut self, screen_w: f32, screen_h: f32) {
        let Some(world) = self.play.world.as_ref() else {
            return;
        };
        if self.play.player.is_none() {
            return;
        }
        self.stamp_viewport_authority();
        let Some(world) = self.play.world.as_ref() else {
            return;
        };
        let phase = self.play.day_t / 180.0;
        let dayness = dayness_for_phase(phase);
        let sky_amb = sky_ambient(dayness);
        let view_w = view_extent(screen_w);
        let view_h = view_extent(screen_h);
        let x0 = (self.camera.x / TILE).floor() as i32 - 1;
        let y0 = (self.camera.y / TILE).floor() as i32 - 1;
        let x1 = ((self.camera.x + view_w) / TILE).ceil() as i32 + 1;
        let y1 = ((self.camera.y + view_h) / TILE).ceil() as i32 + 1;
        let lmap = LightMap::build(world, x0, y0, x1, y1, sky_amb, dayness);
        self.minimap.reveal(world, &lmap, x0, y0, x1, y1);
    }

    pub(crate) fn draw_world(&mut self, draw: &mut DrawList) {
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        let Some(world) = self.play.world.as_ref() else {
            return;
        };
        let Some(player) = self.play.player.as_ref() else {
            return;
        };

        let phase = self.play.day_t / 180.0;
        let dayness = dayness_from_phase(phase);
        let sky_amb = sky_ambient(dayness);
        let ptx = world.wrap_tx(((player.x + crate::player::HIT_W * 0.5) / TILE).floor() as i32);
        let pty = (player.y / TILE).floor() as i32;
        let biome = world.biome_at_xy(ptx, pty);
        crate::render::sky::paint_sky_parallax(
            draw,
            &self.render.sky_atlas,
            sw,
            sh,
            self.camera.x,
            self.camera.y,
            // 原版 `Main.Draw()` / `DrawSurfaceBG` 的 `num3` 与地表层显示判定都以
            // `Main.worldSurface`（世界全局地表高度）为准，不能用当前列局部地表高度，
            // 否则出生点附近局部地表更高时整组天空山/林视差层会被顶出屏幕、只剩松林铺满全屏。
            world.surface_level,
            world.height(),
            dayness,
            biome,
            phase,
            // 原版 `Main.UpdateWeather`：任一活动玩家 `statLifeMax >= 120` 才解除 0.35 低风上限。
            self.play.player.as_ref().is_some_and(|p| p.max_hp >= 120.0),
        );

        let view_w = view_extent(sw);
        let view_h = view_extent(sh);
        let tile_px = screen_len(TILE);
        let x0 = (self.camera.x / TILE).floor() as i32 - 1;
        let y0 = (self.camera.y / TILE).floor() as i32 - 1;
        let x1 = ((self.camera.x + view_w) / TILE).ceil() as i32 + 1;
        let y1 = ((self.camera.y + view_h) / TILE).ceil() as i32 + 1;
        let lmap = LightMap::build(world, x0, y0, x1, y1, sky_amb, dayness);
        // 探索记录已归固定模拟步（update_exploration）；绘制只消费 minimap 数据。

        // 原版 `OldDrawBackground`（森林 undergroundBackground=0）：地表以下先铺真实地下背景
        // `Background_1`（地表唇边）+ `Background_2`（128×96 洞穴土壁，按 16px 格采样光照）。
        // 它在地表森林远景之前、墙与实心块之后被覆盖；无墙无光的洞穴空格会在这里得到
        // 全黑/受光土壁，不再漏出地表森林图层。
        let (cave_lip, cave_fill) = self.render.sky_atlas.cave_layers();
        paint_cave_backdrop(
            draw,
            cave_lip,
            cave_fill,
            world,
            &lmap,
            self.camera.x,
            self.camera.y,
            sw,
            sh,
        );

        // 原版 `Main.DoDraw` 背景液体层（`DrawLiquid(bg: true)`，Main.cs:58126）：
        // 在缓存背景（此处为天空/洞穴远景）之后、背景墙与瓦片之前，以 `Opacity * 1f`
        // 不透明绘制（`LiquidRenderer.DrawNormalLiquids`，bg:true 不乘 DEFAULT_OPACITY）。
        // 前景遍在实体之后以水 0.6 / 岩浆 0.95 再叠一次（Main.cs:58255 `bg: false`）。
        let anim = self.liquid_anim_frame();
        let waterfall_anim = self.liquid_waterfall_frame();
        let liquid_frames = prepare_liquid_frames(
            x0,
            y0,
            x1 - x0 + 1,
            y1 - y0 + 1,
            world.surface_level,
            |tx, ty| liquid_tile_at(world, tx, ty),
        );
        self.paint_liquid_pass(draw, &lmap, &liquid_frames, anim, waterfall_anim, true);
        // 背景墙整层先画。后面的实心块盖住同一格；平台、火把、家具不再挡住墙。
        // 原版墙：32×32 源格居中盖在格子上（四边各伸出半格），实心满格遮挡或全黑格不画。
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let wall = world.get_wall(tx, ty);
                if wall == WallId::NONE || tr_world::wall_occluded(world, tx, ty) {
                    continue;
                }
                // 原版 `WallDrawing.DrawOwnBlacks`：全黑墙格不画带透明边的贴图，
                // 直接铺满一格纯黑（`DrawBlackHelper`），避免墙贴图透明边漏出远景。
                let wall_light = lmap.sample(tx, ty);
                let sx = screen_of(tx as f32 * TILE, self.camera.x);
                let sy = screen_of(ty as f32 * TILE, self.camera.y);
                if wall_light.r <= 0.0 && wall_light.g <= 0.0 && wall_light.b <= 0.0 {
                    // 必须走纹理批：Spark 的纯色 quad 批先于纹理批绘制，不能用来盖住远景。
                    if let Some(white) = self.render.tile_atlas.white() {
                        draw.tex_rect(
                            white.tex,
                            Rect::new(sx, sy, tile_px, tile_px),
                            white.uv,
                            Color::rgba(0.0, 0.0, 0.0, 1.0),
                        );
                    }
                    continue;
                }
                // 灯全黑也必须画墙：原版未照亮的背景墙会挡住后面远景，不能把近景森林图层漏出来。
                if let Some(view) = self.render.tile_atlas.wall_framed(world, tx, ty) {
                    draw_lit_rect(
                        draw,
                        &lmap,
                        tx,
                        ty,
                        view.tex,
                        Rect::new(
                            sx - tile_px * 0.5,
                            sy - tile_px * 0.5,
                            tile_px * 2.0,
                            tile_px * 2.0,
                        ),
                        view.uv,
                        Color::rgb(1.0, 1.0, 1.0),
                        0.0,
                        0.0,
                        1.0,
                        1.0,
                    );
                }
            }
        }

        // 自然树在实心物块之前（背景层）：人走在树前，放置的方块盖在树冠前。
        self.render.tree_atlas.paint_behind_solids(
            draw,
            world,
            self.camera.x,
            self.camera.y,
            x0,
            y0,
            x1,
            y1,
            self.play.tree_wind_counter,
            self.render.sky_atlas.wind_current(),
            |tx, ty| shade(Color::rgb(1.0, 1.0, 1.0), lmap.sample(tx, ty)),
        );

        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let id = world.get(tx, ty);
                if id == BlockId::AIR {
                    continue;
                }
                if id.is_tree()
                    || id == BlockId::LEAF
                    || id == BlockId::WATER
                    || id == BlockId::LAVA
                    || (self.render.tree_atlas.ready() && crate::render::trees::hides_block(world, tx, ty))
                {
                    continue;
                }
                let light = lmap.sample(tx, ty);
                let sx = screen_of(tx as f32 * TILE, self.camera.x);
                let sy = screen_of(ty as f32 * TILE, self.camera.y);

                if let Some(view) = self.render.tile_atlas.block_framed(world, tx, ty) {
                    draw_block_tile(
                        draw,
                        &lmap,
                        &self.render.tile_atlas,
                        world,
                        tx,
                        ty,
                        id,
                        view,
                        sx,
                        sy,
                        tile_px,
                    );
                }

                if let Some(view) =
                    self.render.tile_atlas.crack_frame(world.damage_ratio(tx, ty), tx, ty)
                {
                    draw_lit_rect(
                        draw,
                        &lmap,
                        tx,
                        ty,
                        view.tex,
                        Rect::new(sx, sy, tile_px, tile_px),
                        view.uv,
                        Color::rgb(1.0, 1.0, 1.0),
                        0.0,
                        0.0,
                        1.0,
                        1.0,
                    );
                }
            }
        }


        // 原版 `Main.DrawItem`：按物品真实贴图尺寸、底部对齐碰撞盒、按所在格光照着色。
        for d in &world.drops {
            if let Some(icon) = self.render.icon_atlas.view(d.item) {
                let foot_x = d.x + 4.0;
                let foot_y = d.y + 10.0;
                let w = screen_len(icon.w);
                let h = screen_len(icon.h);
                let sx = screen_of(foot_x, self.camera.x) - w * 0.5;
                let sy = screen_of(foot_y, self.camera.y) - h;
                let tx = (foot_x / TILE).floor() as i32;
                let ty = ((foot_y - 1.0) / TILE).floor() as i32;
                let light = lmap.sample(tx, ty);
                draw.tex_rect(
                    icon.tex,
                    Rect::new(sx, sy, w, h),
                    icon.uv,
                    shade(Color::rgb(1.0, 1.0, 1.0), light),
                );
            }
        }

        let player_light = entity_light(
            &lmap,
            player.x + crate::player::HIT_W * 0.5,
            player.y + crate::player::HIT_H * 0.5,
        );
        player.draw(
            draw,
            self.camera.x,
            self.camera.y,
            &self.render.player_atlas,
            player_light,
        );
        crate::grapple::draw(
            player,
            draw,
            self.camera.x,
            self.camera.y,
            &self.render.grapple_atlas,
            &self.render.projectile_atlas,
            &lmap,
        );
        for npc in &self.play.town_npcs {
            let light = entity_light(&lmap, npc.x, npc.y + 21.0);
            npc.draw(
                draw,
                self.camera.x,
                self.camera.y,
                &self.render.npc_atlas,
                light,
            );
        }
        for e in &self.play.enemies {
            let light = entity_light(&lmap, e.x + e.kind.width() * 0.5, e.y + e.kind.height() * 0.5);
            e.draw(
                draw,
                self.camera.x,
                self.camera.y,
                self.render.npc_atlas.slime(),
                self.render.npc_atlas.zombie(),
                self.render.npc_atlas.demon_eye(),
                light,
            );
        }
        crate::weapon::draw_projectiles(
            &self.play.projectiles,
            draw,
            self.camera.x,
            self.camera.y,
            &self.render.projectile_atlas,
            &lmap,
        );
        crate::fx::draw_floaters(&self.play.damage_fx, draw, self.camera.x, self.camera.y);
        self.render.dust_atlas.draw_dust(
            draw,
            &self.play.dust_fx,
            self.camera.x,
            self.camera.y,
            &lmap,
        );

        // 原版 `Main.DoDraw` 前景液体层：在墙、实心物块、玩家/NPC/物品之后绘制
        // （Main.cs:58251–58265 `DrawLiquid(bg: false)`），乘 DEFAULT_OPACITY（水 0.6 / 岩浆 0.95），
        // 水中的玩家、藤蔓与非实心物块因此会被水色覆盖。帧列表已在上方背景遍之前准备。
        self.paint_liquid_pass(draw, &lmap, &liquid_frames, anim, waterfall_anim, false);
    }

    /// 绘制一遍液体：`background=true` 为原版 `bg: true` 的不透明背景遍，
    /// `false` 为乘 `DEFAULT_OPACITY` 的前景遍。
    #[allow(clippy::too_many_arguments)]
    fn paint_liquid_pass(
        &self,
        draw: &mut DrawList,
        lmap: &LightMap,
        liquid_frames: &[LiquidDraw],
        anim: u32,
        waterfall_anim: u32,
        background: bool,
    ) {
        let tile_px = screen_len(TILE);
        let px_per_src = tile_px / 16.0;
        for frame in liquid_frames {
            let lava = frame.liquid_type == 1;
            let Some((tex, sheet_w, sheet_h)) = self.render.tile_atlas.liquid_sheet(lava)
            else {
                continue;
            };
            let Some(uv) = liquid_frame_uv(
                frame.src_x,
                frame.src_y,
                frame.src_w,
                frame.src_h,
                frame.is_surface,
                anim,
                waterfall_anim,
                sheet_w,
                sheet_h,
            ) else {
                continue;
            };
            // 原版 LiquidRenderer.DrawNormalLiquids：背景遍 `Opacity * 1f`；
            // 前景遍乘 DEFAULT_OPACITY（水 0.6、岩浆 0.95）。
            let base_alpha = if background {
                1.0
            } else if lava {
                0.95
            } else {
                0.6
            };
            let alpha = (frame.opacity * base_alpha).clamp(0.0, 1.0);
            let sx = screen_of(frame.tx as f32 * TILE, self.camera.x)
                + frame.offset_x as f32 * px_per_src;
            let sy = screen_of(frame.ty as f32 * TILE, self.camera.y)
                + frame.offset_y as f32 * px_per_src;
            let dest = Rect::new(
                sx,
                sy,
                frame.src_w as f32 * px_per_src,
                frame.src_h as f32 * px_per_src,
            );
            let u0 = frame.offset_x as f32 / 16.0;
            let v0 = frame.offset_y as f32 / 16.0;
            let u1 = u0 + frame.src_w as f32 / 16.0;
            let v1 = v0 + frame.src_h as f32 / 16.0;
            // 水样式 0 主体底色（water_0.png 内部格中心像素 9,61,191）；按原版 sRGB 空间
            // 乘法反解线性顶点色，保证深水逐格变暗不被 gamma 压平。
            let water_base_srgb = if lava {
                None
            } else {
                Some([9.0 / 255.0, 61.0 / 255.0, 191.0 / 255.0])
            };
            draw_lit_rect_inner(
                draw,
                lmap,
                frame.tx,
                frame.ty,
                tex,
                dest,
                uv,
                Color::rgba(1.0, 1.0, 1.0, alpha),
                u0,
                v0,
                u1,
                v1,
                water_base_srgb,
            );
        }
    }
    /// 标题屏前景世界：按原版 `Main.DrawMenu` 的 `screenPosition.X += MenuXMovement` 横向滚动，
    /// 地表对齐屏幕底部并绘制真实瓦片与前景树（不使用任何程序化色块或假树）。
    pub(crate) fn draw_title_world(&self, draw: &mut DrawList) {
        let Some(world) = self.title_world.as_ref() else {
            return;
        };
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        let tile_px = screen_len(TILE);
        let view_w = view_extent(sw);
        let view_h = view_extent(sh);
        let world_px = world.width() as f32 * TILE;
        // `cam_*` 是世界物理像素，`sw/sh` 是逻辑屏幕像素；必须先除以 DISPLAY_SCALE。
        let span = (world_px - view_w).max(TILE);
        // 世界较窄时在 [0, span] 内往返，避免长时间停在屏幕外；等价于原版无限右移的稳态。
        let step = (self.ui.title_t * 240.0).rem_euclid(span * 2.0);
        let cam_x = if step <= span { step } else { span * 2.0 - step };
        // 按画面中心所在列地表定位，而不是固定取整个世界中心；否则镜头横向漂移时
        // 遇到山坡会把整块地下剖面抬到屏幕中央（前景地表随机高低）。
        let center_tile = ((cam_x + view_w * 0.5) / TILE)
            .floor()
            .clamp(0.0, (world.width() - 1) as f32) as i32;
        let ground_y = world.surface_at(center_tile) as f32 * TILE;
        // 地表顶边抬到屏幕底部上方 2 格，露出草皮与树根。
        let cam_y = ground_y - view_h + 2.0 * TILE;
        let x0 = (cam_x / TILE).floor() as i32 - 1;
        let y0 = (cam_y / TILE).floor() as i32 - 1;
        let x1 = ((cam_x + view_w) / TILE).ceil() as i32 + 1;
        let y1 = ((cam_y + view_h) / TILE).ceil() as i32 + 1;
        // 白天满天空光，等价原版标题世界 dayTime=true、dayLight=1。
        let sky_amb = sky_ambient(1.0);
        let lmap = LightMap::build(world, x0, y0, x1, y1, sky_amb, 1.0);

        self.render.tree_atlas.paint_behind_solids(
            draw,
            world,
            cam_x,
            cam_y,
            x0,
            y0,
            x1,
            y1,
            self.ui.title_t * 0.25,
            self.render.sky_atlas.wind_current(),
            |tx, ty| shade(Color::rgb(1.0, 1.0, 1.0), lmap.sample(tx, ty)),
        );

        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let id = world.get(tx, ty);
                if id == BlockId::AIR {
                    continue;
                }
                if id.is_tree()
                    || id == BlockId::LEAF
                    || id == BlockId::WATER
                    || id == BlockId::LAVA
                    || (self.render.tree_atlas.ready() && crate::render::trees::hides_block(world, tx, ty))
                {
                    continue;
                }
                let sx = screen_of(tx as f32 * TILE, cam_x);
                let sy = screen_of(ty as f32 * TILE, cam_y);
                if let Some(view) = self.render.tile_atlas.block_framed(world, tx, ty) {
                    draw_block_tile(
                        draw,
                        &lmap,
                        &self.render.tile_atlas,
                        world,
                        tx,
                        ty,
                        id,
                        view,
                        sx,
                        sy,
                        tile_px,
                    );
                }
            }
        }
    }

    /// 动态液体帧：读取原版 `LiquidRenderer._animationFrame`（由 `play.rs` 按风速推进）。
    fn liquid_anim_frame(&self) -> u32 {
        (self.play.liquid_frame_state.floor() as i64).rem_euclid(16) as u32
    }

    /// 瀑布帧：读取原版 `LiquidRenderer._waterfallAnimationFrame`（0.5 帧/秒）。
    fn liquid_waterfall_frame(&self) -> u32 {
        (self.play.liquid_waterfall_state.floor() as i64).rem_euclid(16) as u32
    }}

/// 把世界一格转成原版 `LiquidRenderer` 需要的输入快照。
fn liquid_tile_at(world: &World, tx: i32, ty: i32) -> LiquidTile {
    let id = world.get(tx, ty);
    let (liquid, liquid_type) = if id == BlockId::WATER {
        let fill = world.liquid_level(tx, ty).fill_ratio().clamp(0.0, 1.0);
        ((fill * 255.0).round().clamp(0.0, 255.0) as u8, 0u8)
    } else if id == BlockId::LAVA {
        (255u8, 1u8)
    } else {
        (0u8, 0u8)
    };
    let (_slope, half) = world.shape(tx, ty);
    let is_solid = id.blocks_motion() && !id.is_platform() && id != BlockId::WATER && id != BlockId::LAVA;
    LiquidTile {
        liquid,
        liquid_type,
        is_solid,
        is_half_brick: is_solid && half,
        has_wall: world.get_wall(tx, ty) != WallId::NONE,
    }
}

    
