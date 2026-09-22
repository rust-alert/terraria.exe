//! Playing HUD 纹理解析：合成 `AssetId` → 已上传的 GPU 纹理。

use std::collections::HashMap;

use spark_asset::AssetId;
use spark_types::Vec2;
use spark_renderer::TextureId;
use spark_widget::{ResolvedTexture, UiTextureResolver};
use tr_types::ItemId;

use crate::hud_chrome::HudChrome;
use crate::icons::IconAtlas;

/// 物品图标。
pub fn asset_item(id: ItemId) -> AssetId {
    AssetId(id.0.saturating_add(1))
}

/// 生命心整图。
pub fn asset_heart() -> AssetId {
    AssetId(0x1000_0001)
}

/// 魔力星整图。
pub fn asset_mana() -> AssetId {
    AssetId(0x1000_0002)
}

/// 小地图烘焙视口。
pub fn asset_minimap() -> AssetId {
    AssetId(0x1000_0004)
}

/// 世界地图烘焙视口。
pub fn asset_map() -> AssetId {
    AssetId(0x1000_0005)
}

/// `UiRuntime` 用的 HUD 纹理解析器。
#[derive(Debug, Default)]
pub struct HudTextureResolver {
    map: HashMap<AssetId, (TextureId, Vec2)>,
}

impl HudTextureResolver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.map.clear();
    }

    pub fn insert(&mut self, asset: AssetId, tex: TextureId, size: Vec2) {
        self.map.insert(asset, (tex, size));
    }

    /// 从图集 / 铬件灌入当前帧可用纹理。
    pub fn ingest_atlases(&mut self, icons: &IconAtlas, chrome: &HudChrome) {
        for id in ItemId::ALL.iter().copied() {
            if let Some(view) = icons.view(id) {
                // 尺寸未知时用 32；layout 主要靠 preferred_size。
                self.insert(asset_item(id), view.tex, Vec2::new(32.0, 32.0));
            }
        }
        if let Some(tex) = chrome.heart_tex() {
            self.insert(asset_heart(), tex, Vec2::new(22.0, 22.0));
        }
        if let Some(tex) = chrome.mana_tex() {
            self.insert(asset_mana(), tex, Vec2::new(20.0, 20.0));
        }
    }
}

impl UiTextureResolver for HudTextureResolver {
    fn resolve(&mut self, asset: AssetId) -> Option<ResolvedTexture> {
        let (tex, size) = *self.map.get(&asset)?;
        Some(ResolvedTexture::resident(tex, size))
    }
}
