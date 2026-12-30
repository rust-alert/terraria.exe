//! 抓钩链条贴图：原版 `Content/Images/Chain.xnb`（12×12）。

use spark_renderer::{DrawList, TextureId};
use tr_assets::content_boot::ContentAssets;

pub const CHAIN_SHEET: &str = "Content/Images/Chain.xnb";

#[derive(Debug, Default)]
pub struct GrappleAtlas {
    chain: Option<(TextureId, u32, u32)>,
}

impl GrappleAtlas {
    /// 交还抓钩链条纹理。
    pub fn release(&mut self, draw: &mut DrawList) {
        if let Some((tex, _, _)) = self.chain.take() { draw.release_texture(tex); }
    }

    pub fn ensure(&mut self, draw: &mut DrawList, assets: &ContentAssets) {
        if self.chain.is_some() {
            return;
        }
        let Some(root) = assets.install_root.as_ref() else {
            return;
        };
        let path = root.join(CHAIN_SHEET);
        let Ok(decoded) = assets.decode_xnb(&path) else {
            return;
        };
        let Ok(tex) = draw.create_texture(decoded.width, decoded.height, decoded.rgba) else {
            return;
        };
        self.chain = Some((tex, decoded.width, decoded.height));
    }

    pub fn chain(&self) -> Option<(TextureId, u32, u32)> {
        self.chain
    }
}