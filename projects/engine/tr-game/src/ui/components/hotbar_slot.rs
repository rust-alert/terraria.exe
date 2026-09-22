//! 热栏单槽 chrome（环 / 面 / 高亮 / 数字键）。

use spark_types::Color;
use spark_widget::{
    Layout, LayoutSpec, Size, Style, WidgetBuilder, WidgetId, WidgetTree, label_widget, panel,
};

use crate::palette::{
    HUD_HOTBAR_IDLE, HUD_HOTBAR_RING, HUD_HOTBAR_RING_IDLE, HUD_HOTBAR_SELECTED, HUD_TEXT_DIM,
};

/// 一个热栏槽的 retained 句柄。
pub struct HotbarSlot {
    root: WidgetId,
    ring: WidgetId,
    face: WidgetId,
    hilite: WidgetId,
    key_label: WidgetId,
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
                        offset_x: 0.0,
                        offset_y: 0.0,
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
            .child(
                panel()
                    .key("hilite")
                    .style(Style {
                        background: Some(Color::rgba(1.0, 0.92, 0.35, 0.95)),
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        width: Size::Px(48.0),
                        height: Size::Px(2.0),
                        ..LayoutSpec::default()
                    }),
            )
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
        })
    }

    pub fn sync(&self, tree: &mut WidgetTree, x: f32, y: f32, slot: f32, selected: bool) {
        let ring_c = if selected {
            HUD_HOTBAR_RING
        } else {
            HUD_HOTBAR_RING_IDLE
        };
        let face_c = if selected {
            HUD_HOTBAR_SELECTED
        } else {
            HUD_HOTBAR_IDLE
        };

        if let Some(n) = tree.node_mut(self.root) {
            n.state.visible = true;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = x - 2.0;
            n.layout.offset_y = y - 2.0;
            n.layout.width = Size::Px(slot + 4.0);
            n.layout.height = Size::Px(slot + 4.0);
        }
        if let Some(n) = tree.node_mut(self.ring) {
            n.state.visible = true;
            n.style.background = Some(ring_c);
            n.layout.offset_x = 0.0;
            n.layout.offset_y = 0.0;
            n.layout.width = Size::Px(slot + 4.0);
            n.layout.height = Size::Px(slot + 4.0);
        }
        if let Some(n) = tree.node_mut(self.face) {
            n.state.visible = true;
            n.style.background = Some(face_c);
            n.layout.offset_x = 2.0;
            n.layout.offset_y = 2.0;
            n.layout.width = Size::Px(slot);
            n.layout.height = Size::Px(slot);
        }
        if let Some(n) = tree.node_mut(self.hilite) {
            n.state.visible = selected;
            n.layout.offset_x = 0.0;
            n.layout.offset_y = 0.0;
            n.layout.width = Size::Px(slot + 4.0);
        }
        if let Some(n) = tree.node_mut(self.key_label) {
            n.state.visible = true;
            n.layout.offset_x = 6.0;
            n.layout.offset_y = 4.0;
        }
    }
}
