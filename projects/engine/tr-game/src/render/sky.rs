//! 视差天空：全部取自安装 `Content/Images` 的真实 XNB（天空色带、日/月、星、云、远山与林带）。

use spark_types::{Color, Rect};
use spark_renderer::{DrawList, TextureId};
use tr_world::BiomeId;

/// 单层天空贴图。
#[derive(Debug, Clone, Copy)]
pub struct SkyLayer {
    pub tex: TextureId,
    pub w: u32,
    pub h: u32,
}

/// 已上传的天空贴图层。
#[derive(Debug, Default)]
pub struct SkyAtlas {
    sky: Option<SkyLayer>,
    sun: Option<SkyLayer>,
    moon: Option<SkyLayer>,
    stars: Vec<SkyLayer>,
    clouds: Vec<SkyLayer>,
    bg_far: Option<SkyLayer>,
    bg_mid: Option<SkyLayer>,
    bg_near: Option<SkyLayer>,
    bg_ground: Option<SkyLayer>,
    bg_front: Option<SkyLayer>,
    ready: bool,
}

impl SkyAtlas {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ensure(&mut self, draw: &mut DrawList, assets: &tr_assets::content_boot::ContentAssets) {
        if self.ready {
            return;
        }
        self.ready = true;
        let root = assets.install_root.as_deref();
        if let Some(root) = root {
            let images = root.join("Content").join("Images");
            self.sky = upload_path(draw, Some(images.join("Background_0.xnb")).as_deref());
            self.sun = upload_path(draw, Some(images.join("Sun.xnb")).as_deref());
            self.moon = upload_path(draw, Some(images.join("Moon_0.xnb")).as_deref());
            for i in 0..5 {
                if let Some(s) = upload_path(draw, Some(images.join(format!("Star_{i}.xnb"))).as_deref()) {
                    self.stars.push(s);
                }
            }
        }
        for p in &assets.title_clouds {
            if let Some(c) = upload_path(draw, Some(p.as_path())) {
                self.clouds.push(c);
            }
        }
        if let Some(root) = root {
            let images = root.join("Content").join("Images");
            // 原版森林 bgStyle=0 默认组（WorldGen.SetForestBGSet）：山层 7/8，林带层 9/10/11。
            self.bg_far = upload_path(draw, Some(images.join("Background_7.xnb")).as_deref());
            self.bg_mid = upload_path(draw, Some(images.join("Background_8.xnb")).as_deref());
            self.bg_near = upload_path(draw, Some(images.join("Background_9.xnb")).as_deref());
            self.bg_ground = upload_path(draw, Some(images.join("Background_10.xnb")).as_deref());
            self.bg_front = upload_path(draw, Some(images.join("Background_11.xnb")).as_deref());
        }
        tracing::info!(
            sky = self.sky.is_some(),
            sun = self.sun.is_some(),
            moon = self.moon.is_some(),
            stars = self.stars.len(),
            clouds = self.clouds.len(),
            mountains = self.bg_far.is_some(),
            "天空真实 XNB 图层已上传"
        );
    }
}

fn upload_path(draw: &mut DrawList, path: Option<&std::path::Path>) -> Option<SkyLayer> {
    let path = path?;
    if !path.is_file() {
        return None;
    }
    let tex = tr_assets::xnb::decode_texture_file(path).ok()?;
    if tex.width == 0 || tex.height == 0 {
        return None;
    }
    draw.create_texture(tex.width, tex.height, tex.rgba)
        .ok()
        .map(|tex_id| SkyLayer { tex: tex_id, w: tex.width, h: tex.height })
}

/// 画一层横向无缝循环、底边锚定的视差远山/林带。
#[allow(clippy::too_many_arguments)]
fn paint_wrapped_layer(
    draw: &mut DrawList,
    layer: Option<SkyLayer>,
    sw: f32,
    sh: f32,
    px: f32,
    lift_frac: f32,
    width_mul: f32,
    cam_x: f32,
    cam_y: f32,
    tint: Color,
) {
    let Some(l) = layer else { return };
    let dw = (sw * width_mul).max(l.w as f32 * 0.5);
    let scale = dw / l.w.max(1) as f32;
    let dh = l.h as f32 * scale;
    let bottom_y = sh * (0.96 - lift_frac) - cam_y * px * 0.02;
    let x0 = (-cam_x * px).rem_euclid(dw) - dw;
    let mut x = x0;
    while x < sw {
        draw.tex_rect(
            l.tex,
            Rect::new(x, bottom_y - dh, dw + 1.0, dh),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            tint,
        );
        x += dw;
    }
}

/// 用安装真实 XNB 绘制天空、星/日月、云与远中近山视差。`day_phase` 为 `day_t / 180` 的循环相位（0=00:00）。
pub fn paint_sky_parallax(
    draw: &mut DrawList,
    atlas: &SkyAtlas,
    sw: f32,
    sh: f32,
    cam_x: f32,
    cam_y: f32,
    dayness: f32,
    biome: BiomeId,
    day_phase: f32,
) {
    let d = dayness.clamp(0.0, 1.0);
    let sky_tint = if matches!(biome, BiomeId::Underworld) {
        Color::rgba(0.42, 0.16, 0.12, 1.0)
    } else {
        Color::rgba(0.22 + 0.78 * d, 0.26 + 0.74 * d, 0.44 + 0.56 * d, 1.0)
    };
    if let Some(sky) = atlas.sky {
        draw.tex_rect(
            sky.tex,
            Rect::new(0.0, 0.0, sw, sh),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            sky_tint,
        );
    } else {
        draw.fill_rect(Rect::new(0.0, 0.0, sw, sh), sky_tint);
    }

    // 星星：只在入夜后出现，按屏幕尺寸均匀撒布并带缓慢视差。
    if !atlas.stars.is_empty() && d < 0.65 {
        let alpha = ((0.65 - d) / 0.65).clamp(0.0, 1.0);
        let span = sw + 120.0;
        for i in 0..46u32 {
            let hx = ((i.wrapping_mul(7919).wrapping_add(137)) % 1000) as f32 / 1000.0;
            let hy = ((i.wrapping_mul(6271).wrapping_add(311)) % 700) as f32 / 1000.0;
            let x = (hx * span - cam_x * 0.012).rem_euclid(span) - 60.0;
            let y = hy * sh * 0.85;
            let star = atlas.stars[(i as usize) % atlas.stars.len()];
            let sz = (sh * 0.016).clamp(8.0, 16.0) * (0.7 + 0.5 * hx);
            draw.tex_rect(
                star.tex,
                Rect::new(x, y, sz, sz),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 1.0, 1.0, alpha),
            );
        }
    }

    let phase = day_phase.rem_euclid(1.0);
    // 白天 04:30..19:30 对应相位 0.1875..0.8125；夜晚 19:30..次日04:30 对应 0.8125..1.1875。
    if let Some(sun) = atlas.sun {
        if phase >= 0.17 && phase <= 0.83 {
            let u = ((phase - 0.1875) / 0.625).clamp(0.0, 1.0);
            let sx = sw * (0.12 + 0.76 * u);
            let sy = sh * (0.60 - 0.46 * (std::f32::consts::PI * u).sin());
            let sz = (sh * 0.11).clamp(36.0, 84.0);
            draw.tex_rect(
                sun.tex,
                Rect::new(sx - sz * 0.5, sy - sz * 0.5, sz, sz),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 1.0, 1.0, (1.0 - (1.0 - d) * 0.3).clamp(0.5, 1.0)),
            );
        }
    }
    if let Some(moon) = atlas.moon {
        let nu = ((phase - 0.8125).rem_euclid(1.0)) / 0.375;
        if (0.0..=1.0).contains(&nu) {
            let mx = sw * (0.12 + 0.76 * nu);
            let my = sh * (0.58 - 0.44 * (std::f32::consts::PI * nu).sin());
            let sz = (sh * 0.08).clamp(28.0, 58.0);
            let frames = (moon.h / moon.w.max(1)).max(1);
            draw.tex_rect(
                moon.tex,
                Rect::new(mx - sz * 0.5, my - sz * 0.5, sz, sz),
                Rect::new(0.0, 0.0, 1.0, 1.0 / frames as f32),
                Color::rgba(0.92, 0.95, 1.0, 1.0),
            );
        }
    }

    // 云：多层小尺寸视差，白昼原色、入夜压暗。
    if !atlas.clouds.is_empty() {
        let ct = 0.25 + 0.75 * d;
        let tint = Color::rgba(ct, ct, (ct * 1.05).min(1.0), 0.72);
        let slots = [
            (0.08f32, 0.07f32, 0.045f32, 0.10f32),
            (0.32, 0.13, 0.03, 0.08),
            (0.55, 0.05, 0.05, 0.11),
            (0.78, 0.16, 0.035, 0.09),
            (0.18, 0.22, 0.028, 0.075),
            (0.68, 0.25, 0.04, 0.095),
            (0.90, 0.19, 0.032, 0.08),
        ];
        for (i, (cx, cy, speed, size_frac)) in slots.iter().enumerate() {
            let c = atlas.clouds[i % atlas.clouds.len()];
            let dw = (sw * size_frac).max(c.w as f32);
            let scale = dw / c.w.max(1) as f32;
            let dh = c.h as f32 * scale;
            let x = (sw * cx + cam_x * 0.0 - cam_x * speed).rem_euclid(sw + dw) - dw * 0.5;
            let y = sh * cy - cam_y * 0.01;
            draw.tex_rect(c.tex, Rect::new(x, y, dw, dh), Rect::new(0.0, 0.0, 1.0, 1.0), tint);
        }
    }

    // 远 → 近山与林带：原版森林组 Background_7 / 8 / 9 / 10 / 11（对应视差 0.15 / 0.22 / 0.40 / 0.43 / 0.49）。
    let mt = 0.45 + 0.55 * d;
    let mtint = Color::rgba(mt, mt, (mt * 1.04).min(1.0), 1.0);
    paint_wrapped_layer(draw, atlas.bg_far, sw, sh, 0.15, 0.14, 0.85, cam_x, cam_y, mtint);
    paint_wrapped_layer(draw, atlas.bg_mid, sw, sh, 0.22, 0.08, 0.95, cam_x, cam_y, mtint);
    paint_wrapped_layer(draw, atlas.bg_near, sw, sh, 0.40, 0.02, 0.95, cam_x, cam_y, mtint);
    paint_wrapped_layer(draw, atlas.bg_ground, sw, sh, 0.43, -0.02, 1.02, cam_x, cam_y, mtint);
    paint_wrapped_layer(draw, atlas.bg_front, sw, sh, 0.49, -0.06, 1.10, cam_x, cam_y, mtint);
}
