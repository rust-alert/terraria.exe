//! 菜单场景声明式构建。

use spark_types::Color;
use spark_widget::{
    Align, Justify, LayoutSpec, Size, Style, UiCommand, WidgetBuilder, column, label_widget, row,
    spacer_widget,
};

use crate::resources::{Screen, TerrariaState};

use super::components::{
    CMD_BACK, CMD_NEW_CHARACTER, CMD_NEW_WORLD, CMD_PAUSE_QUIT, CMD_PAUSE_RESUME, CMD_TITLE_EXIT,
    CMD_TITLE_SINGLE, CMD_TITLE_STUB_BASE, ROOT_STUBS, character_row_from_state, chrome_btn_sized,
    logo_top_pad, menu_footer_btns, select_panel_with_badge, text_btn, toast_label, version_label,
    world_row_from_state,
};

const TITLE_ITEMS: &[(&str, MenuAction)] = &[
    ("单人模式", MenuAction::Single),
    ("多人模式", MenuAction::Stub(0)),
    ("成就", MenuAction::Stub(1)),
    ("创意工坊", MenuAction::Stub(2)),
    ("设置", MenuAction::Stub(3)),
    ("制作人员", MenuAction::Stub(4)),
    ("退出", MenuAction::Exit),
];

#[derive(Clone, Copy)]
enum MenuAction {
    Single,
    Exit,
    Stub(usize),
}

fn cmd_of(action: MenuAction) -> UiCommand {
    match action {
        MenuAction::Single => UiCommand::Custom(CMD_TITLE_SINGLE),
        MenuAction::Exit => UiCommand::Custom(CMD_TITLE_EXIT),
        MenuAction::Stub(i) => UiCommand::Custom(CMD_TITLE_STUB_BASE + i as u64),
    }
}

/// 按当前 `Screen` 构建 GUI scene。
pub fn build_menu_scene(state: &TerrariaState) -> WidgetBuilder {
    match state.ui.screen {
        Screen::Title => build_title(state),
        Screen::CharacterSelect => build_character_select(state),
        Screen::CharacterCreate => build_stub_page(state, "创建角色尚未实现"),
        Screen::WorldSelect => build_world_select(state),
        Screen::WorldCreate => build_stub_page(state, "创建世界尚未实现"),
        Screen::Pause => build_pause(state),
        Screen::Playing => column().key("playing-empty"),
    }
}

fn build_title(state: &TerrariaState) -> WidgetBuilder {
    let font = (state.view.screen_h * 0.038).clamp(22.0, 34.0);
    let mut items = Vec::new();
    for (label, action) in TITLE_ITEMS {
        // 原版 idle：偏灰白；hover/focus 金黄由 widget 伪态上色。
        items.push(text_btn(
            label,
            cmd_of(*action),
            font,
            Color::rgba(0.82, 0.84, 0.88, 0.95),
        ));
    }

    let mut col = column()
        .key("title-menu")
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Fill,
            align: Align::Center,
            justify: Justify::Center,
            gap: 4.0,
            padding: spark_widget::Insets::all(24.0),
            ..LayoutSpec::vertical()
        })
        .children(items);

    if let Some(ver) = version_label(state) {
        col = col.child(ver.layout(LayoutSpec {
            margin: spark_widget::Insets {
                top: 24.0,
                ..spark_widget::Insets::default()
            },
            ..LayoutSpec::default()
        }));
    }
    if let Some(toast) = toast_label(state) {
        col = col.child(toast);
    }
    col
}

fn build_stub_page(state: &TerrariaState, msg: &str) -> WidgetBuilder {
    let mut col = column()
        .key("stub-page")
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Fill,
            align: Align::Center,
            justify: Justify::Center,
            gap: 24.0,
            ..LayoutSpec::vertical()
        })
        .child(
            label_widget()
                .text(msg.to_string())
                .style(Style {
                    foreground: Some(Color::rgb(0.9, 0.95, 1.0)),
                    font_size: Some(22.0),
                    ..Style::default()
                }),
        )
        .child(chrome_btn_sized("返回", UiCommand::Custom(CMD_BACK), 260.0, 48.0));
    if let Some(toast) = toast_label(state) {
        col = col.child(toast);
    }
    col
}

fn build_pause(state: &TerrariaState) -> WidgetBuilder {
    let mut col = column()
        .key("pause")
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Fill,
            align: Align::Center,
            justify: Justify::Center,
            gap: 16.0,
            ..LayoutSpec::vertical()
        })
        .style(Style {
            background: Some(Color::rgba(0.0, 0.0, 0.0, 0.55)),
            ..Style::default()
        })
        .child(
            label_widget()
                .text("暂停")
                .style(Style {
                    foreground: Some(Color::rgb(1.0, 1.0, 1.0)),
                    font_size: Some(36.0),
                    ..Style::default()
                }),
        )
        .child(chrome_btn_sized(
            "继续",
            UiCommand::Custom(CMD_PAUSE_RESUME),
            260.0,
            48.0,
        ))
        .child(chrome_btn_sized(
            "退出到标题",
            UiCommand::Custom(CMD_PAUSE_QUIT),
            260.0,
            48.0,
        ));
    if let Some(toast) = toast_label(state) {
        col = col.child(toast);
    }
    col
}

fn build_select_shell(
    state: &TerrariaState,
    key: &str,
    badge: &str,
    list_key: &str,
    list_children: Vec<WidgetBuilder>,
    new_cmd: UiCommand,
) -> WidgetBuilder {
    let top = logo_top_pad(state.view.screen_w, state.view.screen_h);
    let list_h = (state.view.screen_h - top - 150.0).clamp(320.0, 560.0);
    let list_w = (state.view.screen_w * 0.58).clamp(620.0, 820.0);

    let mut root = column()
        .key(key)
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Fill,
            align: Align::Center,
            justify: Justify::Start,
            gap: 8.0,
            padding: spark_widget::Insets {
                top,
                left: 24.0,
                right: 24.0,
                bottom: 8.0,
            },
            ..LayoutSpec::vertical()
        })
        .child(select_panel_with_badge(
            badge,
            list_key,
            list_w,
            list_h,
            list_children,
        ))
        .child(menu_footer_btns(UiCommand::Custom(CMD_BACK), new_cmd));

    if let Some(ver) = version_label(state) {
        root = root.child(spacer_widget()).child(
            row()
                .layout(LayoutSpec {
                    width: Size::Fill,
                    align: Align::Start,
                    ..LayoutSpec::horizontal()
                })
                .child(ver),
        );
    }
    if let Some(toast) = toast_label(state) {
        root = root.child(toast);
    }
    root
}

fn build_character_select(state: &TerrariaState) -> WidgetBuilder {
    let mut list_children: Vec<WidgetBuilder> = Vec::new();
    if state.session.characters.is_empty() {
        list_children.push(
            label_widget()
                .text("没有玩家存档。请先用 Terraria 创建角色")
                .style(Style {
                    foreground: Some(Color::rgb(0.7, 0.78, 0.9)),
                    font_size: Some(16.0),
                    ..Style::default()
                }),
        );
    } else {
        let n = state.session.characters.len().min(8);
        for i in 0..n {
            list_children.push(character_row_from_state(state, i));
        }
    }

    build_select_shell(
        state,
        "character-select",
        "选择玩家",
        "player-list",
        list_children,
        UiCommand::Custom(CMD_NEW_CHARACTER),
    )
}

fn build_world_select(state: &TerrariaState) -> WidgetBuilder {
    let mut list_children: Vec<WidgetBuilder> = Vec::new();
    if state.session.worlds.is_empty() {
        list_children.push(
            label_widget()
                .text("没有世界存档。请先用 Terraria 创建世界")
                .style(Style {
                    foreground: Some(Color::rgb(0.7, 0.78, 0.9)),
                    font_size: Some(16.0),
                    ..Style::default()
                }),
        );
    } else {
        let n = state.session.worlds.len().min(8);
        for i in 0..n {
            list_children.push(world_row_from_state(state, i));
        }
    }

    build_select_shell(
        state,
        "world-select",
        "选择世界",
        "world-list",
        list_children,
        UiCommand::Custom(CMD_NEW_WORLD),
    )
}
