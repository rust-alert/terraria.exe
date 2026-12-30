//! 标题根菜单铬件：Logo、版本 Footer、toast、指针。
//!
//! 标题背景统一走 `render::sky::paint_title_backdrop` 的真实天空/云/山/林绘制，
//! 本模块不再保存任何自制远景槽位或手摆云月位置。
//!
//! 必需槽位（Logo / 光标）失败时进入诊断态，不再静默画残缺菜单。

use std::path::Path;

use spark_types::{Color, Rect};
use spark_renderer::{DrawList, HudCanvas, TextureId};

use tr_assets::content_boot::ContentAssets;
use tr_assets::{TextureFailKind, classify_texture_error};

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
    cursor: Option<Tex>,
    ready: bool,
    /// 各槽装载报告（`ensure` 后填充）。
    reports: Vec<TitleSlotReport>,
}

impl TitleChrome {
    pub fn new() -> Self {
        Self::default()
    }

    /// 交还标题铬件纹理并清空报告，下次 `ensure` 重新上传。
    pub fn release(&mut self, draw: &mut DrawList) {
        for tex in [self.logo.as_ref(), self.cursor.as_ref()].into_iter().flatten() {
            draw.release_texture(tex.id);
        }
        *self = Self::default();
    }

    /// 必需槽是否齐全（Logo + 光标）。背景贴图由 `SkyAtlas` 独立装载。
    pub fn is_healthy(&self) -> bool {
        self.ready && self.logo.is_some() && self.cursor.is_some()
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

        self.logo = upload_slot(draw, assets,
            &mut self.reports,
            "logo",
            "Logo.xnb",
            assets.title_logo.as_deref(),
            true,
        );
        self.cursor = upload_slot(draw, assets,
            &mut self.reports,
            "cursor",
            "UI/Cursor_0.xnb",
            assets.title_cursor.as_deref(),
            true,
        );

        let healthy = self.is_healthy();
        tracing::info!(
            event = "tr.title.chrome_upload",
            logo = self.logo.is_some(),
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
    pub fn paint_diagnostic(
        &self,
        canvas: &mut impl HudCanvas,
        sw: f32,
        sh: f32,
        lang: crate::text::GameLang,
    ) {
        canvas.fill_rect(Rect::new(0.0, 0.0, sw, sh), Color::rgb(0.08, 0.09, 0.12));
        let fg = Color::rgb(0.95, 0.92, 0.85);
        let dim = Color::rgb(0.70, 0.72, 0.78);
        let bad = Color::rgb(0.95, 0.45, 0.40);
        let ok_c = Color::rgb(0.45, 0.85, 0.55);
        let mut y = 48.0;
        canvas.text(
            40.0,
            y,
            28.0,
            fg,
            crate::text::text(lang, "title_diag_title"),
        );
        y += 40.0;
        canvas.text(
            40.0,
            y,
            16.0,
            dim,
            crate::text::text(lang, "title_diag_required"),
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
                canvas.text(
                    40.0,
                    y,
                    14.0,
                    dim,
                    crate::text::text(lang, "title_diag_more"),
                );
                break;
            }
        }
        y = (y + 16.0).min(sh - 48.0);
        canvas.text(
            40.0,
            y,
            14.0,
            dim,
            crate::text::text(lang, "title_diag_footer"),
        );
    }

    /// Logo 目标矩形（与菜单顶栏留白共用）。
    pub fn logo_rect(&self, sw: f32, _sh: f32) -> Rect {
        // 原版 `Main.DrawMenu`：`Draw(Logo, new Vector2(screenWidth / 2, 100f), ..., Vector2(Width/2, Height/2), logoScale)`，
        // 也就是原生尺寸、水平居中、中心在屏幕 y=100，不按屏宽拉伸。
        let (w, h) = self
            .logo
            .map(|t| (t.w as f32, t.h as f32))
            .unwrap_or((486.0, 142.0));
        Rect::new((sw - w) * 0.5, 100.0 - h * 0.5, w, h)
    }

    /// 居中绘制原版 Logo 贴图。
    pub fn paint_logo(&self, canvas: &mut impl HudCanvas, sw: f32, sh: f32) {
        let Some(logo) = self.logo else {
            return;
        };
        let r = self.logo_rect(sw, sh);
        canvas.tex_rect(
            logo.id,
            r,
            Rect::new(0.0, 0.0, 1.0, 1.0),
            Color::rgba(1.0, 1.0, 1.0, 1.0),
        );
    }

    /// 标题 Footer：左下角版本号。
    ///
    /// 对齐 `Main.DrawVersionNumber`：`MouseText` 0.5 倍缩放，水平 x=10、
    /// 底部留 2px，上移 `up_bump`（标题屏社交按钮占位 32px）；
    /// 先画 (-2,0)/(2,0)/(0,-2)/(0,2) 四次黑色 30% 阴影，再画 30% 白色主体。
    pub fn paint_footer(
        &self,
        canvas: &mut impl HudCanvas,
        _sw: f32,
        sh: f32,
        version: Option<&str>,
        up_bump: f32,
    ) {
        let Some(ver) = version.filter(|s| !s.is_empty()) else {
            return;
        };
        let label = format!("v{ver}");
        let size = 14.0;
        let x = 10.0;
        let y = sh - size - 2.0 - up_bump;
        let shadow = Color::rgba(0.0, 0.0, 0.0, 0.3);
        for (dx, dy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
            canvas.text(x + dx, y + dy, size, shadow, &label);
        }
        canvas.text(x, y, size, Color::rgba(1.0, 1.0, 1.0, 0.3), &label);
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
    ///
    /// 原版 `Main.DrawCursor` 默认分支按贴图原生尺寸、以鼠标坐标为左上角绘制；
    /// 先画向右下偏移 1px、放大 1.1 倍、20% 亮度的阴影，再画白色主体。
    pub fn paint_cursor(&self, canvas: &mut impl HudCanvas, mx: f32, my: f32) {
        let Some(cursor) = self.cursor else {
            return;
        };
        let w = cursor.w as f32;
        let h = cursor.h as f32;
        canvas.tex_rect(
            cursor.id,
            Rect::new(mx + 1.0, my + 1.0, w * 1.1, h * 1.1),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            Color::rgba(0.2, 0.2, 0.2, 0.5),
        );
        canvas.tex_rect(
            cursor.id,
            Rect::new(mx, my, w, h),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            Color::rgba(1.0, 1.0, 1.0, 1.0),
        );
    }
}

fn upload_slot(
    draw: &mut DrawList,
    assets: &ContentAssets,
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
            detail: Some(format!("missing from install directory: {expected_name}")),
            required,
        });
        return None;
    };
    let path_s = path.display().to_string();
    let tex = match assets.decode_xnb(path) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_rect_matches_vanilla_native_size_and_center_y() {
        let chrome = TitleChrome::new();
        let r = chrome.logo_rect(1280.0, 720.0);
        assert_eq!((r.x, r.y, r.w, r.h), ((1280.0 - 486.0) * 0.5, 100.0 - 71.0, 486.0, 142.0));
        // 原版中心固定在屏幕 y=100、水平居中，不随屏高比例漂移。
        let tall = chrome.logo_rect(1600.0, 900.0);
        assert_eq!((tall.x + tall.w * 0.5, tall.y + tall.h * 0.5), (800.0, 100.0));
    }
}
