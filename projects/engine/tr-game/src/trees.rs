//! 自然树：权威格是不挡移动的 `TREE` 树干；树冠与侧枝是特殊绘制。
//!
//! 绘制落在实心物块之前（背景物）。不使用假 `LEAF` 格，也不用整图遮盖错误逻辑块。
//! 树干帧由本模块 stamp；地形 framing 不得清掉这些帧。

use spark_core::{Color, Rect};
use spark_renderer::{DrawList, TextureId};
use tr_core::BlockId;

use crate::fx::DustParticle;
use crate::tile_frame::CELL;
use crate::world::{TILE, World, screen_len, screen_of};

/// 树图集帧步长（`Tiles_5`）：16 画面 + 6 间距。
const TREE_STRIDE: u32 = 22;
/// `Tree_Tops_0`：三帧，步长 82，可画 80。
const TOP_STRIDE: u32 = 82;
const TOP_CELL: u32 = 80;
const TOP_SHEET_W: f32 = 246.0;
const TOP_SHEET_H: f32 = 82.0;
/// `Tree_Branches_0`：左右两列、三行，步长 42，可画 40。
const BRANCH_STRIDE: u32 = 42;
const BRANCH_CELL: u32 = 40;
const BRANCH_SHEET_W: f32 = 84.0;
const BRANCH_SHEET_H: f32 = 126.0;

struct Sheet {
    tex: TextureId,
    w: u32,
    h: u32,
}

/// 已上传的森林树部件。
#[derive(Default)]
pub struct TreeAtlas {
    /// `Tiles_5`：树干格。
    trunks: Option<Sheet>,
    tops: Option<Sheet>,
    branches: Option<Sheet>,
    ready: bool,
}

impl TreeAtlas {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ready(&self) -> bool {
        self.trunks.is_some() || self.tops.is_some()
    }

    pub fn ensure(&mut self, draw: &mut DrawList, install: Option<&std::path::Path>) {
        if self.ready {
            return;
        }
        self.ready = true;
        let Some(root) = install else {
            return;
        };
        let images = root.join("Content").join("Images");
        self.trunks = upload(draw, &images.join("Tiles_5.xnb"));
        self.tops = upload(draw, &images.join("Tree_Tops_0.xnb"));
        self.branches = upload(draw, &images.join("Tree_Branches_0.xnb"));
        tracing::info!(
            trunks = self.trunks.is_some(),
            tops = self.tops.is_some(),
            branches = self.branches.is_some(),
            "森林树贴图已上传"
        );
    }

    /// 画在实心物块之前：树干 → 侧枝 → 树冠。`wind_t` 驱动摇晃相位。
    pub fn paint_behind_solids<F>(
        &self,
        draw: &mut DrawList,
        world: &World,
        cam_x: f32,
        cam_y: f32,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        wind_t: f32,
        tint_at: F,
    ) where
        F: Fn(i32, i32) -> Color,
    {
        let x_lo = x0 - 6;
        let x_hi = x1 + 6;
        for tx in x_lo..=x_hi {
            let Some(trunk) = trunk_at(world, tx) else {
                continue;
            };
            if trunk.soil < y0 - 2 || trunk.top > y1 + 6 {
                continue;
            }
            let tint = tint_at(tx, trunk.top);
            let top_style = world
                .frame(tx, trunk.top)
                .map(|(fx, _)| (fx.max(0) as u32) / TREE_STRIDE)
                .unwrap_or(0)
                % 3;
            let sway = wind_sway(wind_t, tx, trunk.top);

            for y in trunk.top..trunk.soil {
                if y < y0 - 1 || y > y1 + 1 {
                    continue;
                }
                let Some((fx, fy)) = world.frame(tx, y) else {
                    continue;
                };
                let (fu, fv, branch) = unpack_frame(fx, fy);
                // 树干随高度略偏，树冠摇得更明显。
                let lean = sway * ((trunk.soil - y) as f32 / (trunk.soil - trunk.top).max(1) as f32);
                paint_trunk_cell(
                    draw,
                    self.trunks.as_ref(),
                    self.tops.as_ref(),
                    fu,
                    fv,
                    tx,
                    y,
                    cam_x,
                    cam_y,
                    lean,
                    tint,
                );
                if let (Some(branches), Some((side, row))) = (&self.branches, branch) {
                    paint_branch(
                        draw,
                        branches,
                        side,
                        row,
                        tx,
                        y,
                        cam_x,
                        cam_y,
                        sway * 1.15,
                        tint,
                    );
                }
            }

            if let Some(tops) = &self.tops {
                paint_top(
                    draw,
                    tops,
                    top_style,
                    tx,
                    trunk.top,
                    cam_x,
                    cam_y,
                    sway * 1.35,
                    tint,
                );
            }
        }
    }
}

fn upload(draw: &mut DrawList, path: &std::path::Path) -> Option<Sheet> {
    if !path.is_file() {
        tracing::warn!(path = %path.display(), "缺少树贴图");
        return None;
    }
    let tex = crate::xnb::decode_texture_file(path).ok()?;
    if tex.width == 0 || tex.height == 0 {
        return None;
    }
    match draw.create_texture(tex.width, tex.height, tex.rgba) {
        Ok(id) => Some(Sheet {
            tex: id,
            w: tex.width,
            h: tex.height,
        }),
        Err(e) => {
            tracing::warn!(?e, "树贴图上传失败");
            None
        }
    }
}

/// 自然树干格由本模块绘制时，跳过通用方块通道。
pub fn hides_block(world: &World, tx: i32, ty: i32) -> bool {
    world.get(tx, ty).is_tree() && trunk_at(world, tx).is_some()
}

struct Trunk {
    top: i32,
    soil: i32,
}

fn trunk_at(world: &World, tx: i32) -> Option<Trunk> {
    if !world.x_in_bounds(tx) {
        return None;
    }
    // 从地表往上找连续 `TREE`，不依赖生成时的噪声地表函数是否仍准确。
    let mut y = 0;
    let mut found_soil = None;
    while y < world.height() {
        let id = world.get(tx, y);
        if matches!(
            id,
            BlockId::GRASS | BlockId::DIRT | BlockId::SNOW | BlockId::SAND | BlockId::STONE
        ) {
            // 可能的土壤：上方若是树干则确认。
            if y > 0 && world.get(tx, y - 1).is_tree() {
                found_soil = Some(y);
                break;
            }
        }
        y += 1;
    }
    let soil = found_soil.or_else(|| {
        let s = world.surface_at(tx);
        if world.get(tx, s - 1).is_tree() {
            Some(s)
        } else {
            None
        }
    })?;
    if !world.get(tx, soil - 1).is_tree() {
        return None;
    }
    let mut top = soil - 1;
    while top > 1 && world.get(tx, top - 1).is_tree() {
        top -= 1;
    }
    Some(Trunk { top, soil })
}

/// 给世界上每一列自然树写入帧。绘制只读这些值。
pub fn stamp_frames(world: &mut World) {
    for x in 0..world.width() {
        stamp_column(world, x);
    }
}

/// 给一列树写入 `frame_x` / `frame_y`。没有树则跳过。
pub fn stamp_column(world: &mut World, tx: i32) {
    let Some(trunk) = trunk_at(world, tx) else {
        return;
    };
    // `.wld` 已带 frameImportant 树帧时禁止覆盖，否则树冠/侧枝会错成自制编码。
    if world.type_frame_important(BlockId::TREES) {
        if world.frame(tx, trunk.top).is_some() {
            return;
        }
    }
    // 树冠三变体 + 树干列，用种子打散，避免列间距整齐时全长一样。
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

/// 风摆水平位移（世界像素）。每棵树相位不同。
fn wind_sway(wind_t: f32, tx: i32, top: i32) -> f32 {
    let phase = wind_t * 1.15 + tx as f32 * 0.37 + top as f32 * 0.11;
    let gust = (wind_t * 0.31 + tx as f32 * 0.09).sin() * 0.35 + 0.65;
    phase.sin() * TILE * 0.22 * gust
}

/// `frame_y` 第 8 位表示这格带侧枝。
const BRANCH_BIT: i16 = 256;

fn unpack_frame(fx: i16, fy: i16) -> (u32, u32, Option<(u32, u32)>) {
    let fu = fx.max(0) as u32;
    let fv = (fy & 255) as u32;
    if fy & BRANCH_BIT == 0 {
        return (fu, fv, None);
    }
    let side = ((fy >> 9) & 1) as u32;
    let row = ((fy >> 10) & 3) as u32;
    (fu, fv, Some((side, row)))
}

fn paint_trunk_cell(
    draw: &mut DrawList,
    trunks: Option<&Sheet>,
    tops_fallback: Option<&Sheet>,
    fu: u32,
    fv: u32,
    tx: i32,
    ty: i32,
    cam_x: f32,
    cam_y: f32,
    sway_x: f32,
    tint: Color,
) {
    let sx = screen_of(tx as f32 * TILE, cam_x) + screen_len(sway_x);
    let sy = screen_of(ty as f32 * TILE, cam_y);
    let tile_px = screen_len(TILE);

    if let Some(sheet) = trunks {
        let uv = cell_uv(sheet, fu, fv);
        draw.tex_rect(sheet.tex, Rect::new(sx, sy, tile_px, tile_px), uv, tint);
        return;
    }

    // 无 `Tiles_5` 时：从树冠图裁树皮，宽度收窄，仍画在背景层。
    if let Some(sheet) = tops_fallback {
        let style = fu / TREE_STRIDE;
        let x = style * TOP_STRIDE + 32;
        let y = 64u32;
        let uv = Rect::new(
            x as f32 / sheet.w.max(1) as f32,
            y as f32 / sheet.h.max(1) as f32,
            16.0 / sheet.w.max(1) as f32,
            16.0 / sheet.h.max(1) as f32,
        );
        let w = screen_len(TILE * 0.55);
        let x0 = sx + (tile_px - w) * 0.5;
        draw.tex_rect(sheet.tex, Rect::new(x0, sy, w, tile_px), uv, tint);
        return;
    }

    let w = tile_px * 0.45;
    draw.fill_rect(
        Rect::new(sx + (tile_px - w) * 0.5, sy, w, tile_px),
        Color::rgba(tint.r * 0.55, tint.g * 0.35, tint.b * 0.18, tint.a),
    );
}

fn cell_uv(sheet: &Sheet, px: u32, py: u32) -> Rect {
    Rect::new(
        px as f32 / sheet.w.max(1) as f32,
        py as f32 / sheet.h.max(1) as f32,
        CELL as f32 / sheet.w.max(1) as f32,
        CELL as f32 / sheet.h.max(1) as f32,
    )
}

fn paint_top(
    draw: &mut DrawList,
    sheet: &Sheet,
    frame: u32,
    tx: i32,
    top: i32,
    cam_x: f32,
    cam_y: f32,
    sway_x: f32,
    tint: Color,
) {
    let u = (frame * TOP_STRIDE) as f32 / TOP_SHEET_W;
    let uv = Rect::new(
        u,
        0.0,
        TOP_CELL as f32 / TOP_SHEET_W,
        TOP_CELL as f32 / TOP_SHEET_H,
    );
    let sprite = screen_len(TILE * (TOP_CELL as f32 / 16.0));
    let foot_x = screen_of(tx as f32 * TILE + TILE * 0.5, cam_x) + screen_len(sway_x);
    let foot_y = screen_of((top as f32 + 1.0) * TILE, cam_y);
    draw.tex_rect(
        sheet.tex,
        Rect::new(foot_x - sprite * 0.5, foot_y - sprite, sprite, sprite),
        uv,
        tint,
    );
}

fn paint_branch(
    draw: &mut DrawList,
    sheet: &Sheet,
    side: u32,
    row: u32,
    tx: i32,
    ty: i32,
    cam_x: f32,
    cam_y: f32,
    sway_x: f32,
    tint: Color,
) {
    let u = (side * BRANCH_STRIDE) as f32 / BRANCH_SHEET_W;
    let v = (row * BRANCH_STRIDE) as f32 / BRANCH_SHEET_H;
    let uv = Rect::new(
        u,
        v,
        BRANCH_CELL as f32 / BRANCH_SHEET_W,
        BRANCH_CELL as f32 / BRANCH_SHEET_H,
    );
    let sprite = screen_len(TILE * (BRANCH_CELL as f32 / 16.0));
    let tile_x = screen_of(tx as f32 * TILE, cam_x) + screen_len(sway_x);
    let tile_y = screen_of(ty as f32 * TILE, cam_y);
    let tile_px = screen_len(TILE);
    let x = if side == 0 {
        tile_x + tile_px - sprite
    } else {
        tile_x
    };
    let y = tile_y + (tile_px - sprite) * 0.5;
    draw.tex_rect(sheet.tex, Rect::new(x, y, sprite, sprite), uv, tint);
}

/// 视野内树冠偶发落叶。`dt` 控制发射率。
pub fn emit_falling_leaves(
    world: &World,
    dust: &mut Vec<DustParticle>,
    cam_x: f32,
    cam_y: f32,
    view_w: f32,
    view_h: f32,
    wind_t: f32,
    dt: f32,
) {
    let x0 = (cam_x / TILE).floor() as i32 - 2;
    let x1 = ((cam_x + view_w) / TILE).ceil() as i32 + 2;
    let y0 = (cam_y / TILE).floor() as i32 - 2;
    let y1 = ((cam_y + view_h) / TILE).ceil() as i32 + 2;
    // 约每秒每棵树 0.35 片，按列相位打散。
    let chance = (0.35 * dt).clamp(0.0, 0.2);
    for tx in x0..=x1 {
        let Some(trunk) = trunk_at(world, tx) else {
            continue;
        };
        if trunk.top < y0 - 4 || trunk.top > y1 + 2 {
            continue;
        }
        let phase = (wind_t * 2.7 + tx as f32 * 1.13).fract();
        if phase > chance {
            continue;
        }
        let sway = wind_sway(wind_t, tx, trunk.top);
        let ox = (tx as f32 + 0.5) * TILE + sway + (phase - 0.5) * TILE * 2.5;
        let oy = trunk.top as f32 * TILE + TILE * 0.2;
        dust.push(DustParticle {
            x: ox,
            y: oy,
            vx: sway * 4.0 + (phase - 0.5) * 18.0,
            vy: 8.0 + phase * 12.0,
            ttl: 1.6 + phase,
            max_ttl: 1.6 + phase,
            size: 2.2 + phase * 1.6,
            tint: 3,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;

    #[test]
    fn tree_frames_survive_terrain_stamp() {
        crate::content_boot::register_play_content();
        let mut world = World::generate(7);
        let mut before = 0;
        for x in 0..crate::world::WORLD_W {
            if let Some(t) = trunk_at(&world, x) {
                for y in t.top..t.soil {
                    assert!(world.frame(x, y).is_some(), "生成后树干应有帧");
                    before += 1;
                }
            }
        }
        assert!(before > 0, "世界应有树");
        crate::tile_frame::stamp_terrain_all(&mut world);
        let mut after = 0;
        let mut styles = [0u32; 3];
        for x in 0..crate::world::WORLD_W {
            if let Some(t) = trunk_at(&world, x) {
                for y in t.top..t.soil {
                    let (fx, _) = world.frame(x, y).expect("地形 stamp 后树帧仍在");
                    after += 1;
                    if y == t.top {
                        styles[((fx.max(0) as u32) / TREE_STRIDE % 3) as usize] += 1;
                    }
                }
            }
        }
        assert_eq!(before, after);
        assert!(
            styles.iter().filter(|&&n| n > 0).count() >= 2,
            "树冠样式应有多种，得到 {styles:?}"
        );
    }
}
