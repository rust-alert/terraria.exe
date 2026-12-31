//! 原版小地图（minimap）地图数据与栅格化。
//!
//! 对应反编译 `Terraria.Map.WorldMap` / `MapHelper` / `LightingEngine.ExportToMiniMap`
//! 与 `Main.DrawMap`（mapStyle 1，非全屏）：
//! - 每帧把视口光照区域写入 `WorldMap`：亮度取 RGB 最大通道 × 255，已揭示格保留历史最大亮度；
//! - 未揭示格透明，底图由 `MinimapFrame` 黑色 244×244 垫底；
//! - 地图按 `MapScale=1`、`mapMinimapScale=1.05` UI px/tile 围绕屏幕中心绘制，裁剪到 240×240；
//! - 格子基色：物块 → 液体 → 墙 → 背景（天空渐变 / 地表泥土 / 岩石），再乘 `Light/255`。

use std::collections::HashMap;

use spark_renderer::DrawList;
use tr_types::{BlockId, WallId};
use tr_world::{LightMap, TILE, World, view_extent};

use crate::player::{HIT_H, HIT_W};
use crate::resources::TerrariaState;

/// 原版 `Main.miniMapWidth/miniMapHeight`。
pub const MINIMAP_SIZE: f32 = 240.0;
/// 原版默认 `MapScale`（UI 缩放系数，布局锚点偏移 52 + 240*MapScale）。
pub const MAP_SCALE: f32 = 1.0;
/// 原版默认 `mapMinimapScale`（每格在地图贴图上的像素数）。
pub const MAP_MINIMAP_SCALE: f32 = 1.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapCell {
    pub base: [u8; 3],
    pub light: u8,
}

/// 稀疏世界地图（只记录已揭示格）。
#[derive(Debug, Default)]
pub struct MinimapMap {
    tiles: HashMap<(i32, i32), MapCell>,
    /// 已揭示内容每次真实变化递增；绘制缓存/纹理更新按它判断是否失效。
    revision: u64,
    /// TR-9E：探索摘要的增量内容哈希与包围盒；等数量换格也会改变摘要。
    content_digest: u64,
    min_tx: Option<i32>,
    max_tx: Option<i32>,
    min_ty: Option<i32>,
    max_ty: Option<i32>,
}

fn map_cell_hash(key: (i32, i32), cell: MapCell) -> u64 {
    let mut z = (key.0 as u32 as u64)
        | ((key.1 as u32 as u64) << 32);
    z ^= u64::from(cell.base[0])
        | (u64::from(cell.base[1]) << 8)
        | (u64::from(cell.base[2]) << 16)
        | (u64::from(cell.light) << 24);
    z = z.wrapping_mul(0x9e3779b97f4a7c15);
    z ^= z >> 29;
    z = z.wrapping_mul(0xbf58476d1ce4e5b9);
    z ^ (z >> 32)
}

fn block_map_color(id: BlockId) -> Option<[u8; 3]> {
    // 颜色取自原版 `MapHelper.Initialize` 的 `array[TileID][0]`。
    Some(match id {
        BlockId::DIRT | BlockId::TREES | BlockId::WOOD => [151, 107, 75],
        BlockId::STONE => [128, 128, 128],
        BlockId::GRASS => [28, 216, 94],
        BlockId(3) => [26, 196, 84],   // Plants
        BlockId::TORCH => [253, 221, 3], // Torches
        BlockId(52) => [23, 177, 76],  // Vines
        BlockId::SAND => [186, 168, 84],
        BlockId::SNOW => [211, 236, 241],
        BlockId(185) | BlockId(187) => [99, 99, 99], // SmallPiles / LargePiles2 option0
        BlockId(190) => [182, 175, 130],             // MushroomBlock
        BlockId::LEAF => [26, 196, 84],
        _ => return None,
    })
}

fn wall_map_color(id: WallId) -> Option<[u8; 3]> {
    // `MapHelper.Initialize` 的 `array4[WallID][0]`。
    Some(match id {
        WallId::STONE => [52, 52, 52],
        WallId::DIRT => [88, 61, 46],
        WallId::WOOD => [73, 51, 36],
        WallId(26) => [21, 63, 70], // StoneWall
        _ => return None,
    })
}

/// 原版 `MapHelper.CalcSkyGradient`：`j / worldSurface` 在 (50,40,255)→(145,185,255) 间插值。
fn sky_gradient_color(ty: i32, world_surface: i32) -> [u8; 3] {
    if world_surface <= 0 {
        return [145, 185, 255];
    }
    let idx = (255.0 * ty as f32 / world_surface as f32)
        .floor()
        .clamp(0.0, 255.0) as f32;
    let t = idx / 256.0;
    let lerp = |a: f32, b: f32| (a + (b - a) * t).round().clamp(0.0, 255.0) as u8;
    [lerp(50.0, 145.0), lerp(40.0, 185.0), lerp(255.0, 255.0)]
}

/// 原版 `MapHelper.CreateMapTile`：返回该格地图基色与最终亮度。
fn map_cell(world: &World, tx: i32, ty: i32, light: u8) -> ([u8; 3], u8) {
    let id = world.get(tx, ty);
    if id != BlockId::AIR {
        if id == BlockId::WATER {
            return ([9, 61, 191], light);
        }
        if id == BlockId::LAVA {
            return ([253, 32, 3], light);
        }
        if let Some(rgb) = block_map_color(id) {
            return (rgb, light);
        }
    }
    let wall = world.get_wall(tx, ty);
    if let Some(rgb) = wall_map_color(wall) {
        return (rgb, light);
    }
    if ty < world.surface_level {
        return (sky_gradient_color(ty, world.surface_level), 255);
    }
    if ty < world.rock_level {
        return ([88, 61, 46], light);
    }
    ([74, 67, 60], light)
}

impl MinimapMap {
    pub fn new() -> Self {
        Self::default()
    }

    /// 原版 `ExportToMiniMap` + `WorldMap.UpdateLighting`：
    /// 以本帧视口（`LightMap`）区域更新地图格，保留历史最大亮度；亮度 0 且从未揭示的格保持透明。
    pub fn reveal(&mut self, world: &World, lmap: &LightMap, x0: i32, y0: i32, x1: i32, y1: i32) {
        let ty0 = y0.max(0);
        let ty1 = y1.min(world.height() - 1);
        for ty in ty0..=ty1 {
            for raw_tx in x0..=x1 {
                let tx = world.wrap_tx(raw_tx);
                let light = lmap.light_byte(raw_tx, ty);
                let key = (tx, ty);
                let old = self.tiles.get(&key).copied();
                if old.is_none() && light == 0 {
                    continue;
                }
                let new_light = old.map_or(light, |o| o.light.max(light));
                let (base, out_light) = map_cell(world, tx, ty, new_light);
                if out_light > 0 {
                    let cell = MapCell { base, light: out_light };
                    if old != Some(cell) {
                        if let Some(prev) = old {
                            self.content_digest ^= map_cell_hash(key, prev);
                        } else {
                            self.min_tx = Some(self.min_tx.map_or(tx, |v| v.min(tx)));
                            self.max_tx = Some(self.max_tx.map_or(tx, |v| v.max(tx)));
                            self.min_ty = Some(self.min_ty.map_or(ty, |v| v.min(ty)));
                            self.max_ty = Some(self.max_ty.map_or(ty, |v| v.max(ty)));
                        }
                        self.content_digest ^= map_cell_hash(key, cell);
                        self.tiles.insert(key, cell);
                        self.revision = self.revision.wrapping_add(1);
                    }
                }
            }
        }
    }

    /// 当前已揭示数据的版本号（只增不减）。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// TR-9E：探索摘要（揭示格数、包围盒、增量内容哈希与更新序号）。
    pub fn exploration_summary(&self) -> (usize, Option<(i32, i32, i32, i32)>, u64, u64) {
        let bounds = match (self.min_tx, self.min_ty, self.max_tx, self.max_ty) {
            (Some(x0), Some(y0), Some(x1), Some(y1)) => Some((x0, y0, x1, y1)),
            _ => None,
        };
        (self.tiles.len(), bounds, self.content_digest, self.revision)
    }

    /// 规范化内容摘要，供跨绘制频率的状态一致性比较。
    pub fn canonical_tiles(&self) -> Vec<((i32, i32), [u8; 4])> {
        let mut v: Vec<_> = self
            .tiles
            .iter()
            .map(|(k, c)| (*k, [c.base[0], c.base[1], c.base[2], c.light]))
            .collect();
        v.sort_unstable_by_key(|(k, _)| *k);
        v
    }

    /// 把地图按 `center`（世界格浮点中心）与 `scale`（每格像素）栅格化为 RGBA。
    /// 未揭示像素透明（alpha 0），由 HUD 黑色底板透出。
    pub fn rasterize(
        &self,
        width: usize,
        height: usize,
        center_tx: f32,
        center_ty: f32,
        scale: f32,
    ) -> Vec<u8> {
        let mut out = vec![0u8; width * height * 4];
        let half_w = width as f32 * 0.5;
        let half_h = height as f32 * 0.5;
        for py in 0..height {
            let wy = center_ty + (py as f32 + 0.5 - half_h) / scale;
            let ty = wy.floor() as i32;
            for px in 0..width {
                let wx = center_tx + (px as f32 + 0.5 - half_w) / scale;
                let tx = wx.floor() as i32;
                let Some(cell) = self.tiles.get(&(tx, ty)) else {
                    continue;
                };
                let f = cell.light as f32 / 255.0;
                let o = (py * width + px) * 4;
                out[o] = (cell.base[0] as f32 * f).round().clamp(0.0, 255.0) as u8;
                out[o + 1] = (cell.base[1] as f32 * f).round().clamp(0.0, 255.0) as u8;
                out[o + 2] = (cell.base[2] as f32 * f).round().clamp(0.0, 255.0) as u8;
                out[o + 3] = 255;
            }
        }
        out
    }
}


/// 把原版 84×84 玩家头像（线性采样，对应 `SamplerState.LinearClamp`）叠到地图贴图上。
#[allow(clippy::too_many_arguments)]
fn overlay_head(
    dst: &mut [u8],
    dst_w: usize,
    dst_h: usize,
    head: &[u8],
    hw: u32,
    hh: u32,
    cx: f32,
    cy: f32,
    scale: f32,
) {
    if scale <= 0.0 || head.len() < (hw * hh * 4) as usize {
        return;
    }
    let tw = hw as f32 * scale;
    let th = hh as f32 * scale;
    let x0 = (cx - tw * 0.5).floor().max(0.0) as usize;
    let y0 = (cy - th * 0.5).floor().max(0.0) as usize;
    let x1 = ((cx + tw * 0.5).ceil() as i64).clamp(0, dst_w as i64) as usize;
    let y1 = ((cy + th * 0.5).ceil() as i64).clamp(0, dst_h as i64) as usize;
    let sample = |sx: i32, sy: i32, ch: usize| -> f32 {
        let sx = sx.clamp(0, hw as i32 - 1);
        let sy = sy.clamp(0, hh as i32 - 1);
        head[((sy as u32 * hw + sx as u32) * 4 + ch as u32) as usize] as f32 / 255.0
    };
    for py in y0..y1 {
        for px in x0..x1 {
            let fx = (px as f32 + 0.5 - (cx - tw * 0.5)) / scale - 0.5;
            let fy = (py as f32 + 0.5 - (cy - th * 0.5)) / scale - 0.5;
            let ix = fx.floor() as i32;
            let iy = fy.floor() as i32;
            let tx = fx - ix as f32;
            let ty = fy - iy as f32;
            let mut sample_ch = [0.0f32; 4];
            for (c, v) in sample_ch.iter_mut().enumerate() {
                let a = sample(ix, iy, c) * (1.0 - tx) + sample(ix + 1, iy, c) * tx;
                let b = sample(ix, iy + 1, c) * (1.0 - tx) + sample(ix + 1, iy + 1, c) * tx;
                *v = a * (1.0 - ty) + b * ty;
            }
            let sa = sample_ch[3];
            if sa < 1.0 / 255.0 {
                continue;
            }
            let di = (py * dst_w + px) * 4;
            let da = dst[di + 3] as f32 / 255.0;
            let out_a = sa + da * (1.0 - sa);
            if out_a < 1.0 / 255.0 {
                continue;
            }
            let dst_rgba = [
                dst[di] as f32 / 255.0,
                dst[di + 1] as f32 / 255.0,
                dst[di + 2] as f32 / 255.0,
            ];
            for c in 0..3 {
                let out = (sample_ch[c] * sa + dst_rgba[c] * da * (1.0 - sa)) / out_a;
                dst[di + c] = (out * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            dst[di + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}
impl TerrariaState {
    /// 每帧绘制前按当前地图视图重栅格化并上传/更新小地图贴图。
    /// 贴图尺寸取 HUD 有效缩放后的物理像素（`240 * hud_ui_k`），使 HUD 1:1 显示不模糊；
    /// 低高度窗口下受最小布局高度钳制，不能用原始 DPI 另行放大。
    pub(crate) fn sync_minimap_texture(&mut self, draw: &mut DrawList) {
        let k = crate::render::hud::hud_ui_k(self.view.screen_h, self.view.dpi_scale);
        let size = (MINIMAP_SIZE * k).round().max(1.0) as u32;
        let view_w = view_extent(self.view.screen_w);
        let view_h = view_extent(self.view.screen_h);
        let center_tx = (self.camera.x + view_w * 0.5) / TILE;
        let center_ty = (self.camera.y + view_h * 0.5) / TILE;
        let ppos = self
            .play
            .player
            .as_ref()
            .map(|p| (p.x.to_bits(), p.y.to_bits()))
            .unwrap_or((0, 0));
        let key = (
            size,
            center_tx.to_bits(),
            center_ty.to_bits(),
            ppos.0,
            ppos.1,
            self.minimap.revision(),
        );
        if self.render.minimap_key == Some(key) && self.render.minimap_tex.is_some() {
            return;
        }
        let mut rgba = self.minimap.rasterize(
            size as usize,
            size as usize,
            center_tx,
            center_ty,
            MAP_MINIMAP_SCALE * k,
        );
        // 原版 `Main.DrawMap`（mapStyle 1）：玩家头像叠在地图中心偏 (−6,−6) UI px，
        // 缩放 `num48 = (mapMinimapScale*0.25*2+1)/3`，且必须落在小地图内框内。
        if let (Some(player), Some((head, hw, hh))) = (
            self.play.player.as_ref(),
            self.render.player_atlas.head_icon(),
        ) {
            let map_scale = MAP_MINIMAP_SCALE * k;
            let ptx = (player.x + HIT_W * 0.5) / TILE;
            let pty = (player.y + HIT_H * 0.5) / TILE;
            let cx = size as f32 * 0.5 + (ptx - center_tx) * map_scale - 6.0 * k;
            let cy = size as f32 * 0.5 + (pty - center_ty) * map_scale - 6.0 * k;
            if cx > 6.0 * k && cx < 224.0 * k && cy > 6.0 * k && cy < 226.0 * k {
                let head_scale = ((MAP_MINIMAP_SCALE * 0.25 * 2.0 + 1.0) / 3.0).min(1.0) * k;
                overlay_head(
                    &mut rgba,
                    size as usize,
                    size as usize,
                    head,
                    hw,
                    hh,
                    cx,
                    cy,
                    head_scale,
                );
            }
        }
        let tex = match self.render.minimap_tex {
            Some((id, w, h)) if w == size && h == size => {
                if draw.update_texture(id, size, size, rgba).is_ok() {
                    Some(id)
                } else {
                    None
                }
            }
            _ => match draw.create_texture(size, size, rgba) {
                Ok(id) => {
                    self.render.minimap_tex = Some((id, size, size));
                    Some(id)
                }
                Err(_) => None,
            },
        };
        self.render.hud_chrome.set_minimap_map(tex);
        if tex.is_some() {
            self.render.minimap_key = Some(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_world::World;

    fn test_world() -> World {
        let mut w = World::generate(7);
        w.surface_level = 80;
        w.rock_level = 120;
        w
    }

    #[test]
    fn sky_gradient_matches_vanilla_stops() {
        assert_eq!(sky_gradient_color(0, 300), [50, 40, 255]);
        let horizon = sky_gradient_color(299, 300);
        assert!(horizon[0] > 140 && horizon[2] == 255, "{horizon:?}");
    }

    #[test]
    fn map_cell_prefers_block_then_liquid_then_wall_then_background() {
        let mut w = test_world();
        w.set(10, 130, BlockId::DIRT);
        w.set(11, 130, BlockId::AIR);
        w.set_wall(11, 130, WallId::DIRT);
        w.set(12, 130, BlockId::AIR);
        w.set_wall(12, 130, WallId::NONE);
        w.set(12, 100, BlockId::AIR);
        w.set_wall(12, 100, WallId::NONE);
        w.set(12, 150, BlockId::AIR);
        w.set_wall(12, 150, WallId::NONE);
        w.set(13, 130, BlockId::WATER);
        let dirt = map_cell(&w, 10, 130, 200);
        assert_eq!(dirt, ([151, 107, 75], 200));
        let wall = map_cell(&w, 11, 130, 200);
        assert_eq!(wall, ([88, 61, 46], 200));
        // 地下（地表与岩石层之间）无物块无墙 → 泥土背景色。
        let bg = map_cell(&w, 12, 100, 128);
        assert_eq!(bg, ([88, 61, 46], 128));
        // 岩石层以下无物块无墙 → 岩石背景色。
        let rock = map_cell(&w, 12, 150, 128);
        assert_eq!(rock, ([74, 67, 60], 128));
        let water = map_cell(&w, 13, 130, 255);
        assert_eq!(water, ([9, 61, 191], 255));
    }

    #[test]
    fn sky_always_lit_even_with_low_light() {
        let w = test_world();
        assert_eq!(map_cell(&w, 50, 10, 0).1, 255);
    }

    #[test]
    fn rasterize_revealed_cell_uses_light_tint_and_unrevealed_is_transparent() {
        let mut map = MinimapMap::new();
        map.tiles.insert(
            (10, 10),
            MapCell {
                base: [200, 100, 50],
                light: 128,
            },
        );
        // 10×10 贴图，中心落在格边界 (15,15)，1px/格 → 左上角像素落格 (10,10)。
        let rgba = map.rasterize(10, 10, 15.0, 15.0, 1.0);
        assert_eq!(&rgba[0..4], &[100, 50, 25, 255]);
        // 未被揭示的格子透明。
        let far = map.rasterize(4, 4, 100.5, 100.5, 1.0);
        assert!(far.iter().all(|&b| b == 0));
    }
}