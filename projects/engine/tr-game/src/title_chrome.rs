//! 标题根菜单铬件：Logo、分层远景、月相帧、云、指针。
//!
//! 贴图来自用户 `Content/Images`。禁止把 `Background_0`（天空色带）当远景层，
//! 也禁止把整张 `Moon_0` 月相条带当成单枚月亮。

use std::path::Path;

use spark_types::{Color, Rect};
use spark_renderer::{DrawList, TextureId};

use tr_assets::content_boot::ContentAssets;
use tr_assets::xnb::decode_texture_file;

#[derive(Debug, Clone, Copy)]
struct Tex {
    id: TextureId,
    w: u32,
    h: u32,
}

/// 标题屏 GPU 贴图缓存。
#[derive(Debug, Default)]
pub struct TitleChrome {
    logo: Option<Tex>,
    bg_far: Option<Tex>,
    bg_mid: Option<Tex>,
    bg_near: Option<Tex>,
    bg_ground: Option<Tex>,
    clouds: Vec<Tex>,
    tree_tops: Option<Tex>,
    sun: Option<Tex>,
    moon: Option<Tex>,
    cursor: Option<Tex>,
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
        self.bg_far = upload(draw, assets.title_bg_far.as_deref());
        self.bg_mid = upload(draw, assets.title_bg_mid.as_deref());
        self.bg_near = upload(draw, assets.title_bg_near.as_deref());
        self.bg_ground = upload(draw, assets.title_bg_ground.as_deref());
        self.tree_tops = upload(draw, assets.title_tree_tops.as_deref());
        self.sun = upload(draw, assets.title_sun.as_deref());
        self.moon = upload(draw, assets.title_moon.as_deref());
        self.cursor = upload(draw, assets.title_cursor.as_deref());
        self.clouds.clear();
        for path in &assets.title_clouds {
            if let Some(tex) = upload(draw, Some(path.as_path())) {
                self.clouds.push(tex);
            }
        }
        tracing::info!(
            logo = self.logo.is_some(),
            far = self.bg_far.is_some(),
            mid = self.bg_mid.is_some(),
            near = self.bg_near.is_some(),
            ground = self.bg_ground.is_some(),
            clouds = self.clouds.len(),
            moon = self.moon.is_some(),
            cursor = self.cursor.is_some(),
            "标题铬件已上传"
        );
    }

    /// 绘制标题远景：暮色天空 + 分层 Background + 云 + 月相首帧 + 前景树。
    pub fn paint_backdrop(&self, draw: &mut DrawList, sw: f32, sh: f32, t: f32) {
        paint_dusk_gradient(draw, sw, sh);

        // 远 → 近，缓慢视差。
        let drift_far = (t * 2.5).sin() * 10.0;
        let drift_mid = (t * 3.5).sin() * 16.0;
        let drift_near = (t * 4.5).sin() * 22.0;

        paint_layer_strip(
            draw,
            self.bg_far,
            sw,
            sh,
            0.38,
            0.52,
            drift_far,
            Color::rgba(0.42, 0.32, 0.62, 0.95),
        );
        paint_layer_strip(
            draw,
            self.bg_mid,
            sw,
            sh,
            0.48,
            0.42,
            drift_mid,
            Color::rgba(0.28, 0.22, 0.42, 0.95),
        );
        paint_layer_strip(
            draw,
            self.bg_near,
            sw,
            sh,
            0.52,
            0.48,
            drift_near,
            Color::rgba(0.18, 0.28, 0.22, 0.98),
        );
        paint_layer_strip(
            draw,
            self.bg_ground,
            sw,
            sh,
            0.68,
            0.40,
            drift_near * 0.6,
            Color::rgba(0.55, 0.22, 0.22, 0.95),
        );

        self.paint_clouds(draw, sw, sh, t);
        self.paint_moon(draw, sw, sh, t);
        self.paint_foreground_trees(draw, sw, sh);
    }

    fn paint_clouds(&self, draw: &mut DrawList, sw: f32, sh: f32, t: f32) {
        if self.clouds.is_empty() {
            return;
        }
        let tint = Color::rgba(0.90, 0.55, 0.72, 0.75);
        let slots = [
            (0.12, 0.14, 0.018),
            (0.42, 0.10, -0.012),
            (0.68, 0.18, 0.010),
            (0.28, 0.22, -0.008),
            (0.78, 0.12, 0.014),
        ];
        for (i, (cx, cy, speed)) in slots.iter().enumerate() {
            let tex = self.clouds[i % self.clouds.len()];
            let scale = (sw * 0.14 / tex.w as f32).clamp(1.2, 2.8);
            let dw = tex.w as f32 * scale;
            let dh = tex.h as f32 * scale;
            let x = (sw * cx + t * speed * sw).rem_euclid(sw + dw) - dw * 0.5;
            let y = sh * cy;
            draw.tex_rect(
                tex.id,
                Rect::new(x, y, dw, dh),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                tint,
            );
        }
    }

    fn paint_moon(&self, draw: &mut DrawList, sw: f32, sh: f32, t: f32) {
        let body_x = sw * 0.82;
        let body_y = sh * 0.16;
        let body_s = (sh * 0.10).clamp(40.0, 72.0);
        let glow = Color::rgba(1.0, 0.95, 0.88, 0.20);
        draw.fill_rect(
            Rect::new(
                body_x - body_s * 0.4,
                body_y - body_s * 0.4,
                body_s * 1.8,
                body_s * 1.8,
            ),
            glow,
        );
        let pulse = 0.96 + 0.04 * (t * 0.5).sin();
        let dest = Rect::new(body_x, body_y, body_s * pulse, body_s * pulse);
        if let Some(moon) = self.moon {
            // Moon_0：竖排月相帧，边长 = 宽度。
            let frame = moon.w.max(1);
            let frames = (moon.h / frame).max(1);
            let uv_h = 1.0 / frames as f32;
            draw.tex_rect(
                moon.id,
                dest,
                Rect::new(0.0, 0.0, 1.0, uv_h),
                Color::rgba(1.0, 0.98, 0.92, 1.0),
            );
        } else if let Some(sun) = self.sun {
            draw.tex_rect(
                sun.id,
                dest,
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 0.95, 0.85, 1.0),
            );
        } else {
            draw.fill_rect(dest, Color::rgba(1.0, 0.97, 0.9, 0.95));
        }
    }

    fn paint_foreground_trees(&self, draw: &mut DrawList, sw: f32, sh: f32) {
        let Some(tops) = self.tree_tops else {
            return;
        };
        // Tree_Tops_0：横排约 3 棵。取左右各一棵放大作前景框。
        let cols = 3u32;
        let cell_w = tops.w as f32 / cols as f32;
        let uv_w = 1.0 / cols as f32;
        let ground = sh * 0.88;
        let scale = (sh * 0.55 / tops.h as f32).clamp(3.0, 7.0);
        let dw = cell_w * scale;
        let dh = tops.h as f32 * scale;
        // 左
        draw.tex_rect(
            tops.id,
            Rect::new(sw * 0.02 - dw * 0.15, ground - dh, dw, dh),
            Rect::new(0.0, 0.0, uv_w, 1.0),
            Color::rgba(0.12, 0.18, 0.12, 1.0),
        );
        // 右（镜像用最右帧）
        draw.tex_rect(
            tops.id,
            Rect::new(sw * 0.98 - dw * 0.85, ground - dh * 1.05, dw, dh),
            Rect::new(uv_w * 2.0, 0.0, uv_w, 1.0),
            Color::rgba(0.10, 0.16, 0.10, 1.0),
        );
    }

    /// 居中绘制 Logo，带绿色外发光。
    pub fn paint_logo(&self, draw: &mut DrawList, sw: f32, sh: f32) {
        let dest_w = (sw * 0.38).clamp(260.0, 480.0);
        let dest_h = dest_w * (142.0 / 486.0);
        let x = (sw - dest_w) * 0.5;
        let y = sh * 0.06;
        if let Some(logo) = self.logo {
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
                    logo.id,
                    Rect::new(x + ox, y + oy, dest_w, dest_h),
                    Rect::new(0.0, 0.0, 1.0, 1.0),
                    glow,
                );
            }
            draw.tex_rect(
                logo.id,
                Rect::new(x, y, dest_w, dest_h),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 1.0, 1.0, 1.0),
            );
        } else {
            let label = "Terraria";
            let size = 56.0;
            let tw = estimate_text_w(label, size);
            let tx = (sw - tw) * 0.5;
            let ty = y + dest_h * 0.25;
            draw.text(tx + 2.0, ty + 2.0, size, Color::rgba(0.2, 0.85, 0.3, 0.8), label);
            draw.text(tx, ty, size, Color::rgb(0.85, 0.9, 0.75), label);
        }
    }

    /// 在指针位置绘制Cursor_0。
    pub fn paint_cursor(&self, draw: &mut DrawList, mx: f32, my: f32) {
        let size = 28.0;
        if let Some(cursor) = self.cursor {
            draw.tex_rect(
                cursor.id,
                Rect::new(mx, my, size, size),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 1.0, 1.0, 1.0),
            );
        }
    }
}

fn paint_layer_strip(
    draw: &mut DrawList,
    layer: Option<Tex>,
    sw: f32,
    sh: f32,
    y_frac: f32,
    h_frac: f32,
    drift: f32,
    tint: Color,
) {
    let Some(tex) = layer else {
        return;
    };
    let dest_h = sh * h_frac;
    let aspect = tex.w as f32 / (tex.h as f32).max(1.0);
    let mut dest_w = dest_h * aspect;
    if dest_w < sw * 1.15 {
        dest_w = sw * 1.15;
    }
    let x = (sw - dest_w) * 0.5 + drift;
    let y = sh * y_frac;
    // 左右各铺一块，避免窄图露边。
    for ox in [-dest_w, 0.0, dest_w] {
        draw.tex_rect(
            tex.id,
            Rect::new(x + ox, y, dest_w, dest_h),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            tint,
        );
    }
}

fn upload(draw: &mut DrawList, path: Option<&Path>) -> Option<Tex> {
    let path = path?;
    let tex = match decode_texture_file(path) {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!(path = %path.display(), %e, "标题贴图解码失败");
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
            tracing::warn!(?e, name = %tex.name, "标题贴图上传失败");
            None
        }
    }
}

fn paint_dusk_gradient(draw: &mut DrawList, sw: f32, sh: f32) {
    let bands = 28;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let y0 = sh * t;
        let y1 = sh * ((i + 1) as f32 / bands as f32);
        // 上靛紫 → 中品红 → 下褐红，贴近暮色菜单。
        let (r, g, b) = if t < 0.40 {
            let u = t / 0.40;
            (
                0.10 + 0.20 * u,
                0.04 + 0.06 * u,
                0.22 + 0.08 * u,
            )
        } else if t < 0.65 {
            let u = (t - 0.40) / 0.25;
            (0.30 + 0.20 * u, 0.10 + 0.08 * u, 0.28 - 0.05 * u)
        } else {
            let u = (t - 0.65) / 0.35;
            (0.38 - 0.10 * u, 0.14 - 0.06 * u, 0.16 - 0.05 * u)
        };
        draw.fill_rect(Rect::new(0.0, y0, sw, (y1 - y0).max(1.0)), Color::rgb(r, g, b));
    }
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
