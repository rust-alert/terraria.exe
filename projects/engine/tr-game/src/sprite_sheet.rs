//! 角色贴图资源契约。
//!
//! 绘制侧只消费本模块给出的帧 UV、单元尺寸与锚点，不再按 NPC 类型硬猜布局。

use spark_core::Rect;
use spark_renderer::TextureId;

use crate::world::screen_len;

/// 图集内帧的排列方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameLayout {
    /// 竖条：每帧占满宽，高度均分。
    Vertical,
    /// 横条：每帧占满高，宽度均分。
    Horizontal,
}

/// 精灵相对碰撞盒的对齐方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpriteAnchor {
    /// 脚底对齐碰撞盒底（地面单位）。
    Feet,
    /// 中心对齐碰撞盒中心（飞行单位）。
    Center,
}

/// 已上传的角色图集元数据。
#[derive(Debug, Clone, Copy)]
pub struct CharacterSheet {
    /// GPU 纹理。
    pub tex: TextureId,
    /// 单帧像素宽。
    pub cell_w: u32,
    /// 单帧像素高。
    pub cell_h: u32,
    /// 帧数（至少 1）。
    pub frames: u32,
    /// 帧排列。
    pub layout: FrameLayout,
    /// 相对碰撞盒的锚点。
    pub anchor: SpriteAnchor,
    /// 单帧底部透明行数；`Feet` 时抬高绘制以贴合可见脚底。
    pub foot_inset: u32,
}

impl CharacterSheet {
    /// 构造竖条 NPC 图集（`NPC_N` 常见布局）。
    pub fn vertical(
        tex: TextureId,
        sheet_w: u32,
        sheet_h: u32,
        frames: u32,
        anchor: SpriteAnchor,
        rgba: &[u8],
    ) -> Self {
        let frames = frames.max(1);
        let cell_w = sheet_w.max(1);
        let cell_h = (sheet_h / frames).max(1);
        let foot_inset = measure_foot_inset(rgba, sheet_w, 0, 0, cell_w, cell_h);
        Self {
            tex,
            cell_w,
            cell_h,
            frames,
            layout: FrameLayout::Vertical,
            anchor,
            foot_inset,
        }
    }

    /// 构造横条图集（玩家合成条带）。
    pub fn horizontal(
        tex: TextureId,
        cell_w: u32,
        cell_h: u32,
        frames: u32,
        anchor: SpriteAnchor,
        rgba: &[u8],
        sheet_w: u32,
    ) -> Self {
        let frames = frames.max(1);
        let foot_inset = measure_foot_inset(rgba, sheet_w, 0, 0, cell_w, cell_h);
        Self {
            tex,
            cell_w: cell_w.max(1),
            cell_h: cell_h.max(1),
            frames,
            layout: FrameLayout::Horizontal,
            anchor,
            foot_inset,
        }
    }

    /// 第 `frame` 帧的归一化 UV（可再水平翻转）。
    pub fn frame_uv(self, frame: u32) -> Rect {
        let frames = self.frames.max(1);
        let frame = frame % frames;
        match self.layout {
            FrameLayout::Vertical => {
                let h = 1.0 / frames as f32;
                Rect::new(0.0, frame as f32 * h, 1.0, h)
            }
            FrameLayout::Horizontal => {
                let w = 1.0 / frames as f32;
                Rect::new(frame as f32 * w, 0.0, w, 1.0)
            }
        }
    }

    /// 按碰撞盒屏幕矩形算出贴图目标矩形。
    pub fn dest_rect(self, hit_sx: f32, hit_sy: f32, hit_sw: f32, hit_sh: f32) -> Rect {
        let sprite_w = screen_len(self.cell_w as f32);
        let sprite_h = screen_len(self.cell_h as f32);
        let ox = hit_sx + hit_sw * 0.5 - sprite_w * 0.5;
        let oy = match self.anchor {
            SpriteAnchor::Feet => {
                hit_sy + hit_sh - sprite_h + screen_len(self.foot_inset as f32)
            }
            SpriteAnchor::Center => hit_sy + hit_sh * 0.5 - sprite_h * 0.5,
        };
        Rect::new(ox, oy, sprite_w, sprite_h)
    }

    /// 水平翻转 UV（朝左）。
    pub fn flip_uv_x(uv: Rect) -> Rect {
        Rect::new(uv.x + uv.w, uv.y, -uv.w, uv.h)
    }
}

/// 统计单帧底部连续透明行，用作脚底 inset。
pub fn measure_foot_inset(
    rgba: &[u8],
    sheet_w: u32,
    x0: u32,
    y0: u32,
    cell_w: u32,
    cell_h: u32,
) -> u32 {
    if cell_w == 0 || cell_h == 0 || sheet_w == 0 {
        return 0;
    }
    let mut inset = 0u32;
    for row in (0..cell_h).rev() {
        let mut opaque = false;
        for x in 0..cell_w {
            let i = (((y0 + row) * sheet_w + x0 + x) * 4 + 3) as usize;
            if rgba.get(i).copied().unwrap_or(0) > 16 {
                opaque = true;
                break;
            }
        }
        if opaque {
            break;
        }
        inset += 1;
    }
    inset.min(cell_h.saturating_sub(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_uv_splits_evenly() {
        let sheet = CharacterSheet {
            tex: TextureId(1),
            cell_w: 40,
            cell_h: 56,
            frames: 3,
            layout: FrameLayout::Vertical,
            anchor: SpriteAnchor::Feet,
            foot_inset: 0,
        };
        let uv0 = sheet.frame_uv(0);
        let uv2 = sheet.frame_uv(2);
        assert!((uv0.h - 1.0 / 3.0).abs() < 1e-5);
        assert!((uv2.y - 2.0 / 3.0).abs() < 1e-5);
    }

    #[test]
    fn foot_inset_skips_transparent_bottom() {
        let w = 4u32;
        let h = 4u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        // 只有上面两行不透明。
        for y in 0..2u32 {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                rgba[i + 3] = 255;
            }
        }
        assert_eq!(measure_foot_inset(&rgba, w, 0, 0, w, h), 2);
    }
}
