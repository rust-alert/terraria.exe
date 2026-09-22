//! 物品图标快照：供热栏 / 背包 / 商店 / 光标共用。

use spark_types::{Color, Rect};
use spark_widget::{Layout, Size, UiImage, WidgetId, WidgetTree, label_widget, panel};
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
    pub count: u32,
    /// 耐久比例；`None` 表示不画条。
    pub dur_ratio: Option<f32>,
}

impl ItemIconSnap {
    pub fn from_stack(atlas: &IconAtlas, stack: &ItemStack) -> Self {
        let uv = atlas.view(stack.id).map(|v| v.uv).unwrap_or(FULL_UV);
        let dur_ratio = stack.tool_dur_left().map(|(cur, max)| {
            (cur as f32 / max.max(1) as f32).clamp(0.0, 1.0)
        });
        Self {
            id: stack.id,
            uv,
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
    let Some(n) = tree.node_mut(icon) else {
        return;
    };
    let Some(s) = snap else {
        n.state.visible = false;
        return;
    };
    let ox = slot_x + (slot_size - icon_size) * 0.5;
    let oy = slot_y + (slot_size - icon_size) * 0.5 - 2.0;
    n.state.visible = true;
    n.layout.kind = Layout::Absolute;
    n.layout.offset_x = ox;
    n.layout.offset_y = oy;
    n.layout.width = Size::Px(icon_size);
    n.layout.height = Size::Px(icon_size);
    n.content.image = Some(
        UiImage::new(asset_item(s.id))
            .with_uv(s.uv)
            .with_tint(Color::rgba(1.0, 1.0, 1.0, 1.0))
            .with_preferred_size(spark_types::Vec2::new(icon_size, icon_size)),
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
    let Some(n) = tree.node_mut(label) else {
        return;
    };
    match snap {
        Some(s) if s.count > 1 => {
            n.state.visible = true;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = slot_x + 4.0;
            n.layout.offset_y = slot_y + slot_size - 16.0;
            n.content.text = Some(format!("{}", s.count));
        }
        _ => n.state.visible = false,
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
    let Some(n) = tree.node_mut(bar) else {
        return;
    };
    match snap.and_then(|s| s.dur_ratio) {
        Some(r) => {
            n.state.visible = true;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = slot_x + 4.0;
            n.layout.offset_y = slot_y + slot_size - 6.0;
            n.layout.width = Size::Px((slot_size - 8.0) * r);
            n.layout.height = Size::Px(3.0);
            n.style.background = Some(Color::rgb(0.35, 0.85, 0.5));
        }
        None => n.state.visible = false,
    }
}

/// 构建槽内图标叶。
pub fn build_icon_leaf(key: &str) -> spark_widget::WidgetBuilder {
    spark_widget::image_widget()
        .key(key)
        .image(UiImage::new(asset_item(ItemId(0))))
        .layout(spark_widget::LayoutSpec {
            kind: Layout::Absolute,
            width: Size::Px(28.0),
            height: Size::Px(28.0),
            ..spark_widget::LayoutSpec::default()
        })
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
        .layout(spark_widget::LayoutSpec {
            kind: Layout::Absolute,
            ..spark_widget::LayoutSpec::default()
        })
}

/// 构建耐久条。
pub fn build_dur_leaf(key: &str) -> spark_widget::WidgetBuilder {
    panel()
        .key(key)
        .style(spark_widget::Style {
            background: Some(Color::rgb(0.35, 0.85, 0.5)),
            ..spark_widget::Style::default()
        })
        .layout(spark_widget::LayoutSpec {
            kind: Layout::Absolute,
            width: Size::Px(1.0),
            height: Size::Px(3.0),
            ..spark_widget::LayoutSpec::default()
        })
}
