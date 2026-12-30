//! 原版瓦片图集上传与按帧采样：只消费 `Tiles_*.xnb` / `Wall_*.xnb` / `TileCracks.xnb` 真贴图。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use spark_renderer::{DrawList, TextureId};
use spark_types::Rect;
use tr_content::queries::{BlockQueries, ItemQueries, WallQueries};
use tr_types::{BlockId, WallId};

use tr_world::{CELL, STRIDE, WALL_CELL, WALL_STRIDE, frame_to_uv, wall_frame_to_uv};

const FULL_UV: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 1.0,
    h: 1.0,
};

/// 一格图集绘制所需的纹理与 UV。
#[derive(Debug, Clone, Copy)]
pub struct TileView {
    pub tex: TextureId,
    pub uv: Rect,
}

#[derive(Debug, Clone, Copy)]
struct SheetMeta {
    tex: TextureId,
    w: u32,
    h: u32,
    default_uv: Rect,
}

/// 瓦片纹理缓存。键：方块图集用文件名编号（`def.texture_file`），墙用 `WallId.0`。
pub struct TileAtlas {
    sheets: HashMap<u32, SheetMeta>,
    blocks: HashMap<u32, TextureId>,
    wall_sheets: HashMap<u8, SheetMeta>,
    walls: HashMap<u8, TextureId>,
    white: Option<TextureId>,
    crack_sheet: Option<SheetMeta>,
    liquid_water: Option<SheetMeta>,
    liquid_lava: Option<SheetMeta>,
    ready: bool,
}

impl TileAtlas {
    pub fn new() -> Self {
        Self {
            sheets: HashMap::new(),
            blocks: HashMap::new(),
            wall_sheets: HashMap::new(),
            walls: HashMap::new(),
            white: None,
            crack_sheet: None,
            liquid_water: None,
            liquid_lava: None,
            ready: false,
        }
    }

    pub fn ready(&self) -> bool {
        self.ready
    }

    /// 交还方块/墙/裂纹/液体等全部瓦片纹理并清空缓存。
    pub fn release(&mut self, draw: &mut DrawList) {
        let mut ids = std::collections::HashSet::new();
        for id in self.sheets.values().map(|s| s.tex)
            .chain(self.blocks.values().copied())
            .chain(self.wall_sheets.values().map(|s| s.tex))
            .chain(self.walls.values().copied())
            .chain(self.white)
            .chain(self.crack_sheet.as_ref().map(|s| s.tex))
            .chain(self.liquid_water.as_ref().map(|s| s.tex))
            .chain(self.liquid_lava.as_ref().map(|s| s.tex))
        {
            ids.insert(id);
        }
        for id in ids {
            draw.release_texture(id);
        }
        *self = Self::new();
    }

    /// 上传常用真图集与 `TileCracks.xnb`；不生成任何程序化兜底贴图。
    pub fn ensure(&mut self, draw: &mut DrawList, assets: &tr_assets::content_boot::ContentAssets) {
        if self.ready {
            return;
        }
        self.upload_registered_wall_sheets(draw, assets);
        let sheets = self.upload_registered_sheets(draw, assets);

        for (&wall, path) in &assets.wall_tex {
            if self.walls.contains_key(&wall.0) {
                continue;
            }
            if let Some(tex) = upload_png(draw, assets, path) {
                self.walls.insert(wall.0, tex);
            }
        }

        self.crack_sheet = self.load_crack_sheet(draw, assets);
        self.liquid_water = self.load_liquid_sheet(draw, assets, "water_0.xnb");
        self.liquid_lava = self.load_liquid_sheet(draw, assets, "water_1.xnb");
        self.white = upload_rgba(
            draw,
            4,
            4,
            vec![255u8; 4 * 4 * 4],
        );

        tracing::info!(
            sheets,
            cached_sheets = self.sheets.len(),
            walls = self.wall_sheets.len(),
            "瓦片真图集已上传（其余按视口按需）"
        );
        self.ready = true;
    }

    fn load_crack_sheet(
        &self,
        draw: &mut DrawList,
        assets: &tr_assets::content_boot::ContentAssets,
    ) -> Option<SheetMeta> {
        let dir = assets
            .hud_inv_back
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .or_else(|| assets.tile_sheets.values().next().and_then(|p| p.parent().map(Path::to_path_buf)))?;
        let path: PathBuf = dir.join("TileCracks.xnb");
        let tex = assets.decode_xnb(&path).ok()?;
        let w = tex.width;
        let h = tex.height;
        let gpu = upload_rgba(draw, w, h, tex.rgba)?;
        Some(SheetMeta {
            tex: gpu,
            w,
            h,
            default_uv: FULL_UV,
        })
    }

    /// 原版现代液体渲染器纹理：`Content/Images/Misc/water_0.xnb`（水）与 `water_1.xnb`（岩浆）。
    fn load_liquid_sheet(
        &self,
        draw: &mut DrawList,
        assets: &tr_assets::content_boot::ContentAssets,
        file: &str,
    ) -> Option<SheetMeta> {
        let dir = assets
            .hud_inv_back
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .or_else(|| assets.tile_sheets.values().next().and_then(|p| p.parent().map(Path::to_path_buf)))?;
        let path = dir.join("Misc").join(file);
        let tex = assets.decode_xnb(&path).ok()?;
        let w = tex.width;
        let h = tex.height;
        let gpu = upload_rgba(draw, w, h, tex.rgba)?;
        Some(SheetMeta {
            tex: gpu,
            w,
            h,
            default_uv: FULL_UV,
        })
    }

    /// 原版现代液体渲染器纹理：`Content/Images/Misc/water_0.xnb`（水）与 `water_1.xnb`（岩浆）。
    pub fn liquid_sheet(&self, lava: bool) -> Option<(TextureId, u32, u32)> {
        let meta = if lava {
            self.liquid_lava.as_ref()?
        } else {
            self.liquid_water.as_ref()?
        };
        Some((meta.tex, meta.w, meta.h))
    }

    /// 视口内出现的方块 / 墙：缺图集则立刻 decode 一张，禁止一次挂全 Content。
    pub fn ensure_visible(
        &mut self,
        draw: &mut DrawList,
        assets: &tr_assets::content_boot::ContentAssets,
        block_ids: impl IntoIterator<Item = u32>,
        wall_ids: impl IntoIterator<Item = u8>,
    ) {
        for id in block_ids {
            self.ensure_block_sheet(draw, assets, block_file_key(BlockId(id)));
        }
        for id in wall_ids {
            self.ensure_wall_sheet(draw, assets, id);
        }
    }

    fn upload_registered_sheets(
        &mut self,
        draw: &mut DrawList,
        assets: &tr_assets::content_boot::ContentAssets,
    ) -> u32 {
        let mut n = 0u32;
        let Some(content) = tr_content::try_content() else {
            return n;
        };
        for (_id, def) in content.iter_blocks() {
            let Some(file_id) = def.texture_file else {
                continue;
            };
            if self.ensure_block_sheet(draw, assets, file_id) {
                n += 1;
            }
        }
        n
    }

    fn upload_registered_wall_sheets(
        &mut self,
        draw: &mut DrawList,
        assets: &tr_assets::content_boot::ContentAssets,
    ) -> u32 {
        let mut n = 0u32;
        for id in [WallId::DIRT, WallId::STONE, WallId::WOOD] {
            if self.ensure_wall_sheet(draw, assets, id.0) {
                n += 1;
            }
        }
        n
    }

    fn ensure_block_sheet(
        &mut self,
        draw: &mut DrawList,
        assets: &tr_assets::content_boot::ContentAssets,
        file_id: u32,
    ) -> bool {
        if self.sheets.contains_key(&file_id) {
            return true;
        }
        let Some(path) = assets.tile_sheets.get(&file_id) else {
            return false;
        };
        let Ok(tex) = assets.decode_xnb(path) else {
            tracing::warn!(file = file_id, "Content 方块图集解码失败");
            return false;
        };
        let w = tex.width;
        let h = tex.height;
        if w < CELL || h < CELL {
            return false;
        }
        let default_uv = tr_world::frame_to_uv(0, 0, w, h).unwrap_or(FULL_UV);
        let Some(gpu) = upload_rgba(draw, w, h, tex.rgba) else {
            return false;
        };
        self.blocks.insert(file_id, gpu);
        self.sheets.insert(
            file_id,
            SheetMeta {
                tex: gpu,
                w,
                h,
                default_uv,
            },
        );
        true
    }

    fn ensure_wall_sheet(
        &mut self,
        draw: &mut DrawList,
        assets: &tr_assets::content_boot::ContentAssets,
        wid: u8,
    ) -> bool {
        if self.wall_sheets.contains_key(&wid) {
            return true;
        }
        let file_id = u32::from(wid);
        let Some(path) = assets.wall_sheets.get(&file_id) else {
            return false;
        };
        let Ok(tex) = assets.decode_xnb(path) else {
            tracing::warn!(file = file_id, "Content 墙图集解码失败");
            return false;
        };
        let w = tex.width;
        let h = tex.height;
        if w < WALL_CELL || h < WALL_CELL {
            return false;
        }
        let default_uv = tr_world::wall_frame_to_uv(0, 0, w, h).unwrap_or(FULL_UV);
        let Some(gpu) = upload_rgba(draw, w, h, tex.rgba) else {
            return false;
        };
        self.walls.insert(wid, gpu);
        self.wall_sheets.insert(
            wid,
            SheetMeta {
                tex: gpu,
                w,
                h,
                default_uv,
            },
        );
        true
    }

    /// 静态采样（未走邻接帧的调用点兜底为图集首格 UV）。地形绘制请用 [`Self::block_framed`]。
    pub fn block(&self, id: BlockId) -> Option<TileView> {
        let meta = self.sheets.get(&block_file_key(id))?;
        Some(TileView {
            tex: meta.tex,
            uv: meta.default_uv,
        })
    }

    /// 按已写入邻接帧（或 `.wld` 自带帧）从真图集采样。图集或帧缺失/越界返回 `None`，不回退猜帧。
    pub fn block_framed(&self, world: &tr_world::World, tx: i32, ty: i32) -> Option<TileView> {
        let id = world.get(tx, ty);
        if id == BlockId::AIR {
            return None;
        }
        let meta = self.sheets.get(&block_file_key(id))?;
        let (fx, fy) = world.frame(tx, ty)?;
        if fx < 0 || fy < 0 {
            return None;
        }
        let uv = frame_to_uv(fx as u16, fy as u16, meta.w, meta.h)?;
        Some(TileView { tex: meta.tex, uv })
    }

    /// 当前格帧内的子矩形（源像素偏移与尺寸，按图集实际宽高换算 UV）。
    pub fn block_uv_rect(
        &self,
        world: &tr_world::World,
        tx: i32,
        ty: i32,
        dx: u32,
        dy: u32,
        w: u32,
        h: u32,
    ) -> Option<TileView> {
        let id = world.get(tx, ty);
        if id == BlockId::AIR {
            return None;
        }
        let meta = self.sheets.get(&block_file_key(id))?;
        let (fx, fy) = world.frame(tx, ty)?;
        if fx < 0 || fy < 0 {
            return None;
        }
        let x = fx as u32 + dx;
        let y = fy as u32 + dy;
        if w == 0 || h == 0 || x + w > meta.w || y + h > meta.h {
            return None;
        }
        Some(TileView {
            tex: meta.tex,
            uv: Rect::new(
                x as f32 / meta.w as f32,
                y as f32 / meta.h as f32,
                w as f32 / meta.w as f32,
                h as f32 / meta.h as f32,
            ),
        })
    }

    /// 方块图集上的绝对源矩形（用于半砖邻格补边等固定图集片）。
    pub fn block_sheet_rect(
        &self,
        id: BlockId,
        sx: u32,
        sy: u32,
        w: u32,
        h: u32,
    ) -> Option<TileView> {
        let meta = self.sheets.get(&block_file_key(id))?;
        if w == 0 || h == 0 || sx + w > meta.w || sy + h > meta.h {
            return None;
        }
        Some(TileView {
            tex: meta.tex,
            uv: Rect::new(
                sx as f32 / meta.w as f32,
                sy as f32 / meta.h as f32,
                w as f32 / meta.w as f32,
                h as f32 / meta.h as f32,
            ),
        })
    }
    pub fn wall(&self, id: WallId) -> Option<TileView> {
        let meta = self.wall_sheets.get(&id.0)?;
        Some(TileView {
            tex: meta.tex,
            uv: meta.default_uv,
        })
    }

    /// 按原版墙邻接帧从真图集采样（32×32 源格）。帧缺失或越界返回 `None`，绝不回落 `default_uv`。
    pub fn wall_framed(&self, world: &tr_world::World, tx: i32, ty: i32) -> Option<TileView> {
        let id = world.get_wall(tx, ty);
        if id == WallId::NONE {
            return None;
        }
        let meta = self.wall_sheets.get(&id.0)?;
        let (fx, fy) = world.wall_frame(tx, ty)?;
        if fx < 0 || fy < 0 {
            return None;
        }
        let uv = wall_frame_to_uv(fx as u16, fy as u16, meta.w, meta.h)?;
        Some(TileView { tex: meta.tex, uv })
    }

    pub fn white(&self) -> Option<TileView> {
        Some(TileView {
            tex: self.white?,
            uv: FULL_UV,
        })
    }

    /// 原版 `Main.DrawTileCracks` 裂纹子帧：`Rectangle(crackStyle * 18, stage * 18, 16, 16)`。
    pub fn crack_frame(&self, ratio: f32, tx: i32, ty: i32) -> Option<TileView> {
        if ratio < 0.2 {
            return None;
        }
        let stage = if ratio >= 0.8 {
            3u32
        } else if ratio >= 0.6 {
            2
        } else if ratio >= 0.4 {
            1
        } else {
            0
        };
        let style = ((tx.wrapping_add(ty.wrapping_mul(31))) as u32) % 3;
        let fx = style * STRIDE;
        let fy = stage * STRIDE;
        let meta = self.crack_sheet.as_ref()?;
        if fx + CELL > meta.w || fy + CELL > meta.h {
            return None;
        }
        Some(TileView {
            tex: meta.tex,
            uv: Rect::new(
                fx as f32 / meta.w as f32,
                fy as f32 / meta.h as f32,
                CELL as f32 / meta.w as f32,
                CELL as f32 / meta.h as f32,
            ),
        })
    }
}

/// 原版 `LiquidRenderer.DrawNormalLiquids` 的源矩形到图集 UV 换算。
///
/// 表面液体固定取 `y=1280` 这一行；普通液体按 `x==16` 区分瀑布/静水动画，
/// 分别加 `waterfall_anim * 80` 或 `anim * 80`（16 帧循环，每帧 5 行 16px 单元）。
pub fn liquid_frame_uv(
    src_x: i32,
    src_y: i32,
    src_w: i32,
    src_h: i32,
    is_surface: bool,
    anim: u32,
    waterfall_anim: u32,
    sheet_w: u32,
    sheet_h: u32,
) -> Option<Rect> {
    if src_x < 0 || src_y < 0 || src_w <= 0 || src_h <= 0 || sheet_w < 16 || sheet_h < 16 {
        return None;
    }
    let frame_y = if is_surface {
        1280u32
    } else if src_x == 16 {
        (waterfall_anim % 16) * 80
    } else {
        (anim % 16) * 80
    };
    let x = src_x as u32;
    let y = frame_y + src_y as u32;
    if x + src_w as u32 > sheet_w || y + src_h as u32 > sheet_h {
        return None;
    }
    Some(Rect::new(
        x as f32 / sheet_w as f32,
        y as f32 / sheet_h as f32,
        src_w as f32 / sheet_w as f32,
        src_h as f32 / sheet_h as f32,
    ))
}

fn block_file_key(id: BlockId) -> u32 {
    if id == BlockId::AIR {
        return u32::MAX;
    }
    tr_content::try_content()
        .and_then(|c| c.block(id))
        .and_then(|d| d.texture_file)
        .unwrap_or(id.0)
}

fn upload_rgba(draw: &mut DrawList, w: u32, h: u32, rgba: Vec<u8>) -> Option<TextureId> {
    match draw.create_texture(w, h, rgba) {
        Ok(id) => Some(id),
        Err(e) => {
            tracing::warn!(?e, "瓦片纹理上传失败");
            None
        }
    }
}

#[cfg(test)]
mod liquid_frame_tests {
    use super::liquid_frame_uv;

    #[test]
    fn body_frame_uses_vanilla_80px_animation_stride() {
        let uv = liquid_frame_uv(0, 48, 16, 16, false, 3, 9, 48, 1360).expect("body frame");
        assert!((uv.x - 0.0 / 48.0).abs() < 1e-6);
        assert!((uv.y - 288.0 / 1360.0).abs() < 1e-6);
        assert!((uv.w - 16.0 / 48.0).abs() < 1e-6);
        assert!((uv.h - 16.0 / 1360.0).abs() < 1e-6);
    }

    #[test]
    fn surface_frame_uses_vanilla_1280_row() {
        let uv = liquid_frame_uv(16, 0, 16, 16, true, 9, 4, 48, 1360).expect("surface frame");
        assert!((uv.y - 1280.0 / 1360.0).abs() < 1e-6);
    }

    #[test]
    fn waterfall_uses_waterfall_animation_counter() {
        let uv = liquid_frame_uv(16, 0, 16, 16, false, 3, 7, 48, 1360).expect("waterfall");
        assert!((uv.y - (7.0 * 80.0) / 1360.0).abs() < 1e-6);
    }

    #[test]
    fn short_sheet_rejects_out_of_range_frames() {
        assert!(liquid_frame_uv(16, 0, 16, 16, true, 0, 0, 48, 1024).is_none());
        assert!(liquid_frame_uv(16, 0, 16, 16, false, 15, 0, 16, 1200).is_none());
        assert!(liquid_frame_uv(16, 0, 16, 16, false, 0, 0, 48, 1360).is_some());
    }

    #[test]
    fn partial_rect_keeps_subcell_offsets_and_size() {
        let uv = liquid_frame_uv(10, 4, 6, 8, false, 2, 0, 48, 1360).expect("partial rect");
        assert!((uv.x - 10.0 / 48.0).abs() < 1e-6);
        assert!((uv.w - 6.0 / 48.0).abs() < 1e-6);
        assert!((uv.y - (160.0 + 4.0) / 1360.0).abs() < 1e-6);
        assert!((uv.h - 8.0 / 1360.0).abs() < 1e-6);
    }
}

fn upload_png(draw: &mut DrawList, assets: &tr_assets::content_boot::ContentAssets, path: &Path) -> Option<TextureId> {
    let (w, h, rgba) = assets.decode_png(path)?;
    upload_rgba(draw, w, h, rgba)
}
