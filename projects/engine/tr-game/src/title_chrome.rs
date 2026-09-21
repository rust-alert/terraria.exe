//! 标题根菜单铬件：Logo、远景、日月、指针。贴图来自用户正版 `Content/Images`。

use std::path::Path;

use spark_core::{Color, Rect};
use spark_renderer::{DrawList, TextureId};

use tr_assets::content_boot::ContentAssets;
use tr_assets::xnb::decode_texture_file;

/// 标题屏 GPU 贴图缓存。
#[derive(Debug, Default)]
pub struct TitleChrome {
    logo: Option<(TextureId, u32, u32)>,
    backdrop: Option<(TextureId, u32, u32)>,
    sun: Option<(TextureId, u32, u32)>,
    moon: Option<(TextureId, u32, u32)>,
    cursor: Option<(TextureId, u32, u32)>,
    ready: bool,
}

impl TitleChrome {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ensure(&mut self, draw: &mut DrawList, assets: &ContentAssets) {
        if self.ready {
            return;
        }
        self.ready = true;
        self.logo = upload(draw, assets.title_logo.as_deref());
        self.backdrop = upload(draw, assets.forest_background.as_deref());
        self.sun = upload(draw, assets.title_sun.as_deref());
        self.moon = upload(draw, assets.title_moon.as_deref());
        self.cursor = upload(draw, assets.title_cursor.as_deref());
        tracing::info!(
            logo = self.logo.is_some(),
            backdrop = self.backdrop.is_some(),
            sun = self.sun.is_some(),
            moon = self.moon.is_some(),
            cursor = self.cursor.is_some(),
            "标题铬件已上传"
        );
    }

    /// 绘制标题远景：暮色渐变 + 远山 + 日月 + 前景树影。
    pub fn paint_backdrop(&self, draw: &mut DrawList, sw: f32, sh: f32, t: f32) {
        paint_dusk_gradient(draw, sw, sh);
        paint_cloud_wisps(draw, sw, sh, t);
        // 远山剪影（在背景贴图下方再压一层，保证没有贴图时也有层次）。
        paint_mountain_bands(draw, sw, sh);
        if let Some((tex, w, h)) = self.backdrop {
            let aspect = w as f32 / (h as f32).max(1.0);
            let dest_h = sh * 0.58;
            let dest_w = (dest_h * aspect).max(sw * 1.05);
            let drift = (t * 6.0).sin() * 8.0;
            let x = (sw - dest_w) * 0.5 + drift;
            let y = sh - dest_h * 0.90;
            draw.tex_rect(
                tex,
                Rect::new(x, y, dest_w, dest_h),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(0.55, 0.42, 0.55, 0.95),
            );
        } else {
            paint_hills_fallback(draw, sw, sh);
        }
        // 右侧天体（暮色用月亮感更强；有 Sun 也偏冷白光）。
        let body_x = sw * 0.82;
        let body_y = sh * 0.18;
        let body_s = (sh * 0.11).clamp(44.0, 88.0);
        let glow = Color::rgba(1.0, 0.95, 0.88, 0.22);
        draw.fill_rect(
            Rect::new(body_x - body_s * 0.35, body_y - body_s * 0.35, body_s * 1.7, body_s * 1.7),
            glow,
        );
        if let Some((tex, _, _)) = self.moon.or(self.sun) {
            let pulse = 0.94 + 0.06 * (t * 0.55).sin();
            draw.tex_rect(
                tex,
                Rect::new(body_x, body_y, body_s * pulse, body_s * pulse),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 0.98, 0.92, 1.0),
            );
        } else {
            draw.fill_rect(
                Rect::new(body_x, body_y, body_s, body_s),
                Color::rgba(1.0, 0.97, 0.9, 0.95),
            );
        }
        paint_tree_silhouettes(draw, sw, sh);
    }

    /// 居中绘制 Logo，带绿色外发光。
    pub fn paint_logo(&self, draw: &mut DrawList, sw: f32, sh: f32) {
        let dest_w = (sw * 0.38).clamp(260.0, 480.0);
        let dest_h = dest_w * 0.30;
        let x = (sw - dest_w) * 0.5;
        let y = sh * 0.06;
        if let Some((tex, _, _)) = self.logo {
            let glow = Color::rgba(0.20, 0.95, 0.32, 0.45);
            for (ox, oy) in [
                (-4.0, 0.0),
                (4.0, 0.0),
                (0.0, -4.0),
                (0.0, 4.0),
                (-3.0, -3.0),
                (3.0, 3.0),
            ] {
                draw.tex_rect(
                    tex,
                    Rect::new(x + ox, y + oy, dest_w, dest_h),
                    Rect::new(0.0, 0.0, 1.0, 1.0),
                    glow,
                );
            }
            draw.tex_rect(
                tex,
                Rect::new(x, y, dest_w, dest_h),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 1.0, 1.0, 1.0),
            );
        } else {
            // 缺 Logo 时用文字占位，仍带绿色描边感。
            let label = "Terraria";
            let size = 56.0;
            let tw = estimate_text_w(label, size);
            let tx = (sw - tw) * 0.5;
            let ty = y + dest_h * 0.25;
            draw.text(tx + 2.0, ty + 2.0, size, Color::rgba(0.2, 0.85, 0.3, 0.8), label);
            draw.text(tx, ty, size, Color::rgb(0.85, 0.9, 0.75), label);
        }
    }

    /// 在指针位置绘制正版 Cursor_0。
    pub fn paint_cursor(&self, draw: &mut DrawList, mx: f32, my: f32) {
        let size = 28.0;
        if let Some((tex, _, _)) = self.cursor {
            draw.tex_rect(
                tex,
                Rect::new(mx, my, size, size),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 1.0, 1.0, 1.0),
            );
        }
    }
}

fn upload(draw: &mut DrawList, path: Option<&Path>) -> Option<(TextureId, u32, u32)> {
    let path = path?;
    let tex = match decode_texture_file(path) {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!(path = %path.display(), %e, "标题贴图解码失败");
            return None;
        }
    };
    match draw.create_texture(tex.width, tex.height, tex.rgba) {
        Ok(id) => Some((id, tex.width, tex.height)),
        Err(e) => {
            tracing::warn!(?e, name = %tex.name, "标题贴图上传失败");
            None
        }
    }
}

fn paint_dusk_gradient(draw: &mut DrawList, sw: f32, sh: f32) {
    let bands = 24;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let y0 = sh * t;
        let y1 = sh * ((i + 1) as f32 / bands as f32);
        // 上紫 → 中橙 → 下褐红。
        let (r, g, b) = if t < 0.45 {
            let u = t / 0.45;
            (
                0.12 + 0.18 * u,
                0.05 + 0.08 * u,
                0.22 + 0.05 * (1.0 - u),
            )
        } else if t < 0.70 {
            let u = (t - 0.45) / 0.25;
            (0.30 + 0.25 * u, 0.13 + 0.10 * u, 0.20 - 0.05 * u)
        } else {
            let u = (t - 0.70) / 0.30;
            (0.35 - 0.12 * u, 0.14 - 0.06 * u, 0.12 - 0.04 * u)
        };
        draw.fill_rect(Rect::new(0.0, y0, sw, (y1 - y0).max(1.0)), Color::rgb(r, g, b));
    }
}

fn paint_cloud_wisps(draw: &mut DrawList, sw: f32, sh: f32, t: f32) {
    let tint = Color::rgba(0.55, 0.35, 0.55, 0.28);
    for (cx, cy, w, h, speed) in [
        (0.18, 0.16, 0.22, 0.04, 3.0),
        (0.55, 0.12, 0.28, 0.035, -2.2),
        (0.72, 0.28, 0.18, 0.03, 1.6),
    ] {
        let drift = (t * speed).sin() * 18.0;
        draw.fill_rect(
            Rect::new(sw * cx + drift, sh * cy, sw * w, sh * h),
            tint,
        );
    }
}

fn paint_mountain_bands(draw: &mut DrawList, sw: f32, sh: f32) {
    draw.fill_rect(
        Rect::new(0.0, sh * 0.42, sw, sh * 0.20),
        Color::rgba(0.18, 0.14, 0.32, 0.85),
    );
    draw.fill_rect(
        Rect::new(0.0, sh * 0.52, sw, sh * 0.22),
        Color::rgba(0.12, 0.10, 0.22, 0.9),
    );
}

fn paint_hills_fallback(draw: &mut DrawList, sw: f32, sh: f32) {
    draw.fill_rect(
        Rect::new(0.0, sh * 0.58, sw, sh * 0.42),
        Color::rgb(0.28, 0.12, 0.12),
    );
    draw.fill_rect(
        Rect::new(0.0, sh * 0.68, sw, sh * 0.32),
        Color::rgb(0.36, 0.16, 0.12),
    );
}

fn paint_tree_silhouettes(draw: &mut DrawList, sw: f32, sh: f32) {
    let trunk = Color::rgb(0.05, 0.04, 0.05);
    let canopy = Color::rgb(0.04, 0.08, 0.05);
    let ground = sh * 0.82;
    // 左前景大树，框住菜单。
    let lx = sw * 0.12;
    draw.fill_rect(Rect::new(lx - 14.0, ground - 220.0, 28.0, 220.0), trunk);
    draw.fill_rect(Rect::new(lx - 90.0, ground - 320.0, 180.0, 130.0), canopy);
    draw.fill_rect(Rect::new(lx - 70.0, ground - 400.0, 140.0, 110.0), canopy);
    draw.fill_rect(Rect::new(lx - 50.0, ground - 470.0, 100.0, 90.0), canopy);
    // 右前景大树。
    let rx = sw * 0.90;
    draw.fill_rect(Rect::new(rx - 16.0, ground - 250.0, 32.0, 250.0), trunk);
    draw.fill_rect(Rect::new(rx - 110.0, ground - 360.0, 220.0, 150.0), canopy);
    draw.fill_rect(Rect::new(rx - 85.0, ground - 450.0, 170.0, 120.0), canopy);
    draw.fill_rect(Rect::new(rx - 60.0, ground - 520.0, 120.0, 95.0), canopy);
}

/// 估算居中用文本宽度（中文按全宽）。
pub fn estimate_text_w(text: &str, size: f32) -> f32 {
    text.chars()
        .map(|c| {
            if c.is_ascii() {
                size * 0.55
            } else {
                size * 1.05
            }
        })
        .sum()
}
