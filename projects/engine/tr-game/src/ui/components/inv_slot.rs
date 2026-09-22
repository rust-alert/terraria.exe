//! 通用物品格 chrome（环 + 面），供背包 / 箱子 / 装备共用。

use spark_widget::{
    Layout, LayoutSpec, Size, Style, WidgetBuilder, WidgetId, WidgetTree, panel,
};

use crate::palette::{HUD_HOTBAR_IDLE, HUD_HOTBAR_RING_IDLE};

/// 无数字键的槽位 chrome。
pub struct InvSlotChrome {
    root: WidgetId,
    ring: WidgetId,
    face: WidgetId,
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
    }

    pub fn bind(tree: &WidgetTree, root: WidgetId) -> Option<Self> {
        Some(Self {
            root,
            ring: tree.child_by_key(root, "ring")?,
            face: tree.child_by_key(root, "face")?,
        })
    }

    pub fn sync(&self, tree: &mut WidgetTree, x: f32, y: f32, size: f32, visible: bool) {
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
    }
}
