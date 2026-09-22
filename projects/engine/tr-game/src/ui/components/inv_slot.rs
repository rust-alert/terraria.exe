//! 通用物品格：环 + 面 + 图标 + 数量 + 耐久。

use spark_widget::{
    Layout, LayoutSpec, Size, Style, WidgetBuilder, WidgetId, WidgetTree, panel,
};

use crate::palette::{HUD_HOTBAR_IDLE, HUD_HOTBAR_RING_IDLE};

use super::super::item_icon::{
    ItemIconSnap, build_count_leaf, build_dur_leaf, build_icon_leaf, place_item_count,
    place_item_dur, place_item_icon,
};

/// 无数字键的槽位 chrome。
pub struct InvSlotChrome {
    root: WidgetId,
    ring: WidgetId,
    face: WidgetId,
    icon: WidgetId,
    count: WidgetId,
    dur: WidgetId,
}

impl InvSlotChrome {
    pub fn build(key: impl Into<String>) -> WidgetBuilder {
        let key = key.into();
        panel()
            .key(key)
            .layout(LayoutSpec {
                kind: Layout::Absolute,
                width: Size::Px(48.0),
                height: Size::Px(48.0),
                ..LayoutSpec::default()
            })
            .child(
                panel()
                    .key("ring")
                    .style(Style {
                        background: Some(HUD_HOTBAR_RING_IDLE),
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        width: Size::Px(48.0),
                        height: Size::Px(48.0),
                        ..LayoutSpec::default()
                    }),
            )
            .child(
                panel()
                    .key("face")
                    .style(Style {
                        background: Some(HUD_HOTBAR_IDLE),
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: 2.0,
                        offset_y: 2.0,
                        width: Size::Px(44.0),
                        height: Size::Px(44.0),
                        ..LayoutSpec::default()
                    }),
            )
            .child(build_icon_leaf("icon"))
            .child(build_dur_leaf("dur"))
            .child(build_count_leaf("count"))
    }

    pub fn bind(tree: &WidgetTree, root: WidgetId) -> Option<Self> {
        Some(Self {
            root,
            ring: tree.child_by_key(root, "ring")?,
            face: tree.child_by_key(root, "face")?,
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
        size: f32,
        visible: bool,
        item: Option<&ItemIconSnap>,
    ) {
        if let Some(n) = tree.node_mut(self.root) {
            n.state.visible = visible;
            if visible {
                n.layout.kind = Layout::Absolute;
                n.layout.offset_x = x - 2.0;
                n.layout.offset_y = y - 2.0;
                n.layout.width = Size::Px(size + 4.0);
                n.layout.height = Size::Px(size + 4.0);
            }
        }
        if !visible {
            return;
        }
        if let Some(n) = tree.node_mut(self.ring) {
            n.state.visible = true;
            n.layout.width = Size::Px(size + 4.0);
            n.layout.height = Size::Px(size + 4.0);
        }
        if let Some(n) = tree.node_mut(self.face) {
            n.state.visible = true;
            n.layout.offset_x = 2.0;
            n.layout.offset_y = 2.0;
            n.layout.width = Size::Px(size);
            n.layout.height = Size::Px(size);
        }
        let icon_sz = 28.0_f32.min(size - 8.0);
        place_item_icon(tree, self.icon, item, 2.0, 2.0, size, icon_sz);
        place_item_dur(tree, self.dur, item, 2.0, 2.0, size);
        place_item_count(tree, self.count, item, 2.0, 2.0, size);
    }
}
