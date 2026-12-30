//! HUD 物品图标：真实 `Item_N.xnb` 原尺寸贴图。
//! 文件名编号不是夹具 `ItemId`。

use std::collections::HashMap;
use std::path::Path;

use spark_types::Rect;
use tr_assets::RgbaImage;
use spark_renderer::{DrawList, TextureId};
use tr_types::ItemId;

const FULL_UV: Rect = Rect::new(0.0, 0.0, 1.0, 1.0);

/// 单个图标采样视图（`w`/`h` 为贴图原生像素尺寸，供原版 `sizeLimit=32` 图标缩放）。
#[derive(Debug, Clone, Copy)]
pub struct IconView {
    pub tex: TextureId,
    pub uv: Rect,
    pub w: f32,
    pub h: f32,
}

/// 按物品索引的原尺寸图标纹理。
pub struct IconAtlas {
    icons: HashMap<u32, TextureId>,
    icon_uv: HashMap<u32, Rect>,
    icon_size: HashMap<u32, (f32, f32)>,
    ready: bool,
}

impl IconAtlas {
    pub fn new() -> Self {
        Self {
            icons: HashMap::new(),
            icon_uv: HashMap::new(),
            icon_size: HashMap::new(),
            ready: false,
        }
    }

    /// 交还本图集持有的全部 GPU 纹理并清空缓存。
    pub fn release(&mut self, draw: &mut DrawList) {
        for id in self.icons.values() {
            draw.release_texture(*id);
        }
        *self = Self::new();
    }

    /// 首帧上传。优先内容包 PNG（原尺寸）。
    pub fn ensure(&mut self, draw: &mut DrawList, assets: &tr_assets::content_boot::ContentAssets) {
        if self.ready {
            return;
        }
        self.ready = true;
        let mut from_sheet = 0u32;
        for id in ItemId::ALL.iter().copied() {
            if let Some((tex, uv, w, h)) = sheet_icon(draw, assets, id) {
                self.icons.insert(id.0, tex);
                self.icon_uv.insert(id.0, uv);
                self.icon_size.insert(id.0, (w as f32, h as f32));
                from_sheet += 1;
                continue;
            }
            if let Some((tex, w, h)) = assets
                .item_icon
                .get(&id)
                .and_then(|p| upload_png(draw, assets, p))
            {
                self.icons.insert(id.0, tex);
                self.icon_size.insert(id.0, (w as f32, h as f32));
            }
        }
        tracing::info!(n = self.icons.len(), from_sheet, "物品图标已上传");
    }

    pub fn view(&self, item: ItemId) -> Option<IconView> {
        self.view_net(item.0)
    }

    /// 按真实 netID 取已上传图标视图。
    pub fn view_net(&self, net_id: u32) -> Option<IconView> {
        let tex = *self.icons.get(&net_id)?;
        let uv = self.icon_uv.get(&net_id).copied().unwrap_or(FULL_UV);
        let (w, h) = self.icon_size.get(&net_id).copied().unwrap_or((32.0, 32.0));
        Some(IconView { tex, uv, w, h })
    }

    /// 遍历所有已上传图标的 netID。
    pub fn loaded_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.icons.keys().copied()
    }

    /// 按需解码并上传存档里出现的 `Item_{netID}.xnb`（背包/箱子物品无需在静态表里）。
    pub fn ensure_net_ids(
        &mut self,
        draw: &mut DrawList,
        assets: &tr_assets::content_boot::ContentAssets,
        net_ids: impl IntoIterator<Item = u32>,
    ) {
        for net_id in net_ids {
            if net_id == 0 || self.icons.contains_key(&net_id) {
                continue;
            }
            let Some((tex, uv, w, h)) = sheet_icon_by_file(draw, assets, net_id) else {
                continue;
            };
            self.icons.insert(net_id, tex);
            self.icon_uv.insert(net_id, uv);
            self.icon_size.insert(net_id, (w as f32, h as f32));
        }
    }
}

fn sheet_icon(
    draw: &mut DrawList,
    assets: &tr_assets::content_boot::ContentAssets,
    id: ItemId,
) -> Option<(TextureId, Rect, u32, u32)> {
    let file_id = tr_assets::sheets::item_file(id).unwrap_or(id.0);
    sheet_icon_by_file(draw, assets, file_id)
}

fn sheet_icon_by_file(
    draw: &mut DrawList,
    assets: &tr_assets::content_boot::ContentAssets,
    file_id: u32,
) -> Option<(TextureId, Rect, u32, u32)> {
    let path_buf;
    let path = if let Some(p) = assets.item_sheets.get(&file_id) {
        p.as_path()
    } else {
        let root = assets.install_root.as_ref()?;
        path_buf = root.join(format!("Content/Images/Item_{file_id}.xnb"));
        if !path_buf.is_file() {
            return None;
        }
        path_buf.as_path()
    };
    let tex = assets.decode_xnb(path).ok()?;
    let image = RgbaImage::from_rgba8(tex.width, tex.height, tex.rgba).ok()?;
    let uv = icon_frame_uv(&image);
    let (w, h) = (image.width(), image.height());
    let gpu = upload_rgba(draw, w, h, image.into_rgba())?;
    Some((gpu, uv, w, h))
}

fn icon_frame_uv(image: &RgbaImage) -> Rect {
    let w = image.width();
    let h = image.height();
    if w > 0 && h > w && h.is_multiple_of(w) {
        Rect::new(0.0, 0.0, 1.0, w as f32 / h as f32)
    } else {
        FULL_UV
    }
}

fn upload_rgba(draw: &mut DrawList, w: u32, h: u32, rgba: Vec<u8>) -> Option<TextureId> {
    match draw.create_texture(w, h, rgba) {
        Ok(id) => Some(id),
        Err(e) => {
            tracing::warn!(?e, "图标纹理上传失败");
            None
        }
    }
}

fn upload_png(draw: &mut DrawList, assets: &tr_assets::content_boot::ContentAssets, path: &Path) -> Option<(TextureId, u32, u32)> {
    let (w, h, rgba) = assets.decode_png(path)?;
    let id = upload_rgba(draw, w, h, rgba)?;
    Some((id, w, h))
}
