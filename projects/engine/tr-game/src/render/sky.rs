//! 视差天空：全部取自安装 `Content/Images` 的真实 XNB（天空色带、日/月、星、云、远山与林带）。

use spark_types::{Color, Rect};
use spark_renderer::{DrawList, TextureId};
use tr_world::BiomeId;

/// 原版 `Terraria.Star` 的绘制字段（`Star.SpawnStars` 的坐标 / 缩放 / 类型 / 闪烁）。
#[derive(Debug, Clone, Copy)]
struct StarSprite {
    x: f32,
    y: f32,
    scale: f32,
    texture_type: usize,
    twinkle: f32,
    twinkle_speed: f32,
}

/// 与 `FastRandom` 同范围的小型确定性发生器，仅用于生成星点表。
struct StarRng(u64);

impl StarRng {
    fn next(&mut self, max: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 16) as u32) % max.max(1)
    }
}

/// 对齐原版 `Star.SpawnStars`：数量 200..399、X 0..1920、Y 0..1200、
/// scale `Next(70,130)*0.006`、type `Next(0,4)`、twinkle `Next(60,101)*0.01`、
/// twinkleSpeed `Next(30,110)*0.0001`（随机反向）。
fn spawn_star_field(seed: u64) -> Vec<StarSprite> {
    let mut rng = StarRng(seed);
    let count = 200 + rng.next(200);
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let x = rng.next(1921) as f32;
        let y = rng.next(1201) as f32;
        let scale = rng.next(60) as f32 * 0.006 + 70.0 * 0.006;
        let texture_type = rng.next(4) as usize;
        let twinkle = rng.next(41) as f32 * 0.01 + 0.6;
        let mut twinkle_speed = (rng.next(80) as f32 + 30.0) * 0.0001;
        if rng.next(2) == 0 {
            twinkle_speed = -twinkle_speed;
        }
        out.push(StarSprite {
            x,
            y,
            scale,
            texture_type,
            twinkle,
            twinkle_speed,
        });
    }
    out
}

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
    star_sprites: Vec<StarSprite>,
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
            self.star_sprites = spawn_star_field(0x5EED_1234_ABCD_0001);
        for i in 0..4 {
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

    // 星星：按原版 `Star.SpawnStars` / `DrawStarsInBackground` 的坐标与缩放绘制。
    if !atlas.stars.is_empty() && d < 0.65 {
        let alpha = ((0.65 - d) / 0.65).clamp(0.0, 1.0);
        let ticks = day_phase.max(0.0) * 60.0 * 360.0;
        for star in &atlas.star_sprites {
            // 原版 twinkle 在 0.6..1.0 之间往返。
            let span = 0.8f32;
            let phase = (star.twinkle - 0.6 + star.twinkle_speed * ticks).rem_euclid(span);
            let tw = 0.6 + if phase <= 0.4 { phase } else { span - phase };
            let layer = atlas.stars[star.texture_type % atlas.stars.len()];
            let dw = layer.w as f32 * star.scale * tw;
            let dh = layer.h as f32 * star.scale * tw;
            let cx = star.x / 1920.0 * sw;
            let cy = star.y / 1200.0 * sh;
            draw.tex_rect(
                layer.tex,
                Rect::new(cx - dw * 0.5, cy - dh * 0.5, dw, dh),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 1.0, 1.0, alpha * tw),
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

#[cfg(test)]
mod star_field_tests {
    use super::spawn_star_field;

    #[test]
    fn star_field_matches_vanilla_spawn_ranges() {
        let stars = spawn_star_field(0x5EED_1234_ABCD_0001);
        assert!((200..400).contains(&stars.len()));
        for s in &stars {
            assert!((0.0..=1920.0).contains(&s.x));
            assert!((0.0..=1200.0).contains(&s.y));
            assert!((0.42..=0.78).contains(&s.scale));
            assert!(s.texture_type < 4);
            assert!((0.6..=1.0).contains(&s.twinkle));
            let speed = s.twinkle_speed.abs();
            assert!((0.003..=0.011).contains(&speed));
        }
    }
}
