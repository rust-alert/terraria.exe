//! 热栏单槽：原版 `GUIHotbarDrawInner` + `ItemSlot.Draw`（context 13）的槽底 / 图标 / 数量 / 槽号。
//!
//! - 槽底：未选中 `Inventory_Back` ×(200,200,200)，选中 `Inventory_Back14` ×白色；
//!   透明度 = 槽底亮度 × `(75 + 150 * hotbarScale) / 255`（`MultiplyRGBA(lightColor)`）。
//! - 槽号：`position + (8,4) * scale`，`ItemStack` 字体随槽缩放，第 10 格显示 `0`。
//! - 数量（仅 stack > 1）：左上角 `position + (10, 26) * scale`，同样随槽缩放。
//! - 图标：以槽中心 `position + 52*scale/2` 为锚点，按槽缩放绘制，原生边 > 32 时钳到 32。

use spark_types::{Color, Vec2};
use spark_widget::{
    Layout, LayoutSpec, Size, Style, UiImage, WidgetBuilder, WidgetId, WidgetTree, image_widget,
    label_widget, panel, set_absolute_bounds, set_absolute_offset, set_background, set_font_size,
    set_foreground, set_image, set_text, set_visible,
};

use crate::hud_chrome::FancyTex;
use crate::ui::hud_textures::{asset_fancy, asset_item};
use crate::palette::HUD_TEXT_MAIN;

use super::super::item_icon::{ItemIconSnap, build_icon_leaf};

/// 原版 `Inventory_Back` 原生尺寸。
const SLOT_TEX: f32 = 52.0;
/// 原版 `ItemStack` 字体在槽内的基准字号（UI 像素，随槽缩放）。
const ITEMSTACK_FONT: f32 = 15.0;
/// `ItemSlot.DrawItemIcon(..., sizeLimit: 32f, ...)`。
const ICON_SIZE_LIMIT: f32 = 32.0;

/// 一个热栏槽的 retained 句柄。
pub struct HotbarSlot {
    root: WidgetId,
    face: WidgetId,
    digit: WidgetId,
    icon: WidgetId,
    count: WidgetId,
}

impl HotbarSlot {
    pub fn key_for(index: usize) -> String {
        format!("hotbar-{index}")
    }

    /// 自包含子树；根 key = `hotbar-{index}`。
    pub fn build(index: usize) -> WidgetBuilder {
        let key_n = if index + 1 >= 10 { 0 } else { index + 1 };
        panel()
            .key(Self::key_for(index))
            .layout(LayoutSpec {
                kind: Layout::Absolute,
                width: Size::Px(SLOT_TEX),
                height: Size::Px(SLOT_TEX),
                ..LayoutSpec::default()
            })
            .child(
                crate::ui::transparent_image()
                    .key("face")
                    .image(
                        UiImage::new(asset_fancy(FancyTex::InvBack))
                            .with_preferred_size(Vec2::new(SLOT_TEX, SLOT_TEX)),
                    )
                    .style(Style {
                        background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
                        ..Style::default()
                    })
                    .layout(LayoutSpec::absolute_bounds(0.0, 0.0, SLOT_TEX, SLOT_TEX)),
            )
            .child(build_icon_leaf("icon"))
            .child(
                label_widget()
                    .key("count")
                    .text("")
                    .style(Style {
                        foreground: Some(HUD_TEXT_MAIN),
                        font_size: Some(ITEMSTACK_FONT),
                        ..Style::default()
                    })
                    .layout(LayoutSpec::absolute_at(0.0, 0.0)),
            )
            .child(
                label_widget()
                    .key("digit")
                    .text(format!("{key_n}"))
                    .style(Style {
                        foreground: Some(HUD_TEXT_MAIN),
                        font_size: Some(ITEMSTACK_FONT),
                        ..Style::default()
                    })
                    .layout(LayoutSpec::absolute_at(0.0, 0.0)),
            )
    }

    pub fn bind(tree: &WidgetTree, root: WidgetId) -> Option<Self> {
        Some(Self {
            root,
            face: tree.child_by_key(root, "face")?,
            digit: tree.child_by_key(root, "digit")?,
            icon: tree.child_by_key(root, "icon")?,
            count: tree.child_by_key(root, "count")?,
        })
    }

    /// 背包界面打开时原版 `GUIHotbarDrawInner` 直接 return：整格隐藏。
    pub fn hide(&self, tree: &mut WidgetTree) {
        set_visible(tree, self.root, false);
    }

    /// `x_ui/y_ui/scale` 为 UI 像素空间的原版量；`k` 为物理像素 / UI 像素。
    #[allow(clippy::too_many_arguments)]
    pub fn sync(
        &self,
        tree: &mut WidgetTree,
        slot_index: usize,
        x_ui: f32,
        y_ui: f32,
        scale: f32,
        k: f32,
        selected: bool,
        item: Option<&ItemIconSnap>,
    ) {
        let slot_px = SLOT_TEX * scale * k;
        if let Some(n) = tree.node_mut(self.root) {
            n.state.visible = true;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = x_ui * k;
            n.layout.offset_y = y_ui * k;
            n.layout.width = Size::Px(slot_px);
            n.layout.height = Size::Px(slot_px);
        }

        // ---- 槽底 ----
        // GUIHotbarDrawInner: a = (int)(75 + 150*scale)，lightColor = (255,255,255,a)。
        let light_a = (75.0 + 150.0 * scale).floor() / 255.0;
        // ItemSlot context 13: 选中 InventoryBack14 + (255,255,255,255)；未选中 InventoryBack + (200,200,200,200)。
        let base = if selected {
            (FancyTex::InvBack14, 1.0_f32)
        } else {
            (FancyTex::InvBack, 200.0 / 255.0)
        };
        let face_tint = Color::rgba(base.1, base.1, base.1, base.1 * light_a);
        set_image(
            tree,
            self.face,
            Some(
                UiImage::new(asset_fancy(base.0))
                    .with_tint(face_tint)
                    .with_preferred_size(Vec2::new(slot_px, slot_px)),
            ),
        );
        if let Some(n) = tree.node_mut(self.face) {
            n.state.visible = true;
            n.style.background = None;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = 0.0;
            n.layout.offset_y = 0.0;
            n.layout.width = Size::Px(slot_px);
            n.layout.height = Size::Px(slot_px);
        }

        let font_px = ITEMSTACK_FONT * scale * k;
        let text_color = Color::rgba(1.0, 1.0, 1.0, light_a);

        // ---- 槽号（ItemSlot.cs: `position + new Vector2(8f, 4f) * inventoryScale`）----
        let digit_text = if slot_index + 1 >= 10 {
            "0".to_string()
        } else {
            format!("{}", slot_index + 1)
        };
        set_visible(tree, self.digit, true);
        set_text(tree, self.digit, digit_text);
        set_font_size(tree, self.digit, Some(font_px));
        set_foreground(tree, self.digit, Some(text_color));
        set_absolute_offset(tree, self.digit, 8.0 * scale * k, 4.0 * scale * k);

        // ---- 图标：DrawItemIcon(item, ..., position + vector/2, inventoryScale, 32f, color) ----
        match item {
            Some(s) => {
                let longest = s.w.max(s.h);
                let limit = if longest > ICON_SIZE_LIMIT {
                    ICON_SIZE_LIMIT / longest
                } else {
                    1.0
                };
                let fs = scale * limit * k; // 物理像素 / 贴图像素
                let iw = s.w * fs;
                let ih = s.h * fs;
                let center = SLOT_TEX * 0.5 * scale * k;
                set_visible(tree, self.icon, true);
                set_absolute_bounds(
                    tree,
                    self.icon,
                    center - iw * 0.5,
                    center - ih * 0.5,
                    iw,
                    ih,
                );
                set_image(
                    tree,
                    self.icon,
                    Some(
                        UiImage::new(asset_item(s.id))
                            .with_uv(s.uv)
                            .with_tint(Color::rgba(1.0, 1.0, 1.0, light_a))
                            .with_preferred_size(Vec2::new(iw, ih)),
                    ),
                );
            }
            None => {
                set_visible(tree, self.icon, false);
            }
        }

        // ---- 数量（仅 stack > 1）：`position + (10, 26) * inventoryScale`，字号 `inventoryScale * 0.8` ----
        match item {
            Some(s) if s.count > 1 => {
                set_visible(tree, self.count, true);
                set_text(tree, self.count, format!("{}", s.count));
                set_font_size(tree, self.count, Some(font_px * 0.8));
                set_foreground(tree, self.count, Some(text_color));
                set_absolute_offset(tree, self.count, 10.0 * scale * k, 26.0 * scale * k);
                set_background(tree, self.count, None);
            }
            _ => {
                set_visible(tree, self.count, false);
            }
        }
    }
}