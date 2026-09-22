//! 品牌字 + Playing toast。

use spark_types::Color;
use spark_widget::{
    LayoutSpec, Style, WidgetBuilder, WidgetId, WidgetTree, label_widget, set_absolute_offset,
    set_text, set_visible,
};

use crate::palette::HUD_TEXT_DIM;
use crate::render::hud::brand_anchor;

/// 品牌与 toast 句柄（挂在 HUD 根下的两个兄弟节点）。
pub struct BrandToast {
    brand: WidgetId,
    toast: WidgetId,
}

impl BrandToast {
    pub fn build_brand() -> WidgetBuilder {
        label_widget()
            .key("brand")
            .text("Terraria")
            .style(Style {
                foreground: Some(HUD_TEXT_DIM),
                font_size: Some(14.0),
                ..Style::default()
            })
            .layout(LayoutSpec {
                kind: spark_widget::Layout::Absolute,
                ..LayoutSpec::default()
            })
    }

    pub fn build_toast() -> WidgetBuilder {
        label_widget()
            .key("toast")
            .text("")
            .style(Style {
                foreground: Some(Color::rgb(0.95, 0.85, 0.45)),
                font_size: Some(13.0),
                ..Style::default()
            })
            .layout(LayoutSpec::absolute_at(16.0, 0.0))
    }

    pub fn bind(tree: &WidgetTree, hud_root: WidgetId) -> Option<Self> {
        Some(Self {
            brand: tree.child_by_key(hud_root, "brand")?,
            toast: tree.child_by_key(hud_root, "toast")?,
        })
    }

    pub fn sync(
        &self,
        tree: &mut WidgetTree,
        screen_w: f32,
        screen_h: f32,
        toast: &str,
        toast_t: f32,
    ) {
        let anchor = brand_anchor(screen_w, screen_h);
        set_visible(tree, self.brand, true);
        set_text(tree, self.brand, "Terraria");
        set_absolute_offset(tree, self.brand, anchor.x, anchor.y);
        let show = toast_t > 0.0 && !toast.is_empty();
        set_visible(tree, self.toast, show);
        set_text(tree, self.toast, if show { toast } else { "" });
        set_absolute_offset(tree, self.toast, 16.0, (screen_h - 72.0).max(0.0));
    }
}
