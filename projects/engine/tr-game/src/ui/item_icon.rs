//! 物品图标快照与格子绘制辅助：供热栏 / 背包 / 箱子 / 装备 / 光标共用。
//!
//! 原版常量来自 `Terraria.UI.ItemSlot`：
//! - 槽底贴图 `Inventory_Back*.xnb` 原生 52×52；
//! - 图标以 `position + 52*scale/2` 为中心，`sizeLimit = 32`，`finalScale = scale * min(1, 32/max(w,h))`；
//! - 数量（仅 stack > 1）在 `position + (10, 26) * scale`，字缩放 `inventoryScale * 0.8`。

use spark_types::{Color, Rect};
use spark_widget::{
    LayoutSpec, Size, Style, UiImage, WidgetBuilder, WidgetId, WidgetTree, label_widget,
    set_absolute_offset, set_font_size, set_foreground, set_image, set_text, set_visible,
};
use tr_types::ItemId;

use crate::icons::IconAtlas;
use crate::palette::HUD_TEXT_MAIN;
use crate::player::ItemStack;

use super::hud_textures::asset_item;

const FULL_UV: Rect = Rect::new(0.0, 0.0, 1.0, 1.0);

/// 原版 `Inventory_Back` 原生边宽（UI 像素）。
pub const SLOT_TEX: f32 = 52.0;
/// 原版 `FontAssets.ItemStack` 基准字号（UI 像素，随槽缩放）。
pub const ITEMSTACK_FONT: f32 = 15.0;
/// `ItemSlot.DrawItemIcon(..., sizeLimit: 32f, ...)`。
pub const ICON_SIZE_LIMIT: f32 = 32.0;

/// 一格物品的渲染快照。
#[derive(Debug, Clone, Copy)]
pub struct ItemIconSnap {
    pub id: ItemId,
    pub uv: Rect,
    /// 贴图原生像素宽高（原版 `DrawItemIcon` 按原生尺寸算缩放）。
    pub w: f32,
    pub h: f32,
    pub count: u32,
}

impl ItemIconSnap {
    pub fn from_stack(atlas: &IconAtlas, stack: &ItemStack) -> Self {
        let (uv, w, h) = atlas
            .view(stack.id)
            .map(|v| (v.uv, v.w, v.h))
            .unwrap_or((FULL_UV, 32.0, 32.0));
        Self {
            id: stack.id,
            uv,
            w,
            h,
            count: stack.count,
        }
    }

    pub fn from_entry(atlas: &IconAtlas, id: ItemId, count: u32) -> Self {
        Self::from_stack(atlas, &ItemStack::new(id, count))
    }
}

/// 原版图标最终缩放：`scale * min(1, 32 / max(w, h))`。
pub fn icon_draw_scale(native_w: f32, native_h: f32, inventory_scale: f32) -> f32 {
    let longest = native_w.max(native_h);
    let limit = if longest > ICON_SIZE_LIMIT {
        ICON_SIZE_LIMIT / longest
    } else {
        1.0
    };
    inventory_scale * limit
}

/// 原版图标绘制尺寸（贴图像素 × 最终缩放）。
pub fn icon_draw_size(native_w: f32, native_h: f32, inventory_scale: f32) -> (f32, f32) {
    let fs = icon_draw_scale(native_w, native_h, inventory_scale);
    (native_w * fs, native_h * fs)
}

/// 把图标叶节点按原版 `DrawItemIcon` 摆到槽中心。
///
/// `slot_x/slot_y/inventory_scale` 已是物理像素口径（UI 像素 × dpi），
/// 槽底尺寸为 `52 * inventory_scale`。
pub fn place_item_icon(
    tree: &mut WidgetTree,
    icon: WidgetId,
    snap: Option<&ItemIconSnap>,
    slot_x: f32,
    slot_y: f32,
    inventory_scale: f32,
) {
    let Some(s) = snap else {
        set_visible(tree, icon, false);
        return;
    };
    let (dw, dh) = icon_draw_size(s.w, s.h, inventory_scale);
    let center = SLOT_TEX * 0.5 * inventory_scale;
    let ox = slot_x + center - dw * 0.5;
    let oy = slot_y + center - dh * 0.5;
    set_visible(tree, icon, true);
    if let Some(n) = tree.node_mut(icon) {
        n.layout.kind = spark_widget::Layout::Absolute;
        n.layout.offset_x = ox;
        n.layout.offset_y = oy;
        n.layout.width = Size::Px(dw);
        n.layout.height = Size::Px(dh);
    }
    set_image(
        tree,
        icon,
        Some(
            UiImage::new(asset_item(s.id))
                .with_uv(s.uv)
                .with_tint(Color::rgba(1.0, 1.0, 1.0, 1.0))
                .with_preferred_size(spark_types::Vec2::new(dw, dh)),
        ),
    );
}

/// 堆叠数字：原版 `position + (10, 26) * scale`，字缩放 `scale * 0.8`。
pub fn place_item_count(
    tree: &mut WidgetTree,
    label: WidgetId,
    snap: Option<&ItemIconSnap>,
    slot_x: f32,
    slot_y: f32,
    inventory_scale: f32,
) {
    match snap {
        Some(s) if s.count > 1 => {
            set_visible(tree, label, true);
            set_absolute_offset(
                tree,
                label,
                slot_x + 10.0 * inventory_scale,
                slot_y + 26.0 * inventory_scale,
            );
            set_font_size(tree, label, Some(ITEMSTACK_FONT * 0.8 * inventory_scale));
            set_foreground(tree, label, Some(Color::rgba(1.0, 1.0, 1.0, 1.0)));
            set_text(tree, label, format!("{}", s.count));
        }
        _ => {
            set_visible(tree, label, false);
        }
    }
}

/// 构建槽内图标叶。
pub fn build_icon_leaf(key: &str) -> WidgetBuilder {
    crate::ui::transparent_image()
        .key(key)
        .image(UiImage::new(asset_item(ItemId(0))))
        .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 28.0, 28.0))
}

/// 构建数量标签。
pub fn build_count_leaf(key: &str) -> WidgetBuilder {
    label_widget()
        .key(key)
        .text("")
        .style(Style {
            foreground: Some(HUD_TEXT_MAIN),
            font_size: Some(11.0),
            ..Style::default()
        })
        .layout(LayoutSpec::absolute_at(0.0, 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_scale_matches_item_slot_size_limit() {
        // 32px 以内原样按 inventoryScale 绘制。
        assert_eq!(icon_draw_size(32.0, 32.0, 0.85), (27.2, 27.2));
        // 超长边钳到 32px。
        let (w, h) = icon_draw_size(64.0, 32.0, 0.85);
        assert!((w - 27.2).abs() < 1e-4);
        assert!((h - 13.6).abs() < 1e-4);
        // 热栏选中 scale = 1.0。
        assert_eq!(icon_draw_size(16.0, 16.0, 1.0), (16.0, 16.0));
    }
}