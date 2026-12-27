//! 物品图标快照：供热栏 / 背包 / 商店 / 光标共用。

use spark_types::{Color, Rect};
use spark_widget::{
    LayoutSpec, Size, UiImage, WidgetId, WidgetTree, label_widget, panel, set_absolute_bounds,
    set_absolute_offset, set_background, set_image, set_text, set_visible,
};
use tr_types::ItemId;

use crate::icons::IconAtlas;
use crate::palette::HUD_TEXT_MAIN;
use crate::player::ItemStack;

use super::hud_textures::asset_item;

const FULL_UV: Rect = Rect::new(0.0, 0.0, 1.0, 1.0);

/// 一格物品的渲染快照。
#[derive(Debug, Clone, Copy)]
pub struct ItemIconSnap {
    pub id: ItemId,
    pub uv: Rect,
    /// 贴图原生像素宽高（原版 `DrawItemIcon` 按原生尺寸算缩放）。
    pub w: f32,
    pub h: f32,
    pub count: u32,
    /// 耐久比例；`None` 表示不画条。
    pub dur_ratio: Option<f32>,
}

impl ItemIconSnap {
    pub fn from_stack(atlas: &IconAtlas, stack: &ItemStack) -> Self {
        let (uv, w, h) = atlas
            .view(stack.id)
            .map(|v| (v.uv, v.w, v.h))
            .unwrap_or((FULL_UV, 32.0, 32.0));
        let dur_ratio = stack.tool_dur_left().map(|(cur, max)| {
            (cur as f32 / max.max(1) as f32).clamp(0.0, 1.0)
        });
        Self {
            id: stack.id,
            uv,
            w,
            h,
            count: stack.count,
            dur_ratio,
        }
    }

    pub fn from_entry(atlas: &IconAtlas, id: ItemId, count: u32) -> Self {
        Self::from_stack(atlas, &ItemStack::new(id, count))
    }
}

/// 把图标叶节点摆到槽内居中。
pub fn place_item_icon(
    tree: &mut WidgetTree,
    icon: WidgetId,
    snap: Option<&ItemIconSnap>,
    slot_x: f32,
    slot_y: f32,
    slot_size: f32,
    icon_size: f32,
) {
    let Some(s) = snap else {
        set_visible(tree, icon, false);
        return;
    };
    let ox = slot_x + (slot_size - icon_size) * 0.5;
    let oy = slot_y + (slot_size - icon_size) * 0.5 - 2.0;
    set_visible(tree, icon, true);
    set_absolute_bounds(tree, icon, ox, oy, icon_size, icon_size);
    set_image(
        tree,
        icon,
        Some(
            UiImage::new(asset_item(s.id))
                .with_uv(s.uv)
                .with_tint(Color::rgba(1.0, 1.0, 1.0, 1.0))
                .with_preferred_size(spark_types::Vec2::new(icon_size, icon_size)),
        ),
    );
}

/// 堆叠数字。
pub fn place_item_count(
    tree: &mut WidgetTree,
    label: WidgetId,
    snap: Option<&ItemIconSnap>,
    slot_x: f32,
    slot_y: f32,
    slot_size: f32,
) {
    match snap {
        Some(s) if s.count > 1 => {
            set_visible(tree, label, true);
            set_absolute_offset(tree, label, slot_x + 4.0, slot_y + slot_size - 16.0);
            set_text(tree, label, format!("{}", s.count));
        }
        _ => {
            set_visible(tree, label, false);
        }
    }
}

/// 耐久条。
pub fn place_item_dur(
    tree: &mut WidgetTree,
    bar: WidgetId,
    snap: Option<&ItemIconSnap>,
    slot_x: f32,
    slot_y: f32,
    slot_size: f32,
) {
    match snap.and_then(|s| s.dur_ratio) {
        Some(r) => {
            set_visible(tree, bar, true);
            set_absolute_bounds(
                tree,
                bar,
                slot_x + 4.0,
                slot_y + slot_size - 6.0,
                (slot_size - 8.0) * r,
                3.0,
            );
            set_background(tree, bar, Some(Color::rgb(0.35, 0.85, 0.5)));
        }
        None => {
            set_visible(tree, bar, false);
        }
    }
}

/// 构建槽内图标叶。
pub fn build_icon_leaf(key: &str) -> spark_widget::WidgetBuilder {
    spark_widget::image_widget()
        .key(key)
        .image(UiImage::new(asset_item(ItemId(0))))
        .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 28.0, 28.0))
}

/// 构建数量标签。
pub fn build_count_leaf(key: &str) -> spark_widget::WidgetBuilder {
    label_widget()
        .key(key)
        .text("")
        .style(spark_widget::Style {
            foreground: Some(HUD_TEXT_MAIN),
            font_size: Some(11.0),
            ..spark_widget::Style::default()
        })
        .layout(LayoutSpec::absolute_at(0.0, 0.0))
}

/// 构建耐久条。
pub fn build_dur_leaf(key: &str) -> spark_widget::WidgetBuilder {
    panel()
        .key(key)
        .style(spark_widget::Style {
            background: Some(Color::rgb(0.35, 0.85, 0.5)),
            ..spark_widget::Style::default()
        })
        .layout(LayoutSpec {
            kind: spark_widget::Layout::Absolute,
            width: Size::Px(1.0),
            height: Size::Px(3.0),
            ..LayoutSpec::default()
        })
}
