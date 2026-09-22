//! 菜单场景声明式构建。

use spark_types::Color;
use spark_widget::{
    Align, Justify, LayoutSpec, Size, Style, UiCommand, WidgetBuilder, button_widget, column,
    label_widget, panel, row,
};

use crate::resources::{Screen, TerrariaState};

pub const CMD_TITLE_SINGLE: u64 = 1;
pub const CMD_TITLE_EXIT: u64 = 2;
pub const CMD_TITLE_STUB_BASE: u64 = 10;
pub const CMD_BACK: u64 = 20;
pub const CMD_NEW_CHARACTER: u64 = 21;
pub const CMD_NEW_WORLD: u64 = 22;
pub const CMD_PAUSE_RESUME: u64 = 30;
pub const CMD_PAUSE_QUIT: u64 = 31;
pub const CMD_CHAR_FAV: u64 = 40;
pub const CMD_CHAR_CLOUD: u64 = 41;
pub const CMD_CHAR_DELETE: u64 = 42;
pub const CMD_CHAR_PLAY_BASE: u64 = 1_000;
pub const CMD_WORLD_PLAY_BASE: u64 = 5_000;

/// 与根菜单 stub 项一一对应（跳过「单人」「退出」）。
pub const ROOT_STUBS: &[&str] = &[
    "多人模式尚未实装",
    "成就尚未实装",
    "创意工坊尚未实装",
    "设置尚未实装",
    "制作人员尚未实装",
];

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

fn text_btn(label: &str, cmd: UiCommand, font: f32, fg: Color) -> WidgetBuilder {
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

fn chrome_btn(label: &str, cmd: UiCommand) -> WidgetBuilder {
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

fn toast_label(state: &TerrariaState) -> Option<WidgetBuilder> {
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
        items.push(text_btn(
            label,
            cmd_of(*action),
            font,
            Color::rgba(0.88, 0.90, 0.92, 0.92),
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

    if let Some(ver) = state.content_assets.install_version.as_deref() {
        col = col.child(
            label_widget()
                .key("version")
                .text(format!("v{ver}"))
                .style(Style {
                    foreground: Some(Color::rgba(0.95, 0.95, 0.95, 0.9)),
                    font_size: Some(14.0),
                    ..Style::default()
                })
                .layout(LayoutSpec {
                    margin: spark_widget::Insets {
                        top: 24.0,
                        ..spark_widget::Insets::default()
                    },
                    ..LayoutSpec::default()
                }),
        );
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
        .child(chrome_btn("返回", UiCommand::Custom(CMD_BACK)));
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
        .child(
            chrome_btn("继续", UiCommand::Custom(CMD_PAUSE_RESUME)).layout(LayoutSpec {
                width: Size::Px(260.0),
                height: Size::Px(48.0),
                ..LayoutSpec::default()
            }),
        )
        .child(
            chrome_btn("退出到标题", UiCommand::Custom(CMD_PAUSE_QUIT)).layout(LayoutSpec {
                width: Size::Px(260.0),
                height: Size::Px(48.0),
                ..LayoutSpec::default()
            }),
        );
    if let Some(toast) = toast_label(state) {
        col = col.child(toast);
    }
    col
}

fn character_row(state: &TerrariaState, index: usize) -> WidgetBuilder {
    let ch = &state.session.characters[index];
    let selected = state.session.selected_character == Some(index);
    let bg = if selected {
        Color::rgba(0.16, 0.38, 0.34, 0.95)
    } else {
        Color::rgba(0.09, 0.16, 0.28, 0.9)
    };

    let mut stats = column()
        .layout(LayoutSpec {
            width: Size::Fill,
            gap: 4.0,
            flex_grow: 1.0,
            ..LayoutSpec::vertical()
        })
        .child(
            label_widget()
                .text(ch.name.clone())
                .style(Style {
                    foreground: Some(Color::rgb(1.0, 1.0, 1.0)),
                    font_size: Some(22.0),
                    ..Style::default()
                }),
        );

    if let Some(sum) = ch.summary.as_ref() {
        let mode_color = if sum.difficulty == 3 {
            Color::rgb(1.0, 0.45, 0.85)
        } else {
            Color::rgb(0.92, 0.95, 1.0)
        };
        stats = stats
            .child(
                row()
                    .layout(LayoutSpec {
                        width: Size::Fill,
                        gap: 16.0,
                        ..LayoutSpec::horizontal()
                    })
                    .child(
                        label_widget()
                            .text(format!("♥ {}生命", sum.max_life))
                            .style(Style {
                                foreground: Some(Color::rgb(0.95, 0.42, 0.42)),
                                font_size: Some(15.0),
                                ..Style::default()
                            }),
                    )
                    .child(
                        label_widget()
                            .text(format!("★ {}魔力", sum.max_mana))
                            .style(Style {
                                foreground: Some(Color::rgb(0.45, 0.72, 1.0)),
                                font_size: Some(15.0),
                                ..Style::default()
                            }),
                    ),
            )
            .child(
                row()
                    .layout(LayoutSpec {
                        width: Size::Fill,
                        gap: 16.0,
                        ..LayoutSpec::horizontal()
                    })
                    .child(
                        label_widget()
                            .text(sum.difficulty_label().to_string())
                            .style(Style {
                                foreground: Some(mode_color),
                                font_size: Some(16.0),
                                ..Style::default()
                            }),
                    )
                    .child(
                        label_widget()
                            .text(sum.playtime_hms())
                            .style(Style {
                                foreground: Some(Color::rgb(0.9, 0.93, 1.0)),
                                font_size: Some(16.0),
                                ..Style::default()
                            }),
                    ),
            );
    } else {
        stats = stats.child(
            label_widget()
                .text("无法读取存档摘要")
                .style(Style {
                    foreground: Some(Color::rgb(0.75, 0.55, 0.45)),
                    font_size: Some(14.0),
                    ..Style::default()
                }),
        );
    }

    let play = UiCommand::Custom(CMD_CHAR_PLAY_BASE + index as u64);
    panel()
        .key(format!("char-{index}"))
        .on_click(play.clone())
        .style(Style {
            background: Some(bg),
            corner_radius: Some(4.0),
            ..Style::default()
        })
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Px(92.0),
            padding: spark_widget::Insets::symmetric(12.0, 10.0),
            gap: 12.0,
            ..LayoutSpec::horizontal()
        })
        .child(
            panel()
                .style(Style {
                    background: Some(Color::rgb(0.14, 0.22, 0.34)),
                    ..Style::default()
                })
                .layout(LayoutSpec {
                    width: Size::Px(56.0),
                    height: Size::Px(68.0),
                    flex_shrink: 0.0,
                    ..LayoutSpec::default()
                }),
        )
        .child(stats)
        .child(
            row()
                .layout(LayoutSpec {
                    gap: 6.0,
                    align: Align::Center,
                    ..LayoutSpec::horizontal()
                })
                .child(icon_btn("▶", play))
                .child(icon_btn("★", UiCommand::Custom(CMD_CHAR_FAV)))
                .child(icon_btn("☁", UiCommand::Custom(CMD_CHAR_CLOUD)))
                .child(icon_btn("🗑", UiCommand::Custom(CMD_CHAR_DELETE))),
        )
}

fn icon_btn(label: &str, cmd: UiCommand) -> WidgetBuilder {
    button_widget()
        .text(label.to_string())
        .on_click(cmd)
        .style(Style {
            background: Some(Color::rgb(0.14, 0.26, 0.40)),
            foreground: Some(Color::rgb(0.92, 0.95, 1.0)),
            font_size: Some(14.0),
            ..Style::default()
        })
        .layout(LayoutSpec {
            width: Size::Px(32.0),
            height: Size::Px(22.0),
            ..LayoutSpec::default()
        })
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
        let n = state.session.characters.len().min(6);
        for i in 0..n {
            list_children.push(character_row(state, i));
        }
    }

    let mut root = column()
        .key("character-select")
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Fill,
            align: Align::Center,
            gap: 12.0,
            padding: spark_widget::Insets::symmetric(24.0, 28.0),
            ..LayoutSpec::vertical()
        })
        .child(
            label_widget()
                .text("Terraria")
                .style(Style {
                    foreground: Some(Color::rgb(0.92, 0.96, 1.0)),
                    font_size: Some(44.0),
                    ..Style::default()
                }),
        )
        .child(
            panel()
                .style(Style {
                    background: Some(Color::rgb(0.18, 0.34, 0.58)),
                    ..Style::default()
                })
                .layout(LayoutSpec {
                    width: Size::Px(156.0),
                    height: Size::Px(30.0),
                    align: Align::Center,
                    justify: Justify::Center,
                    ..LayoutSpec::horizontal()
                })
                .child(
                    label_widget()
                        .text("选择玩家")
                        .style(Style {
                            foreground: Some(Color::rgb(0.97, 0.98, 1.0)),
                            font_size: Some(18.0),
                            ..Style::default()
                        }),
                ),
        )
        .child(
            panel()
                .key("player-list")
                .style(Style {
                    background: Some(Color::rgba(0.05, 0.10, 0.20, 0.94)),
                    ..Style::default()
                })
                .layout(LayoutSpec {
                    width: Size::Px(720.0),
                    height: Size::Px(420.0),
                    padding: spark_widget::Insets::all(12.0),
                    gap: 10.0,
                    flex_grow: 1.0,
                    ..LayoutSpec::vertical()
                })
                .children(list_children),
        )
        .child(
            row()
                .layout(LayoutSpec {
                    gap: 24.0,
                    ..LayoutSpec::horizontal()
                })
                .child(chrome_btn("返回", UiCommand::Custom(CMD_BACK)))
                .child(chrome_btn("新建", UiCommand::Custom(CMD_NEW_CHARACTER))),
        );

    if let Some(toast) = toast_label(state) {
        root = root.child(toast);
    }
    root
}

fn world_row(state: &TerrariaState, index: usize) -> WidgetBuilder {
    let w = &state.session.worlds[index];
    let selected = state.session.selected_world == Some(index);
    let bg = if selected {
        Color::rgb(0.14, 0.32, 0.28)
    } else {
        Color::rgb(0.10, 0.18, 0.30)
    };
    let play = UiCommand::Custom(CMD_WORLD_PLAY_BASE + index as u64);
    panel()
        .key(format!("world-{index}"))
        .on_click(play.clone())
        .style(Style {
            background: Some(bg),
            ..Style::default()
        })
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Px(92.0),
            padding: spark_widget::Insets::symmetric(20.0, 16.0),
            gap: 8.0,
            ..LayoutSpec::horizontal()
        })
        .child(
            column()
                .layout(LayoutSpec {
                    width: Size::Fill,
                    gap: 8.0,
                    flex_grow: 1.0,
                    ..LayoutSpec::vertical()
                })
                .child(
                    label_widget()
                        .text(w.name.clone())
                        .style(Style {
                            foreground: Some(Color::rgb(1.0, 1.0, 1.0)),
                            font_size: Some(22.0),
                            ..Style::default()
                        }),
                )
                .child(
                    label_widget()
                        .text("点击进入")
                        .style(Style {
                            foreground: Some(Color::rgb(0.65, 0.75, 0.9)),
                            font_size: Some(14.0),
                            ..Style::default()
                        }),
                ),
        )
        .child(icon_btn("▶", play))
}

fn build_world_select(state: &TerrariaState) -> WidgetBuilder {
    let who = state
        .session
        .current_character()
        .map(|c| c.name.as_str())
        .unwrap_or("?");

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
        let n = state.session.worlds.len().min(6);
        for i in 0..n {
            list_children.push(world_row(state, i));
        }
    }

    let mut root = column()
        .key("world-select")
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Fill,
            align: Align::Center,
            gap: 10.0,
            padding: spark_widget::Insets::symmetric(24.0, 28.0),
            ..LayoutSpec::vertical()
        })
        .child(
            label_widget()
                .text("Terraria")
                .style(Style {
                    foreground: Some(Color::rgb(0.9, 0.95, 1.0)),
                    font_size: Some(42.0),
                    ..Style::default()
                }),
        )
        .child(
            panel()
                .style(Style {
                    background: Some(Color::rgb(0.16, 0.28, 0.48)),
                    ..Style::default()
                })
                .layout(LayoutSpec {
                    width: Size::Px(140.0),
                    height: Size::Px(28.0),
                    align: Align::Center,
                    justify: Justify::Center,
                    ..LayoutSpec::horizontal()
                })
                .child(
                    label_widget()
                        .text("选择世界")
                        .style(Style {
                            foreground: Some(Color::rgb(0.95, 0.97, 1.0)),
                            font_size: Some(16.0),
                            ..Style::default()
                        }),
                ),
        )
        .child(
            label_widget()
                .text(format!("玩家：{who}"))
                .style(Style {
                    foreground: Some(Color::rgb(0.6, 0.7, 0.85)),
                    font_size: Some(14.0),
                    ..Style::default()
                }),
        )
        .child(
            panel()
                .style(Style {
                    background: Some(Color::rgba(0.06, 0.12, 0.22, 0.92)),
                    ..Style::default()
                })
                .layout(LayoutSpec {
                    width: Size::Px(720.0),
                    height: Size::Px(400.0),
                    padding: spark_widget::Insets::all(12.0),
                    gap: 10.0,
                    flex_grow: 1.0,
                    ..LayoutSpec::vertical()
                })
                .children(list_children),
        )
        .child(
            row()
                .layout(LayoutSpec {
                    gap: 24.0,
                    ..LayoutSpec::horizontal()
                })
                .child(chrome_btn("返回", UiCommand::Custom(CMD_BACK)))
                .child(chrome_btn("新建", UiCommand::Custom(CMD_NEW_WORLD))),
        );

    if let Some(toast) = toast_label(state) {
        root = root.child(toast);
    }
    root
}
