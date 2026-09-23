//! 世界地图面板 chrome。
//!
//! 地形带与出生点/玩家标记由 `paint_hud` 经 `HudCanvas` 叠到 `UiRenderBatch`。

use spark_types::Color;
use spark_widget::{
    Layout, LayoutSpec, Size, Style, WidgetBuilder, WidgetId, WidgetTree, label_widget, panel,
};

use crate::palette::{HUD_PANEL, HUD_PANEL_EDGE, HUD_TEXT_DIM, HUD_TEXT_MAIN};
use crate::render::hud::map_panel_rect;

/// 一帧地图面板数据。
pub struct MapPanelSnap {
    pub open: bool,
    pub screen_w: f32,
    pub screen_h: f32,
}

/// 地图面板组件。
pub struct MapPanel {
    root: WidgetId,
    edge: WidgetId,
    title: WidgetId,
    subtitle: WidgetId,
    viewport: WidgetId,
}

impl MapPanel {
    pub const KEY: &'static str = "map-panel";

    pub fn build() -> WidgetBuilder {
        panel()
            .key(Self::KEY)
            .style(Style {
                background: Some(HUD_PANEL),
                ..Style::default()
            })
            .layout(LayoutSpec {
                kind: Layout::Absolute,
                width: Size::Px(640.0),
                height: Size::Px(420.0),
                ..LayoutSpec::default()
            })
            .child(
                panel()
                    .key("edge")
                    .style(Style {
                        background: Some(HUD_PANEL_EDGE),
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        width: Size::Fill,
                        height: Size::Px(2.0),
                        ..LayoutSpec::default()
                    }),
            )
            .child(
                label_widget()
                    .key("title")
                    .text("世界地图")
                    .style(Style {
                        foreground: Some(HUD_TEXT_MAIN),
                        font_size: Some(18.0),
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: 16.0,
                        offset_y: 12.0,
                        ..LayoutSpec::default()
                    }),
            )
            .child(
                label_widget()
                    .key("subtitle")
                    .text("M / Esc 关闭 · 青=出生点 黄=你")
                    .style(Style {
                        foreground: Some(HUD_TEXT_DIM),
                        font_size: Some(12.0),
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: 120.0,
                        offset_y: 16.0,
                        ..LayoutSpec::default()
                    }),
            )
            .child(
                panel()
                    .key("viewport")
                    .style(Style {
                        background: Some(Color::rgb(0.05, 0.07, 0.10)),
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: 16.0,
                        offset_y: 48.0,
                        width: Size::Px(600.0),
                        height: Size::Px(340.0),
                        ..LayoutSpec::default()
                    }),
            )
    }

    pub fn bind(tree: &WidgetTree, hud_root: WidgetId) -> Option<Self> {
        let root = tree.child_by_key(hud_root, Self::KEY)?;
        Some(Self {
            root,
            edge: tree.child_by_key(root, "edge")?,
            title: tree.child_by_key(root, "title")?,
            subtitle: tree.child_by_key(root, "subtitle")?,
            viewport: tree.child_by_key(root, "viewport")?,
        })
    }

    pub fn sync(&self, tree: &mut WidgetTree, snap: &MapPanelSnap) {
        if !snap.open {
            if let Some(n) = tree.node_mut(self.root) {
                n.state.visible = false;
            }
            return;
        }
        let box_r = map_panel_rect(snap.screen_w, snap.screen_h);
        if let Some(n) = tree.node_mut(self.root) {
            n.state.visible = true;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = box_r.x;
            n.layout.offset_y = box_r.y;
            n.layout.width = Size::Px(box_r.w);
            n.layout.height = Size::Px(box_r.h);
        }
        if let Some(n) = tree.node_mut(self.edge) {
            n.state.visible = true;
            n.layout.width = Size::Px(box_r.w);
            n.layout.height = Size::Px(2.0);
        }
        for id in [self.title, self.subtitle] {
            if let Some(n) = tree.node_mut(id) {
                n.state.visible = true;
            }
        }
        if let Some(n) = tree.node_mut(self.viewport) {
            n.state.visible = true;
            n.layout.offset_x = 16.0;
            n.layout.offset_y = 48.0;
            n.layout.width = Size::Px(box_r.w - 32.0);
            n.layout.height = Size::Px(box_r.h - 72.0);
        }
    }
}
