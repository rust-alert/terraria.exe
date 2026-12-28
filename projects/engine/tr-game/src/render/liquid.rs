//! 原版 `Terraria.GameContent.Liquid.LiquidRenderer` 的液体帧布局移植。
//!
//! 只负责“每一格液体该取 48×1360 图集的哪一块、偏移多少”，不依赖 GPU 或世界类型，
//! 由调用方把 [`LiquidTile`] 填进来，再把 [`LiquidDraw`] 画到屏幕。
//! 参考 `LiquidRenderer.InternalPrepareDraw` 与 `DrawNormalLiquids`。

/// 每格液体的输入快照。`liquid` 为 0..=255 液量，`liquid_type`：0 水、1 岩浆。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LiquidTile {
    pub liquid: u8,
    pub liquid_type: u8,
    pub is_solid: bool,
    pub is_half_brick: bool,
    pub has_wall: bool,
}

/// 原版 `LiquidDrawCache` 中真正影响绘制的一项。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LiquidDraw {
    pub tx: i32,
    pub ty: i32,
    /// 未加动画行偏移的源矩形（像素，相对 48×1360 图集）。
    pub src_x: i32,
    pub src_y: i32,
    pub src_w: i32,
    pub src_h: i32,
    /// 原版 `LiquidOffset`（16px 源格像素，左上为正）。
    pub offset_x: i32,
    pub offset_y: i32,
    /// 原版 `VisibleType`：0 水、1 岩浆。
    pub liquid_type: u8,
    /// 同一可见液体层内的衰减透明度（表面 1，瀑布向下递减）。
    pub opacity: f32,
    /// 原版 `IsSurfaceLiquid`：要求 `FrameOffset == (16, 0)` 且在地表以下 40 格内。
    pub is_surface: bool,
}

const WATERFALL_LENGTH: [i32; 4] = [10, 3, 2, 10];

#[derive(Debug, Clone, Copy, Default)]
struct Cache {
    liquid_level: f32,
    visible_liquid_level: f32,
    is_solid: bool,
    is_half_brick: bool,
    has_liquid: bool,
    has_visible_liquid: bool,
    has_wall: bool,
    liquid_type: u8,
    visible_type: u8,
    opacity: f32,
    left_wall: f32,
    right_wall: f32,
    bottom_wall: f32,
    top_wall: f32,
    visible_left_wall: f32,
    visible_right_wall: f32,
    visible_bottom_wall: f32,
    visible_top_wall: f32,
    frame_x: i32,
    frame_y: i32,
    has_left_edge: bool,
    has_top_edge: bool,
    has_right_edge: bool,
    has_bottom_edge: bool,
}

fn idx(x: i32, y: i32, h: i32) -> usize {
    (x * h + y) as usize
}

/// 对绘制矩形 `[draw_x0..draw_x0+draw_w) × [draw_y0..draw_y0+draw_h)` 按原版算法准备液体帧。
///
/// `tile_at(tx, ty)` 返回该格液体输入；调用方负责越界格按实心/无液体处理。
pub fn prepare_liquid_frames<F>(
    draw_x0: i32,
    draw_y0: i32,
    draw_w: i32,
    draw_h: i32,
    world_surface: i32,
    mut tile_at: F,
) -> Vec<LiquidDraw>
where
    F: FnMut(i32, i32) -> LiquidTile,
{
    if draw_w <= 0 || draw_h <= 0 {
        return Vec::new();
    }
    // 原版 rectangle = drawArea 外扩 2 格。
    let w = draw_w + 4;
    let h = draw_h + 4;
    let x0 = draw_x0 - 2;
    let y0 = draw_y0 - 2;
    let mut cells = vec![Cache::default(); (w * h) as usize];

    // 1) 读取每格液量/类型/实心/半砖/背景墙。
    for ix in 0..w {
        for iy in 0..h {
            let t = tile_at(x0 + ix, y0 + iy);
            let i = idx(ix, iy, h);
            let above_has_liquid = if iy > 0 {
                cells[idx(ix, iy - 1, h)].has_liquid
            } else {
                false
            };
            let is_half_brick = t.is_half_brick && above_has_liquid;
            let mut liquid_type = t.liquid_type;
            if is_half_brick && t.liquid == 0 {
                liquid_type = if iy > 0 {
                    cells[idx(ix, iy - 1, h)].liquid_type
                } else {
                    0
                };
            }
            cells[i] = Cache {
                liquid_level: t.liquid as f32 / 255.0,
                is_half_brick,
                is_solid: t.is_solid,
                has_liquid: t.liquid != 0,
                has_wall: t.has_wall,
                liquid_type,
                ..Cache::default()
            };
        }
    }

    // 2) 相邻液体渗入空格 / 半砖所在格的可见液面。
    for ix in 2..w - 2 {
        for iy in 2..h - 2 {
            let cur = cells[idx(ix, iy, h)];
            let above = cells[idx(ix, iy - 1, h)];
            let below = cells[idx(ix, iy + 1, h)];
            let left = cells[idx(ix - 1, iy, h)];
            let right = cells[idx(ix + 1, iy, h)];
            let mut level = 0.0f32;
            let mut liq_type = cur.liquid_type;
            if cur.is_half_brick && above.has_liquid {
                level = 1.0;
            } else if !cur.has_liquid {
                if above.has_liquid
                    && below.has_liquid
                    && above.liquid_type == below.liquid_type
                    && !above.is_solid
                    && !below.is_solid
                {
                    level = above.liquid_level + below.liquid_level;
                    liq_type = above.liquid_type;
                }
                if left.has_liquid
                    && right.has_liquid
                    && left.liquid_type == right.liquid_type
                    && !left.is_solid
                    && !right.is_solid
                {
                    level = level.max(left.liquid_level + right.liquid_level);
                    liq_type = left.liquid_type;
                }
                level *= 0.5;
            } else {
                level = cur.liquid_level;
            }
            let c = &mut cells[idx(ix, iy, h)];
            c.visible_liquid_level = level;
            c.has_visible_liquid = level != 0.0;
            if !cur.has_liquid {
                c.liquid_type = liq_type;
            }
        }
    }

    // 3) 下落水柱视觉延展：从每个可见液面往下逐格衰减复制 10/3/2/10 格。
    for ix in 0..w {
        for iy in 0..h {
            let cur = cells[idx(ix, iy, h)];
            if cur.has_visible_liquid && (!cur.is_solid || cur.is_half_brick) {
                let ty = cur.liquid_type.min(3) as usize;
                let fall_len = WATERFALL_LENGTH[ty].max(0) as i32;
                let step = 1.0 / (fall_len as f32 + 1.0);
                // 原版：可见液格自身透明度从 1 起算，瀑布向下的格子逐级衰减。
                cells[idx(ix, iy, h)].opacity = 1.0;
                cells[idx(ix, iy, h)].visible_type = cur.liquid_type;
                let mut opacity = 1.0f32;
                let limit = (h - iy).min(fall_len + 1);
                for n in 1..limit {
                    opacity -= step;
                    if cells[idx(ix, iy + n, h)].is_solid {
                        break;
                    }
                    let target = &mut cells[idx(ix, iy + n, h)];
                    let propagated = cur.visible_liquid_level * opacity;
                    if propagated > target.visible_liquid_level {
                        target.visible_liquid_level = propagated;
                    }
                    target.opacity = opacity;
                    target.visible_type = cur.liquid_type;
                }
            }
            let c = &mut cells[idx(ix, iy, h)];
            if c.is_solid && !c.is_half_brick {
                c.visible_liquid_level = 1.0;
                c.has_visible_liquid = false;
            } else {
                c.has_visible_liquid = c.visible_liquid_level != 0.0;
            }
        }
    }

    // 4) 四邻液体壁面与边标记 + 48×80 单元偏移。
    for ix in 2..w - 2 {
        for iy in 2..h - 2 {
            let i = idx(ix, iy, h);
            let cur = cells[i];
            if !cur.has_visible_liquid {
                let c = &mut cells[i];
                c.has_left_edge = false;
                c.has_top_edge = false;
                c.has_right_edge = false;
                c.has_bottom_edge = false;
                continue;
            }
            let above = cells[idx(ix, iy - 1, h)];
            let below = cells[idx(ix, iy + 1, h)];
            let left = cells[idx(ix - 1, iy, h)];
            let right = cells[idx(ix + 1, iy, h)];
            let mut left_wall = 0.0f32;
            let mut right_wall = 1.0f32;
            let mut top_wall = 0.0f32;
            let mut bottom_wall = 1.0f32;
            let visible_level = cur.visible_liquid_level;
            if !above.has_visible_liquid {
                top_wall += below.visible_liquid_level * (1.0 - visible_level);
            }
            if !below.has_visible_liquid && !below.is_solid && !below.is_half_brick {
                bottom_wall -= above.visible_liquid_level * (1.0 - visible_level);
            }
            if !left.has_visible_liquid && !left.is_solid && !left.is_half_brick {
                left_wall += right.visible_liquid_level * (1.0 - visible_level);
            }
            if !right.has_visible_liquid && !right.is_solid && !right.is_half_brick {
                right_wall -= left.visible_liquid_level * (1.0 - visible_level);
            }
            let has_top_edge = (!above.has_visible_liquid && !above.is_solid) || top_wall != 0.0;
            let has_bottom_edge =
                (!below.has_visible_liquid && !below.is_solid) || bottom_wall != 1.0;
            let has_left_edge =
                (!left.has_visible_liquid && !left.is_solid) || left_wall != 0.0;
            let has_right_edge =
                (!right.has_visible_liquid && !right.is_solid) || right_wall != 1.0;
            let mut frame_x = 0i32;
            let mut frame_y = 0i32;
            if !has_left_edge {
                if has_right_edge {
                    frame_x += 32;
                } else {
                    frame_x += 16;
                }
            }
            if has_left_edge && has_right_edge {
                frame_x = 16;
                frame_y += 32;
                if has_top_edge {
                    frame_y = 16;
                }
            } else if !has_top_edge {
                if !has_left_edge && !has_right_edge {
                    frame_y += 48;
                } else {
                    frame_y += 16;
                }
            }
            let world_y = y0 + iy;
            if frame_y == 16
                && (has_left_edge ^ has_right_edge)
                && world_y.rem_euclid(2) == 0
            {
                frame_y += 16;
            }
            let c = &mut cells[i];
            c.left_wall = left_wall;
            c.right_wall = right_wall;
            c.bottom_wall = bottom_wall;
            c.top_wall = top_wall;
            c.has_top_edge = has_top_edge;
            c.has_bottom_edge = has_bottom_edge;
            c.has_left_edge = has_left_edge;
            c.has_right_edge = has_right_edge;
            c.frame_x = frame_x;
            c.frame_y = frame_y;
        }
    }

    // 5) 平滑相邻液体格共享的壁面。
    for ix in 2..w - 2 {
        for iy in 2..h - 2 {
            let i = idx(ix, iy, h);
            let cur = cells[i];
            if !cur.has_visible_liquid {
                continue;
            }
            let above = cells[idx(ix, iy - 1, h)];
            let below = cells[idx(ix, iy + 1, h)];
            let left = cells[idx(ix - 1, iy, h)];
            let right = cells[idx(ix + 1, iy, h)];
            let mut vl = cur.left_wall;
            let mut vr = cur.right_wall;
            let mut vt = cur.top_wall;
            let mut vb = cur.bottom_wall;
            if above.has_visible_liquid && below.has_visible_liquid {
                if cur.has_left_edge {
                    vl = (cur.left_wall * 2.0 + above.left_wall + below.left_wall) * 0.25;
                }
                if cur.has_right_edge {
                    vr = (cur.right_wall * 2.0 + above.right_wall + below.right_wall) * 0.25;
                }
            }
            if left.has_visible_liquid && right.has_visible_liquid {
                if cur.has_top_edge {
                    vt = (cur.top_wall * 2.0 + left.top_wall + right.top_wall) * 0.25;
                }
                if cur.has_bottom_edge {
                    vb = (cur.bottom_wall * 2.0 + left.bottom_wall + right.bottom_wall) * 0.25;
                }
            }
            let c = &mut cells[i];
            c.visible_left_wall = vl;
            c.visible_right_wall = vr;
            c.visible_top_wall = vt;
            c.visible_bottom_wall = vb;
        }
    }

    // 6) 原版对角/阶梯补丁。
    for ix in 2..w - 2 {
        for iy in 2..h - 2 {
            let i = idx(ix, iy, h);
            let cur = cells[i];
            if !cur.has_liquid {
                continue;
            }
            let above = cells[idx(ix, iy - 1, h)];
            let below = cells[idx(ix, iy + 1, h)];
            let left = cells[idx(ix - 1, iy, h)];
            let right = cells[idx(ix + 1, iy, h)];
            if cur.has_top_edge
                && !cur.has_bottom_edge
                && (cur.has_left_edge ^ cur.has_right_edge)
            {
                if cur.has_right_edge {
                    cells[i].visible_right_wall = below.visible_right_wall;
                    cells[i].visible_top_wall = left.visible_top_wall;
                } else {
                    cells[i].visible_left_wall = below.visible_left_wall;
                    cells[i].visible_top_wall = right.visible_top_wall;
                }
            } else if below.frame_x == 16 && below.frame_y == 32 {
                if cells[i].visible_left_wall > 0.5 {
                    cells[i].visible_left_wall = 0.0;
                    cells[i].frame_x = 0;
                    cells[i].frame_y = 0;
                } else if cells[i].visible_right_wall < 0.5 {
                    cells[i].visible_right_wall = 1.0;
                    cells[i].frame_x = 32;
                    cells[i].frame_y = 0;
                }
            }
        }
    }

    // 7) 原版内部角格偏移修正。
    for ix in 2..w - 2 {
        for iy in 2..h - 2 {
            let i = idx(ix, iy, h);
            let cur = cells[i];
            if !cur.has_liquid
                || cur.has_bottom_edge
                || cur.has_left_edge
                || cur.has_top_edge
                || cur.has_right_edge
            {
                continue;
            }
            let above = cells[idx(ix, iy - 1, h)];
            let left = cells[idx(ix - 1, iy, h)];
            let right = cells[idx(ix + 1, iy, h)];
            if left.has_top_edge && above.has_left_edge {
                let fx = (16.0 - above.visible_left_wall * 16.0) as i32;
                let fy = (16.0 - left.visible_top_wall * 16.0) as i32;
                cells[i].frame_x = fx.max(4) - 4;
                cells[i].frame_y = 48 + fy.max(4) - 4;
                cells[i].visible_left_wall = 0.0;
                cells[i].visible_top_wall = 0.0;
                cells[i].visible_right_wall = 1.0;
                cells[i].visible_bottom_wall = 1.0;
            } else if right.has_top_edge && above.has_right_edge {
                let fx = (above.visible_right_wall * 16.0) as i32;
                let fy = (16.0 - right.visible_top_wall * 16.0) as i32;
                cells[i].frame_x = 32 - (fx - 4).min(16);
                cells[i].frame_y = 48 + fy.max(4) - 4;
                cells[i].visible_left_wall = 0.0;
                cells[i].visible_top_wall = 0.0;
                cells[i].visible_right_wall = 1.0;
                cells[i].visible_bottom_wall = 1.0;
            }
        }
    }

    // 8) 输出绘制矩形。
    let mut out = Vec::new();
    for ix in 2..w - 2 {
        for iy in 2..h - 2 {
            let cur = cells[idx(ix, iy, h)];
            if !cur.has_visible_liquid {
                continue;
            }
            let left = cur.visible_left_wall.min(0.75);
            let right = cur.visible_right_wall.max(0.25);
            let top = cur.visible_top_wall.min(0.75);
            let mut bottom = cur.visible_bottom_wall.max(0.25);
            if cur.is_half_brick && cur.is_solid && bottom > 0.5 {
                bottom = 0.5;
            }
            let is_visible = cur.has_wall
                || !cur.is_half_brick
                || !cur.has_liquid
                || cur.liquid_level >= 1.0;
            if !is_visible {
                continue;
            }
            let src_x = (16.0 - right * 16.0) as i32 + cur.frame_x;
            let src_y = (16.0 - bottom * 16.0) as i32 + cur.frame_y;
            let src_w = ((right - left) * 16.0).ceil() as i32;
            let src_h = ((bottom - top) * 16.0).ceil() as i32;
            if src_w <= 0 || src_h <= 0 {
                continue;
            }
            let tx = x0 + ix;
            let ty = y0 + iy;
            out.push(LiquidDraw {
                tx,
                ty,
                src_x,
                src_y,
                src_w,
                src_h,
                offset_x: (left * 16.0).floor() as i32,
                offset_y: (top * 16.0).floor() as i32,
                liquid_type: cur.visible_type,
                opacity: cur.opacity,
                is_surface: cur.frame_x == 16
                    && cur.frame_y == 0
                    && (ty as f32) > (world_surface as f32 - 40.0),
            });
        }
    }
    out
}


/// 原版 `LiquidRenderer.Update`：按 `Main.windSpeedCurrent` 推进动态水帧与瀑布帧。
///
/// `rate = wind*25 ± 6`（非负加 6、负减 6），`frame_state` 负值补 16 后对 16 取模；
/// `waterfall_state` 以每秒 0.5 帧推进。返回 `(_animationFrame, _waterfallAnimationFrame)`。
pub fn advance_liquid_animation(
    frame_state: &mut f32,
    waterfall_state: &mut f32,
    wind_current: f32,
    dt: f32,
) -> (u32, u32) {
    let mut rate = wind_current * 25.0;
    rate = if rate < 0.0 { rate - 6.0 } else { rate + 6.0 };
    *frame_state += rate * dt;
    *waterfall_state += 0.5 * dt;
    if *frame_state < 0.0 {
        *frame_state += 16.0;
    }
    *frame_state %= 16.0;
    *waterfall_state %= 16.0;
    (
        (*frame_state).floor() as u32 % 16,
        (*waterfall_state).floor() as u32 % 16,
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn liquid_animation_follows_vanilla_wind_rates_and_wrap() {
        let (mut f, mut w) = (0.0f32, 0.0f32);
        let (a, wa) = advance_liquid_animation(&mut f, &mut w, 0.0, 0.5);
        assert_eq!((a, wa), (3, 0));
        assert!((f - 3.0).abs() < 1e-4 && (w - 0.25).abs() < 1e-4);
        // 负风：rate = -0.4*25 - 6 = -16，0.1s 后 -1.6 补 16 → 14.4 → 帧 14。
        let (mut f2, mut w2) = (0.0f32, 0.0f32);
        let (a2, _) = advance_liquid_animation(&mut f2, &mut w2, -0.4, 0.1);
        assert_eq!(a2, 14);
        // 瀑布 0.5 帧/秒：2s 后恰好 1 帧。
        let (mut f3, mut w3) = (0.0f32, 0.0f32);
        let (_, wa3) = advance_liquid_animation(&mut f3, &mut w3, 0.0, 2.0);
        assert_eq!(wa3, 1);
        // 循环回到 16 以内。
        let (mut f4, mut w4) = (15.0f32, 15.0f32);
        let (a4, wa4) = advance_liquid_animation(&mut f4, &mut w4, 0.0, 0.5);
        assert_eq!((a4, wa4), (2, 15));
    }

    use super::*;

    fn water_cell() -> LiquidTile {
        LiquidTile {
            liquid: 255,
            liquid_type: 0,
            is_solid: false,
            is_half_brick: false,
            has_wall: true,
        }
    }

    fn air_cell() -> LiquidTile {
        LiquidTile {
            liquid: 0,
            liquid_type: 0,
            is_solid: false,
            is_half_brick: false,
            has_wall: false,
        }
    }

    #[test]
    fn full_water_body_uses_center_bottom_sheet_cell() {
        // 5×5 全水，中心格应当取 48×80 单元的中间列、48px 行，且不是表面帧。
        let frames = prepare_liquid_frames(0, 0, 5, 5, 20, |_, _| water_cell());
        let center = frames
            .iter()
            .find(|d| d.tx == 2 && d.ty == 2)
            .expect("center water draw");
        assert_eq!((center.src_x, center.src_y, center.src_w, center.src_h), (16, 48, 16, 16));
        assert!(!center.is_surface);
        assert_eq!((center.offset_x, center.offset_y), (0, 0));
        assert!((center.opacity - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn exposed_top_water_uses_surface_marker_and_sheet_row() {
        // 中间一行水，上方空气，左右相连，下方水相连。
        let frames = prepare_liquid_frames(0, 0, 5, 5, 20, |x, y| {
            if y == 2 && (1..=3).contains(&x) {
                water_cell()
            } else if y == 3 && (1..=3).contains(&x) {
                water_cell()
            } else {
                air_cell()
            }
        });
        let top = frames
            .iter()
            .find(|d| d.tx == 2 && d.ty == 2)
            .expect("surface water draw");
        assert_eq!((top.src_x, top.src_y), (16, 0));
        assert!(top.is_surface);
    }

    #[test]
    fn waterfall_extends_below_exposed_liquid_with_fade() {
        // 单格水悬空，往下应出现衰减的瀑布绘制项。
        let frames = prepare_liquid_frames(0, 0, 5, 5, 20, |x, y| {
            if x == 2 && y == 2 {
                water_cell()
            } else {
                air_cell()
            }
        });
        let top = frames.iter().find(|d| d.tx == 2 && d.ty == 2).expect("top");
        let below = frames
            .iter()
            .find(|d| d.tx == 2 && d.ty == 3)
            .expect("waterfall cell below");
        assert!(below.opacity < top.opacity);
        assert!(below.opacity > 0.0);
    }

    #[test]
    fn solid_cells_do_not_emit_draw_items() {
        let solid = LiquidTile {
            liquid: 0,
            liquid_type: 0,
            is_solid: true,
            is_half_brick: false,
            has_wall: true,
        };
        let frames = prepare_liquid_frames(0, 0, 4, 4, 20, |_, _| solid);
        assert!(frames.is_empty());
    }
}