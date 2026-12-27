//! HUD 铬件：生命心、魔力星、快捷栏底图、选单操作按钮。
//! 贴图来自 `Content/Images` 与 `Content/Images/UI`。

use std::path::Path;

use spark_types::{Color, Rect};
use spark_renderer::{DrawList, HudCanvas, TextureId};

use tr_assets::xnb::decode_texture_file;

#[derive(Debug, Clone, Copy)]
struct Tex {
    id: TextureId,
    w: u32,
    h: u32,
}

/// 已上传的 HUD 铬件纹理。
#[derive(Debug, Default)]
pub struct HudChrome {
    white: Option<TextureId>,
    world_crimson: Option<Tex>,
    world_corruption: Option<Tex>,
    heart: Option<TextureId>,
    mana: Option<TextureId>,
    inv_back: Option<TextureId>,
    btn_play: Option<Tex>,
    btn_delete: Option<Tex>,
    btn_fav_active: Option<Tex>,
    btn_fav_inactive: Option<Tex>,
    btn_cloud_active: Option<Tex>,
    btn_cloud_inactive: Option<Tex>,
    btn_rename: Option<Tex>,
    ready: bool,
}

impl HudChrome {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ensure(&mut self, draw: &mut DrawList, assets: &tr_assets::content_boot::ContentAssets) {
        if self.ready {
            return;
        }
        self.ready = true;
        self.white = draw.create_texture(4, 4, vec![255u8; 4 * 4 * 4]).ok();
        let images_ui = assets
            .install_root
            .as_ref()
            .map(|r| r.join("Content").join("Images").join("UI"));
        self.world_crimson = upload_named(
            draw,
            images_ui.as_ref().map(|p| p.join("IconCrimson.xnb")).as_deref(),
        );
        self.world_corruption = upload_named(
            draw,
            images_ui.as_ref().map(|p| p.join("IconCorruption.xnb")).as_deref(),
        );
        self.heart = upload_named(draw, assets.hud_heart.as_deref()).map(|t| t.id);
        self.mana = upload_named(draw, assets.hud_mana.as_deref()).map(|t| t.id);
        self.inv_back = upload_named(draw, assets.hud_inv_back.as_deref()).map(|t| t.id);
        self.btn_play = upload_named(draw, assets.ui_btn_play.as_deref());
        self.btn_delete = upload_named(draw, assets.ui_btn_delete.as_deref());
        self.btn_fav_active = upload_named(draw, assets.ui_btn_fav_active.as_deref());
        self.btn_fav_inactive = upload_named(draw, assets.ui_btn_fav_inactive.as_deref());
        self.btn_cloud_active = upload_named(draw, assets.ui_btn_cloud_active.as_deref());
        self.btn_cloud_inactive = upload_named(draw, assets.ui_btn_cloud_inactive.as_deref());
        self.btn_rename = upload_named(draw, assets.ui_btn_rename.as_deref());
        tracing::info!(
            heart = self.heart.is_some(),
            mana = self.mana.is_some(),
            inv_back = self.inv_back.is_some(),
            btn_play = self.btn_play.is_some(),
            btn_delete = self.btn_delete.is_some(),
            "HUD 铬件已上传"
        );
    }

    /// 纯白纹理（配合 `UiImage` tint 画在 `tex_quads` 层的底板）。
    pub fn white_tex(&self) -> Option<TextureId> {
        self.white
    }

    /// 世界预览图标（真实 `IconCrimson` / `IconCorruption`）。
    pub fn world_icon_tex(&self, crimson: bool) -> Option<(TextureId, f32, f32)> {
        let t = if crimson {
            self.world_crimson.or(self.world_corruption)
        } else {
            self.world_corruption.or(self.world_crimson)
        }?;
        Some((t.id, t.w as f32, t.h as f32))
    }

    /// 生命心纹理（若已上传）。
    pub fn heart_tex(&self) -> Option<TextureId> {
        self.heart
    }

    /// 魔力星纹理（若已上传）。
    pub fn mana_tex(&self) -> Option<TextureId> {
        self.mana
    }

    /// 背包槽底图（若已上传）。
    pub fn inv_back_tex(&self) -> Option<TextureId> {
        self.inv_back
    }

    /// 选单播放按钮。
    pub fn btn_play(&self) -> Option<(TextureId, f32, f32)> {
        self.btn_play.map(|t| (t.id, t.w as f32, t.h as f32))
    }

    /// 选单删除按钮。
    pub fn btn_delete(&self) -> Option<(TextureId, f32, f32)> {
        self.btn_delete.map(|t| (t.id, t.w as f32, t.h as f32))
    }

    /// 选单收藏按钮（`active` 选中态）。
    pub fn btn_favorite(&self, active: bool) -> Option<(TextureId, f32, f32)> {
        let t = if active {
            self.btn_fav_active.or(self.btn_fav_inactive)
        } else {
            self.btn_fav_inactive.or(self.btn_fav_active)
        }?;
        Some((t.id, t.w as f32, t.h as f32))
    }

    /// 选单云存档按钮（`active` 选中态）。
    pub fn btn_cloud(&self, active: bool) -> Option<(TextureId, f32, f32)> {
        let t = if active {
            self.btn_cloud_active.or(self.btn_cloud_inactive)
        } else {
            self.btn_cloud_inactive.or(self.btn_cloud_active)
        }?;
        Some((t.id, t.w as f32, t.h as f32))
    }

    /// 选单重命名按钮。
    pub fn btn_rename(&self) -> Option<(TextureId, f32, f32)> {
        self.btn_rename.map(|t| (t.id, t.w as f32, t.h as f32))
    }

    /// 绘制一颗生命心。`fill` ∈ [0,1]：按水平裁切表现半心。
    pub fn paint_heart(&self, canvas: &mut impl HudCanvas, x: f32, y: f32, size: f32, fill: f32) {
        let dest = Rect::new(x, y, size, size);
        if let Some(tex) = self.heart {
            // 空心底：略暗。
            canvas.tex_rect(
                tex,
                dest,
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(0.35, 0.12, 0.14, 0.85),
            );
            let f = fill.clamp(0.0, 1.0);
            if f > 0.02 {
                canvas.tex_rect(
                    tex,
                    Rect::new(x, y, size * f, size),
                    Rect::new(0.0, 0.0, f, 1.0),
                    Color::rgba(1.0, 1.0, 1.0, 1.0),
                );
            }
        } else {
            paint_heart_fallback(canvas, x, y, fill);
        }
    }

    /// 绘制一颗魔力星。
    pub fn paint_mana(&self, canvas: &mut impl HudCanvas, x: f32, y: f32, size: f32, fill: f32) {
        let dest = Rect::new(x, y, size, size);
        if let Some(tex) = self.mana {
            canvas.tex_rect(
                tex,
                dest,
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(0.2, 0.25, 0.45, 0.8),
            );
            let f = fill.clamp(0.0, 1.0);
            if f > 0.02 {
                let a = 0.35 + 0.65 * f;
                canvas.tex_rect(
                    tex,
                    dest,
                    Rect::new(0.0, 0.0, 1.0, 1.0),
                    Color::rgba(1.0, 1.0, 1.0, a),
                );
            }
        } else {
            paint_star_fallback(canvas, x, y, fill);
        }
    }

    /// 快捷栏槽底图。无色块描边表示选中。
    pub fn paint_slot(&self, canvas: &mut impl HudCanvas, x: f32, y: f32, size: f32, selected: bool) {
        if let Some(tex) = self.inv_back {
            let tint = if selected {
                Color::rgba(1.0, 1.0, 0.85, 1.0)
            } else {
                Color::rgba(0.85, 0.88, 0.95, 0.92)
            };
            canvas.tex_rect(
                tex,
                Rect::new(x, y, size, size),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                tint,
            );
            if selected {
                canvas.fill_rect(
                    Rect::new(x - 2.0, y - 2.0, size + 4.0, 2.0),
                    Color::rgba(1.0, 0.92, 0.35, 0.95),
                );
                canvas.fill_rect(
                    Rect::new(x - 2.0, y + size, size + 4.0, 2.0),
                    Color::rgba(1.0, 0.92, 0.35, 0.95),
                );
            }
        } else {
            canvas.fill_rect(
                Rect::new(x - 2.0, y - 2.0, size + 4.0, size + 4.0),
                if selected {
                    crate::palette::HUD_HOTBAR_RING
                } else {
                    crate::palette::HUD_HOTBAR_RING_IDLE
                },
            );
            canvas.fill_rect(
                Rect::new(x, y, size, size),
                if selected {
                    crate::palette::HUD_HOTBAR_SELECTED
                } else {
                    crate::palette::HUD_HOTBAR_IDLE
                },
            );
        }
    }
}

fn upload_named(draw: &mut DrawList, path: Option<&Path>) -> Option<Tex> {
    let path = path?;
    let tex = match decode_texture_file(path) {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!(path = %path.display(), %e, "HUD 铬件解码失败");
            return None;
        }
    };
    match draw.create_texture(tex.width, tex.height, tex.rgba) {
        Ok(id) => Some(Tex {
            id,
            w: tex.width,
            h: tex.height,
        }),
        Err(e) => {
            tracing::warn!(?e, name = %tex.name, "HUD 铬件上传失败");
            None
        }
    }
}

fn paint_heart_fallback(canvas: &mut impl HudCanvas, x: f32, y: f32, fill: f32) {
    let empty = Color::rgba(0.25, 0.08, 0.10, 0.85);
    let full = Color::rgb(0.92, 0.18, 0.28);
    canvas.fill_rect(Rect::new(x + 4.0, y + 2.0, 6.0, 6.0), empty);
    canvas.fill_rect(Rect::new(x + 12.0, y + 2.0, 6.0, 6.0), empty);
    canvas.fill_rect(Rect::new(x + 2.0, y + 6.0, 18.0, 10.0), empty);
    canvas.fill_rect(Rect::new(x + 6.0, y + 14.0, 10.0, 6.0), empty);
    if fill > 0.02 {
        let c = if fill >= 0.99 {
            full
        } else {
            Color::rgba(full.r, full.g, full.b, 0.35 + 0.65 * fill)
        };
        let w = 18.0 * fill.clamp(0.0, 1.0);
        canvas.fill_rect(Rect::new(x + 2.0, y + 6.0, w, 10.0), c);
        if fill > 0.45 {
            canvas.fill_rect(Rect::new(x + 4.0, y + 2.0, 6.0, 6.0), c);
        }
        if fill > 0.7 {
            canvas.fill_rect(Rect::new(x + 12.0, y + 2.0, 6.0, 6.0), c);
        }
    }
}

fn fill_disc(canvas: &mut impl HudCanvas, cx: f32, cy: f32, radius: f32, color: Color) {
    let r = radius.max(1.0);
    let y0 = (cy - r).floor() as i32;
    let y1 = (cy + r).ceil() as i32;
    for y in y0..=y1 {
        let dy = y as f32 + 0.5 - cy;
        let inner = r * r - dy * dy;
        if inner <= 0.0 {
            continue;
        }
        let half = inner.sqrt();
        canvas.fill_rect(Rect::new(cx - half, y as f32, half * 2.0, 1.0), color);
    }
}

fn paint_star_fallback(canvas: &mut impl HudCanvas, x: f32, y: f32, fill: f32) {
    let empty = Color::rgba(0.12, 0.16, 0.35, 0.8);
    let full = Color::rgb(0.45, 0.65, 1.0);
    fill_disc(canvas, x + 10.0, y + 10.0, 9.0, empty);
    if fill > 0.02 {
        let r = 3.0 + 6.0 * fill.clamp(0.0, 1.0);
        fill_disc(canvas, x + 10.0, y + 10.0, r, full);
    }
}
