//! 右上生命/魔力显示：原版 `FancyClassicPlayerResourcesDisplaySet`。
//!
//! 对应本机配置 `PlayerResourcesSet = "New"`（`_drawText = false`，只画面板与填充层，
//! 不画 Life/Mana 文字，也没有钱币显示）。全部坐标/缩放/步进照抄反编译实现，单位为
//! Terraria UI 像素（`screenWidth` 空间），再乘 `dpi_scale` 落到物理像素。

use spark_types::{Color, Vec2};
use spark_widget::{
    Layout, LayoutSpec, Size, UiImage, WidgetBuilder, WidgetId, WidgetTree, column, image_widget,
    set_absolute_bounds, set_image, set_visible,
};

use crate::hud_chrome::FancyTex;
use crate::ui::hud_textures::asset_fancy;

const HEART_CAP: usize = 20;
const STAR_CAP: usize = 20;
const LIFE_PER_HEART: f32 = 20.0;
const MANA_PER_STAR: f32 = 20.0;

/// 生命/魔力显示句柄。
pub struct VitalsChrome {
    root: WidgetId,
    heart_panels: [WidgetId; HEART_CAP],
    heart_fills: [WidgetId; HEART_CAP],
    star_panels: [WidgetId; STAR_CAP],
    star_fills: [WidgetId; STAR_CAP],
}

/// 一帧 vitals 快照。
pub struct VitalsSnap {
    pub screen_w: f32,
    /// 物理像素 / UI 像素。
    pub dpi_scale: f32,
    pub life: f32,
    pub life_max: f32,
    pub mana: f32,
    pub mana_max: f32,
}

impl VitalsChrome {
    pub const KEY: &'static str = "vitals";

    pub fn build() -> WidgetBuilder {
        // 容器根必须透明且无 Panel 边框，否则会铺满全屏盖住下层世界画面。
        let mut root = column()
            .key(Self::KEY)
            .layout(LayoutSpec {
                kind: Layout::Absolute,
                width: Size::Fill,
                height: Size::Fill,
                ..LayoutSpec::default()
            });
        // 子节点顺序即绘制顺序：心面板 → 心填充 → 星面板 → 星填充。
        for i in 0..HEART_CAP {
            root = root.child(panel_leaf(&format!("hp-{i}"), FancyTex::HeartLeft));
        }
        for i in 0..HEART_CAP {
            root = root.child(panel_leaf(&format!("hf-{i}"), FancyTex::HeartFill));
        }
        for i in 0..STAR_CAP {
            root = root.child(panel_leaf(&format!("sp-{i}"), FancyTex::StarA));
        }
        for i in 0..STAR_CAP {
            root = root.child(panel_leaf(&format!("sf-{i}"), FancyTex::StarFill));
        }
        root
    }

    pub fn bind(tree: &WidgetTree, hud_root: WidgetId) -> Option<Self> {
        let root = tree.child_by_key(hud_root, Self::KEY)?;
        Some(Self {
            root,
            heart_panels: std::array::from_fn(|i| {
                tree.child_by_key(root, &format!("hp-{i}"))
                    .expect("heart panel")
            }),
            heart_fills: std::array::from_fn(|i| {
                tree.child_by_key(root, &format!("hf-{i}"))
                    .expect("heart fill")
            }),
            star_panels: std::array::from_fn(|i| {
                tree.child_by_key(root, &format!("sp-{i}"))
                    .expect("star panel")
            }),
            star_fills: std::array::from_fn(|i| {
                tree.child_by_key(root, &format!("sf-{i}"))
                    .expect("star fill")
            }),
        })
    }

    pub fn sync(&self, tree: &mut WidgetTree, snap: &VitalsSnap) {
        set_visible(tree, self.root, true);
        let k = snap.dpi_scale.max(0.01);
        let ui_w = snap.screen_w / k;

        self.sync_life(tree, snap, ui_w, k);
        self.sync_mana(tree, snap, ui_w, k);
    }

    fn sync_life(&self, tree: &mut WidgetTree, snap: &VitalsSnap, ui_w: f32, k: f32) {
        // FancyClassicPlayerResourcesDisplaySet.PrepareFields / DrawLifeBar
        let row1 = ((snap.life_max / LIFE_PER_HEART).floor() as i32).clamp(0, 10);
        let row2 = (((snap.life_max - 200.0) / LIFE_PER_HEART).floor() as i32).clamp(0, 10);
        let last_panel = row1 + row2 - 1;
        let anchor = (ui_w - 300.0 + 4.0, 15.0);

        // 面板第一排：elementIndex 0..row1，步进 = 贴图自身宽度。
        let mut cursor = anchor;
        for i in 0..row1 as usize {
            let (kind, off) = heart_panel_tex(i as i32, 0, row1 - 1, last_panel);
            place_panel(
                tree,
                self.heart_panels[i],
                kind,
                cursor.0 + off.0,
                cursor.1 + off.1,
                k,
            );
            cursor.0 += kind.size().0;
        }
        // 面板第二排：elementIndex 10..10+row2，起点下移 28。
        let mut cursor = (anchor.0, anchor.1 + 28.0);
        for j in 0..row2 as usize {
            let idx = 10 + j as i32;
            let (kind, off) = heart_panel_tex(idx, 10, 10 + row2 - 1, last_panel);
            place_panel(
                tree,
                self.heart_panels[10 + j],
                kind,
                cursor.0 + off.0,
                cursor.1 + off.1,
                k,
            );
            cursor.0 += kind.size().0;
        }
        for id in self.heart_panels.iter().skip(row1 as usize).take(10usize.saturating_sub(row1 as usize)) {
            set_visible(tree, *id, false);
        }
        for id in self
            .heart_panels
            .iter()
            .skip((10 + row2 as usize).min(HEART_CAP))
        {
            set_visible(tree, *id, false);
        }

        // 填充层：锚点 vector + (15,15)，OffsetPerDraw = UnitX * 2，步进 = 2 + 22 = 24。
        let fill_anchor = (anchor.0 + 15.0, anchor.1 + 15.0);
        for i in 0..row1 as usize {
            let scale = lerp_clamped(
                LIFE_PER_HEART * i as f32,
                LIFE_PER_HEART * (i + 1) as f32,
                snap.life,
            );
            place_centered(
                tree,
                self.heart_fills[i],
                FancyTex::HeartFill,
                fill_anchor.0 + 24.0 * i as f32,
                fill_anchor.1,
                22.0,
                22.0,
                scale,
                k,
            );
        }
        for j in 0..row2 as usize {
            let idx = 10 + j;
            let scale = lerp_clamped(
                LIFE_PER_HEART * idx as f32,
                LIFE_PER_HEART * (idx + 1) as f32,
                snap.life,
            );
            place_centered(
                tree,
                self.heart_fills[idx],
                FancyTex::HeartFill,
                fill_anchor.0 + 24.0 * j as f32,
                fill_anchor.1 + 28.0,
                22.0,
                22.0,
                scale,
                k,
            );
        }
        for id in self
            .heart_fills
            .iter()
            .skip(row1 as usize)
            .take(10usize.saturating_sub(row1 as usize))
        {
            set_visible(tree, *id, false);
        }
        for id in self
            .heart_fills
            .iter()
            .skip((10 + row2 as usize).min(HEART_CAP))
        {
            set_visible(tree, *id, false);
        }
    }

    fn sync_mana(&self, tree: &mut WidgetTree, snap: &VitalsSnap, ui_w: f32, k: f32) {
        // FancyClassicPlayerResourcesDisplaySet.DrawManaBar
        let star_n = ((snap.mana_max / MANA_PER_STAR) as i32).clamp(0, STAR_CAP as i32);
        let anchor = (ui_w - 40.0, 22.0);

        // 面板纵向排布：步进 = 贴图自身高度。
        let mut cy = anchor.1;
        for i in 0..star_n as usize {
            let kind = star_panel_tex(i as i32, star_n - 1);
            place_panel(tree, self.star_panels[i], kind, anchor.0, cy, k);
            cy += kind.size().1;
        }
        for id in self.star_panels.iter().skip(star_n as usize) {
            set_visible(tree, *id, false);
        }

        // 填充层：锚点 vector + (15,16)，OffsetPerDraw = UnitY * -2，步进 = 24 - 2 = 22。
        let fill_anchor = (anchor.0 + 15.0, anchor.1 + 16.0);
        for i in 0..star_n as usize {
            let scale = lerp_clamped(
                MANA_PER_STAR * i as f32,
                MANA_PER_STAR * (i + 1) as f32,
                snap.mana,
            );
            place_centered(
                tree,
                self.star_fills[i],
                FancyTex::StarFill,
                fill_anchor.0,
                fill_anchor.1 + 22.0 * i as f32,
                22.0,
                24.0,
                scale,
                k,
            );
        }
        for id in self.star_fills.iter().skip(star_n as usize) {
            set_visible(tree, *id, false);
        }
    }

    pub fn hide(&self, tree: &mut WidgetTree) {
        set_visible(tree, self.root, false);
    }
}

/// 与布局一致的心行数。
pub fn heart_rows_for(max_hp: f32) -> i32 {
    let row1 = ((max_hp / LIFE_PER_HEART).floor() as i32).clamp(0, 10);
    let row2 = (((max_hp - 200.0) / LIFE_PER_HEART).floor() as i32).clamp(0, 10);
    i32::from(row1 > 0) + i32::from(row2 > 0)
}

pub fn vitals_from_player(
    screen_w: f32,
    dpi_scale: f32,
    hp: f32,
    max_hp: f32,
    mp: f32,
    max_mp: f32,
) -> VitalsSnap {
    VitalsSnap {
        screen_w,
        dpi_scale,
        life: hp,
        life_max: max_hp,
        mana: mp,
        mana_max: max_mp,
    }
}

/// `HeartPanelDrawer`：返回贴图种类与偏移。
fn heart_panel_tex(
    element_index: i32,
    first: i32,
    last: i32,
    last_panel: i32,
) -> (FancyTex, (f32, f32)) {
    if element_index == last && element_index == first {
        (FancyTex::HeartSingleFancy, (-4.0, -4.0))
    } else if element_index == last && last == last_panel {
        (FancyTex::HeartRightFancy, (-8.0, -4.0))
    } else if element_index == last {
        (FancyTex::HeartRight, (0.0, 0.0))
    } else if element_index != first {
        (FancyTex::HeartMiddle, (0.0, 0.0))
    } else {
        (FancyTex::HeartLeft, (0.0, 0.0))
    }
}

/// `StarPanelDrawer`：返回贴图种类。
fn star_panel_tex(element_index: i32, last: i32) -> FancyTex {
    if element_index == last && element_index == 0 {
        FancyTex::StarSingle
    } else if element_index == last {
        FancyTex::StarC
    } else if element_index != 0 {
        FancyTex::StarB
    } else {
        FancyTex::StarA
    }
}

/// `Utils.GetLerpValue(a, b, x, clamped: true)`。
fn lerp_clamped(a: f32, b: f32, x: f32) -> f32 {
    if (b - a).abs() < f32::EPSILON {
        return 0.0;
    }
    ((x - a) / (b - a)).clamp(0.0, 1.0)
}

fn panel_leaf(key: &str, kind: FancyTex) -> WidgetBuilder {
    crate::ui::transparent_image()
        .key(key)
        .image(UiImage::new(asset_fancy(kind)))
        .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 1.0, 1.0))
}

/// 面板贴图：左上角对齐，原生尺寸。
fn place_panel(tree: &mut WidgetTree, id: WidgetId, kind: FancyTex, x_ui: f32, y_ui: f32, k: f32) {
    let (w, h) = kind.size();
    let pw = w * k;
    let ph = h * k;
    set_visible(tree, id, true);
    set_absolute_bounds(tree, id, x_ui * k, y_ui * k, pw, ph);
    set_image(
        tree,
        id,
        Some(
            UiImage::new(asset_fancy(kind))
                .with_tint(Color::rgba(1.0, 1.0, 1.0, 1.0))
                .with_preferred_size(Vec2::new(pw, ph)),
        ),
    );
}

/// 填充贴图：以贴图中心为原点按 `scale` 缩放（原版 `OffsetSpriteAnchorByTexturePercentile = (0.5, 0.5)`）。
#[allow(clippy::too_many_arguments)]
fn place_centered(
    tree: &mut WidgetTree,
    id: WidgetId,
    kind: FancyTex,
    cx_ui: f32,
    cy_ui: f32,
    w_ui: f32,
    h_ui: f32,
    scale: f32,
    k: f32,
) {
    if scale <= 0.001 {
        set_visible(tree, id, false);
        return;
    }
    let sw = w_ui * scale;
    let sh = h_ui * scale;
    let pw = sw * k;
    let ph = sh * k;
    set_visible(tree, id, true);
    set_absolute_bounds(
        tree,
        id,
        (cx_ui - sw * 0.5) * k,
        (cy_ui - sh * 0.5) * k,
        pw,
        ph,
    );
    set_image(
        tree,
        id,
        Some(
            UiImage::new(asset_fancy(kind))
                .with_tint(Color::rgba(1.0, 1.0, 1.0, 1.0))
                .with_preferred_size(Vec2::new(pw, ph)),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heart_rows_follow_life_max() {
        assert_eq!(heart_rows_for(0.0), 0);
        assert_eq!(heart_rows_for(100.0), 1);
        assert_eq!(heart_rows_for(200.0), 1);
        assert_eq!(heart_rows_for(220.0), 2);
        assert_eq!(heart_rows_for(400.0), 2);
        assert_eq!(heart_rows_for(500.0), 2);
    }

    /// 原版 `HeartPanelDrawer`：单颗用 `Heart_Single_Fancy(-4,-4)`；
    /// 末颗且是最后面板用 `Heart_Right_Fancy(-8,-4)`；否则首颗 Left、中间 Middle、末颗 Right。
    #[test]
    fn heart_panel_textures_follow_vanilla_drawer() {
        assert_eq!(
            heart_panel_tex(0, 0, 0, 0),
            (FancyTex::HeartSingleFancy, (-4.0, -4.0))
        );
        assert_eq!(heart_panel_tex(0, 0, 4, 4), (FancyTex::HeartLeft, (0.0, 0.0)));
        assert_eq!(heart_panel_tex(2, 0, 4, 4), (FancyTex::HeartMiddle, (0.0, 0.0)));
        // 单排的末颗就是最后面板 → Fancy 右端。
        assert_eq!(
            heart_panel_tex(4, 0, 4, 4),
            (FancyTex::HeartRightFancy, (-8.0, -4.0))
        );
        // 不是最后面板的末颗 → 普通右端。
        assert_eq!(heart_panel_tex(4, 0, 4, 9), (FancyTex::HeartRight, (0.0, 0.0)));
        // 两排满血：第一排末颗不是最后面板 → 普通右端；第二排末颗才是 Fancy 右端。
        assert_eq!(heart_panel_tex(9, 0, 9, 19), (FancyTex::HeartRight, (0.0, 0.0)));
        assert_eq!(
            heart_panel_tex(19, 10, 19, 19),
            (FancyTex::HeartRightFancy, (-8.0, -4.0))
        );
        // 第二排只有一颗时也是单颗样式。
        assert_eq!(
            heart_panel_tex(10, 10, 10, 10),
            (FancyTex::HeartSingleFancy, (-4.0, -4.0))
        );
    }

    /// 原版 `StarPanelDrawer`：单颗 `Star_Single`，末颗 `Star_C`，首颗 `Star_A`，中间 `Star_B`。
    #[test]
    fn star_panel_textures_follow_vanilla_drawer() {
        assert_eq!(star_panel_tex(0, 0), FancyTex::StarSingle);
        assert_eq!(star_panel_tex(0, 2), FancyTex::StarA);
        assert_eq!(star_panel_tex(1, 2), FancyTex::StarB);
        assert_eq!(star_panel_tex(2, 2), FancyTex::StarC);
    }

    /// 原版 `Utils.GetLerpValue(a, b, x, clamped: true)`。
    #[test]
    fn lerp_matches_get_lerp_value() {
        assert_eq!(lerp_clamped(0.0, 20.0, -5.0), 0.0);
        assert_eq!(lerp_clamped(0.0, 20.0, 10.0), 0.5);
        assert_eq!(lerp_clamped(0.0, 20.0, 45.0), 1.0);
    }
}