//! 自然树：权威格是不挡移动的 `TREE` 树干；树冠与侧枝是特殊绘制。
//!
//! 绘制落在实心物块之前（背景物）。不使用假 `LEAF` 格，也不用整图遮盖错误逻辑块。
//! 树干帧由本模块 stamp；地形 framing 不得清掉这些帧。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use spark_types::{Color, Rect};
use spark_renderer::{DrawList, TextureId};
use tr_types::BlockId;

use crate::fx::DustParticle;
use tr_world::{TILE, World, screen_len, screen_of};

/// 树图集帧步长（`Tiles_5`）：16 画面 + 6 间距。
const TREE_STRIDE: u32 = 22;
/// `Tree_Tops_0`：三帧，步长 82，可画 80。
const TOP_STRIDE: u32 = 82;
const TOP_CELL: u32 = 80;
const TOP_SHEET_W: f32 = 246.0;
const TOP_SHEET_H: f32 = 82.0;
/// `Tree_Branches_0`：左右两列、三行，步长 42，可画 40。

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
        tracing::info!(
            trunks = self.trunks.is_some(),
            tops = self.tops.is_some(),
            "森林树贴图已上传"
        );
    }

    /// 画在实心物块之前：按 `.wld` / 世界帧直读 `Tiles_5`（22px 格），仅在树顶放树冠。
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
        for tx in x0 - 4..=x1 + 4 {
            if !world.x_in_bounds(tx) {
                continue;
            }
            let mut drawn_top = false;
            for ty in y0 - 2..=y1 + 2 {
                if !world.get(tx, ty).is_tree() {
                    continue;
                }
                let tint = tint_at(tx, ty);
                let (fx, fy) = world.frame(tx, ty).unwrap_or((0, 0));
                if let Some(trunks) = &self.trunks {
                    paint_trunk_cell_22(
                        draw,
                        trunks,
                        fx.max(0) as u32,
                        fy.max(0) as u32,
                        tx,
                        ty,
                        cam_x,
                        cam_y,
                        tint,
                    );
                }
                // 连续树干段的顶端：上方不再是同种树格时绘制树冠。
                if !drawn_top && !world.get(tx, ty - 1).is_tree() {
                    drawn_top = true;
                    if let Some(tops) = &self.tops {
                        let frame = ((world.seed as u32).wrapping_add(tx as u32)) % 3;
                        let sway = wind_sway(wind_t, tx, ty);
                        paint_top(draw, tops, frame, tx, ty, cam_x, cam_y, sway, tint);
                    }
                }
            }
        }
    }
}

fn upload(draw: &mut DrawList, path: &std::path::Path) -> Option<Sheet> {
    if !path.is_file() {
        tracing::warn!(path = %path.display(), "缺少树贴图");
        return None;
    }
    let tex = tr_assets::xnb::decode_texture_file(path).ok()?;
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
            return Some(Trunk { top, soil });
        }
    }
    None
}

fn wind_sway(wind_t: f32, tx: i32, top: i32) -> f32 {
    let phase = wind_t * 1.15 + tx as f32 * 0.37 + top as f32 * 0.11;
    phase.sin() * TILE * 0.12
}

/// `Tiles_5` 每格 22×22（内含 16×16 图元及边距）：按 `.wld` 像素 `fx/fy` 采样，22×22 居中绘制。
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
    let box_px = TREE_STRIDE as f32 * scale;
    let sx = screen_of(tx as f32 * TILE, cam_x) - 3.0 * scale;
    let sy = screen_of(ty as f32 * TILE, cam_y) - 3.0 * scale;
    let uv = Rect::new(
        fx as f32 / sheet.w.max(1) as f32,
        fy as f32 / sheet.h.max(1) as f32,
        TREE_STRIDE as f32 / sheet.w.max(1) as f32,
        TREE_STRIDE as f32 / sheet.h.max(1) as f32,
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
        if trunk.top < y0 - 4 || trunk.soil > y1 + 40 {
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
    use tr_world::World;

    #[test]
    fn tree_frames_survive_terrain_stamp() {
        tr_assets::content_boot::register_play_content();
        let mut world = World::generate(7);
        let mut before = 0;
        for x in 0..tr_world::WORLD_W {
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
        let mut styles = [0u32; 3];
        for x in 0..tr_world::WORLD_W {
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
