//! 菜单共用按钮与 toast 标签。

use spark_types::Color;
use spark_widget::{LayoutSpec, Size, Style, UiCommand, WidgetBuilder, button_widget, label_widget};

use crate::resources::TerrariaState;

/// 标题透明文字按钮。
pub fn text_btn(label: &str, cmd: UiCommand, font: f32, fg: Color) -> WidgetBuilder {
    button_widget()
        .text(label.to_string())
        .on_click(cmd)
        .style(Style {
            background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
            foreground: Some(fg),
            font_size: Some(font),
            corner_radius: Some(0.0),
            ..Style::default()
        })
        .layout(LayoutSpec {
            width: Size::Px(320.0),
            height: Size::Px(font + 14.0),
            ..LayoutSpec::default()
        })
}

/// 实心底 chrome 按钮（选角 / 暂停等）。
pub fn chrome_btn(label: &str, cmd: UiCommand) -> WidgetBuilder {
    button_widget()
        .text(label.to_string())
        .on_click(cmd)
        .style(Style {
            background: Some(Color::rgb(0.12, 0.22, 0.38)),
            foreground: Some(Color::rgb(0.92, 0.96, 1.0)),
            font_size: Some(20.0),
            corner_radius: Some(4.0),
            ..Style::default()
        })
        .layout(LayoutSpec {
            width: Size::Px(200.0),
            height: Size::Px(48.0),
            ..LayoutSpec::default()
        })
}

/// 菜单 toast（有内容才挂）。
pub fn toast_label(state: &TerrariaState) -> Option<WidgetBuilder> {
    if state.ui.toast_t <= 0.0 || state.ui.toast.is_empty() {
        return None;
    }
    Some(
        label_widget()
            .key("toast")
            .text(state.ui.toast.clone())
            .style(Style {
                foreground: Some(Color::rgb(0.95, 0.85, 0.45)),
                font_size: Some(14.0),
                ..Style::default()
            }),
    )
}
