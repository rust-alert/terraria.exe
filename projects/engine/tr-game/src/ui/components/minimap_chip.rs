//! 小地图信息芯片（面板 + 群系/时钟 + 坐标）。

use spark_types::Color;
use spark_widget::{
    LayoutSpec, Style, WidgetBuilder, WidgetId, WidgetTree, label_widget, panel,
    set_absolute_bounds, set_text, set_visible,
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
            .layout(LayoutSpec::absolute_bounds(chip.x, chip.y, chip.w, chip.h))
            .child(
                label_widget()
                    .key("biome")
                    .text("")
                    .style(Style {
                        foreground: Some(HUD_TEXT_DIM),
                        font_size: Some(12.0),
                        ..Style::default()
                    })
                    .layout(LayoutSpec::absolute_at(8.0, 6.0)),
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
                    .layout(LayoutSpec::absolute_at(8.0, 24.0)),
            )
    }

    pub fn bind(tree: &WidgetTree, hud_root: WidgetId) -> Option<Self> {
        let root = tree.child_by_key(hud_root, Self::KEY)?;
        let ids = tree.children_by_keys(root, &["biome", "coords"])?;
        Some(Self {
            root,
            biome: ids[0],
            coords: ids[1],
        })
    }

    pub fn sync(&self, tree: &mut WidgetTree, biome_clock: &str, coords: &str) {
        let chip = minimap_chip_rect();
        set_visible(tree, self.root, true);
        set_absolute_bounds(tree, self.root, chip.x, chip.y, chip.w, chip.h);
        set_visible(tree, self.biome, true);
        set_text(tree, self.biome, biome_clock);
        set_visible(tree, self.coords, true);
        set_text(tree, self.coords, coords);
    }
}
