//! Content 贴图条。启动时解码的图直接画在界面上。泥土方块另用 `Tiles_0` 第一格。

use spark_types::{Color, Rect};
use tr_assets::RgbaImage;
use spark_renderer::{DrawList, HudCanvas, TextureId};

use crate::resources::TerrariaState;
use tr_assets::xnb::RgbaTexture;

struct Slot {
    tex: TextureId,
    w: u32,
    h: u32,
    label: String,
}

pub(crate) struct ProofGpu {
    done: bool,
    logged: bool,
    slots: Vec<Slot>,
}

impl ProofGpu {
    pub(crate) fn new() -> Self {
        Self {
            done: false,
            logged: false,
            slots: Vec::new(),
        }
    }

    /// 交还启动证明贴图并允许下次绘制重新上传。
    pub(crate) fn release(&mut self, draw: &mut DrawList) {
        for slot in self.slots.drain(..) {
            draw.release_texture(slot.tex);
        }
        self.done = false;
        self.logged = false;
    }

    fn upload(&mut self, draw: &mut DrawList, images: &[RgbaTexture]) {
        self.done = true;
        for image in images {
            let pixels = match RgbaImage::from_rgba8(image.width, image.height, image.rgba.clone())
            {
                Ok(pixels) => pixels,
                Err(e) => {
                    tracing::error!(name = %image.name, ?e, "Content 贴图无法交给像素图");
                    continue;
                }
            };
            let (w, h) = (pixels.width(), pixels.height());
            match draw.create_texture(w, h, pixels.into_rgba()) {
                Ok(tex) => self.slots.push(Slot {
                    tex,
                    w: image.width,
                    h: image.height,
                    label: image.name.clone(),
                }),
                Err(e) => {
                    tracing::error!(name = %image.name, ?e, "Content 证明贴图上传失败");
                }
            }
        }
    }
}

impl TerrariaState {
    /// `draw` 仅用于纹理上传；绘制写入 `canvas`（通常是 `UiRenderBatch`）。
    pub(crate) fn paint_boot_frames(
        &mut self,
        draw: &mut DrawList,
        canvas: &mut impl HudCanvas,
    ) {
        if !self.render.proof_gpu.done {
            let images = self.content_assets.boot_frames.clone();
            self.render.proof_gpu.upload(draw, &images);
        }
        if self.render.proof_gpu.slots.is_empty() {
            return;
        }
        if !self.render.proof_gpu.logged {
            self.render.proof_gpu.logged = true;
            tracing::info!(
                target: "tr.content",
                n = self.render.proof_gpu.slots.len(),
                "Content 证明贴图已绘制"
            );
        }

        let box_px = 112.0;
        let gap = 8.0;
        let mut widths = Vec::with_capacity(self.render.proof_gpu.slots.len());
        for slot in &self.render.proof_gpu.slots {
            widths.push(fit(slot.w, slot.h, box_px).0);
        }
        let total: f32 = widths.iter().sum::<f32>() + gap * (widths.len().saturating_sub(1)) as f32;
        let panel_w = total + 24.0;
        let panel_h = box_px + 46.0;
        let x0 = (self.view.screen_w - panel_w - 16.0).max(8.0);
        let y0 = 12.0;
        canvas.fill_rect(
            Rect::new(x0, y0, panel_w, panel_h),
            Color::rgba(0.05, 0.07, 0.12, 0.88),
        );
        canvas.text(
            x0 + 10.0,
            y0 + 6.0,
            12.0,
            Color::rgb(0.85, 0.9, 0.75),
            "Content textures",
        );
        let mut x = x0 + 12.0;
        for slot in &self.render.proof_gpu.slots {
            let (dw, dh) = fit(slot.w, slot.h, box_px);
            let y = y0 + 24.0 + (box_px - dh) * 0.5;
            canvas.tex_rect(
                slot.tex,
                Rect::new(x, y, dw, dh),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Color::rgba(1.0, 1.0, 1.0, 1.0),
            );
            x += dw + gap;
        }
    }
}

fn fit(w: u32, h: u32, box_px: f32) -> (f32, f32) {
    let w = w.max(1) as f32;
    let h = h.max(1) as f32;
    let s = (box_px / w).min(box_px / h);
    (w * s, h * s)
}
