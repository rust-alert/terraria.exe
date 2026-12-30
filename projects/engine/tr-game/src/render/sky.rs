//! 视差天空：全部取自安装 `Content/Images` 的真实 XNB（天空色带、日/月、星、云、远山与林带）。

use std::sync::Mutex;

use tr_assets::content_boot::ContentAssets;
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

/// 与 `FastRandom` 同范围的小型确定性发生器，用于星点与云生成。
#[derive(Debug)]
struct StarRng(u64);

impl StarRng {
    fn next(&mut self, max: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 16) as u32) % max.max(1)
    }

    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            return lo;
        }
        lo + self.next((hi - lo) as u32) as i32
    }
}

/// 原版 `Terraria.Cloud` 的背景云字段。
#[derive(Debug, Clone, Copy)]
struct CloudSprite {
    x: f32,
    y: f32,
    scale: f32,
    ty: usize,
    alpha: f32,
}

/// 原版 `Cloud.resetClouds` / `UpdateClouds` / `DrawClouds_*` 的背景云场。
#[derive(Debug)]
struct CloudField {
    rng: StarRng,
    num_clouds: usize,
    clouds: Vec<CloudSprite>,
    initialized: bool,
    last_phase: f32,
    last_cam_x: Option<f32>,
    /// 原版 `Main.windSpeedCurrent` / `windSpeedTarget` / `windCounter` / `extremeWindCounter`。
    wind_current: f32,
    wind_target: f32,
    wind_counter: i32,
    extreme_wind_counter: i32,
    wind_initialized: bool,
    wind_tick_acc: f32,
}

impl Default for CloudField {
    fn default() -> Self {
        Self {
            rng: StarRng(0xC10D_5EED_2026_1227),
            num_clouds: 0,
            clouds: Vec::new(),
            initialized: false,
            last_phase: 0.0,
            last_cam_x: None,
            wind_current: 0.0,
            wind_target: 0.0,
            wind_counter: 0,
            extreme_wind_counter: 0,
            wind_initialized: false,
            wind_tick_acc: 0.0,
        }
    }
}

/// 原版 `Cloud.GetParallax()`。
fn cloud_parallax(scale: f32) -> f32 {
    let (num, mut num2) = if scale < 1.0 {
        (0.07, (scale + 0.15 + 1.0) / 2.0)
    } else if scale <= 1.15 {
        (0.19, scale - 0.075)
    } else {
        (0.23, scale - 0.15 - 0.075)
    };
    num2 *= num2;
    num * num2
}

impl CloudField {
    /// 原版 `Main.ResetWindCounter`。
    fn reset_wind_counter(&mut self, reset_extreme: bool) {
        self.wind_counter = self.rng.range(900, 2701);
        if reset_extreme {
            self.extreme_wind_counter = self.rng.range(10, 31);
        }
    }

    /// 单个原版 60Hz tick 的 `Main.UpdateWeather` 风场更新。
    fn step_wind(&mut self, strong_player: bool) {
        if !self.wind_initialized {
            self.wind_initialized = true;
            self.wind_current = self.rng.range(-800, 801) as f32 * 0.001;
            self.wind_target = self.wind_current;
            self.reset_wind_counter(true);
        }
        let max_target = 0.8f32;
        let step = 0.0003f32 + (self.wind_target - self.wind_current).abs() * 0.0015;
        if self.wind_current < self.wind_target {
            self.wind_current = (self.wind_current + step).min(self.wind_target);
        } else if self.wind_current > self.wind_target {
            self.wind_current = (self.wind_current - step).max(self.wind_target);
        }
        self.wind_counter -= 1;
        if self.wind_counter <= 0 {
            let old_sign = if self.wind_target < 0.0 { -1.0 } else { 1.0 };
            let r = self.rng.next(4);
            if r == 0 {
                self.wind_target += self.rng.range(-25, 26) as f32 * 0.001;
            } else if self.rng.next(2) == 0 {
                self.wind_target += self.rng.range(-50, 51) as f32 * 0.001;
            } else {
                self.wind_target += self.rng.range(-100, 101) as f32 * 0.001;
            }
            if !strong_player && self.wind_target.abs() > 0.35 {
                self.wind_target = 0.35 * self.wind_target.signum();
            }
            self.extreme_wind_counter -= 1;
            if self.extreme_wind_counter <= 0 {
                self.reset_wind_counter(true);
                if self.rng.next(30) < 13 {
                    if self.rng.next(2) == 0 {
                        self.wind_target = 0.0;
                        self.wind_counter = self.rng.range(7200, 28801);
                    } else {
                        self.wind_target = self.rng.range(-200, 201) as f32 * 0.001;
                    }
                } else if self.rng.next(20) < 13 {
                    self.wind_target = self.rng.range(-400, 401) as f32 * 0.001;
                } else {
                    self.wind_target = self.rng.range(-850, 851) as f32 * 0.001;
                }
                if !strong_player && self.wind_target.abs() > 0.35 {
                    self.wind_target = 0.35 * self.wind_target.signum();
                }
                if self.wind_target.abs() > 0.3 {
                    self.extreme_wind_counter += self.rng.range(5, 11);
                }
                if self.wind_target.abs() > 0.5 {
                    self.extreme_wind_counter += self.rng.range(10, 21);
                }
                if self.wind_target.abs() > 0.7 {
                    self.extreme_wind_counter += self.rng.range(15, 31);
                }
            } else {
                self.reset_wind_counter(false);
            }
            if self.rng.next(3) != 0
                && ((old_sign < 0.0 && self.wind_target > 0.0)
                    || (old_sign > 0.0 && self.wind_target < 0.0))
            {
                self.wind_target *= -1.0;
            }
        }
        self.wind_target = self.wind_target.clamp(-max_target, max_target);
    }

    fn advance_wind(&mut self, ticks: f32, strong_player: bool) {
        self.wind_tick_acc += ticks.max(0.0);
        let mut steps = self.wind_tick_acc.floor() as i32;
        self.wind_tick_acc -= steps as f32;
        steps = steps.min(64);
        for _ in 0..steps {
            self.step_wind(strong_player);
        }
    }

    fn spawn_cloud(&mut self, sw: f32, sh: f32, layers: &[SkyLayer]) -> bool {
        if self.clouds.len() >= 200 || layers.is_empty() {
            return false;
        }
        // 原版 `Cloud.addCloud`：scale Next(70,131)*0.01，再限制到 0.7..1.3。
        let scale = ((70 + self.rng.next(61)) as f32 * 0.01).clamp(0.7, 1.3);
        // 原版 `Cloud.Update` 将恰好 1.0 / 1.15 的缩放挪开 0.0001，避免取整伪影。
        let scale = if scale == 1.0 || scale == 1.15 {
            scale - 0.0001
        } else {
            scale
        };
        let mut y = self
            .rng
            .range(((-sh * 0.25) as i32), ((sh * 0.15) as i32) + 1) as f32;
        if self.rng.next(3) == 0 {
            y -= self.rng.next((sh * 0.1).max(1.0) as u32) as f32;
        }
        let mut ty = self.rng.next(4) as usize;
        if scale < 1.0
            && y < -sh * 0.15
            && self.num_clouds <= 80
        {
            let idx = 9 + self.rng.next(5) as usize;
            if idx < layers.len() {
                ty = idx;
            }
        } else if ((scale < 1.15 && y < -sh * 0.3)
            || (scale < 0.85 && y < sh * 0.15))
            && self.num_clouds > 70
        {
            let idx = 4 + self.rng.next(5) as usize;
            if idx < layers.len() {
                ty = idx;
            }
        } else if y > -sh * 0.15 && self.rng.next(2) == 0 && self.num_clouds > 20 {
            let idx = 14 + self.rng.next(4) as usize;
            if idx < layers.len() {
                ty = idx;
            }
        }
        // 原版 `Cloud.addCloud` 按 `Main.windSpeedCurrent` 决定生成侧留白。
        let wind = self.wind_current;
        let x_lo = if wind > 0.0 { -500 } else { -300 };
        let x_hi = sw as i32 + if wind < 0.0 { 500 } else { 300 };
        let x = self.rng.range(x_lo, x_hi + 1) as f32;
        let layer = layers[ty.min(layers.len() - 1)];
        let w = layer.w as f32 * scale;
        let h = layer.h as f32 * scale;
        for c in &self.clouds {
            let lw = layers[c.ty.min(layers.len() - 1)].w as f32 * c.scale;
            let lh = layers[c.ty.min(layers.len() - 1)].h as f32 * c.scale;
            if x < c.x + lw && x + w > c.x && y < c.y + lh && y + h > c.y {
                return false;
            }
        }
        self.clouds.push(CloudSprite {
            x,
            y,
            scale,
            ty,
            alpha: 1.0,
        });
        true
    }

    fn ensure_init(&mut self, sw: f32, sh: f32, layers: &[SkyLayer]) {
        if self.initialized {
            return;
        }
        self.initialized = true;
        // 原版世界生成 `Main.numClouds = genRand.Next(10, 200)`。
        self.num_clouds = 10 + self.rng.next(190) as usize;
        let mut attempts = 0;
        while self.clouds.len() < self.num_clouds && attempts < 4000 {
            attempts += 1;
            self.spawn_cloud(sw, sh, layers);
        }
    }

    fn update(
        &mut self,
        phase: f32,
        cam_x: f32,
        sw: f32,
        sh: f32,
        layers: &[SkyLayer],
        strong_player: bool,
    ) {
        self.ensure_init(sw, sh, layers);
        let mut dp = phase - self.last_phase;
        if dp < 0.0 {
            dp += 1.0;
        }
        // 本重写一天 180 秒，原版一天 86400 tick，换算成原版 dayRate 尺度。
        let ticks = (dp * 86400.0).clamp(0.0, 8640.0);
        self.last_phase = phase;
        let cam_dx = self.last_cam_x.map_or(0.0, |p| cam_x - p);
        self.last_cam_x = Some(cam_x);
        self.advance_wind(ticks, strong_player);
        for c in &mut self.clouds {
            let sp = cloud_parallax(c.scale);
            c.x += self.wind_current * 9.0 * sp * ticks;
            c.x -= cam_dx * sp;
            if c.alpha < 1.0 {
                c.alpha = (c.alpha + 0.001 * ticks).min(1.0);
            }
        }
        let swi = sw as i32;
        self.clouds.retain(|c| {
            let lw = layers
                .get(c.ty.min(layers.len().saturating_sub(1)))
                .map(|l| l.w as f32 * c.scale)
                .unwrap_or(0.0);
            c.x + lw >= -600.0 && c.x <= swi as f32 + 600.0
        });
        self.clouds.sort_by(|a, b| a.scale.total_cmp(&b.scale));
        let mut attempts = 0;
        while self.clouds.len() < self.num_clouds && attempts < 8 {
            attempts += 1;
            if !self.spawn_cloud(sw, sh, layers) {
                break;
            }
        }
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
    cloud_layers: Vec<SkyLayer>,
    cloud_field: Mutex<CloudField>,
    bg_mount_far: Option<SkyLayer>,
    bg_mount_near: Option<SkyLayer>,
    bg_forest_far: Option<SkyLayer>,
    bg_forest_mid: Option<SkyLayer>,
    bg_forest_near: Option<SkyLayer>,
    /// 原版森林地下背景组（`OldDrawBackground` case 0）：`Background_1` 地表唇边 + `Background_2` 洞穴土壁。
    bg_cave_lip: Option<SkyLayer>,
    bg_cave_fill: Option<SkyLayer>,
    ready: bool,
}

impl SkyAtlas {
    pub fn new() -> Self {
        Self::default()
    }

    /// 交还天空、日月星、云层与全部背景层纹理并重置装载状态。
    pub fn release(&mut self, draw: &mut DrawList) {
        let mut ids = Vec::new();
        for layer in [
            self.sky.as_ref(),
            self.sun.as_ref(),
            self.moon.as_ref(),
            self.bg_mount_far.as_ref(),
            self.bg_mount_near.as_ref(),
            self.bg_forest_far.as_ref(),
            self.bg_forest_mid.as_ref(),
            self.bg_forest_near.as_ref(),
            self.bg_cave_lip.as_ref(),
            self.bg_cave_fill.as_ref(),
        ]
        .into_iter()
        .flatten()
        .chain(self.stars.iter())
        .chain(self.cloud_layers.iter())
        {
            ids.push(layer.tex);
        }
        for id in ids {
            draw.release_texture(id);
        }
        *self = Self::default();
    }

    /// 原版森林地下背景贴图（`Background_1` 唇边、`Background_2` 洞穴土壁）。
    pub(crate) fn cave_layers(&self) -> (Option<SkyLayer>, Option<SkyLayer>) {
        (self.bg_cave_lip, self.bg_cave_fill)
    }

    /// 原版 `Main.WindForVisuals` / `Main.windSpeedCurrent`，供树冠等视觉摆动读取。
    pub fn wind_current(&self) -> f32 {
        self.cloud_field
            .lock()
            .map(|f| f.wind_current)
            .unwrap_or(0.0)
    }

    pub fn ensure(&mut self, draw: &mut DrawList, assets: &tr_assets::content_boot::ContentAssets) {
        if self.ready {
            return;
        }
        self.ready = true;
        let root = assets.install_root.as_deref();
        if let Some(root) = root {
            let images = root.join("Content").join("Images");
            self.sky = upload_path(draw, assets, Some(images.join("Background_0.xnb")).as_deref());
            self.sun = upload_path(draw, assets, Some(images.join("Sun.xnb")).as_deref());
            self.moon = upload_path(draw, assets, Some(images.join("Moon_0.xnb")).as_deref());
            self.star_sprites = spawn_star_field(0x5EED_1234_ABCD_0001);
        for i in 0..4 {
            if let Some(s) = upload_path(draw, assets, Some(images.join(format!("Star_{i}.xnb"))).as_deref()) {
                self.stars.push(s);
            }
        }
        }
        if let Some(root) = root {
            let images = root.join("Content").join("Images");
            // 原版 `TextureAssets.Cloud[0..21]`：普通云 0..3、中距 4..8、远云 9..13、近云 14..17、风雨云 18..21。
            for i in 0..22 {
                let p = images.join(format!("Cloud_{i}.xnb"));
                if let Some(c) = upload_path(draw, assets, Some(p.as_path())) {
                    self.cloud_layers.push(c);
                }
            }
        }
        if let Some(root) = root {
            let images = root.join("Content").join("Images");
            // 原版森林 bgStyle=0 默认组（WorldGen.SetForestBGSet）：山层 7/8，林带层 9/10/11。
            self.bg_mount_far = upload_path(draw, assets, Some(images.join("Background_7.xnb").as_path()));
            self.bg_mount_near = upload_path(draw, assets, Some(images.join("Background_8.xnb").as_path()));
            self.bg_forest_far = upload_path(draw, assets, Some(images.join("Background_9.xnb").as_path()));
            self.bg_forest_mid = upload_path(draw, assets, Some(images.join("Background_10.xnb").as_path()));
            self.bg_forest_near = upload_path(draw, assets, Some(images.join("Background_11.xnb").as_path()));
            // 原版 `OldDrawBackground` 森林 undergroundBackground=0：array3[0]=1, array3[1]=2。
            self.bg_cave_lip = upload_path(draw, assets, Some(images.join("Background_1.xnb").as_path()));
            self.bg_cave_fill = upload_path(draw, assets, Some(images.join("Background_2.xnb").as_path()));
        }
        tracing::info!(
            sky = self.sky.is_some(),
            sun = self.sun.is_some(),
            moon = self.moon.is_some(),
            stars = self.stars.len(),
            clouds = self.cloud_layers.len(),
            mountains = self.bg_mount_far.is_some(),
            cave_bg = self.bg_cave_fill.is_some(),
            "天空真实 XNB 图层已上传"
        );
    }
}

fn upload_path(draw: &mut DrawList, assets: &ContentAssets, path: Option<&std::path::Path>) -> Option<SkyLayer> {
    let path = path?;
    if !path.is_file() {
        return None;
    }
    let tex = assets.decode_xnb(path).ok()?;
    if tex.width == 0 || tex.height == 0 {
        return None;
    }
    draw.create_texture(tex.width, tex.height, tex.rgba)
        .ok()
        .map(|tex_id| SkyLayer { tex: tex_id, w: tex.width, h: tex.height })
}

fn tiled_layer_span(
    layer_w: f32,
    layer_h: f32,
    sw: f32,
    cam_x: f32,
    top_y: f32,
    scale: f32,
    parallax: f32,
) -> Option<(f32, f32, f32, f32, i32)> {
    let width_scaled = (layer_w * scale).trunc();
    // 原版 `bgW = (int)(backgroundWidth * bgScale)`、`bgTop = (int)(...)`、
    // `bgStart = (int)(...)`：整张背景按整数像素步长平铺。Spark 使用线性过滤，
    // 若步长取截断值而四边形宽取浮点值，每块会重叠 0.3~0.6px 形成竖直接缝；
    // 按同一整数宽高绘制，相邻块共享同一条像素边。
    let height_scaled = (layer_h * scale).trunc();
    if width_scaled < 1.0 || height_scaled < 1.0 {
        return None;
    }
    let displaced = cam_x * parallax;
    let rem = displaced - (displaced / width_scaled).round() * width_scaled;
    let start = (-rem - width_scaled * 0.5).trunc();
    let top = top_y.trunc();
    let loops = (sw / width_scaled).floor() as i32 + 2;
    Some((start, top, width_scaled, height_scaled, loops))
}

/// 原版背景平铺：`bgStartX = -IEEERemainder(camX * parallax, widthScaled) - widthScaled / 2`，
/// 贴图左上角锚定 `bgTopY`，按 `bgScale` 放大，循环 `screenWidth / widthScaled + 2` 次。
#[allow(clippy::too_many_arguments)]
fn paint_tiled_layer(
    draw: &mut DrawList,
    layer: Option<SkyLayer>,
    sw: f32,
    cam_x: f32,
    top_y: f32,
    scale: f32,
    parallax: f32,
    tint: Color,
) {
    let Some(l) = layer else { return };
    let Some((start, top, dw, dh, loops)) =
        tiled_layer_span(l.w as f32, l.h as f32, sw, cam_x, top_y, scale, parallax)
    else {
        return;
    };
    for i in 0..loops {
        draw.tex_rect(
            l.tex,
            Rect::new(start + dw * i as f32, top, dw, dh),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            tint,
        );
    }
}

/// 原版 `Draw()` 里传给 `DrawStarsInBackground` / `DrawSunAndMoon` 的 `sceneArea.bgTopY`。
fn celestial_scene_bg_top(cam_y: f32, surface_tile: i32) -> f32 {
    let denom = surface_tile.max(1) as f32 * 16.0 - 600.0;
    if denom.abs() < 1e-3 {
        0.0
    } else {
        (-cam_y / denom) * 200.0
    }
}

/// 原版 `Cloud.UpdateClouds` 更新后的三个绘制通道。
#[allow(clippy::too_many_arguments)]
fn paint_cloud_pass(
    draw: &mut DrawList,
    clouds: &[CloudSprite],
    layers: &[SkyLayer],
    pass: u8,
    sh: f32,
    sc_adj: f32,
    num3: f32,
    bg_top: f32,
    sky_tint: Color,
) {
    if layers.is_empty() {
        return;
    }
    for c in clouds {
        let cy = match pass {
            1 if c.scale < 1.0 => c.y + num3 * 750.0 + 830.0 + sc_adj,
            2 if (1.0..1.15).contains(&c.scale) => {
                c.y * (sh / 600.0) + (bg_top - 50.0) + 200.0
            }
            3 if c.scale >= 1.15 => {
                c.y * (sh / 600.0) - 100.0 + bg_top * 1.01 - 150.0
            }
            _ => continue,
        };
        draw_cloud_sprite(
            draw,
            layers[c.ty.min(layers.len() - 1)],
            c,
            cy,
            sky_tint,
            pass,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_cloud_sprite(
    draw: &mut DrawList,
    layer: SkyLayer,
    c: &CloudSprite,
    final_y: f32,
    sky_tint: Color,
    pass: u8,
) {
    let w = layer.w as f32 * c.scale;
    let h = layer.h as f32 * c.scale;
    let off_x = layer.w as f32 * (1.0 - c.scale) * 0.5;
    let off_y = layer.h as f32 * (1.0 - c.scale) * 0.5;
    // 原版 `Cloud.cloudColor(ColorOfTheSkies)`。
    let k = (c.scale * c.alpha).min(1.0);
    let mut r = sky_tint.r * k;
    let mut g = sky_tint.g * k;
    let b = sky_tint.b * k;
    // 原版 `NextHorizonRenderer.OriginalColorsForCloud` pass 1。
    if pass == 1 {
        r *= c.scale * 0.8;
        g *= (c.scale + 1.0) / 2.0 * 0.9;
    }
    draw.tex_rect(
        layer.tex,
        Rect::new(c.x + off_x, final_y + off_y, w, h),
        Rect::new(0.0, 0.0, 1.0, 1.0),
        Color::rgba(r.min(1.0), g.min(1.0), b.min(1.0), (sky_tint.a * k).min(1.0)),
    );
}

fn day_time_for_phase(phase: f32) -> bool {
    (0.1875..0.8125).contains(&phase.rem_euclid(1.0))
}

fn celestial_time_ticks(phase: f32, day_time: bool) -> f32 {
    let phase = phase.rem_euclid(1.0);
    if day_time {
        (phase - 0.1875) * 86400.0
    } else {
        (phase - 0.8125).rem_euclid(1.0) * 86400.0
    }
}

/// 原版 `Main.ComputeScAdj`。
fn surface_sc_adj(sh: f32, cam_y: f32, surface_tile: i32, world_height: i32) -> f32 {
    let surface_px = surface_tile.max(1) as f32 * 16.0;
    let num = surface_px / (cam_y + sh).max(1.0);
    let mut n2 = world_height.max(1) as f32 * 16.0 * 0.15 - cam_y;
    if n2 < 0.0 {
        n2 = 0.0;
    }
    n2 *= 0.00025;
    let sq = n2 * n2;
    let num = num * (0.45 - sq);
    if world_height <= 1200 {
        num * -500.0
    } else if world_height <= 1800 {
        num * -300.0
    } else {
        num * -150.0
    }
}

/// 原版 `DrawSurfaceBG` 的 `backgroundTopMagicNumber = -(screenPosition.Y - 300) / (worldSurface * 16)`。
fn surface_num3(cam_y: f32, surface_tile: i32) -> f32 {
    let surface_px = surface_tile.max(1) as f32 * 16.0;
    (-(cam_y - 300.0) / surface_px).clamp(-2.0, 2.0)
}

/// 标题/菜单背景：按原版 `Main.DrawMenu` 的相机与时间基准，走同一套真实天空/日月/云/山/林绘制。
///
/// 原版标题并非独立拼图，而是真实世界在 `screenPosition.Y = worldSurface*16 - screenHeight`
/// 处的背景绘制，`screenPosition.X` 每 tick 推进 `MenuXMovement = 4` 像素。
pub fn paint_title_backdrop(
    draw: &mut DrawList,
    atlas: &SkyAtlas,
    sw: f32,
    sh: f32,
    t: f32,
    world_surface: i32,
    world_height: i32,
) {
    let cam_y = world_surface as f32 * 16.0 - sh;
    // 4px/tick * 60tick/s。
    let cam_x = (t * 240.0).rem_euclid(1.0e7);
    // 以 24 分钟/游戏日推进，使云风场在标题屏按原版 dayRate=1 流动。
    let phase = (0.25 + t / 1440.0).rem_euclid(1.0);
    paint_sky_parallax(
        draw,
        atlas,
        sw,
        sh,
        cam_x,
        cam_y,
        world_surface,
        world_height,
        1.0,
        BiomeId::Forest,
        phase,
        // 标题屏没有活动玩家，原版 `flag` 为 false，强风被压到 0.35。
        false,
    );
}

/// 用安装真实 XNB 绘制天空、星/日月、云与远中近山视差。`day_phase` 为 `day_t / 180` 的循环相位（0=00:00）。
#[allow(clippy::too_many_arguments)]
pub fn paint_sky_parallax(
    draw: &mut DrawList,
    atlas: &SkyAtlas,
    sw: f32,
    sh: f32,
    cam_x: f32,
    cam_y: f32,
    surface_tile: i32,
    world_height: i32,
    dayness: f32,
    biome: BiomeId,
    day_phase: f32,
    strong_player: bool,
) {
    let d = dayness.clamp(0.0, 1.0);
    let sky_tint = if matches!(biome, BiomeId::Underworld) {
        Color::rgba(0.42, 0.16, 0.12, 1.0)
    } else {
        Color::rgba(0.22 + 0.78 * d, 0.26 + 0.74 * d, 0.44 + 0.56 * d, 1.0)
    };
    let scene_bg_top = celestial_scene_bg_top(cam_y, surface_tile);
    // 原版 `Draw()`：`TextureAssets.Background[0]` 按原生 48px 宽横向平铺，纵向拉伸到 max(screenH, texH)。
    if let Some(sky) = atlas.sky {
        let w = sky.w as f32;
        if w >= 1.0 {
            let displaced = cam_x * 0.1;
            let rem = displaced - (displaced / w).round() * w;
            let start = (-rem - w * 0.5).trunc();
            let h = sh.max(sky.h as f32);
            let loops = (sw / w).floor() as i32 + 2;
            for i in 0..loops {
                draw.tex_rect(
                    sky.tex,
                    Rect::new(start + w * i as f32, scene_bg_top, w, h),
                    Rect::new(0.0, 0.0, 1.0, 1.0),
                    sky_tint,
                );
            }
        }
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
            let cy = scene_bg_top + star.y / 1200.0 * sh;
            draw.tex_rect(
                layer.tex,
                Rect::new(cx - dw * 0.5, cy - dh * 0.5, dw, dh),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 1.0, 1.0, alpha * tw),
            );
        }
    }

    let phase = day_phase.rem_euclid(1.0);
    // 原版 `Main.dayTime/time`：白天 04:30..19:30 用 54000 tick，夜晚 19:30..04:30 用 32400 tick。
    let day_time = day_time_for_phase(phase);
    let time = celestial_time_ticks(phase, day_time);
    // 原版 `Main.DrawSunAndMoon`：日月按线性 x 与平方纵向偏移，不使用正弦弧。
    if let Some(sun) = atlas.sun {
        if day_time {
            let u = (time / 54000.0).clamp(0.0, 1.0) as f32;
            let sx = u * (sw + sun.w as f32 * 2.0) - sun.w as f32;
            let k = (u * 2.0 - 1.0).abs();
            let sy = scene_bg_top + k * k * 250.0 + 180.0;
            let scale = (1.2 - k * k * 0.4) * 1.1;
            let dw = sun.w as f32 * scale;
            let dh = sun.h as f32 * scale;
            draw.tex_rect(
                sun.tex,
                Rect::new(sx - dw * 0.5, sy - dh * 0.5, dw, dh),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 1.0, 1.0, 1.0),
            );
        }
    }
    if let Some(moon) = atlas.moon {
        if !day_time {
            let u = (time / 32400.0).clamp(0.0, 1.0) as f32;
            let mx = u * (sw + moon.w as f32 * 2.0) - moon.w as f32;
            let k = (u * 2.0 - 1.0).abs();
            let my = scene_bg_top + k * k * 250.0 + 180.0;
            let scale = 1.2 - k * k * 0.4;
            let dw = moon.w as f32 * scale;
            let dh = moon.h as f32 * scale;
            let frames = (moon.h / moon.w.max(1)).max(1) as f32;
            draw.tex_rect(
                moon.tex,
                Rect::new(mx - dw * 0.5, my - dh * 0.5, dw, dh),
                Rect::new(0.0, 0.0, 1.0, 1.0 / frames),
                Color::rgba(0.92, 0.95, 1.0, 1.0),
            );
        }
    }

    // 原版 `DrawSurfaceBG_BackMountainsStep1/2` 与 `DrawSurfaceBG_Forest`：
    // 森林 bgStyle=0 山层 7/8，林带 9/10/11；bgGlobalScaleMultiplier = 2。
    let surface_px = surface_tile.max(1) as f32 * 16.0;
    let above_surface = cam_y < surface_px + 16.0;
    let sc_adj = surface_sc_adj(sh, cam_y, surface_tile, world_height);
    let num3 = surface_num3(cam_y, surface_tile);
    let bg_top = num3 * 1200.0 + 1190.0 + sc_adj;
    let y_mount_far = num3 * 1300.0 + 1090.0 + sc_adj;
    let y_mount_near = num3 * 1400.0 + 1260.0 + sc_adj;
    let y_forest_far = num3 * 1800.0 + 1500.0 + sc_adj;
    let y_forest_mid = num3 * 1950.0 + 1750.0 + sc_adj;
    let y_forest_near = num3 * 2100.0 + 2000.0 + sc_adj;
    let clouds = if atlas.cloud_layers.is_empty() {
        None
    } else {
        atlas.cloud_field.lock().ok()
    };
    if let Some(mut field) = clouds {
        field.update(day_phase, cam_x, sw, sh, &atlas.cloud_layers, strong_player);
        if above_surface {
            paint_cloud_pass(
                draw, &field.clouds, &atlas.cloud_layers, 1, sh, sc_adj, num3, bg_top,
                sky_tint,
            );
            paint_tiled_layer(
                draw, atlas.bg_mount_far, sw, cam_x, y_mount_far, 2.0, 0.15, sky_tint,
            );
            paint_cloud_pass(
                draw, &field.clouds, &atlas.cloud_layers, 2, sh, sc_adj, num3, bg_top,
                sky_tint,
            );
            paint_tiled_layer(
                draw, atlas.bg_mount_near, sw, cam_x, y_mount_near, 2.3, 0.20, sky_tint,
            );
            paint_cloud_pass(
                draw, &field.clouds, &atlas.cloud_layers, 3, sh, sc_adj, num3, bg_top,
                sky_tint,
            );
        }
    } else if above_surface {
        paint_tiled_layer(
            draw, atlas.bg_mount_far, sw, cam_x, y_mount_far, 2.0, 0.15, sky_tint,
        );
        paint_tiled_layer(
            draw, atlas.bg_mount_near, sw, cam_x, y_mount_near, 2.3, 0.20, sky_tint,
        );
    }
    if above_surface {
        paint_tiled_layer(
            draw, atlas.bg_forest_far, sw, cam_x, y_forest_far, 2.5, 0.40, sky_tint,
        );
        paint_tiled_layer(
            draw, atlas.bg_forest_mid, sw, cam_x, y_forest_mid, 2.62, 0.43, sky_tint,
        );
        paint_tiled_layer(
            draw, atlas.bg_forest_near, sw, cam_x, y_forest_near, 2.68, 0.49, sky_tint,
        );
    }
}

#[cfg(test)]
mod star_field_tests {
    use super::{
        celestial_time_ticks, cloud_parallax, day_time_for_phase, spawn_star_field, tiled_layer_span,
        CloudField,
    };

    #[test]
    fn tiled_background_blocks_are_integer_and_share_edges_without_overlap_or_gap() {
        // 原版 `bgW=(int)(w*scale)`、`bgStart=(int)(...)`、`bgTop=(int)(...)`。
        // 旧实现按浮点宽高绘制却以截断宽步进，相邻块在 2.3/2.5/2.62/2.68 等倍率下
        // 重叠 0.3~0.6px 出现竖直接缝；这里锁定所有倍率下的整数共享边几何。
        for (w, h) in [(1024.0_f32, 512.0_f32), (1280.0, 720.0), (1680.0, 760.0)] {
            for scale in [1.0_f32, 1.5, 1.85, 2.3, 2.5, 2.62, 2.68] {
                for (sw, cam_x, parallax) in [
                    (1280.0_f32, 0.0_f32, 0.3_f32),
                    (1920.0, 537.25, 0.88),
                    (2560.0, -303.7, 0.2),
                ] {
                    let (start, top, dw, dh, loops) =
                        tiled_layer_span(w, h, sw, cam_x, -13.37, scale, parallax).expect("span");
                    assert_eq!(dw, dw.trunc(), "宽必须整数 scale={scale}");
                    assert_eq!(dh, dh.trunc(), "高必须整数 scale={scale}");
                    assert_eq!(top, top.trunc());
                    assert_eq!(start, start.trunc());
                    assert!(loops >= 2);
                    for i in 0..loops - 1 {
                        let right = start + dw * i as f32 + dw;
                        let next_left = start + dw * (i + 1) as f32;
                        assert_eq!(right, next_left, "相邻块必须共享整数边 scale={scale} i={i}");
                    }
                }
            }
        }
    }

    #[test]
    fn cloud_wind_follows_vanilla_target_smoothing_and_bounds() {
        let mut field = CloudField::default();
        field.wind_initialized = true;
        field.wind_current = 0.0;
        field.wind_target = 0.8;
        field.wind_counter = 1000;
        field.extreme_wind_counter = 50;
        field.step_wind(true);
        // 按 0.0003+差值*0.0015 逼近目标。
        assert!(field.wind_target <= 0.8);
        let target = field.wind_target;
        let expected = 0.0003 + (target - 0.0).abs() * 0.0015;
        assert!((field.wind_current - expected).abs() < 1e-6);

        let mut field = CloudField::default();
        field.wind_initialized = true;
        field.wind_current = -0.2;
        field.wind_target = -0.2;
        field.wind_counter = 1_000_000;
        field.advance_wind(120.0, true);
        assert!((field.wind_current + 0.2).abs() < 1e-6);
        assert!(field.wind_current.abs() <= 0.8);
    }

    #[test]
    fn wind_target_is_capped_without_strong_player() {
        let mut field = CloudField::default();
        field.wind_initialized = true;
        field.wind_current = 0.8;
        field.wind_target = 0.8;
        field.wind_counter = 1;
        field.extreme_wind_counter = 50;
        field.step_wind(false);
        assert!(field.wind_target.abs() <= 0.35 + 1e-6, "无 120+ 生命玩家时强风应被压到 0.35 以内");
    }

    #[test]
    fn celestial_time_matches_vanilla_day_night_ticks() {
        assert!(day_time_for_phase(0.25));
        assert!(!day_time_for_phase(0.0));
        assert!((celestial_time_ticks(0.1875, true) - 0.0).abs() < 1e-3);
        assert!((celestial_time_ticks(0.25, true) - 5400.0).abs() < 1e-3);
        assert!((celestial_time_ticks(0.8125, false) - 0.0).abs() < 1e-3);
        assert!((celestial_time_ticks(0.0, false) - 16200.0).abs() < 1e-3);
    }

    #[test]
    fn cloud_parallax_matches_vanilla_three_scale_bands() {
        let far = cloud_parallax(0.7);
        let mid = cloud_parallax(1.0);
        let near = cloud_parallax(1.2);
        assert!((far - 0.07 * 0.925 * 0.925).abs() < 1e-5);
        assert!((mid - 0.19 * 0.925 * 0.925).abs() < 1e-5);
        assert!((near - 0.23 * 0.975 * 0.975).abs() < 1e-5);
        assert!(far < mid && mid < near);
    }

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
