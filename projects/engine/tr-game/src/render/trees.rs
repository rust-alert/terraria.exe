//! 自然树：权威格是不挡移动的 `TREE` 树干；树冠与侧枝是特殊绘制。
//!
//! 绘制落在实心物块之前（背景物）。不使用假 `LEAF` 格，也不用整图遮盖错误逻辑块。
//! 树干帧由本模块 stamp；地形 framing 不得清掉这些帧。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use tr_assets::content_boot::ContentAssets;
use spark_types::{Color, Rect};
use spark_renderer::{DrawList, TextureId};
use tr_types::BlockId;

use crate::fx::DustParticle;
use tr_world::{TILE, World, screen_len, screen_of};

/// 原版普通树干（type 5）实际采样宽高：`Tiles_5` 的 `frameX/frameY` 刻度是 22，
/// 但源矩形只取 `20×20`。
const TRUNK_SRC: u32 = 20;
/// `Tree_Tops_0`：三帧，步长 82，可画 80。
const TOP_STRIDE: u32 = 82;
const TOP_CELL: u32 = 80;
const TOP_SHEET_W: f32 = 246.0;
const TOP_SHEET_H: f32 = 82.0;
/// `Tree_Branches_0`：两列（左枝/右枝）、三行，步长 42，可画 40。
const BRANCH_STRIDE: u32 = 42;
const BRANCH_CELL: u32 = 40;
const BRANCH_SHEET_W: f32 = 84.0;
const BRANCH_SHEET_H: f32 = 126.0;
/// 树冠/侧枝特殊帧的起始 `frameY`（原版 `GetTreeFrame` 的 198/220/242）。
const FOLIAGE_FRAME_Y: i16 = 198;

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
    /// `Tree_Tops_0`：树冠。
    tops: Option<Sheet>,
    /// `Tree_Branches_0`：侧枝。
    branches: Option<Sheet>,
    ready: bool,
}

impl TreeAtlas {
    pub fn new() -> Self {
        Self::default()
    }

    /// 交还树干/树冠/侧枝纹理并清空装载状态。
    pub fn release(&mut self, draw: &mut DrawList) {
        for sheet in [self.trunks.take(), self.tops.take(), self.branches.take()]
            .into_iter()
            .flatten()
        {
            draw.release_texture(sheet.tex);
        }
        self.ready = false;
    }

    pub fn ready(&self) -> bool {
        self.trunks.is_some() || self.tops.is_some()
    }

    pub fn ensure(&mut self, draw: &mut DrawList, assets: &ContentAssets) {
        if self.ready {
            return;
        }
        self.ready = true;
        let Some(root) = assets.install_root.as_deref() else {
            return;
        };
        let images = root.join("Content").join("Images");
        self.trunks = upload(draw, assets, &images.join("Tiles_5.xnb"));
        self.tops = upload(draw, assets, &images.join("Tree_Tops_0.xnb"));
        self.branches = upload(draw, assets, &images.join("Tree_Branches_0.xnb"));
        tracing::info!(
            trunks = self.trunks.is_some(),
            tops = self.tops.is_some(),
            branches = self.branches.is_some(),
            "森林树贴图已上传"
        );
    }

    /// 画在实心物块之前：按 `.wld` / 世界帧直读 `Tiles_5`（22px 格），
    /// 并在原版特殊帧位置叠加 `Tree_Tops_0` / `Tree_Branches_0`。
    #[allow(clippy::too_many_arguments)]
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
        tree_wind_counter: f32,
        wind: f32,
        tint_at: F,
    ) where
        F: Fn(i32, i32) -> Color,
    {
        for tx in x0 - 2..=x1 + 2 {
            if !world.x_in_bounds(tx) {
                continue;
            }
            let surface_y = world.surface_at(tx);
            for ty in y0 - 2..=y1 + 2 {
                if !world.get(tx, ty).is_tree() {
                    continue;
                }
                // 帧是权威数据：缺失或越界时跳过，不猜首格。
                let Some((fx, fy)) = world.frame(tx, ty) else {
                    continue;
                };
                if fx < 0 || fy < 0 {
                    continue;
                }
                let tint = tint_at(tx, ty);
                match tree_cell_kind(fx, fy) {
                    TreeCellKind::Trunk => {
                        if let Some(trunks) = &self.trunks {
                            paint_trunk_cell_22(
                                draw,
                                trunks,
                                fx as u32,
                                fy as u32,
                                tx,
                                ty,
                                cam_x,
                                cam_y,
                                tint,
                            );
                        }
                    }
                    TreeCellKind::Top(frame) => {
                        let cycle = wind_cycle(tx, ty, tree_wind_counter, wind, surface_y);
                        if let Some(tops) = &self.tops {
                            // 原版 `DrawTrees` frameX=22：位置偏移 `(cycle*2, |cycle|*2)`，旋转 `cycle*0.08`。
                            paint_top(draw, tops, frame, tx, ty, cam_x, cam_y, cycle, tint);
                        }
                    }
                    TreeCellKind::Branch { is_left, frame } => {
                        let cycle = wind_cycle(tx, ty, tree_wind_counter, wind, surface_y);
                        if let Some(branches) = &self.branches {
                            paint_branch(
                                draw, branches, is_left, frame, tx, ty, cam_x, cam_y, cycle,
                                tint,
                            );
                        }
                    }
                    TreeCellKind::None => {}
                }
            }
        }
    }
}

fn upload(draw: &mut DrawList, assets: &ContentAssets, path: &std::path::Path) -> Option<Sheet> {
    if !path.is_file() {
        tracing::warn!(path = %path.display(), "缺少树贴图");
        return None;
    }
    let tex = assets.decode_xnb(path).ok()?;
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

/// 原版 `TileDrawing.DrawTrees` 的树格帧分派：
/// 普通格走 `Tiles_5`；`frameY >= 198 && frameX >= 22` 是独立树冠/侧枝贴图，
/// 绝不能再采样 `Tiles_5` 的无效区域。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TreeCellKind {
    Trunk,
    Top(u32),
    Branch { is_left: bool, frame: u32 },
    None,
}

fn tree_cell_kind(fx: i16, fy: i16) -> TreeCellKind {
    if fy < FOLIAGE_FRAME_Y || fx < 22 {
        return TreeCellKind::Trunk;
    }
    let frame = ((fy - FOLIAGE_FRAME_Y) / 22) as u32;
    let aligned = (fy - FOLIAGE_FRAME_Y) % 22 == 0 && frame < 3;
    match (fx, aligned) {
        (22, true) => TreeCellKind::Top(frame),
        (44, true) => TreeCellKind::Branch {
            is_left: true,
            frame,
        },
        (66, true) => TreeCellKind::Branch {
            is_left: false,
            frame,
        },
        _ => TreeCellKind::None,
    }
}

/// 自然树干格由本模块绘制时，跳过通用方块通道。
pub fn hides_block(world: &World, tx: i32, ty: i32) -> bool {
    world.get(tx, ty).is_tree()
}

struct Trunk {
    top: i32,
    soil: i32,
}

fn trunk_at(world: &World, tx: i32) -> Option<Trunk> {
    if !world.x_in_bounds(tx) {
        return None;
    }
    for y in 0..world.height() {
        if world.get(tx, y).is_tree() && !world.get(tx, y - 1).is_tree() {
            let top = y;
            let mut soil = y;
            while soil < world.height() && world.get(tx, soil).is_tree() {
                soil += 1;
            }
            // 孤立单格是侧枝，不是独立树干。
            if soil - top < 2 {
                continue;
            }
            return Some(Trunk { top, soil });
        }
    }
    None
}

/// 原版 `TileDrawing.GetWindCycle(x, y, _treeWindCounter)`。
fn wind_cycle(x: i32, y: i32, counter: f32, wind: f32, surface_y: i32) -> f32 {
    if y >= surface_y {
        return 0.0;
    }
    let num = x as f32 * 0.5 + (y / 100) as f32 * 0.5;
    let sway = (counter * std::f32::consts::TAU + num).cos() * 0.5 + wind;
    let lerp = ((wind.abs() - 0.08) / (0.18 - 0.08)).clamp(0.0, 1.0);
    sway * lerp
}

/// `Tiles_5` 每格步长 22，但原版 `DrawTile` 对 type 5 只取 `20×20` 源矩形：
/// 目标 `(x*16 - 2, y*16)`，不把右侧/下侧的 2px 间隔采样进去，否则相邻树干格
/// 会出现重复边线/接缝。
fn paint_trunk_cell_22(
    draw: &mut DrawList,
    sheet: &Sheet,
    fx: u32,
    fy: u32,
    tx: i32,
    ty: i32,
    cam_x: f32,
    cam_y: f32,
    tint: Color,
) {
    let scale = screen_len(TILE) / 16.0;
    let box_px = TRUNK_SRC as f32 * scale;
    let sx = screen_of(tx as f32 * TILE, cam_x) - 2.0 * scale;
    let sy = screen_of(ty as f32 * TILE, cam_y);
    let uv = Rect::new(
        fx as f32 / sheet.w.max(1) as f32,
        fy as f32 / sheet.h.max(1) as f32,
        TRUNK_SRC as f32 / sheet.w.max(1) as f32,
        TRUNK_SRC as f32 / sheet.h.max(1) as f32,
    );
    draw.tex_rect(sheet.tex, Rect::new(sx, sy, box_px, box_px), uv, tint);
}

fn paint_top(
    draw: &mut DrawList,
    sheet: &Sheet,
    frame: u32,
    tx: i32,
    top: i32,
    cam_x: f32,
    cam_y: f32,
    cycle: f32,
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
    // 原版：`position.X += cycle*2; position.Y += |cycle|*2; rotation = cycle*0.08`，
    // 原点为树冠底部中心 `(80/2, 80)`。
    let foot_x = screen_of(tx as f32 * TILE + TILE * 0.5 + cycle * 2.0, cam_x);
    let foot_y = screen_of(
        (top as f32 + 1.0) * TILE + cycle.abs() * 2.0,
        cam_y,
    );
    draw.tex_rect_rot(
        sheet.tex,
        Rect::new(foot_x - sprite * 0.5, foot_y - sprite, sprite, sprite),
        uv,
        tint,
        cycle * 0.08,
        sprite * 0.5,
        sprite,
    );
}

/// 原版 `TileDrawing.DrawTrees` 的特殊侧枝：`fx=44` 为左枝（锚在自身右缘），
/// `fx=66` 为右枝（锚在自身左缘）；源格 40×40，行步长 42。
#[allow(clippy::too_many_arguments)]
fn paint_branch(
    draw: &mut DrawList,
    sheet: &Sheet,
    is_left: bool,
    frame: u32,
    tx: i32,
    ty: i32,
    cam_x: f32,
    cam_y: f32,
    cycle: f32,
    tint: Color,
) {
    let src_x = if is_left { 0.0 } else { BRANCH_STRIDE as f32 };
    let uv = Rect::new(
        src_x / BRANCH_SHEET_W,
        (frame * BRANCH_STRIDE) as f32 / BRANCH_SHEET_H,
        BRANCH_CELL as f32 / BRANCH_SHEET_W,
        BRANCH_CELL as f32 / BRANCH_SHEET_H,
    );
    let scale = screen_len(TILE) / 16.0;
    let size = BRANCH_CELL as f32 * scale;
    let (base_x, base_y, origin_x, origin_y) = if is_left {
        // fx=44：position = (x*16+16, y*16+12)，origin = (40,24)。
        (tx as f32 * TILE + TILE, ty as f32 * TILE + 12.0, 40.0, 24.0)
    } else {
        // fx=66：position = (x*16, y*16+18)，origin = (0,30)。
        (tx as f32 * TILE, ty as f32 * TILE + 18.0, 0.0, 30.0)
    };
    // 原版：左枝 cycle>0 时 X+=cycle，随后 X+=|cycle|*2；右枝 cycle<0 时 X+=cycle，
    // 随后 X-=|cycle|*2；旋转均为 cycle*0.06。
    let shift = if is_left {
        cycle.max(0.0) + cycle.abs() * 2.0
    } else {
        cycle.min(0.0) - cycle.abs() * 2.0
    };
    let sx = screen_of(base_x + shift, cam_x) - origin_x * scale;
    let sy = screen_of(base_y, cam_y) - origin_y * scale;
    draw.tex_rect_rot(
        sheet.tex,
        Rect::new(sx, sy, size, size),
        uv,
        tint,
        cycle * 0.06,
        origin_x * scale,
        origin_y * scale,
    );
}

/// 视野内树冠偶发落叶。`dt` 控制发射率。
pub fn emit_falling_leaves(
    world: &World,
    dust: &mut Vec<DustParticle>,
    cam_x: f32,
    cam_y: f32,
    view_w: f32,
    view_h: f32,
    tree_wind_counter: f32,
    wind: f32,
    dt: f32,
) {
    let x0 = (cam_x / TILE).floor() as i32 - 2;
    let x1 = ((cam_x + view_w) / TILE).ceil() as i32 + 2;
    let y0 = (cam_y / TILE).floor() as i32 - 2;
    let y1 = ((cam_y + view_h) / TILE).ceil() as i32 + 2;
    // 原版 `TileDrawing.UpdateLeafFrequency` + `EmitTreeLeaves` 的 `_rand.Next(freq)`。
    let freq = leaf_frequency(wind.abs());
    let frames = (dt * 60.0).max(0.0);
    let chance = (frames / freq).clamp(0.0, 1.0);
    for tx in x0..=x1 {
        let Some(trunk) = trunk_at(world, tx) else {
            continue;
        };
        if trunk.top < y0 - 4 || trunk.soil > y1 + 40 {
            continue;
        }
        let phase = (tree_wind_counter * 60.0 + tx as f32 * 0.618).fract();
        if phase > chance {
            continue;
        }
        let cycle = wind_cycle(
            tx,
            trunk.top,
            tree_wind_counter,
            wind,
            world.surface_at(tx),
        );
        let ox = tx as f32 * TILE + TILE * 0.5 + cycle * 2.0;
        let oy = trunk.top as f32 * TILE + TILE * 0.5;
        dust.push(DustParticle {
            x: ox,
            y: oy,
            vx: wind + (phase - 0.5) * 0.3,
            vy: 0.13 + phase * 0.2,
            scale: 0.55 + phase * 0.4,
            rotation: 0.0,
            variant: tx.rem_euclid(3) as u8,
            tint: 3,
        });
    }
}

/// 原版 `TileDrawing.UpdateLeafFrequency` 查表（阈值分段）后乘 7。
fn leaf_frequency(wind_abs: f32) -> f32 {
    let base = if wind_abs <= 0.1 {
        2000.0
    } else if wind_abs <= 0.2 {
        1000.0
    } else if wind_abs <= 0.3 {
        450.0
    } else if wind_abs <= 0.4 {
        300.0
    } else if wind_abs <= 0.5 {
        200.0
    } else if wind_abs <= 0.6 {
        130.0
    } else if wind_abs <= 0.7 {
        75.0
    } else if wind_abs <= 0.8 {
        50.0
    } else if wind_abs <= 0.9 {
        40.0
    } else if wind_abs <= 1.0 {
        30.0
    } else if wind_abs <= 1.1 {
        20.0
    } else {
        10.0
    };
    base * 7.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_world::World;

    #[test]
    fn wind_cycle_matches_vanilla_formula_and_surface_cutoff() {
        // 地下（y >= worldSurface）不摆；低风 0.04 被 0.08 下限压到 0。
        assert_eq!(wind_cycle(10, 50, 0.25, 0.8, 40), 0.0);
        assert_eq!(wind_cycle(10, 10, 0.25, 0.04, 40), 0.0);
        // 风 0.18 达到完整权重；x=10,y=10 时 num=5.0。
        let expected = ((0.25f32 * std::f32::consts::TAU + 5.0).cos() * 0.5 + 0.18) * 1.0;
        let got = wind_cycle(10, 10, 0.25, 0.18, 40);
        assert!((got - expected).abs() < 1e-5);
        // 权重在 0.08..0.18 间线性过渡。
        let half = wind_cycle(10, 10, 0.25, 0.13, 40);
        let full = wind_cycle(10, 10, 0.25, 0.18, 40);
        assert!(half.abs() < full.abs());
    }

    #[test]
    fn tree_frame_dispatch_matches_vanilla_tiledrawing() {
        // 普通树干格走 Tiles_5。
        assert_eq!(tree_cell_kind(0, 0), TreeCellKind::Trunk);
        assert_eq!(tree_cell_kind(0, 176), TreeCellKind::Trunk);
        // 198/220/242 三帧树冠。
        for (i, fy) in [198, 220, 242].into_iter().enumerate() {
            assert_eq!(tree_cell_kind(22, fy), TreeCellKind::Top(i as u32));
            assert_eq!(
                tree_cell_kind(44, fy),
                TreeCellKind::Branch { is_left: true, frame: i as u32 }
            );
            assert_eq!(
                tree_cell_kind(66, fy),
                TreeCellKind::Branch { is_left: false, frame: i as u32 }
            );
        }
        // 特殊帧范围外的非 22/44/66 帧不存在有效图元，不能退回 Tiles_5 基础格。
        assert_eq!(tree_cell_kind(44, 264), TreeCellKind::None);
        assert_eq!(tree_cell_kind(88, 220), TreeCellKind::None);
    }

    #[test]
    fn leaf_frequency_matches_vanilla_thresholds() {
        assert_eq!(leaf_frequency(0.0), 14000.0);
        assert_eq!(leaf_frequency(0.2), 7000.0);
        assert_eq!(leaf_frequency(0.35), 2100.0);
        assert_eq!(leaf_frequency(0.8), 350.0);
        assert_eq!(leaf_frequency(1.3), 70.0);
    }

    #[test]
    fn tree_frames_survive_terrain_stamp() {
        tr_content::register_play_content();
        let mut world = World::generate(7);
        let mut before = 0;
        for x in 0..world.width() {
            if let Some(t) = trunk_at(&world, x) {
                for y in t.top..t.soil {
                    assert!(world.frame(x, y).is_some(), "生成后树干应有帧");
                    before += 1;
                }
            }
        }
        assert!(before > 0, "世界应有树");
        tr_world::stamp_terrain_all(&mut world);
        let mut after = 0;
        let mut tops = [0u32; 3];
        for x in 0..world.width() {
            if let Some(t) = trunk_at(&world, x) {
                for y in t.top..t.soil {
                    let (fx, fy) = world.frame(x, y).expect("地形 stamp 后树帧仍在");
                    if y == t.top {
                        assert_eq!(
                            fx, 22,
                            "树干顶端应使用原版树冠特殊帧 frameX=22，位于 ({x},{y})"
                        );
                        assert!(
                            (FOLIAGE_FRAME_Y..=FOLIAGE_FRAME_Y + 44).contains(&fy)
                                && (fy - FOLIAGE_FRAME_Y) % 22 == 0,
                            "树干顶端 frameY 应为原版 198/220/242，得到 {fy}"
                        );
                        tops[((fy - FOLIAGE_FRAME_Y) / 22) as usize] += 1;
                    }
                }
            }
        }
        for x in 0..world.width() {
            if let Some(t) = trunk_at(&world, x) {
                for y in t.top..t.soil {
                    let _ = world.frame(x, y).expect("地形 stamp 后树帧仍在");
                    after += 1;
                }
            }
        }
        let branches = (0..world.width())
            .flat_map(|x| (0..world.height()).map(move |y| (x, y)))
            .filter(|&(x, y)| {
                matches!(
                    world.frame(x, y),
                    Some((44 | 66, fy)) if fy >= FOLIAGE_FRAME_Y
                )
            })
            .count();
        assert_eq!(before, after);
        assert!(
            tops.iter().filter(|&&n| n > 0).count() >= 2,
            "树冠帧 198/220/242 应有多种，得到 {tops:?}"
        );
        assert!(branches > 0, "世界应至少有一根原版特殊侧枝帧");
    }
}
