//! 菜单共用按钮、边框面板与 toast 标签。

use spark_types::{Color, Vec2};
use spark_widget::{
    Align, Insets, Justify, Layout, LayoutSpec, Size, Style, UiCommand, UiImage, WidgetBuilder,
    button_widget, column, image_widget, label_widget, menu_button, panel, row, scroll_view,
};

use crate::ui::hud_textures::asset_white;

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
pub const BADGE_W: f32 = 220.0;
/// 标题徽章高。
pub const BADGE_H: f32 = 34.0;

/// 标题透明文字按钮（hover / focus 金黄由 `spark-widget` 伪态处理）。
pub fn text_btn(label: &str, cmd: UiCommand, font: f32, fg: Color) -> WidgetBuilder {
    menu_button(label, font, fg).on_click(cmd)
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
            .image(
                UiImage::new(asset_white())
                    .with_tint(MENU_PANEL_FILL)
                    .with_preferred_size(Vec2::new(width - 4.0, height - 4.0)),
            )
            .style(Style {
                background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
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

/// 用纯白贴图 tint 出的底板容器：进入 `tex_quads`，位于菜单背景大图之上、文字之下。
fn tex_fill(layout: LayoutSpec, fill: Color, inner: WidgetBuilder) -> WidgetBuilder {
    image_widget()
        .image(UiImage::new(asset_white()).with_tint(fill))
        .layout(layout)
        .child(inner)
}

/// 外描边 + 内填充的面板壳（模拟原版圆角描边框）。
pub fn bordered_shell(inner: WidgetBuilder, width: f32, height: f32) -> WidgetBuilder {
    tex_fill(
        LayoutSpec {
            width: Size::Px(width),
            height: Size::Px(height),
            padding: Insets::all(2.0),
            ..LayoutSpec::vertical()
        },
        MENU_PANEL_BORDER,
        tex_fill(
            LayoutSpec {
                width: Size::Fill,
                height: Size::Fill,
                ..LayoutSpec::vertical()
            },
            MENU_PANEL_FILL,
            inner,
        ),
    )
}

/// 高度随内容的描边卡片（选世界每一行）。
pub fn bordered_card(key: &str, inner: WidgetBuilder) -> WidgetBuilder {
    tex_fill(
        LayoutSpec {
            width: Size::Fill,
            height: Size::Auto,
            padding: Insets::all(2.0),
            flex_shrink: 0.0,
            ..LayoutSpec::vertical()
        },
        MENU_PANEL_BORDER,
        tex_fill(
            LayoutSpec {
                width: Size::Fill,
                height: Size::Auto,
                padding: Insets::symmetric(10.0, 8.0),
                ..LayoutSpec::vertical()
            },
            MENU_ROW_FILL,
            inner,
        ),
    )
    .key(key)
}

/// 可变高度的描边列表面板（内嵌可滚动）。
pub fn bordered_list(key: &str, width: f32, height: f32, children: Vec<WidgetBuilder>) -> WidgetBuilder {
    tex_fill(
        LayoutSpec {
            width: Size::Px(width),
            height: Size::Px(height),
            padding: Insets::all(2.0),
            ..LayoutSpec::vertical()
        },
        MENU_PANEL_BORDER,
        tex_fill(
            LayoutSpec {
                width: Size::Fill,
                height: Size::Fill,
                padding: Insets {
                    left: 10.0,
                    right: 10.0,
                    top: 14.0,
                    bottom: 8.0,
                },
                ..LayoutSpec::vertical()
            },
            MENU_PANEL_FILL,
            scroll_view()
                .layout(LayoutSpec {
                    width: Size::Fill,
                    height: Size::Fill,
                    ..LayoutSpec::vertical()
                })
                .child(
                    // ScrollView 直接排列多个子节点时会按同一内容原点叠放；
                    // 用单一 column 承载列表项，才能让行按 gap 纵向排布并正确撑高滚动内容。
                    column()
                        .layout(LayoutSpec {
                            width: Size::Fill,
                            gap: 6.0,
                            ..LayoutSpec::vertical()
                        })
                        .children(children),
                ),
        ),
    )
    .key(key)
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

/// Logo 下方内容的顶部留白：原版 Logo 以 `(screenWidth/2, 100)` 为中心、原生 486×142 绘制，
/// 菜单项从 Logo 下缘 + 12px 起排（与 `TitleChrome::logo_rect` 同一几何，不随屏宽缩放）。
pub fn logo_top_pad(_sw: f32, _sh: f32) -> f32 {
    100.0 + 142.0 * 0.5 + 12.0
}

/// 底部「返回 / 新建」一行。
pub fn menu_footer_btns(
    back_label: &str,
    new_label: &str,
    back: UiCommand,
    new_cmd: UiCommand,
) -> WidgetBuilder {
    row()
        .key("menu-footer-btns")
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
        .child(chrome_btn(back_label, back).key("menu-back"))
        .child(chrome_btn(new_label, new_cmd).key("menu-new"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_top_pad_follows_native_logo_bottom() {
        // Logo 中心 y=100、原生高 142，下缘 171，再留 12px。
        assert_eq!(logo_top_pad(1280.0, 720.0), 183.0);
        assert_eq!(logo_top_pad(1920.0, 1080.0), 183.0);
    }
}
