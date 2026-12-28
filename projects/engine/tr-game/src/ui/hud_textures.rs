//! Playing HUD 纹理解析：合成 `AssetId` → 已上传的 GPU 纹理。

use std::collections::HashMap;

use spark_asset::AssetId;
use spark_types::Vec2;
use spark_renderer::TextureId;
use spark_widget::{ResolvedTexture, UiTextureResolver};
use tr_types::ItemId;

use crate::hud_chrome::{FancyTex, HudChrome};
use crate::icons::IconAtlas;

/// 物品图标。
pub fn asset_item(id: ItemId) -> AssetId {
    AssetId(id.0.saturating_add(1))
}

/// 原版 `FancyClassic` 资源集 / 热栏槽底贴图。
pub fn asset_fancy(kind: FancyTex) -> AssetId {
    AssetId(0x1000_0020 + kind as u32)
}

/// 纯白 4x4 纹理（tint 后做菜单/卡片底板，走 `tex_quads` 不被背景大图盖住）。
pub fn asset_white() -> AssetId {
    AssetId(0x1000_0006)
}

/// 快捷栏槽底图 `Inventory_Back.xnb`（未选中态 / 背包槽）。
pub fn asset_inv_back() -> AssetId {
    asset_fancy(FancyTex::InvBack)
}

/// 选角条目原版头像底板 `Images/UI/PlayerBackground`。
pub fn asset_player_background() -> AssetId {
    AssetId(0x1000_0009)
}

/// 选角条目角色立绘（按角色索引映射到其 `.plr` 外观合成的纹理）。
pub fn asset_player_avatar(index: usize) -> AssetId {
    AssetId(0x1000_0100_u32.saturating_add(index as u32))
}

/// 世界预览图标（`IconCrimson` / `IconCorruption`）。
pub fn asset_world_icon(crimson: bool) -> AssetId {
    if crimson {
        AssetId(0x1000_0007)
    } else {
        AssetId(0x1000_0008)
    }
}

/// 生命心整图。
pub fn asset_heart() -> AssetId {
    AssetId(0x1000_0001)
}

/// 魔力星整图。
pub fn asset_mana() -> AssetId {
    AssetId(0x1000_0002)
}

/// 选单：播放。
pub fn asset_btn_play() -> AssetId {
    AssetId(0x1000_0010)
}

/// 选单：删除。
pub fn asset_btn_delete() -> AssetId {
    AssetId(0x1000_0011)
}

/// 选单：收藏（关）。
pub fn asset_btn_fav_off() -> AssetId {
    AssetId(0x1000_0012)
}

/// 选单：收藏（开）。
pub fn asset_btn_fav_on() -> AssetId {
    AssetId(0x1000_0013)
}

/// 选单：云存档（关）。
pub fn asset_btn_cloud_off() -> AssetId {
    AssetId(0x1000_0014)
}

/// 选单：云存档（开）。
pub fn asset_btn_cloud_on() -> AssetId {
    AssetId(0x1000_0015)
}

/// 选单：重命名。
pub fn asset_btn_rename() -> AssetId {
    AssetId(0x1000_0016)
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
        for net_id in icons.loaded_ids() {
            if let Some(view) = icons.view_net(net_id) {
                self.insert(
                    AssetId(net_id.saturating_add(1)),
                    view.tex,
                    Vec2::new(32.0, 32.0),
                );
            }
        }
        if let Some(tex) = chrome.white_tex() {
            self.insert(asset_white(), tex, Vec2::new(4.0, 4.0));
        }
        if let Some(tex) = chrome.minimap_map_tex() {
            self.insert(asset_minimap(), tex, Vec2::new(240.0, 240.0));
        }
        for kind in FancyTex::ALL {
            if let Some((tex, w, h)) = chrome.fancy(kind) {
                self.insert(asset_fancy(kind), tex, Vec2::new(w, h));
            }
        }
        if let Some((tex, w, h)) = chrome.world_icon_tex(true) {
            self.insert(asset_world_icon(true), tex, Vec2::new(w, h));
        }
        if let Some((tex, w, h)) = chrome.world_icon_tex(false) {
            self.insert(asset_world_icon(false), tex, Vec2::new(w, h));
        }
        if let Some(tex) = chrome.heart_tex() {
            self.insert(asset_heart(), tex, Vec2::new(22.0, 22.0));
        }
        if let Some(tex) = chrome.mana_tex() {
            self.insert(asset_mana(), tex, Vec2::new(20.0, 20.0));
        }
        if let Some((tex, w, h)) = chrome.btn_play() {
            self.insert(asset_btn_play(), tex, Vec2::new(w, h));
        }
        if let Some((tex, w, h)) = chrome.btn_delete() {
            self.insert(asset_btn_delete(), tex, Vec2::new(w, h));
        }
        if let Some((tex, w, h)) = chrome.btn_favorite(false) {
            self.insert(asset_btn_fav_off(), tex, Vec2::new(w, h));
        }
        if let Some((tex, w, h)) = chrome.btn_favorite(true) {
            self.insert(asset_btn_fav_on(), tex, Vec2::new(w, h));
        }
        if let Some((tex, w, h)) = chrome.btn_cloud(false) {
            self.insert(asset_btn_cloud_off(), tex, Vec2::new(w, h));
        }
        if let Some((tex, w, h)) = chrome.btn_cloud(true) {
            self.insert(asset_btn_cloud_on(), tex, Vec2::new(w, h));
        }
        if let Some((tex, w, h)) = chrome.btn_rename() {
            self.insert(asset_btn_rename(), tex, Vec2::new(w, h));
        }
    }
}

impl UiTextureResolver for HudTextureResolver {
    fn resolve(&mut self, asset: AssetId) -> Option<ResolvedTexture> {
        let (tex, size) = *self.map.get(&asset)?;
        Some(ResolvedTexture::resident(tex, size))
    }
}
