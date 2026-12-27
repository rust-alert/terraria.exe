//! 热栏单槽：原版 `Inventory_Back.xnb` 槽底 + 物品图标 / 数量 / 耐久。

use spark_types::{Color, Vec2};
use spark_widget::{
    Layout, LayoutSpec, Size, Style, UiImage, WidgetBuilder, WidgetId, WidgetTree, image_widget,
    label_widget, panel, set_image,
};

use crate::palette::HUD_TEXT_DIM;
use crate::ui::hud_textures::asset_inv_back;

use super::super::item_icon::{
    ItemIconSnap, build_count_leaf, build_dur_leaf, build_icon_leaf, place_item_count,
    place_item_dur, place_item_icon,
};

/// 一个热栏槽的 retained 句柄。
pub struct HotbarSlot {
    root: WidgetId,
    ring: WidgetId,
    face: WidgetId,
    hilite: WidgetId,
    key_label: WidgetId,
    icon: WidgetId,
    count: WidgetId,
    dur: WidgetId,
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
                width: Size::Px(44.2),
                height: Size::Px(44.2),
                ..LayoutSpec::default()
            })
            .child(
                panel()
                    .key("ring")
                    .style(Style {
                        background: None,
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        width: Size::Px(44.2),
                        height: Size::Px(44.2),
                        ..LayoutSpec::default()
                    }),
            )
            .child(
                image_widget()
                    .key("face")
                    .image(
                        UiImage::new(asset_inv_back())
                            .with_tint(Color::rgba(0.85, 0.88, 0.95, 0.92))
                            .with_preferred_size(Vec2::new(44.2, 44.2)),
                    )
                    .style(Style {
                        background: None,
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        width: Size::Px(44.2),
                        height: Size::Px(44.2),
                        ..LayoutSpec::default()
                    }),
            )
            .child(
                panel()
                    .key("hilite")
                    .style(Style {
                        background: None,
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        width: Size::Px(44.2),
                        height: Size::Px(2.0),
                        ..LayoutSpec::default()
                    }),
            )
            .child(build_icon_leaf("icon"))
            .child(build_dur_leaf("dur"))
            .child(build_count_leaf("count"))
            .child(
                label_widget()
                    .key("digit")
                    .text(format!("{key_n}"))
                    .style(Style {
                        foreground: Some(HUD_TEXT_DIM),
                        font_size: Some(11.0),
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: 6.0,
                        offset_y: 4.0,
                        ..LayoutSpec::default()
                    }),
            )
    }

    pub fn bind(tree: &WidgetTree, root: WidgetId) -> Option<Self> {
        Some(Self {
            root,
            ring: tree.child_by_key(root, "ring")?,
            face: tree.child_by_key(root, "face")?,
            hilite: tree.child_by_key(root, "hilite")?,
            key_label: tree.child_by_key(root, "digit")?,
            icon: tree.child_by_key(root, "icon")?,
            count: tree.child_by_key(root, "count")?,
            dur: tree.child_by_key(root, "dur")?,
        })
    }

    pub fn sync(
        &self,
        tree: &mut WidgetTree,
        x: f32,
        y: f32,
        slot: f32,
        selected: bool,
        item: Option<&ItemIconSnap>,
    ) {
        let tint = if selected {
            Color::rgba(1.0, 1.0, 0.85, 1.0)
        } else {
            Color::rgba(0.85, 0.88, 0.95, 0.92)
        };

        if let Some(n) = tree.node_mut(self.root) {
            n.state.visible = true;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = x;
            n.layout.offset_y = y;
            n.layout.width = Size::Px(slot);
            n.layout.height = Size::Px(slot);
        }
        if let Some(n) = tree.node_mut(self.ring) {
            n.state.visible = false;
        }
        set_image(
            tree,
            self.face,
            Some(UiImage::new(asset_inv_back()).with_tint(tint)),
        );
        if let Some(n) = tree.node_mut(self.face) {
            n.state.visible = true;
            n.style.background = None;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = 0.0;
            n.layout.offset_y = 0.0;
            n.layout.width = Size::Px(slot);
            n.layout.height = Size::Px(slot);
        }
        if let Some(n) = tree.node_mut(self.hilite) {
            n.state.visible = false;
        }
        if let Some(n) = tree.node_mut(self.key_label) {
            n.state.visible = false;
        }

        place_item_icon(tree, self.icon, item, 2.0, 2.0, slot - 4.0, 28.0);
        place_item_dur(tree, self.dur, item, 0.0, 0.0, slot);
        place_item_count(tree, self.count, item, 0.0, 0.0, slot);
    }
}
