//! HUD 铬件：默认生命/魔力资源集（`FancyClassic`）、快捷栏槽底、选单操作按钮。
//! 贴图来自 `Content/Images`、`Content/Images/UI` 与 `Content/Images/UI/PlayerResourceSets/FancyClassic`。

use std::path::Path;

use spark_renderer::{DrawList, TextureId};


#[derive(Debug, Clone, Copy)]
struct Tex {
    id: TextureId,
    w: u32,
    h: u32,
}

/// 原版默认资源集 `PlayerResourcesSet = "New"`（`FancyClassicPlayerResourcesDisplaySet`）
/// 与快捷栏 context 13 用到的全部贴图。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FancyTex {
    HeartLeft,
    HeartMiddle,
    HeartRight,
    HeartRightFancy,
    HeartFill,
    HeartFillB,
    HeartSingleFancy,
    StarA,
    StarB,
    StarC,
    StarSingle,
    StarFill,
    /// `Inventory_Back.xnb`：未选中热栏槽（context 13，亮度 200）与背包第 11 格起（context 0）。
    InvBack,
    /// `Inventory_Back2.xnb`：商店/银行格（context 4/32）。
    InvBack2,
    /// `Inventory_Back4.xnb`：制作配方格（context 22）。
    InvBack4,
    /// `Inventory_Back5.xnb`：木箱格（context 3）。
    InvBack5,
    /// `Inventory_Back6.xnb`：商店货架格（context 15）。
    InvBack6,
    /// `Inventory_Back7.xnb`：垃圾桶格（context 6）。
    InvBack7,
    /// `Inventory_Back9.xnb`：背包界面里的热栏行（context 0 且 slot < 10）。
    InvBack9,
    /// `Inventory_Back13.xnb`：护甲/饰品/染料格（context 8–12，叠 loadout 色）。
    InvBack13,
    /// `Inventory_Back14.xnb`：当前选中热栏槽（context 13，亮度 255）。
    InvBack14,
    /// `Extra_54.xnb`：空护甲/饰品/染料格中央的 3×7 占位轮廓图标（ItemSlot.Draw `item.IsAir` 分支）。
    InvHint,
    /// `Extra_259.xnb`：装备列右侧 3 个配装（loadout）切换按钮，3×3 帧（未选/选中/悬停）。
    InvLoadout,
    /// `UI/Minimap/Default/MinimapFrame.xnb`：小地图默认边框 256×264（内嵌透明地图窗口）。
    MinimapFrame,
}

impl FancyTex {
    pub const ALL: [FancyTex; 24] = [
        FancyTex::HeartLeft,
        FancyTex::HeartMiddle,
        FancyTex::HeartRight,
        FancyTex::HeartRightFancy,
        FancyTex::HeartFill,
        FancyTex::HeartFillB,
        FancyTex::HeartSingleFancy,
        FancyTex::StarA,
        FancyTex::StarB,
        FancyTex::StarC,
        FancyTex::StarSingle,
        FancyTex::StarFill,
        FancyTex::InvBack,
        FancyTex::InvBack2,
        FancyTex::InvBack4,
        FancyTex::InvBack5,
        FancyTex::InvBack6,
        FancyTex::InvBack7,
        FancyTex::InvBack9,
        FancyTex::InvBack13,
        FancyTex::InvBack14,
        FancyTex::InvHint,
        FancyTex::InvLoadout,
        FancyTex::MinimapFrame,
    ];

    /// 原生贴图在 UI 空间里的像素尺寸（来自 XNB 实测，布局步进直接用它）。
    pub fn size(self) -> (f32, f32) {
        match self {
            FancyTex::HeartLeft => (28.0, 30.0),
            FancyTex::HeartMiddle => (24.0, 30.0),
            FancyTex::HeartRight => (26.0, 30.0),
            FancyTex::HeartRightFancy => (36.0, 38.0),
            FancyTex::HeartFill | FancyTex::HeartFillB => (22.0, 22.0),
            FancyTex::HeartSingleFancy => (36.0, 38.0),
            FancyTex::StarA => (30.0, 26.0),
            FancyTex::StarB => (30.0, 22.0),
            FancyTex::StarC => (30.0, 28.0),
            FancyTex::StarSingle => (30.0, 32.0),
            FancyTex::StarFill => (22.0, 24.0),
            FancyTex::InvBack
            | FancyTex::InvBack2
            | FancyTex::InvBack4
            | FancyTex::InvBack5
            | FancyTex::InvBack6
            | FancyTex::InvBack7
            | FancyTex::InvBack9
            | FancyTex::InvBack13
            | FancyTex::InvBack14 => (52.0, 52.0),
            // `Extra_54.xnb` 实测 102×238，3 列 × 7 行，单帧 34×34。
            FancyTex::InvHint => (34.0, 34.0),
            // `Extra_259.xnb` 实测 114×102，3 列 × 3 行，单帧 38×34。
            FancyTex::InvLoadout => (38.0, 34.0),
            // `MinimapFrame.xnb` 实测 256×264。
            FancyTex::MinimapFrame => (256.0, 264.0),
        }
    }

    fn rel_path(self) -> &'static str {
        match self {
            FancyTex::HeartLeft => "UI/PlayerResourceSets/FancyClassic/Heart_Left.xnb",
            FancyTex::HeartMiddle => "UI/PlayerResourceSets/FancyClassic/Heart_Middle.xnb",
            FancyTex::HeartRight => "UI/PlayerResourceSets/FancyClassic/Heart_Right.xnb",
            FancyTex::HeartRightFancy => "UI/PlayerResourceSets/FancyClassic/Heart_Right_Fancy.xnb",
            FancyTex::HeartFill => "UI/PlayerResourceSets/FancyClassic/Heart_Fill.xnb",
            FancyTex::HeartFillB => "UI/PlayerResourceSets/FancyClassic/Heart_Fill_B.xnb",
            FancyTex::HeartSingleFancy => "UI/PlayerResourceSets/FancyClassic/Heart_Single_Fancy.xnb",
            FancyTex::StarA => "UI/PlayerResourceSets/FancyClassic/Star_A.xnb",
            FancyTex::StarB => "UI/PlayerResourceSets/FancyClassic/Star_B.xnb",
            FancyTex::StarC => "UI/PlayerResourceSets/FancyClassic/Star_C.xnb",
            FancyTex::StarSingle => "UI/PlayerResourceSets/FancyClassic/Star_Single.xnb",
            FancyTex::StarFill => "UI/PlayerResourceSets/FancyClassic/Star_Fill.xnb",
            FancyTex::InvBack => "Inventory_Back.xnb",
            FancyTex::InvBack2 => "Inventory_Back2.xnb",
            FancyTex::InvBack4 => "Inventory_Back4.xnb",
            FancyTex::InvBack5 => "Inventory_Back5.xnb",
            FancyTex::InvBack6 => "Inventory_Back6.xnb",
            FancyTex::InvBack7 => "Inventory_Back7.xnb",
            FancyTex::InvBack9 => "Inventory_Back9.xnb",
            FancyTex::InvBack13 => "Inventory_Back13.xnb",
            FancyTex::InvBack14 => "Inventory_Back14.xnb",
            FancyTex::InvHint => "Extra_54.xnb",
            FancyTex::InvLoadout => "Extra_259.xnb",
            FancyTex::MinimapFrame => "UI/Minimap/Default/MinimapFrame.xnb",
        }
    }
}

/// 已上传的 HUD 铬件纹理。
#[derive(Debug, Default)]
pub struct HudChrome {
    white: Option<TextureId>,
    /// 小地图动态贴图（`TerrariaState::sync_minimap_texture` 每帧写入）。
    minimap_map: Option<TextureId>,
    world_crimson: Option<Tex>,
    world_corruption: Option<Tex>,
    player_background: Option<Tex>,
    panel_background: Option<Tex>,
    panel_border: Option<Tex>,
    inner_panel_background: Option<Tex>,
    divider: Option<Tex>,
    heart: Option<TextureId>,
    mana: Option<TextureId>,
    inv_back: Option<TextureId>,
    fancy: [Option<Tex>; FancyTex::ALL.len()],
    btn_play: Option<Tex>,
    btn_delete: Option<Tex>,
    btn_fav_active: Option<Tex>,
    btn_fav_inactive: Option<Tex>,
    btn_cloud_active: Option<Tex>,
    btn_cloud_inactive: Option<Tex>,
    btn_rename: Option<Tex>,
    ready: bool,
}

impl HudChrome {
    pub fn new() -> Self {
        Self::default()
    }

    /// 交还 HUD 持有的纹理并清空装载状态；下次 `ensure` 会重新上传。
    pub fn release(&mut self, draw: &mut DrawList) {
        let mut ids = std::collections::HashSet::new();
        for id in [
            self.white,
            self.minimap_map,
            self.heart,
            self.mana,
            self.inv_back,
        ]
        .into_iter()
        .flatten()
        {
            ids.insert(id);
        }
        for tex in [
            self.world_crimson.as_ref(),
            self.world_corruption.as_ref(),
            self.player_background.as_ref(),
            self.panel_background.as_ref(),
            self.panel_border.as_ref(),
            self.inner_panel_background.as_ref(),
            self.divider.as_ref(),
            self.btn_play.as_ref(),
            self.btn_delete.as_ref(),
            self.btn_fav_active.as_ref(),
            self.btn_fav_inactive.as_ref(),
            self.btn_cloud_active.as_ref(),
            self.btn_cloud_inactive.as_ref(),
            self.btn_rename.as_ref(),
        ]
        .into_iter()
        .flatten()
        .chain(self.fancy.iter().flatten())
        {
            ids.insert(tex.id);
        }
        for id in ids {
            draw.release_texture(id);
        }
        *self = Self::default();
    }

    pub fn ensure(&mut self, draw: &mut DrawList, assets: &tr_assets::content_boot::ContentAssets) {
        if self.ready {
            return;
        }
        self.ready = true;
        self.white = draw.create_texture(4, 4, vec![255u8; 4 * 4 * 4]).ok();
        let images = assets.install_root.as_ref().map(|r| r.join("Content").join("Images"));
        let images_ui = images.as_ref().map(|p| p.join("UI"));
        self.world_crimson = upload_named(draw, assets,
            images_ui.as_ref().map(|p| p.join("IconCrimson.xnb")).as_deref(),
        );
        self.world_corruption = upload_named(draw, assets,
            images_ui.as_ref().map(|p| p.join("IconCorruption.xnb")).as_deref(),
        );
        // 原版 `UICharacter._texture = Images/UI/PlayerBackground`（59×58）。
        self.player_background = upload_named(draw, assets,
            images_ui.as_ref().map(|p| p.join("PlayerBackground.xnb")).as_deref(),
        );
        // 原版 `UIPanel` 的 9-slice 底图/边框（`Images/UI/PanelBackground`、`PanelBorder`）。
        self.panel_background = upload_named(draw, assets,
            images_ui.as_ref().map(|p| p.join("PanelBackground.xnb")).as_deref(),
        );
        self.panel_border = upload_named(draw, assets,
            images_ui.as_ref().map(|p| p.join("PanelBorder.xnb")).as_deref(),
        );
        // 原版列表行内部信息条与分隔线：`Images/UI/InnerPanelBackground`（24×27，三段横向拉伸）、
        // `Images/UI/Divider`（8×4，横向拉伸）。
        self.inner_panel_background = upload_named(draw, assets,
            images_ui.as_ref().map(|p| p.join("InnerPanelBackground.xnb")).as_deref(),
        );
        self.divider = upload_named(draw, assets,
            images_ui.as_ref().map(|p| p.join("Divider.xnb")).as_deref(),
        );
        self.heart = upload_named(draw, assets, assets.hud_heart.as_deref()).map(|t| t.id);
        self.mana = upload_named(draw, assets, assets.hud_mana.as_deref()).map(|t| t.id);
        for (i, kind) in FancyTex::ALL.iter().copied().enumerate() {
            let path = images.as_ref().map(|p| p.join(kind.rel_path()));
            self.fancy[i] = upload_named(draw, assets, path.as_deref());
        }
        self.inv_back = self
            .fancy(FancyTex::InvBack)
            .map(|(tex, _, _)| tex)
            .or_else(|| upload_named(draw, assets, assets.hud_inv_back.as_deref()).map(|t| t.id));
        self.btn_play = upload_named(draw, assets, assets.ui_btn_play.as_deref());
        self.btn_delete = upload_named(draw, assets, assets.ui_btn_delete.as_deref());
        self.btn_fav_active = upload_named(draw, assets, assets.ui_btn_fav_active.as_deref());
        self.btn_fav_inactive = upload_named(draw, assets, assets.ui_btn_fav_inactive.as_deref());
        self.btn_cloud_active = upload_named(draw, assets, assets.ui_btn_cloud_active.as_deref());
        self.btn_cloud_inactive = upload_named(draw, assets, assets.ui_btn_cloud_inactive.as_deref());
        self.btn_rename = upload_named(draw, assets, assets.ui_btn_rename.as_deref());
        let fancy_loaded = self.fancy.iter().filter(|t| t.is_some()).count();
        tracing::info!(
            heart = self.heart.is_some(),
            mana = self.mana.is_some(),
            inv_back = self.inv_back.is_some(),
            fancy_loaded,
            btn_play = self.btn_play.is_some(),
            btn_delete = self.btn_delete.is_some(),
            panel_bg = self.panel_background.is_some(),
            panel_border = self.panel_border.is_some(),
            inner_bg = self.inner_panel_background.is_some(),
            divider = self.divider.is_some(),
            "HUD 铬件已上传"
        );
    }

    /// 小地图动态贴图。
    pub fn minimap_map_tex(&self) -> Option<TextureId> {
        self.minimap_map
    }

    /// 更新小地图动态贴图句柄。
    pub fn set_minimap_map(&mut self, tex: Option<TextureId>) {
        self.minimap_map = tex;
    }

    /// 纯白纹理（配合 `UiImage` tint 画在 `tex_quads` 层的底板）。
    pub fn white_tex(&self) -> Option<TextureId> {
        self.white
    }

    /// 世界预览图标（真实 `IconCrimson` / `IconCorruption`）。
    pub fn world_icon_tex(&self, crimson: bool) -> Option<(TextureId, f32, f32)> {
        let t = if crimson {
            self.world_crimson.or(self.world_corruption)
        } else {
            self.world_corruption.or(self.world_crimson)
        }?;
        Some((t.id, t.w as f32, t.h as f32))
    }

    /// 原版选角条目头像底板 `Images/UI/PlayerBackground`。
    pub fn player_background_tex(&self) -> Option<(TextureId, f32, f32)> {
        self.player_background.map(|t| (t.id, t.w as f32, t.h as f32))
    }

    /// 原版 `UIPanel` 9-slice 底图（白 alpha 蒙版，按背景色 tint）。
    pub fn panel_background_tex(&self) -> Option<(TextureId, f32, f32)> {
        self.panel_background.map(|t| (t.id, t.w as f32, t.h as f32))
    }

    /// 原版 `UIPanel` 9-slice 边框（白 alpha 蒙版，按边框色 tint）。
    pub fn panel_border_tex(&self) -> Option<(TextureId, f32, f32)> {
        self.panel_border.map(|t| (t.id, t.w as f32, t.h as f32))
    }

    /// 原版列表行信息条底板 `Images/UI/InnerPanelBackground`（24×27，已带字色）。
    pub fn inner_panel_background_tex(&self) -> Option<(TextureId, f32, f32)> {
        self.inner_panel_background.map(|t| (t.id, t.w as f32, t.h as f32))
    }

    /// 原版列表行分隔线 `Images/UI/Divider`（8×4，横向拉伸）。
    pub fn divider_tex(&self) -> Option<(TextureId, f32, f32)> {
        self.divider.map(|t| (t.id, t.w as f32, t.h as f32))
    }

    /// 生命心纹理（选角页卡片用）。
    pub fn heart_tex(&self) -> Option<TextureId> {
        self.heart
    }

    /// 魔力星纹理（选角页卡片用）。
    pub fn mana_tex(&self) -> Option<TextureId> {
        self.mana
    }

    /// 背包槽底图（若已上传）。
    pub fn inv_back_tex(&self) -> Option<TextureId> {
        self.inv_back
    }

    /// 原版 `FancyClassic` 资源集 / 热栏槽底贴图。
    pub fn fancy(&self, kind: FancyTex) -> Option<(TextureId, f32, f32)> {
        let t = self.fancy[kind as usize]?;
        Some((t.id, t.w as f32, t.h as f32))
    }

    /// 选单播放按钮。
    pub fn btn_play(&self) -> Option<(TextureId, f32, f32)> {
        self.btn_play.map(|t| (t.id, t.w as f32, t.h as f32))
    }

    /// 选单删除按钮。
    pub fn btn_delete(&self) -> Option<(TextureId, f32, f32)> {
        self.btn_delete.map(|t| (t.id, t.w as f32, t.h as f32))
    }

    /// 选单收藏按钮（`active` 选中态）。
    pub fn btn_favorite(&self, active: bool) -> Option<(TextureId, f32, f32)> {
        let t = if active {
            self.btn_fav_active.or(self.btn_fav_inactive)
        } else {
            self.btn_fav_inactive.or(self.btn_fav_active)
        }?;
        Some((t.id, t.w as f32, t.h as f32))
    }

    /// 选单云存档按钮（`active` 选中态）。
    pub fn btn_cloud(&self, active: bool) -> Option<(TextureId, f32, f32)> {
        let t = if active {
            self.btn_cloud_active.or(self.btn_cloud_inactive)
        } else {
            self.btn_cloud_inactive.or(self.btn_cloud_active)
        }?;
        Some((t.id, t.w as f32, t.h as f32))
    }

    /// 选单重命名按钮。
    pub fn btn_rename(&self) -> Option<(TextureId, f32, f32)> {
        self.btn_rename.map(|t| (t.id, t.w as f32, t.h as f32))
    }
}

fn upload_named(draw: &mut DrawList, assets: &tr_assets::content_boot::ContentAssets, path: Option<&Path>) -> Option<Tex> {
    let path = path?;
    let tex = match assets.decode_xnb(path) {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!(path = %path.display(), %e, "HUD 铬件解码失败");
            return None;
        }
    };
    match draw.create_texture(tex.width, tex.height, tex.rgba) {
        Ok(id) => Some(Tex {
            id,
            w: tex.width,
            h: tex.height,
        }),
        Err(e) => {
            tracing::warn!(?e, name = %tex.name, "HUD 铬件上传失败");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 资源集贴图在安装目录里位于 `Content/Images/UI/PlayerResourceSets/FancyClassic/`，
    /// 槽底贴图位于 `Content/Images/`；`rel_path` 相对 `Content/Images`。
    #[test]
    fn rel_paths_match_install_layout() {
        use FancyTex::*;
        for kind in FancyTex::ALL {
            let rel = kind.rel_path();
            match kind {
                InvBack
                | InvBack2
                | InvBack4
                | InvBack5
                | InvBack6
                | InvBack7
                | InvBack9
                | InvBack13
                | InvBack14 => {
                    assert!(!rel.contains('/'), "{kind:?} 应在 Content/Images 根下: {rel}");
                    assert!(rel.starts_with("Inventory_Back"));
                }
                InvHint => {
                    assert_eq!(rel, "Extra_54.xnb");
                }
                InvLoadout => {
                    assert_eq!(rel, "Extra_259.xnb");
                }
                MinimapFrame => {
                    assert_eq!(rel, "UI/Minimap/Default/MinimapFrame.xnb");
                }
                _ => assert!(
                    rel.starts_with("UI/PlayerResourceSets/FancyClassic/"),
                    "{kind:?} 相对 Content/Images 的路径缺少 UI 前缀: {rel}"
                ),
            }
            assert!(rel.ends_with(".xnb"), "{kind:?}: {rel}");
        }
        assert_eq!(InvBack.rel_path(), "Inventory_Back.xnb");
        assert_eq!(InvBack2.rel_path(), "Inventory_Back2.xnb");
        assert_eq!(InvBack4.rel_path(), "Inventory_Back4.xnb");
        assert_eq!(InvBack5.rel_path(), "Inventory_Back5.xnb");
        assert_eq!(InvBack6.rel_path(), "Inventory_Back6.xnb");
        assert_eq!(InvBack7.rel_path(), "Inventory_Back7.xnb");
        assert_eq!(InvBack9.rel_path(), "Inventory_Back9.xnb");
        assert_eq!(InvBack13.rel_path(), "Inventory_Back13.xnb");
        assert_eq!(InvBack14.rel_path(), "Inventory_Back14.xnb");
        assert_eq!(HeartLeft.rel_path(), "UI/PlayerResourceSets/FancyClassic/Heart_Left.xnb");
    }

    /// 布局步进依赖这些原生尺寸（来自 XNB 实测）。
    #[test]
    fn sizes_match_xnb_dimensions() {
        assert_eq!(FancyTex::InvBack.size(), (52.0, 52.0));
        assert_eq!(FancyTex::InvBack2.size(), (52.0, 52.0));
        assert_eq!(FancyTex::InvBack4.size(), (52.0, 52.0));
        assert_eq!(FancyTex::InvBack5.size(), (52.0, 52.0));
        assert_eq!(FancyTex::InvBack6.size(), (52.0, 52.0));
        assert_eq!(FancyTex::InvBack7.size(), (52.0, 52.0));
        assert_eq!(FancyTex::InvBack9.size(), (52.0, 52.0));
        assert_eq!(FancyTex::InvBack13.size(), (52.0, 52.0));
        assert_eq!(FancyTex::InvBack14.size(), (52.0, 52.0));
        assert_eq!(FancyTex::InvHint.size(), (34.0, 34.0));
        assert_eq!(FancyTex::InvLoadout.size(), (38.0, 34.0));
        assert_eq!(FancyTex::HeartLeft.size(), (28.0, 30.0));
        assert_eq!(FancyTex::HeartMiddle.size(), (24.0, 30.0));
        assert_eq!(FancyTex::HeartRight.size(), (26.0, 30.0));
        assert_eq!(FancyTex::HeartRightFancy.size(), (36.0, 38.0));
        assert_eq!(FancyTex::HeartSingleFancy.size(), (36.0, 38.0));
        assert_eq!(FancyTex::HeartFill.size(), (22.0, 22.0));
        assert_eq!(FancyTex::HeartFillB.size(), (22.0, 22.0));
        assert_eq!(FancyTex::StarA.size(), (30.0, 26.0));
        assert_eq!(FancyTex::StarB.size(), (30.0, 22.0));
        assert_eq!(FancyTex::StarC.size(), (30.0, 28.0));
        assert_eq!(FancyTex::StarSingle.size(), (30.0, 32.0));
        assert_eq!(FancyTex::StarFill.size(), (22.0, 24.0));
    }
}