//! 小地图信息芯片（面板 + 群系/时钟 + 坐标）。

use spark_types::Color;
use spark_widget::{
    Layout, LayoutSpec, Size, Style, WidgetBuilder, WidgetId, WidgetTree, label_widget, panel,
};

use crate::palette::{HUD_PANEL, HUD_TEXT_DIM};
use crate::render::hud::minimap_chip_rect;

/// 迷你地图芯片 chrome。
pub struct MinimapChip {
    root: WidgetId,
    biome: WidgetId,
    coords: WidgetId,
}

impl MinimapChip {
    pub const KEY: &'static str = "minimap-chip";

    pub fn build() -> WidgetBuilder {
        let chip = minimap_chip_rect();
        panel()
            .key(Self::KEY)
            .style(Style {
                background: Some(Color::rgba(HUD_PANEL.r, HUD_PANEL.g, HUD_PANEL.b, 0.55)),
                ..Style::default()
            })
            .layout(LayoutSpec {
                kind: Layout::Absolute,
                offset_x: chip.x,
                offset_y: chip.y,
                width: Size::Px(chip.w),
                height: Size::Px(chip.h),
                ..LayoutSpec::default()
            })
            .child(
                label_widget()
                    .key("biome")
                    .text("")
                    .style(Style {
                        foreground: Some(HUD_TEXT_DIM),
                        font_size: Some(12.0),
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: 8.0,
                        offset_y: 6.0,
                        ..LayoutSpec::default()
                    }),
            )
            .child(
                label_widget()
                    .key("coords")
                    .text("")
                    .style(Style {
                        foreground: Some(HUD_TEXT_DIM),
                        font_size: Some(11.0),
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: 8.0,
                        offset_y: 24.0,
                        ..LayoutSpec::default()
                    }),
            )
    }

    pub fn bind(tree: &WidgetTree, hud_root: WidgetId) -> Option<Self> {
        let root = tree.child_by_key(hud_root, Self::KEY)?;
        Some(Self {
            root,
            biome: tree.child_by_key(root, "biome")?,
            coords: tree.child_by_key(root, "coords")?,
        })
    }

    pub fn sync(&self, tree: &mut WidgetTree, biome_clock: &str, coords: &str) {
        let chip = minimap_chip_rect();
        if let Some(n) = tree.node_mut(self.root) {
            n.state.visible = true;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = chip.x;
            n.layout.offset_y = chip.y;
            n.layout.width = Size::Px(chip.w);
            n.layout.height = Size::Px(chip.h);
        }
        if let Some(n) = tree.node_mut(self.biome) {
            n.state.visible = true;
            n.content.text = Some(biome_clock.to_string());
        }
        if let Some(n) = tree.node_mut(self.coords) {
            n.state.visible = true;
            n.content.text = Some(coords.to_string());
        }
    }
}
