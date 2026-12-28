//! 菜单共用按钮、边框面板与 toast 标签。

use spark_types::Color;
use spark_widget::{
    Align, Insets, Justify, Layout, LayoutSpec, Size, Style, UiCommand, WidgetBuilder,
    button_widget, column, label_widget, menu_button, panel, row, scroll_view,
};

// 原版颜色是 sRGB（0..255）；Spark 渲染管线按线性顶点色输出，这里统一换算为线性值，
// 否则直接填 `63/255` 会在画面上被 gamma 抬亮成浅灰蓝。
/// 原版 `UIPanel` 默认背景色 `new Color(63, 82, 151) * 0.7f`。
pub const MENU_PANEL_FILL: Color = Color::rgba(0.0497, 0.0844, 0.3095, 0.7);
/// 悬停填充 `new Color(73, 94, 171)`。
pub const MENU_HOVER_FILL: Color = Color::rgb(0.0666, 0.1119, 0.4072);
/// 选角/选世界最外层列表面板背景 `new Color(33, 43, 79) * 0.8f`。
pub const MENU_LIST_FILL: Color = Color::rgba(0.0152, 0.0242, 0.0782, 0.8);
/// 标题徽章背景 `new Color(73, 94, 171)`。
pub const MENU_BADGE_FILL: Color = MENU_HOVER_FILL;
/// 列表行卡片边框 `new Color(89, 116, 213) * 0.7f`。
pub const MENU_ROW_BORDER: Color = Color::rgba(0.0999, 0.1746, 0.6654, 0.7);
/// 列表行鼠标悬停边框 `new Color(89, 116, 213)`。
pub const MENU_ROW_HOVER_BORDER: Color = Color::rgb(0.0999, 0.1746, 0.6654);
/// 边框默认黑色。
pub const MENU_PANEL_BORDER: Color = Color::rgb(0.0, 0.0, 0.0);
/// `Main.OurFavoriteColor = new Color(255, 231, 69)` 按钮悬停边框。
pub const MENU_FAVORITE_BORDER: Color = Color::rgb(1.0, 0.7991, 0.0595);
/// 行内分隔线。
pub const MENU_DIVIDER: Color = Color::rgba(0.38, 0.46, 0.78, 0.45);
/// 主文字。
pub const MENU_TEXT: Color = Color::rgb(0.96, 0.97, 1.0);
/// 世界名略偏黄白。
pub const MENU_NAME: Color = Color::rgb(0.98, 0.97, 0.90);
/// 图标按钮字色（浅蓝）。
pub const MENU_ICON: Color = Color::rgb(0.55, 0.68, 0.95);

/// 标题徽章宽（原版 `UITextPanel` 大字 `0.8f` + Padding 15）。
pub const BADGE_W: f32 = 260.0;
/// 标题徽章高（原版大字 32×0.8≈25.6，加上下 Padding 15 → ≈56）。
pub const BADGE_H: f32 = 52.0;
/// 徽章相对列表面板顶边的上探距离：原版 `Top = -40`。
pub const BADGE_TOP_OUTSET: f32 = 40.0;

/// 标题透明文字按钮（hover / focus 金黄由 `spark-widget` 伪态处理）。
pub fn text_btn(label: &str, cmd: UiCommand, font: f32, fg: Color) -> WidgetBuilder {
    menu_button(label, font, fg).on_click(cmd)
}

/// 带 9-slice 原版面板贴图的 chrome 按钮（返回 / 新建），由 `vanilla_panels` 按 key 绘制。
pub fn chrome_btn(label: &str, cmd: UiCommand) -> WidgetBuilder {
    chrome_btn_sized(label, cmd, 300.0, 54.0)
}

/// 指定宽高的 chrome 按钮（透明文字按钮，底板由 `vanilla_panels` 画原版 9-slice）。
pub fn chrome_btn_sized(label: &str, cmd: UiCommand, width: f32, height: f32) -> WidgetBuilder {
    bordered_shell(
        button_widget()
            .text(label.to_string())
            .on_click(cmd)
            .style(Style {
                background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
                foreground: Some(MENU_TEXT),
                font_size: Some(24.0),
                corner_radius: Some(0.0),
                border_width: Some(0.0),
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

/// 原版 `UIPanel` 9-slice 面板由 `ui::vanilla_panels` 在绘制阶段按控件 key 画出真实贴图；
/// 这里只保留透明布局壳。
/// 透明布局壳：不画 `spark-widget` 主题默认 panel 底色，底板由 `vanilla_panels` 绘制。
fn clear_style() -> Style {
    Style {
        background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
        border_color: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
        border_width: Some(0.0),
        ..Style::default()
    }
}

pub fn bordered_shell(inner: WidgetBuilder, width: f32, height: f32) -> WidgetBuilder {
    panel()
        .style(clear_style())
        .layout(LayoutSpec {
            width: Size::Px(width),
            height: Size::Px(height),
            padding: Insets::all(2.0),
            ..LayoutSpec::vertical()
        })
        .child(inner)
}

/// 高度随内容的列表行卡片（原版 `UIPanel` + `SetPadding(6)`）。
pub fn bordered_card(key: &str, inner: WidgetBuilder) -> WidgetBuilder {
    panel()
        .key(key)
        .style(clear_style())
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Auto,
            padding: Insets::all(6.0),
            flex_shrink: 0.0,
            ..LayoutSpec::vertical()
        })
        .child(inner)
}

/// 可变高度的列表面板（原版 `UIPanel` + 内嵌可滚动，`SetPadding(12)`）。
pub fn bordered_list(key: &str, width: f32, height: f32, children: Vec<WidgetBuilder>) -> WidgetBuilder {
    panel()
        .key(key)
        .style(clear_style())
        .layout(LayoutSpec {
            width: Size::Px(width),
            height: Size::Px(height),
            padding: Insets::default(),
            ..LayoutSpec::vertical()
        })
        .child(
            column()
                .layout(LayoutSpec {
                    width: Size::Fill,
                    height: Size::Fill,
                    padding: Insets::all(12.0),
                    ..LayoutSpec::vertical()
                })
                .child(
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
                                    padding: Insets::all(2.0),
                                    ..LayoutSpec::vertical()
                                })
                                .children(children),
                        ),
                ),
        )
}

/// 「选择玩家 / 选择世界」小标题徽章（原版 `UITextPanel` 大号字，文字居中）。
pub fn menu_title_badge(text: &str) -> WidgetBuilder {
    bordered_shell(
        button_widget()
            .text(text.to_string())
            .style(Style {
                background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
                foreground: Some(MENU_TEXT),
                font_size: Some(24.0),
                corner_radius: Some(0.0),
                border_width: Some(0.0),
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
    .key("menu-badge")
}

/// 列表面板 + 顶边叠放的标题徽章（对齐原版选单）。
pub fn select_panel_with_badge(
    badge: &str,
    list_key: &str,
    list_w: f32,
    list_h: f32,
    list_children: Vec<WidgetBuilder>,
) -> WidgetBuilder {
    let stack_h = list_h + BADGE_TOP_OUTSET;
    panel()
        .key(format!("{list_key}-stack"))
        .style(clear_style())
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
                offset_y: BADGE_TOP_OUTSET,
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
    width: f32,
    back_label: &str,
    new_label: &str,
    back: UiCommand,
    new_cmd: UiCommand,
) -> WidgetBuilder {
    let gap = 12.0;
    let btn_w = ((width - gap) * 0.5).max(120.0);
    row()
        .key("menu-footer-btns")
        .layout(LayoutSpec {
            width: Size::Px(width),
            gap,
            justify: Justify::Start,
            margin: spark_widget::Insets {
                top: 10.0,
                ..spark_widget::Insets::default()
            },
            ..LayoutSpec::horizontal()
        })
        .child(chrome_btn_sized(back_label, back, btn_w, 50.0).key("menu-back"))
        .child(chrome_btn_sized(new_label, new_cmd, btn_w, 50.0).key("menu-new"))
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
