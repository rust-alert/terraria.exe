//! 标题根菜单铬件：Logo、分层远景、月相帧、云、指针。
//!
//! 贴图来自用户 `Content/Images`。禁止把 `Background_0`（天空色带）当远景层，
//! 也禁止把整张 `Moon_0` 月相条带当成单枚月亮。
//!
//! 必需槽位（Logo / 任一层远景 / 至少一朵云 / 光标）失败时进入诊断态，
//! 不再静默画「看起来像成品」的残缺菜单。

use std::path::Path;

use spark_types::{Color, Rect};
use spark_renderer::{DrawList, HudCanvas, TextureId};

use tr_assets::content_boot::ContentAssets;
use tr_assets::{TextureFailKind, classify_texture_error, decode_texture_file};

#[derive(Debug, Clone, Copy)]
struct Tex {
    id: TextureId,
    w: u32,
    h: u32,
}

/// 单个标题槽位的装载结果。
#[derive(Debug, Clone)]
pub struct TitleSlotReport {
    /// 稳定槽位名（`logo` / `far` / …）。
    pub slot: &'static str,
    /// 期望或实际路径（缺失时仍写期望文件名）。
    pub path: String,
    /// 是否上传成功。
    pub ok: bool,
    /// 失败分类；成功时为 `None`。
    pub kind: Option<TextureFailKind>,
    /// 原始错误文案。
    pub detail: Option<String>,
    /// 是否为标题屏必需槽（失败则进诊断态）。
    pub required: bool,
}

/// 标题屏 GPU 贴图缓存。
#[derive(Debug, Default)]
pub struct TitleChrome {
    logo: Option<Tex>,
    /// `Background_0` 竖向天空色带（可选）。
    sky: Option<Tex>,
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
    /// 各槽装载报告（`ensure` 后填充）。
    reports: Vec<TitleSlotReport>,
}

impl TitleChrome {
    pub fn new() -> Self {
        Self::default()
    }

    /// 必需槽是否齐全（Logo + 任一层背景 + ≥1 云 + 光标）。
    pub fn is_healthy(&self) -> bool {
        self.ready
            && self.logo.is_some()
            && (self.bg_far.is_some()
                || self.bg_mid.is_some()
                || self.bg_near.is_some()
                || self.bg_ground.is_some())
            && !self.clouds.is_empty()
            && self.cursor.is_some()
    }

    /// 装载报告（只读）。
    pub fn reports(&self) -> &[TitleSlotReport] {
        &self.reports
    }

    pub fn ensure(&mut self, draw: &mut DrawList, assets: &ContentAssets) {
        if self.ready {
            return;
        }
        self.ready = true;
        self.reports.clear();

        self.logo = upload_slot(
            draw,
            &mut self.reports,
            "logo",
            "Logo.xnb",
            assets.title_logo.as_deref(),
            true,
        );
        self.sky = upload_slot(
            draw,
            &mut self.reports,
            "sky",
            "Background_0.xnb",
            assets.forest_background.as_deref(),
            false,
        );
        self.bg_far = upload_slot(
            draw,
            &mut self.reports,
            "far",
            "Background_7.xnb",
            assets.title_bg_far.as_deref(),
            true,
        );
        self.bg_mid = upload_slot(
            draw,
            &mut self.reports,
            "mid",
            "Background_26.xnb",
            assets.title_bg_mid.as_deref(),
            true,
        );
        self.bg_near = upload_slot(
            draw,
            &mut self.reports,
            "near",
            "Background_10.xnb",
            assets.title_bg_near.as_deref(),
            true,
        );
        self.bg_ground = upload_slot(
            draw,
            &mut self.reports,
            "ground",
            "Background_20.xnb",
            assets.title_bg_ground.as_deref(),
            true,
        );
        self.tree_tops = upload_slot(
            draw,
            &mut self.reports,
            "tree_tops",
            "Tree_Tops_0.xnb",
            assets.title_tree_tops.as_deref(),
            false,
        );
        self.sun = upload_slot(
            draw,
            &mut self.reports,
            "sun",
            "Sun.xnb",
            assets.title_sun.as_deref(),
            false,
        );
        self.moon = upload_slot(
            draw,
            &mut self.reports,
            "moon",
            "Moon_0.xnb",
            assets.title_moon.as_deref(),
            false,
        );
        self.cursor = upload_slot(
            draw,
            &mut self.reports,
            "cursor",
            "UI/Cursor_0.xnb",
            assets.title_cursor.as_deref(),
            true,
        );

        self.clouds.clear();
        if assets.title_clouds.is_empty() {
            self.reports.push(TitleSlotReport {
                slot: "clouds",
                path: "Cloud_1..8.xnb".into(),
                ok: false,
                kind: Some(TextureFailKind::Missing),
                detail: Some("安装目录未找到任何 Cloud_*.xnb".into()),
                required: true,
            });
        } else {
            for path in &assets.title_clouds {
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Cloud.xnb");
                if let Some(tex) = upload_slot(
                    draw,
                    &mut self.reports,
                    "cloud",
                    name,
                    Some(path.as_path()),
                    true,
                ) {
                    self.clouds.push(tex);
                }
            }
        }

        let healthy = self.is_healthy();
        tracing::info!(
            event = "tr.title.chrome_upload",
            logo = self.logo.is_some(),
            sky = self.sky.is_some(),
            far = self.bg_far.is_some(),
            mid = self.bg_mid.is_some(),
            near = self.bg_near.is_some(),
            ground = self.bg_ground.is_some(),
            clouds = self.clouds.len(),
            moon = self.moon.is_some(),
            cursor = self.cursor.is_some(),
            healthy,
            "标题铬件已上传"
        );
        if !healthy {
            for r in &self.reports {
                if r.ok {
                    continue;
                }
                tracing::error!(
                    event = "tr.title.asset_failed",
                    slot = r.slot,
                    path = %r.path,
                    kind = r.kind.map(|k| k.as_str()).unwrap_or("other"),
                    required = r.required,
                    detail = r.detail.as_deref().unwrap_or(""),
                    "标题必需/可选贴图失败"
                );
            }
        }
    }

    /// 必需资源失败时的诊断画面（路径 + kind），替代静默残缺标题。
    pub fn paint_diagnostic(&self, canvas: &mut impl HudCanvas, sw: f32, sh: f32) {
        canvas.fill_rect(Rect::new(0.0, 0.0, sw, sh), Color::rgb(0.08, 0.09, 0.12));
        let fg = Color::rgb(0.95, 0.92, 0.85);
        let dim = Color::rgb(0.70, 0.72, 0.78);
        let bad = Color::rgb(0.95, 0.45, 0.40);
        let ok_c = Color::rgb(0.45, 0.85, 0.55);
        let mut y = 48.0;
        canvas.text(40.0, y, 28.0, fg, "标题资源诊断");
        y += 40.0;
        canvas.text(
            40.0,
            y,
            16.0,
            dim,
            "必需槽：Logo、任一层 Background、Cloud、Cursor。失败时不伪装成品菜单。",
        );
        y += 32.0;
        for r in &self.reports {
            if r.ok && !r.required {
                continue;
            }
            let kind = r.kind.map(|k| k.as_str()).unwrap_or("ok");
            let line = if r.ok {
                format!("[ok] {}  {}", r.slot, r.path)
            } else {
                format!(
                    "[{}] {}  {}  — {}",
                    kind,
                    r.slot,
                    r.path,
                    r.detail.as_deref().unwrap_or("")
                )
            };
            let color = if r.ok {
                ok_c
            } else if r.required {
                bad
            } else {
                dim
            };
            canvas.text(40.0, y, 15.0, color, &line);
            y += 22.0;
            if y > sh - 80.0 {
                canvas.text(40.0, y, 14.0, dim, "…（其余见日志 tr.title.asset_failed）");
                break;
            }
        }
        y = (y + 16.0).min(sh - 48.0);
        canvas.text(
            40.0,
            y,
            14.0,
            dim,
            "检查 Content/Images 与 XNB SurfaceFormat。键盘仍可操作下方菜单退出。",
        );
    }

    /// 标题远景分层：Sky → Clouds/Moon → Mountains → Forest → Trees。
    ///
    /// 层贴图用原色（白 tint），底边锚定，不再施加暮色紫/红伪色。
    pub fn paint_backdrop(&self, canvas: &mut impl HudCanvas, sw: f32, sh: f32, t: f32) {
        self.paint_sky_layer(canvas, sw, sh);
        self.paint_clouds(canvas, sw, sh, t);
        self.paint_moon(canvas, sw, sh, t);
        self.paint_mountain_layer(canvas, sw, sh, t);
        self.paint_forest_layer(canvas, sw, sh, t);
        self.paint_foreground_trees(canvas, sw, sh);
    }

    fn paint_sky_layer(&self, canvas: &mut impl HudCanvas, sw: f32, sh: f32) {
        if let Some(sky) = self.sky {
            // Background_0：竖向色带，横拉铺满；自上而下采样。
            canvas.tex_rect(
                sky.id,
                Rect::new(0.0, 0.0, sw, sh),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 1.0, 1.0, 1.0),
            );
        } else {
            paint_night_sky_gradient(canvas, sw, sh);
        }
    }

    fn paint_mountain_layer(&self, canvas: &mut impl HudCanvas, sw: f32, sh: f32, t: f32) {
        let drift_far = (t * 2.5).sin() * 10.0;
        let drift_mid = (t * 3.2).sin() * 16.0;
        // 远→近：铺满屏宽、保持纹理高宽比、底边锚定；远景略缩小并上抬。
        paint_cover_bottom(
            canvas,
            self.bg_far,
            sw,
            sh,
            CoverBottom {
                width_mul: 1.02,
                scale_mul: 0.92,
                lift_frac: 0.10,
                drift_x: drift_far,
                tint: Color::rgba(1.0, 1.0, 1.0, 1.0),
            },
        );
        paint_cover_bottom(
            canvas,
            self.bg_mid,
            sw,
            sh,
            CoverBottom {
                width_mul: 1.06,
                scale_mul: 0.98,
                lift_frac: 0.03,
                drift_x: drift_mid,
                tint: Color::rgba(1.0, 1.0, 1.0, 1.0),
            },
        );
    }

    fn paint_forest_layer(&self, canvas: &mut impl HudCanvas, sw: f32, sh: f32, t: f32) {
        let drift_near = (t * 4.0).sin() * 20.0;
        paint_cover_bottom(
            canvas,
            self.bg_near,
            sw,
            sh,
            CoverBottom {
                width_mul: 1.10,
                scale_mul: 1.0,
                lift_frac: 0.0,
                drift_x: drift_near,
                tint: Color::rgba(1.0, 1.0, 1.0, 1.0),
            },
        );
        paint_cover_bottom(
            canvas,
            self.bg_ground,
            sw,
            sh,
            CoverBottom {
                width_mul: 1.12,
                scale_mul: 1.0,
                lift_frac: 0.0,
                drift_x: drift_near * 0.45,
                tint: Color::rgba(1.0, 1.0, 1.0, 1.0),
            },
        );
    }

    fn paint_clouds(&self, canvas: &mut impl HudCanvas, sw: f32, sh: f32, t: f32) {
        if self.clouds.is_empty() {
            return;
        }
        // 云在远山之后：偏小、贴上半天空、原色半透明。
        let tint = Color::rgba(1.0, 1.0, 1.0, 0.82);
        let slots = [
            (0.08, 0.07, 0.014, 0.10),
            (0.32, 0.11, -0.010, 0.08),
            (0.55, 0.06, 0.012, 0.11),
            (0.78, 0.13, -0.008, 0.09),
            (0.18, 0.18, 0.009, 0.07),
            (0.68, 0.09, -0.011, 0.10),
        ];
        for (i, (cx, cy, speed, size_frac)) in slots.iter().enumerate() {
            let tex = self.clouds[i % self.clouds.len()];
            let scale = (sw * size_frac / (tex.w as f32).max(1.0)).clamp(0.7, 2.2);
            let dw = tex.w as f32 * scale;
            let dh = tex.h as f32 * scale;
            let x = (sw * cx + t * speed * sw).rem_euclid(sw + dw) - dw * 0.5;
            let y = sh * cy;
            canvas.tex_rect(
                tex.id,
                Rect::new(x, y, dw, dh),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                tint,
            );
        }
    }

    fn paint_moon(&self, canvas: &mut impl HudCanvas, sw: f32, sh: f32, t: f32) {
        let body_x = sw * 0.82;
        let body_y = sh * 0.14;
        let body_s = (sh * 0.09).clamp(36.0, 64.0);
        let pulse = 0.98 + 0.02 * (t * 0.5).sin();
        let dest = Rect::new(body_x, body_y, body_s * pulse, body_s * pulse);
        if let Some(moon) = self.moon {
            let frame = moon.w.max(1);
            let frames = (moon.h / frame).max(1);
            let uv_h = 1.0 / frames as f32;
            canvas.tex_rect(
                moon.id,
                dest,
                Rect::new(0.0, 0.0, 1.0, uv_h),
                Color::rgba(1.0, 1.0, 1.0, 1.0),
            );
        } else if let Some(sun) = self.sun {
            canvas.tex_rect(
                sun.id,
                dest,
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 1.0, 1.0, 1.0),
            );
        }
    }

    fn paint_foreground_trees(&self, canvas: &mut impl HudCanvas, sw: f32, sh: f32) {
        let Some(tops) = self.tree_tops else {
            return;
        };
        let cols = 3u32;
        let cell_w = tops.w as f32 / cols as f32;
        let uv_w = 1.0 / cols as f32;
        let ground = sh;
        // 前景树约屏高 1/3，避免盖住菜单中部。
        let scale = (sh * 0.34 / (tops.h as f32).max(1.0)).clamp(1.8, 4.2);
        let dw = cell_w * scale;
        let dh = tops.h as f32 * scale;
        let tint = Color::rgba(1.0, 1.0, 1.0, 1.0);
        canvas.tex_rect(
            tops.id,
            Rect::new(sw * 0.01 - dw * 0.12, ground - dh, dw, dh),
            Rect::new(0.0, 0.0, uv_w, 1.0),
            tint,
        );
        canvas.tex_rect(
            tops.id,
            Rect::new(sw * 0.99 - dw * 0.88, ground - dh * 1.02, dw, dh),
            Rect::new(uv_w * 2.0, 0.0, uv_w, 1.0),
            tint,
        );
    }

    /// Logo 目标矩形（与菜单顶栏留白共用）。
    pub fn logo_rect(&self, sw: f32, sh: f32) -> Rect {
        let aspect = self
            .logo
            .map(|t| (t.h as f32).max(1.0) / (t.w as f32).max(1.0))
            .unwrap_or(142.0 / 486.0);
        // 原版偏上居中：略宽于旧 0.38，避免菜单顶到 Logo。
        let dest_w = (sw * 0.42).clamp(280.0, 520.0);
        let dest_h = dest_w * aspect;
        let x = (sw - dest_w) * 0.5;
        let y = sh * 0.05;
        Rect::new(x, y, dest_w, dest_h)
    }

    /// 居中绘制 Logo，带绿色外发光。
    pub fn paint_logo(&self, canvas: &mut impl HudCanvas, sw: f32, sh: f32) {
        let r = self.logo_rect(sw, sh);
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
                canvas.tex_rect(
                    logo.id,
                    Rect::new(r.x + ox, r.y + oy, r.w, r.h),
                    Rect::new(0.0, 0.0, 1.0, 1.0),
                    glow,
                );
            }
            canvas.tex_rect(
                logo.id,
                r,
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 1.0, 1.0, 1.0),
            );
        } else {
            let label = "Terraria";
            let size = 56.0;
            let tw = estimate_text_w(label, size);
            let tx = (sw - tw) * 0.5;
            let ty = r.y + r.h * 0.25;
            canvas.text(tx + 2.0, ty + 2.0, size, Color::rgba(0.2, 0.85, 0.3, 0.8), label);
            canvas.text(tx, ty, size, Color::rgb(0.85, 0.9, 0.75), label);
        }
    }

    /// 标题 Footer：左下角安装版本（原版同位置语义）。
    pub fn paint_footer(&self, canvas: &mut impl HudCanvas, sw: f32, sh: f32, version: Option<&str>) {
        let _ = sw;
        let Some(ver) = version.filter(|s| !s.is_empty()) else {
            return;
        };
        let label = format!("v{ver}");
        let size = 14.0;
        let x = 14.0;
        let y = sh - size - 12.0;
        canvas.text(x + 1.0, y + 1.0, size, Color::rgba(0.0, 0.0, 0.0, 0.65), &label);
        canvas.text(x, y, size, Color::rgba(0.92, 0.93, 0.95, 0.92), &label);
    }

    /// 菜单 toast（底中）：不进 retained 树，避免改文案时 remount。
    pub fn paint_toast(&self, canvas: &mut impl HudCanvas, sw: f32, sh: f32, toast: &str, toast_t: f32) {
        if toast_t <= 0.0 || toast.is_empty() {
            return;
        }
        let alpha = (toast_t / 1.2).clamp(0.0, 1.0);
        let size = 16.0;
        let tw = estimate_text_w(toast, size);
        let x = ((sw - tw) * 0.5).max(12.0);
        let y = sh - size - 40.0;
        canvas.text(
            x + 1.0,
            y + 1.0,
            size,
            Color::rgba(0.0, 0.0, 0.0, 0.55 * alpha),
            toast,
        );
        canvas.text(
            x,
            y,
            size,
            Color::rgba(0.95, 0.85, 0.45, 0.95 * alpha),
            toast,
        );
    }

    /// 是否应绘制自绘光标（有 Cursor 贴图时）。
    pub fn wants_custom_cursor(&self) -> bool {
        self.cursor.is_some()
    }

    /// 在指针位置绘制 Cursor_0。
    pub fn paint_cursor(&self, canvas: &mut impl HudCanvas, mx: f32, my: f32) {
        let size = 28.0;
        if let Some(cursor) = self.cursor {
            canvas.tex_rect(
                cursor.id,
                Rect::new(mx, my, size, size),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 1.0, 1.0, 1.0),
            );
        }
    }
}

/// 远景层铺盖参数：相对屏宽定缩放，底边锚定，可选上抬与视差。
struct CoverBottom {
    /// 目标覆盖宽度 = `sw * width_mul`（≥1 保证铺满并略超出以便漂移）。
    width_mul: f32,
    /// 在覆盖缩放上再乘一层（远景 < 1，近景 ≈ 1）。
    scale_mul: f32,
    /// 底边上抬占屏高比例（远景抬高露出更多天空）。
    lift_frac: f32,
    drift_x: f32,
    tint: Color,
}

/// 按纹理宽高比铺盖屏宽并底锚；过窄则横向平铺。
fn paint_cover_bottom(
    canvas: &mut impl HudCanvas,
    layer: Option<Tex>,
    sw: f32,
    sh: f32,
    p: CoverBottom,
) {
    let Some(tex) = layer else {
        return;
    };
    let tw = (tex.w as f32).max(1.0);
    let th = (tex.h as f32).max(1.0);
    let scale = (sw * p.width_mul.max(1.0) / tw) * p.scale_mul.max(0.01);
    let dest_w = tw * scale;
    let dest_h = th * scale;
    let lift = sh * p.lift_frac.max(0.0);
    let y = sh - dest_h - lift;
    let x0 = (sw - dest_w) * 0.5 + p.drift_x;
    // 至少铺一屏；漂移时左右各多画一块防露边。
    for ox in [-dest_w, 0.0, dest_w] {
        canvas.tex_rect(
            tex.id,
            Rect::new(x0 + ox, y, dest_w, dest_h),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            p.tint,
        );
    }
}

fn paint_night_sky_gradient(canvas: &mut impl HudCanvas, sw: f32, sh: f32) {
    // 夜空：上深蓝 → 下略亮青，替代旧暮色品红。
    let bands = 32;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let y0 = sh * t;
        let y1 = sh * ((i + 1) as f32 / bands as f32);
        let r = 0.04 + 0.06 * t;
        let g = 0.05 + 0.10 * t;
        let b = 0.14 + 0.18 * t;
        canvas.fill_rect(Rect::new(0.0, y0, sw, (y1 - y0).max(1.0)), Color::rgb(r, g, b));
    }
}

fn upload_slot(
    draw: &mut DrawList,
    reports: &mut Vec<TitleSlotReport>,
    slot: &'static str,
    expected_name: &str,
    path: Option<&Path>,
    required: bool,
) -> Option<Tex> {
    let Some(path) = path else {
        reports.push(TitleSlotReport {
            slot,
            path: expected_name.to_string(),
            ok: false,
            kind: Some(TextureFailKind::Missing),
            detail: Some(format!("安装目录缺少 {expected_name}")),
            required,
        });
        return None;
    };
    let path_s = path.display().to_string();
    let tex = match decode_texture_file(path) {
        Ok(t) => t,
        Err(e) => {
            let kind = classify_texture_error(&e);
            reports.push(TitleSlotReport {
                slot,
                path: path_s,
                ok: false,
                kind: Some(kind),
                detail: Some(e),
                required,
            });
            return None;
        }
    };
    match draw.create_texture(tex.width, tex.height, tex.rgba) {
        Ok(id) => {
            reports.push(TitleSlotReport {
                slot,
                path: path_s,
                ok: true,
                kind: None,
                detail: None,
                required,
            });
            Some(Tex {
                id,
                w: tex.width,
                h: tex.height,
            })
        }
        Err(e) => {
            reports.push(TitleSlotReport {
                slot,
                path: path_s,
                ok: false,
                kind: Some(TextureFailKind::GpuUpload),
                detail: Some(format!("{e:?}")),
                required,
            });
            None
        }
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
