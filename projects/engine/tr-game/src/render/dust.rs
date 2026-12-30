//! 原版 `Dust.xnb` 尘粒图集：1000×120，100 列 × 12 行 10px 单元，
//! 每帧取单元内 8×8；`frame.X = 10 * (type % 100)`，
//! `frame.Y = 30 * (type / 100) + 10 * (variant % 3)`。

use spark_renderer::{DrawList, TextureId};
use spark_types::{Color, Rect};
use tr_assets::content_boot::ContentAssets;

use tr_world::{TILE, screen_len, screen_of};

/// 原版尘粒贴图路径（安装目录 `Content/Images/Dust.xnb`）。
pub const DUST_SHEET: &str = "Content/Images/Dust.xnb";

#[derive(Debug, Clone, Copy)]
pub struct DustAtlas {
    tex: Option<TextureId>,
    w: u32,
    h: u32,
}

impl Default for DustAtlas {
    fn default() -> Self {
        Self {
            tex: None,
            w: 0,
            h: 0,
        }
    }
}

impl DustAtlas {
    /// 交还尘粒图集纹理并清空尺寸缓存。
    pub fn release(&mut self, draw: &mut DrawList) {
        if let Some(tex) = self.tex.take() { draw.release_texture(tex); }
        self.w = 0;
        self.h = 0;
    }

    pub fn ensure(&mut self, draw: &mut DrawList, assets: &ContentAssets) {
        if self.tex.is_some() {
            return;
        }
        let Some(root) = assets.install_root.as_ref() else {
            return;
        };
        let path = root.join(DUST_SHEET);
        let Ok(decoded) = assets.decode_xnb(&path) else {
            return;
        };
        let Ok(tex) = draw.create_texture(decoded.width, decoded.height, decoded.rgba) else {
            return;
        };
        self.tex = Some(tex);
        self.w = decoded.width;
        self.h = decoded.height;
    }

    /// 原版尘粒帧：`variant` 对应 `Main.rand.Next(3)`。
    pub fn frame_uv(&self, dust_type: u32, variant: u32) -> Option<Rect> {
        let w = self.w.max(1) as f32;
        let h = self.h.max(1) as f32;
        let sheet = dust_type / 100;
        if sheet >= 4 {
            return None;
        }
        let cell_x = dust_type % 100;
        let cell_y = sheet * 3 + variant % 3;
        let x = (cell_x * 10) as f32;
        let y = (cell_y * 10) as f32;
        if x + 8.0 > self.w as f32 || y + 8.0 > self.h as f32 {
            return None;
        }
        Some(Rect::new(x / w, y / h, 8.0 / w, 8.0 / h))
    }

    pub fn tex(&self) -> Option<TextureId> {
        self.tex
    }

    /// 从现有粒子分类映射到原版真实尘粒类型：
    /// 0 土尘/0，1 挖掘碎屑/1 石尘，2 凝胶/27 紫尘，3 落叶/3 草绿。
    pub fn type_for_tint(tint: u8) -> u32 {
        match tint {
            1 => 1,
            2 => 27,
            3 => 3,
            _ => 0,
        }
    }

    /// 原版尘粒贴图 8×8 像素按 `scale` 与游戏缩放画到目标位置。
    pub fn draw_dust(
        &self,
        draw: &mut DrawList,
        list: &[crate::fx::DustParticle],
        cam_x: f32,
        cam_y: f32,
        lmap: &tr_world::LightMap,
    ) {
        let Some(tex) = self.tex else {
            return;
        };
        for p in list {
            let Some(uv) = self.frame_uv(Self::type_for_tint(p.tint), p.variant as u32) else {
                continue;
            };
            // 原版 `Main.DrawDust`：取 `(int)(position+4)/16` 所在格光照，
            // `dust.position` 是 8×8 帧中心（原点 4,4）。
            let l = lmap.sample(
                ((p.x + 4.0) / TILE).floor() as i32,
                ((p.y + 4.0) / TILE).floor() as i32,
            );
            let tint = Color::rgba(
                l.r.clamp(0.0, 1.0),
                l.g.clamp(0.0, 1.0),
                l.b.clamp(0.0, 1.0),
                1.0,
            );
            let side = screen_len(8.0 * p.scale);
            let sx = screen_of(p.x, cam_x) - side * 0.5;
            let sy = screen_of(p.y, cam_y) - side * 0.5;
            draw.tex_rect_rot(
                tex,
                Rect::new(sx, sy, side, side),
                uv,
                tint,
                p.rotation,
                side * 0.5,
                side * 0.5,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DustAtlas;

    #[test]
    fn dust_frames_follow_vanilla_cell_layout() {
        let a = DustAtlas {
            tex: None,
            w: 1000,
            h: 120,
        };
        let uv = a.frame_uv(27, 1).expect("gel frame");
        assert!((uv.x - 270.0 / 1000.0).abs() < 1e-6);
        assert!((uv.y - 10.0 / 120.0).abs() < 1e-6);
        assert!((uv.w - 8.0 / 1000.0).abs() < 1e-6);
        assert!((uv.h - 8.0 / 120.0).abs() < 1e-6);
        assert!(a.frame_uv(400, 0).is_none());
    }
}