//! 品牌字 + Playing toast。

use spark_types::Color;
use spark_widget::{
    Layout, LayoutSpec, Style, WidgetBuilder, WidgetId, WidgetTree, label_widget,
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
                kind: Layout::Absolute,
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
            .layout(LayoutSpec {
                kind: Layout::Absolute,
                offset_x: 16.0,
                ..LayoutSpec::default()
            })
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
        if let Some(n) = tree.node_mut(self.brand) {
            n.state.visible = true;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = anchor.x;
            n.layout.offset_y = anchor.y;
            n.content.text = Some("Terraria".into());
        }
        let show = toast_t > 0.0 && !toast.is_empty();
        if let Some(n) = tree.node_mut(self.toast) {
            n.state.visible = show;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = 16.0;
            n.layout.offset_y = (screen_h - 72.0).max(0.0);
            n.content.text = Some(if show {
                toast.to_string()
            } else {
                String::new()
            });
        }
    }
}
