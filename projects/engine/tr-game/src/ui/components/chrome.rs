//! 菜单共用按钮、边框面板与 toast 标签。

use spark_types::Color;
use spark_widget::{
    Align, Justify, Layout, LayoutSpec, Size, Style, UiCommand, WidgetBuilder, button_widget,
    label_widget, panel, row, scroll_view,
};

use crate::resources::TerrariaState;

/// 原版菜单面板填充（半透明深蓝）。
pub const MENU_PANEL_FILL: Color = Color::rgba(0.09, 0.10, 0.24, 0.78);
/// 行内卡片略深。
pub const MENU_ROW_FILL: Color = Color::rgba(0.06, 0.07, 0.18, 0.55);
/// 原版菜单描边（亮蓝）。
pub const MENU_PANEL_BORDER: Color = Color::rgb(0.42, 0.52, 0.82);
/// 行内分隔线。
pub const MENU_DIVIDER: Color = Color::rgba(0.38, 0.46, 0.78, 0.45);
/// 主文字。
pub const MENU_TEXT: Color = Color::rgb(0.96, 0.97, 1.0);
/// 世界名略偏黄白。
pub const MENU_NAME: Color = Color::rgb(0.98, 0.97, 0.90);
/// 图标按钮字色（浅蓝）。
pub const MENU_ICON: Color = Color::rgb(0.55, 0.68, 0.95);

/// 标题徽章宽。
pub const BADGE_W: f32 = 152.0;
/// 标题徽章高。
pub const BADGE_H: f32 = 34.0;

/// 标题透明文字按钮（hover / focus 金黄由 `spark-widget` 伪态处理）。
pub fn text_btn(label: &str, cmd: UiCommand, font: f32, fg: Color) -> WidgetBuilder {
    button_widget()
        .text(label.to_string())
        .on_click(cmd)
        .style(Style {
            // 透明底：触发文字按钮伪态（金黄 hover）。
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

/// 带描边的实心 chrome 按钮（返回 / 新建）。
pub fn chrome_btn(label: &str, cmd: UiCommand) -> WidgetBuilder {
    chrome_btn_sized(label, cmd, 300.0, 54.0)
}

/// 指定宽高的描边按钮。
pub fn chrome_btn_sized(label: &str, cmd: UiCommand, width: f32, height: f32) -> WidgetBuilder {
    bordered_shell(
        button_widget()
            .text(label.to_string())
            .on_click(cmd)
            .style(Style {
                background: Some(MENU_PANEL_FILL),
                foreground: Some(MENU_TEXT),
                font_size: Some(24.0),
                corner_radius: Some(4.0),
                ..Style::default()
            })
            .layout(LayoutSpec {
                width: Size::Fill,
                height: Size::Fill,
                align: Align::Center,
                justify: Justify::Center,
                ..LayoutSpec::default()
            }),
        width,
        height,
    )
}

/// 外描边 + 内填充的面板壳（模拟原版圆角描边框）。
pub fn bordered_shell(inner: WidgetBuilder, width: f32, height: f32) -> WidgetBuilder {
    panel()
        .style(Style {
            background: Some(MENU_PANEL_BORDER),
            corner_radius: Some(6.0),
            ..Style::default()
        })
        .layout(LayoutSpec {
            width: Size::Px(width),
            height: Size::Px(height),
            padding: spark_widget::Insets::all(2.0),
            ..LayoutSpec::default()
        })
        .child(
            panel()
                .style(Style {
                    background: Some(MENU_PANEL_FILL),
                    corner_radius: Some(4.0),
                    ..Style::default()
                })
                .layout(LayoutSpec {
                    width: Size::Fill,
                    height: Size::Fill,
                    ..LayoutSpec::default()
                })
                .child(inner),
        )
}

/// 高度随内容的描边卡片（选世界每一行）。
pub fn bordered_card(key: &str, inner: WidgetBuilder) -> WidgetBuilder {
    panel()
        .key(key)
        .style(Style {
            background: Some(MENU_PANEL_BORDER),
            corner_radius: Some(4.0),
            ..Style::default()
        })
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Auto,
            padding: spark_widget::Insets::all(2.0),
            flex_shrink: 0.0,
            ..LayoutSpec::default()
        })
        .child(
            panel()
                .style(Style {
                    background: Some(MENU_ROW_FILL),
                    corner_radius: Some(3.0),
                    ..Style::default()
                })
                .layout(LayoutSpec {
                    width: Size::Fill,
                    height: Size::Auto,
                    padding: spark_widget::Insets::symmetric(10.0, 8.0),
                    ..LayoutSpec::default()
                })
                .child(inner),
        )
}

/// 可变高度的描边列表面板（内嵌可滚动）。
pub fn bordered_list(key: &str, width: f32, height: f32, children: Vec<WidgetBuilder>) -> WidgetBuilder {
    panel()
        .key(key)
        .style(Style {
            background: Some(MENU_PANEL_BORDER),
            corner_radius: Some(6.0),
            ..Style::default()
        })
        .layout(LayoutSpec {
            width: Size::Px(width),
            height: Size::Px(height),
            padding: spark_widget::Insets::all(2.0),
            ..LayoutSpec::default()
        })
        .child(
            panel()
                .style(Style {
                    background: Some(MENU_PANEL_FILL),
                    corner_radius: Some(4.0),
                    ..Style::default()
                })
                .layout(LayoutSpec {
                    width: Size::Fill,
                    height: Size::Fill,
                    padding: spark_widget::Insets {
                        left: 8.0,
                        right: 8.0,
                        top: 14.0,
                        bottom: 8.0,
                    },
                    ..LayoutSpec::default()
                })
                .child(
                    scroll_view()
                        .layout(LayoutSpec {
                            width: Size::Fill,
                            height: Size::Fill,
                            gap: 0.0,
                            ..LayoutSpec::vertical()
                        })
                        .children(children),
                ),
        )
}

/// 「选择玩家 / 选择世界」小标题徽章。
pub fn menu_title_badge(text: &str) -> WidgetBuilder {
    bordered_shell(
        label_widget()
            .text(text.to_string())
            .style(Style {
                foreground: Some(MENU_TEXT),
                font_size: Some(18.0),
                ..Style::default()
            })
            .layout(LayoutSpec {
                width: Size::Fill,
                height: Size::Fill,
                align: Align::Center,
                justify: Justify::Center,
                ..LayoutSpec::horizontal()
            }),
        BADGE_W,
        BADGE_H,
    )
}

/// 列表面板 + 顶边叠放的标题徽章（对齐原版选单）。
pub fn select_panel_with_badge(
    badge: &str,
    list_key: &str,
    list_w: f32,
    list_h: f32,
    list_children: Vec<WidgetBuilder>,
) -> WidgetBuilder {
    let stack_h = list_h + BADGE_H * 0.55;
    panel()
        .key(format!("{list_key}-stack"))
        .layout(LayoutSpec {
            kind: Layout::Absolute,
            width: Size::Px(list_w),
            height: Size::Px(stack_h),
            flex_shrink: 0.0,
            ..LayoutSpec::default()
        })
        .child(
            bordered_list(list_key, list_w, list_h, list_children).layout(LayoutSpec {
                kind: Layout::Absolute,
                width: Size::Px(list_w),
                height: Size::Px(list_h),
                offset_x: 0.0,
                offset_y: BADGE_H * 0.55,
                ..LayoutSpec::default()
            }),
        )
        .child(
            menu_title_badge(badge).layout(LayoutSpec {
                kind: Layout::Absolute,
                width: Size::Px(BADGE_W),
                height: Size::Px(BADGE_H),
                offset_x: ((list_w - BADGE_W) * 0.5).max(0.0),
                offset_y: 0.0,
                ..LayoutSpec::default()
            }),
        )
}

/// Logo 下方内容的顶部留白（与 `TitleChrome::logo_rect` 对齐）。
pub fn logo_top_pad(sw: f32, sh: f32) -> f32 {
    // 与 `TitleChrome::logo_rect` 默认几何一致（无纹理时的回退宽高比）。
    let dest_w = (sw * 0.42).clamp(280.0, 520.0);
    let dest_h = dest_w * (142.0 / 486.0);
    let y = sh * 0.05;
    y + dest_h + 12.0
}

/// 底部「返回 / 新建」一行。
pub fn menu_footer_btns(back: UiCommand, new_cmd: UiCommand) -> WidgetBuilder {
    row()
        .layout(LayoutSpec {
            width: Size::Px(640.0),
            gap: 32.0,
            justify: Justify::Center,
            margin: spark_widget::Insets {
                top: 10.0,
                ..spark_widget::Insets::default()
            },
            ..LayoutSpec::horizontal()
        })
        .child(chrome_btn("返回", back))
        .child(chrome_btn("新建", new_cmd))
}

/// 左下角版本号。
pub fn version_label(state: &TerrariaState) -> Option<WidgetBuilder> {
    let ver = state.content_assets.install_version.as_deref()?;
    Some(
        label_widget()
            .key("version")
            .text(format!("v{ver}"))
            .style(Style {
                foreground: Some(Color::rgba(0.95, 0.95, 0.95, 0.9)),
                font_size: Some(14.0),
                ..Style::default()
            })
            .layout(LayoutSpec {
                width: Size::Fill,
                margin: spark_widget::Insets {
                    left: 12.0,
                    bottom: 10.0,
                    ..spark_widget::Insets::default()
                },
                ..LayoutSpec::default()
            }),
    )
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
