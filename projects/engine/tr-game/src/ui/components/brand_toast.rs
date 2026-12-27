//! Playing toast（左上角短提示；原版无该 chrome，仅事件提示时短暂出现）。

use spark_types::Color;
use spark_widget::{
    LayoutSpec, Style, WidgetBuilder, WidgetId, WidgetTree, label_widget, set_absolute_offset,
    set_text, set_visible,
};

/// toast 句柄（挂在 HUD 根下的兄弟节点）。
pub struct BrandToast {
    toast: WidgetId,
}

impl BrandToast {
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
        let _ = screen_w;
        let show = toast_t > 0.0 && !toast.is_empty();
        set_visible(tree, self.toast, show);
        set_text(tree, self.toast, if show { toast } else { "" });
        set_absolute_offset(tree, self.toast, 16.0, (screen_h - 72.0).max(0.0));
    }
}