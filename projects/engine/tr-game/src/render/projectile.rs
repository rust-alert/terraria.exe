//! 原版投射物贴图：`Content/Images/Projectile_<type>.xnb`。

use std::collections::HashMap;

use spark_renderer::{DrawList, TextureId};
use tr_assets::content_boot::ContentAssets;

/// 读取原版投射物贴图，按原版类型号缓存。
#[derive(Debug, Default)]
pub struct ProjectileAtlas {
    textures: HashMap<u16, (TextureId, u32, u32)>,
}

impl ProjectileAtlas {
    /// 交还全部投射物纹理。
    pub fn release(&mut self, draw: &mut DrawList) {
        for (_, (tex, _, _)) in self.textures.drain() { draw.release_texture(tex); }
    }

    pub fn ensure(&mut self, draw: &mut DrawList, assets: &ContentAssets, type_id: u16) {
        if self.textures.contains_key(&type_id) {
            return;
        }
        let Some(root) = assets.install_root.as_ref() else {
            return;
        };
        let path = root.join(format!("Content/Images/Projectile_{type_id}.xnb"));
        let Ok(decoded) = assets.decode_xnb(&path) else {
            return;
        };
        let Ok(tex) = draw.create_texture(decoded.width, decoded.height, decoded.rgba) else {
            return;
        };
        self.textures
            .insert(type_id, (tex, decoded.width, decoded.height));
    }

    pub fn sprite(&self, type_id: u16) -> Option<(TextureId, u32, u32)> {
        self.textures.get(&type_id).copied()
    }
}