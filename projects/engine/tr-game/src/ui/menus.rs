//! 菜单场景声明式构建。

use spark_types::Color;
use spark_widget::{
    Align, Justify, LayoutSpec, Size, Style, UiCommand, WidgetBuilder, column, label_widget,
    menu_button,
};

use crate::resources::{Screen, TerrariaState};

use super::components::{
    ACT_BACK, ACT_NEW_CHARACTER, ACT_NEW_WORLD, ACT_PAUSE_QUIT, ACT_PAUSE_RESUME, ACT_TITLE_EXIT,
    ACT_TITLE_SINGLE, ACT_TITLE_STUBS, character_row_from_state, chrome_btn_sized, logo_top_pad,
    menu_footer_btns, select_panel_with_badge, world_row_from_state,
};

/// 标题项：安装本地化键 + 英文回退 + 动作。
const TITLE_ITEMS: &[(&str, &str, MenuAction)] = &[
    ("LegacyMenu.12", "Single Player", MenuAction::Single),
    ("LegacyMenu.13", "Multiplayer", MenuAction::Stub(0)),
    ("LegacyMenu.131", "Achievements", MenuAction::Stub(1)),
    ("UI.Workshop", "Workshop", MenuAction::Stub(2)),
    ("LegacyMenu.14", "Settings", MenuAction::Stub(3)),
    ("UI.Credits", "Credits", MenuAction::Stub(4)),
    ("LegacyMenu.15", "Exit", MenuAction::Exit),
];

/// 菜单根透明底：露出下方 `TitleChrome` 远景。
const MENU_CLEAR: Color = Color::rgba(0.0, 0.0, 0.0, 0.0);
/// 标题 idle 字色（原版偏灰白）。
const TITLE_IDLE: Color = Color::rgba(0.82, 0.84, 0.88, 0.95);

#[derive(Clone, Copy)]
enum MenuAction {
    Single,
    Exit,
    Stub(usize),
}

fn cmd_of(action: MenuAction) -> UiCommand {
    match action {
        MenuAction::Single => UiCommand::action(ACT_TITLE_SINGLE),
        MenuAction::Exit => UiCommand::action(ACT_TITLE_EXIT),
        MenuAction::Stub(i) => UiCommand::action(ACT_TITLE_STUBS[i.min(ACT_TITLE_STUBS.len() - 1)]),
    }
}

fn title_label(state: &TerrariaState, key: &str, fallback: &str) -> String {
    state
        .content_assets
        .locale
        .get_or(key, fallback)
        .to_string()
}

/// 按当前 `Screen` 构建 GUI scene。
pub fn build_menu_scene(state: &TerrariaState) -> WidgetBuilder {
    match state.ui.screen {
        Screen::Title => build_title(state),
        Screen::CharacterSelect => build_character_select(state),
        Screen::CharacterCreate => build_stub_page(
            state,
            "UI.CreatePlayerStub",
            "Create player is not implemented. Use Terraria to create one.",
        ),
        Screen::WorldSelect => build_world_select(state),
        Screen::WorldCreate => build_stub_page(
            state,
            "UI.CreateWorldStub",
            "Create world is not implemented. Use Terraria to create one.",
        ),
        Screen::Pause => build_pause(state),
        Screen::Playing => column().key("playing-empty"),
    }
}

fn build_title(state: &TerrariaState) -> WidgetBuilder {
    let font = (state.view.screen_h * 0.038).clamp(22.0, 34.0);
    let top = logo_top_pad(state.view.screen_w, state.view.screen_h);
    let mut items = Vec::new();
    for (i, (key, fallback, action)) in TITLE_ITEMS.iter().enumerate() {
        // 原版 idle：偏灰白；hover/focus 金黄由 `menu_button` + Theme::menu_item。
        let label = title_label(state, key, fallback);
        items.push(
            menu_button(label, font, TITLE_IDLE)
                .on_click(cmd_of(*action))
                .key(format!("title-{i}")),
        );
    }

    // Logo 由 `TitleChrome` 绘制；选项从 Logo 下缘起顶对齐（原版非屏心居中）。
    column()
        .key("title-menu")
        .style(Style {
            background: Some(MENU_CLEAR),
            ..Style::default()
        })
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Fill,
            align: Align::Center,
            justify: Justify::Start,
            gap: 4.0,
            padding: spark_widget::Insets {
                top,
                left: 24.0,
                right: 24.0,
                bottom: 24.0,
            },
            ..LayoutSpec::vertical()
        })
        .children(items)
}

fn build_stub_page(state: &TerrariaState, msg_key: &str, msg_fallback: &str) -> WidgetBuilder {
    let msg = title_label(state, msg_key, msg_fallback);
    let back = title_label(state, "UI.Back", "Back");
    column()
        .key("stub-page")
        .style(Style {
            background: Some(MENU_CLEAR),
            ..Style::default()
        })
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
                .text(msg)
                .style(Style {
                    foreground: Some(Color::rgb(0.9, 0.95, 1.0)),
                    font_size: Some(22.0),
                    ..Style::default()
                }),
        )
        .child(chrome_btn_sized(
            &back,
            UiCommand::action(ACT_BACK),
            260.0,
            48.0,
        ))
}

fn build_pause(_state: &TerrariaState) -> WidgetBuilder {
    column()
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
            UiCommand::action(ACT_PAUSE_RESUME),
            260.0,
            48.0,
        ))
        .child(chrome_btn_sized(
            "退出到标题",
            UiCommand::action(ACT_PAUSE_QUIT),
            260.0,
            48.0,
        ))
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
    let back = title_label(state, "UI.Back", "Back");
    let new_lbl = title_label(state, "UI.New", "New");

    // 版本号 / toast 由 `TitleChrome` 绘制，不进 retained 树。
    column()
        .key(key)
        .style(Style {
            background: Some(MENU_CLEAR),
            ..Style::default()
        })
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
        .child(menu_footer_btns(
            &back,
            &new_lbl,
            UiCommand::action(ACT_BACK),
            new_cmd,
        ))
}

fn build_character_select(state: &TerrariaState) -> WidgetBuilder {
    let mut list_children: Vec<WidgetBuilder> = Vec::new();
    if state.session.characters.is_empty() {
        list_children.push(
            label_widget()
                .text(title_label(
                    state,
                    "UI.NoPlayersFound",
                    "No characters found",
                ))
                .style(Style {
                    foreground: Some(Color::rgb(0.7, 0.78, 0.9)),
                    font_size: Some(16.0),
                    ..Style::default()
                }),
        );
    } else {
        for i in 0..state.session.characters.len() {
            list_children.push(character_row_from_state(state, i));
        }
    }

    build_select_shell(
        state,
        "character-select",
        &title_label(state, "UI.SelectPlayer", "Select Player"),
        "player-list",
        list_children,
        UiCommand::action(ACT_NEW_CHARACTER),
    )
}

fn build_world_select(state: &TerrariaState) -> WidgetBuilder {
    let mut list_children: Vec<WidgetBuilder> = Vec::new();
    if state.session.worlds.is_empty() {
        list_children.push(
            label_widget()
                .text(title_label(state, "UI.NoWorldsFound", "No worlds found"))
                .style(Style {
                    foreground: Some(Color::rgb(0.7, 0.78, 0.9)),
                    font_size: Some(16.0),
                    ..Style::default()
                }),
        );
    } else {
        for i in 0..state.session.worlds.len() {
            list_children.push(world_row_from_state(state, i));
        }
    }

    let mut badge = title_label(state, "UI.SelectWorld", "Select World");
    if let Some(ch) = state.session.current_character() {
        badge = format!("{badge} — {}", ch.name);
    }

    build_select_shell(
        state,
        "world-select",
        &badge,
        "world-list",
        list_children,
        UiCommand::action(ACT_NEW_WORLD),
    )
}
