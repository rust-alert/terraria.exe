//! 选角 / 选世界列表行（对齐原版选单卡片布局）。

use spark_types::{Color, Vec2};
use spark_widget::{
    Align, Justify, LayoutSpec, Size, Style, UiCommand, UiImage, WidgetBuilder, button_widget,
    column, image_widget, label_widget, panel, row, separator_widget,
};

use crate::session::{SessionCharacter, SessionWorld};
use crate::ui::hud_textures::{asset_heart, asset_mana};

use super::chrome::{
    MENU_DIVIDER, MENU_ICON, MENU_NAME, MENU_PANEL_BORDER, MENU_TEXT, bordered_card,
};
use super::cmds::{
    CMD_CHAR_CLOUD, CMD_CHAR_DELETE, CMD_CHAR_FAV, CMD_CHAR_PLAY_BASE, CMD_WORLD_PLAY_BASE,
};

/// 小图标按钮（播放 / 收藏 / 云 / 删除等）：无底板，浅蓝字，贴近原版小按钮。
pub fn icon_btn(label: &str, cmd: UiCommand) -> WidgetBuilder {
    button_widget()
        .text(label.to_string())
        .on_click(cmd)
        .style(Style {
            background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
            foreground: Some(MENU_ICON),
            font_size: Some(15.0),
            corner_radius: Some(0.0),
            ..Style::default()
        })
        .layout(LayoutSpec {
            width: Size::Px(22.0),
            height: Size::Px(20.0),
            ..LayoutSpec::default()
        })
}

fn mode_color(difficulty: u8) -> Color {
    match difficulty {
        0 => Color::rgb(0.92, 0.93, 0.96),
        1 => Color::rgb(1.0, 0.55, 0.22),
        2 => Color::rgb(1.0, 0.28, 0.28),
        3 => Color::rgb(1.0, 0.42, 0.72),
        _ => MENU_TEXT,
    }
}

fn world_mode_color(game_mode: i32) -> Color {
    match game_mode {
        0 => Color::rgb(0.92, 0.93, 0.96),
        1 => Color::rgb(1.0, 0.55, 0.22),
        2 => Color::rgb(1.0, 0.28, 0.28),
        3 => Color::rgb(1.0, 0.42, 0.72),
        _ => MENU_TEXT,
    }
}

fn row_divider() -> WidgetBuilder {
    separator_widget().style(Style {
        background: Some(MENU_DIVIDER),
        ..Style::default()
    })
}

fn portrait_box(w: f32, h: f32) -> WidgetBuilder {
    panel()
        .style(Style {
            background: Some(Color::rgba(0.05, 0.06, 0.14, 0.85)),
            corner_radius: Some(2.0),
            ..Style::default()
        })
        .layout(LayoutSpec {
            width: Size::Px(w),
            height: Size::Px(h),
            padding: spark_widget::Insets::all(1.5),
            flex_shrink: 0.0,
            ..LayoutSpec::default()
        })
        .child(
            panel()
                .style(Style {
                    background: Some(MENU_PANEL_BORDER),
                    corner_radius: Some(1.0),
                    ..Style::default()
                })
                .layout(LayoutSpec {
                    width: Size::Fill,
                    height: Size::Fill,
                    padding: spark_widget::Insets::all(1.5),
                    ..LayoutSpec::default()
                })
                .child(
                    panel()
                        .style(Style {
                            background: Some(Color::rgba(0.12, 0.16, 0.28, 0.95)),
                            corner_radius: Some(0.0),
                            ..Style::default()
                        })
                        .layout(LayoutSpec {
                            width: Size::Fill,
                            height: Size::Fill,
                            ..LayoutSpec::default()
                        }),
                ),
        )
}

/// 世界预览色块（腐化偏紫 / 猩红偏红）。
fn world_icon(crimson: bool) -> WidgetBuilder {
    let canopy = if crimson {
        Color::rgb(0.72, 0.22, 0.28)
    } else {
        Color::rgb(0.45, 0.72, 0.38)
    };
    let trunk = Color::rgb(0.42, 0.28, 0.16);
    let sky = if crimson {
        Color::rgb(0.35, 0.18, 0.28)
    } else {
        Color::rgb(0.22, 0.28, 0.48)
    };
    panel()
        .style(Style {
            background: Some(MENU_PANEL_BORDER),
            corner_radius: Some(2.0),
            ..Style::default()
        })
        .layout(LayoutSpec {
            width: Size::Px(48.0),
            height: Size::Px(48.0),
            padding: spark_widget::Insets::all(1.5),
            flex_shrink: 0.0,
            ..LayoutSpec::default()
        })
        .child(
            panel()
                .style(Style {
                    background: Some(sky),
                    corner_radius: Some(1.0),
                    ..Style::default()
                })
                .layout(LayoutSpec {
                    width: Size::Fill,
                    height: Size::Fill,
                    padding: spark_widget::Insets {
                        top: 6.0,
                        left: 10.0,
                        right: 10.0,
                        bottom: 4.0,
                    },
                    gap: 2.0,
                    align: Align::Center,
                    ..LayoutSpec::vertical()
                })
                .child(
                    panel()
                        .style(Style {
                            background: Some(canopy),
                            corner_radius: Some(2.0),
                            ..Style::default()
                        })
                        .layout(LayoutSpec {
                            width: Size::Px(22.0),
                            height: Size::Px(16.0),
                            ..LayoutSpec::default()
                        }),
                )
                .child(
                    panel()
                        .style(Style {
                            background: Some(trunk),
                            corner_radius: Some(0.0),
                            ..Style::default()
                        })
                        .layout(LayoutSpec {
                            width: Size::Px(6.0),
                            height: Size::Px(14.0),
                            ..LayoutSpec::default()
                        }),
                ),
        )
}

fn heart_icon() -> WidgetBuilder {
    image_widget()
        .image(
            UiImage::new(asset_heart()).with_preferred_size(Vec2::new(16.0, 16.0)),
        )
        .layout(LayoutSpec {
            width: Size::Px(16.0),
            height: Size::Px(16.0),
            flex_shrink: 0.0,
            ..LayoutSpec::default()
        })
}

fn mana_icon() -> WidgetBuilder {
    image_widget()
        .image(UiImage::new(asset_mana()).with_preferred_size(Vec2::new(14.0, 14.0)))
        .layout(LayoutSpec {
            width: Size::Px(14.0),
            height: Size::Px(14.0),
            flex_shrink: 0.0,
            ..LayoutSpec::default()
        })
}

fn stat_chip(icon: WidgetBuilder, text: String, fg: Color) -> WidgetBuilder {
    row()
        .layout(LayoutSpec {
            gap: 4.0,
            align: Align::Center,
            flex_shrink: 0.0,
            ..LayoutSpec::horizontal()
        })
        .child(icon)
        .child(
            label_widget()
                .text(text)
                .style(Style {
                    foreground: Some(fg),
                    font_size: Some(14.0),
                    ..Style::default()
                }),
        )
}

/// 角色列表一行。
pub fn character_row(ch: &SessionCharacter, index: usize, _selected: bool) -> WidgetBuilder {
    let play = UiCommand::Custom(CMD_CHAR_PLAY_BASE + index as u64);

    let portrait_col = column()
        .layout(LayoutSpec {
            gap: 4.0,
            align: Align::Center,
            flex_shrink: 0.0,
            ..LayoutSpec::vertical()
        })
        .child(portrait_box(52.0, 70.0))
        .child(
            row()
                .layout(LayoutSpec {
                    gap: 2.0,
                    align: Align::Center,
                    justify: Justify::Center,
                    ..LayoutSpec::horizontal()
                })
                .child(icon_btn("▶", play.clone()))
                .child(icon_btn("★", UiCommand::Custom(CMD_CHAR_FAV)))
                .child(icon_btn("☁", UiCommand::Custom(CMD_CHAR_CLOUD)))
                .child(icon_btn("📁", UiCommand::Custom(CMD_CHAR_FAV))),
        );

    let mut mid = column()
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Fill,
            gap: 6.0,
            flex_grow: 1.0,
            justify: Justify::Center,
            ..LayoutSpec::vertical()
        })
        .child(
            label_widget()
                .text(ch.name.clone())
                .style(Style {
                    foreground: Some(MENU_TEXT),
                    font_size: Some(22.0),
                    ..Style::default()
                }),
        );

    if let Some(sum) = ch.summary.as_ref() {
        mid = mid.child(
            row()
                .layout(LayoutSpec {
                    width: Size::Fill,
                    align: Align::Center,
                    justify: Justify::SpaceBetween,
                    ..LayoutSpec::horizontal()
                })
                .child(stat_chip(
                    heart_icon(),
                    format!("{}生命", sum.max_life),
                    Color::rgb(0.95, 0.45, 0.45),
                ))
                .child(stat_chip(
                    mana_icon(),
                    format!("{}魔力", sum.max_mana),
                    Color::rgb(0.45, 0.72, 1.0),
                ))
                .child(
                    label_widget()
                        .text(sum.difficulty_label().to_string())
                        .style(Style {
                            foreground: Some(mode_color(sum.difficulty)),
                            font_size: Some(14.0),
                            ..Style::default()
                        }),
                )
                .child(
                    label_widget()
                        .text(sum.playtime_hms())
                        .style(Style {
                            foreground: Some(MENU_TEXT),
                            font_size: Some(14.0),
                            ..Style::default()
                        }),
                ),
        );
    } else {
        mid = mid.child(
            label_widget()
                .text("无法读取存档摘要")
                .style(Style {
                    foreground: Some(Color::rgb(0.75, 0.55, 0.45)),
                    font_size: Some(13.0),
                    ..Style::default()
                }),
        );
    }

    let body = row()
        .layout(LayoutSpec {
            width: Size::Fill,
            gap: 14.0,
            align: Align::Start,
            padding: spark_widget::Insets::symmetric(6.0, 8.0),
            ..LayoutSpec::horizontal()
        })
        .child(portrait_col)
        .child(mid)
        .child(
            column()
                .layout(LayoutSpec {
                    height: Size::Fill,
                    justify: Justify::End,
                    flex_shrink: 0.0,
                    ..LayoutSpec::vertical()
                })
                .child(icon_btn("🗑", UiCommand::Custom(CMD_CHAR_DELETE))),
        );

    column()
        .key(format!("char-{index}"))
        .layout(LayoutSpec {
            width: Size::Fill,
            ..LayoutSpec::vertical()
        })
        .child(
            panel()
                .on_click(play)
                .style(Style {
                    background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
                    corner_radius: Some(0.0),
                    ..Style::default()
                })
                .layout(LayoutSpec {
                    width: Size::Fill,
                    height: Size::Px(108.0),
                    ..LayoutSpec::default()
                })
                .child(body),
        )
        .child(row_divider())
}

/// 世界列表一行（独立描边卡片）。
pub fn world_row(w: &SessionWorld, index: usize, _selected: bool) -> WidgetBuilder {
    let play = UiCommand::Custom(CMD_WORLD_PLAY_BASE + index as u64);
    let crimson = w.summary.as_ref().is_some_and(|s| s.crimson);
    let favorite = w.summary.as_ref().is_some_and(|s| s.favorite);

    let mut info = column()
        .layout(LayoutSpec {
            width: Size::Fill,
            gap: 4.0,
            flex_grow: 1.0,
            ..LayoutSpec::vertical()
        })
        .child(
            row()
                .layout(LayoutSpec {
                    width: Size::Fill,
                    align: Align::Center,
                    justify: Justify::SpaceBetween,
                    ..LayoutSpec::horizontal()
                })
                .child(
                    label_widget()
                        .text(w.name.clone())
                        .style(Style {
                            foreground: Some(MENU_NAME),
                            font_size: Some(20.0),
                            ..Style::default()
                        }),
                )
                .child(
                    label_widget()
                        .text(if favorite { "⚑" } else { "" })
                        .style(Style {
                            foreground: Some(Color::rgb(0.35, 0.95, 0.40)),
                            font_size: Some(16.0),
                            ..Style::default()
                        }),
                ),
        );

    if let Some(sum) = w.summary.as_ref() {
        info = info.child(
            row()
                .layout(LayoutSpec {
                    width: Size::Fill,
                    align: Align::Center,
                    justify: Justify::SpaceBetween,
                    ..LayoutSpec::horizontal()
                })
                .child(
                    label_widget()
                        .text(sum.game_mode_label().to_string())
                        .style(Style {
                            foreground: Some(world_mode_color(sum.game_mode)),
                            font_size: Some(14.0),
                            ..Style::default()
                        }),
                )
                .child(
                    label_widget()
                        .text(sum.size_label().to_string())
                        .style(Style {
                            foreground: Some(MENU_TEXT),
                            font_size: Some(14.0),
                            ..Style::default()
                        }),
                )
                .child(
                    label_widget()
                        .text(sum.created_label())
                        .style(Style {
                            foreground: Some(MENU_TEXT),
                            font_size: Some(14.0),
                            ..Style::default()
                        }),
                ),
        );
    } else {
        info = info.child(
            label_widget()
                .text("无法读取世界摘要")
                .style(Style {
                    foreground: Some(Color::rgb(0.75, 0.55, 0.45)),
                    font_size: Some(13.0),
                    ..Style::default()
                }),
        );
    }

    info = info.child(
        row()
            .layout(LayoutSpec {
                width: Size::Fill,
                align: Align::Center,
                justify: Justify::SpaceBetween,
                margin: spark_widget::Insets {
                    top: 2.0,
                    ..spark_widget::Insets::default()
                },
                ..LayoutSpec::horizontal()
            })
            .child(
                row()
                    .layout(LayoutSpec {
                        gap: 4.0,
                        align: Align::Center,
                        ..LayoutSpec::horizontal()
                    })
                    .child(icon_btn("▶", play.clone()))
                    .child(icon_btn("★", UiCommand::Custom(CMD_CHAR_FAV)))
                    .child(icon_btn("📁", UiCommand::Custom(CMD_CHAR_FAV)))
                    .child(icon_btn("☁", UiCommand::Custom(CMD_CHAR_CLOUD)))
                    .child(icon_btn("🗑", UiCommand::Custom(CMD_CHAR_DELETE))),
            )
            .child(icon_btn("🔒", UiCommand::Custom(CMD_CHAR_CLOUD))),
    );

    let body = row()
        .on_click(play)
        .layout(LayoutSpec {
            width: Size::Fill,
            gap: 12.0,
            align: Align::Start,
            ..LayoutSpec::horizontal()
        })
        .child(world_icon(crimson))
        .child(info);

    // 卡片外再包一层，给列表 gap。
    column()
        .key(format!("world-{index}"))
        .layout(LayoutSpec {
            width: Size::Fill,
            margin: spark_widget::Insets {
                bottom: 10.0,
                ..spark_widget::Insets::default()
            },
            ..LayoutSpec::vertical()
        })
        .child(bordered_card(&format!("world-card-{index}"), body))
}

/// 从 `TerrariaState` 构建角色行。
pub fn character_row_from_state(state: &crate::resources::TerrariaState, index: usize) -> WidgetBuilder {
    let ch = &state.session.characters[index];
    let selected = state.session.selected_character == Some(index);
    character_row(ch, index, selected)
}

/// 从 `TerrariaState` 构建世界行。
pub fn world_row_from_state(state: &crate::resources::TerrariaState, index: usize) -> WidgetBuilder {
    let w = &state.session.worlds[index];
    let selected = state.session.selected_world == Some(index);
    world_row(w, index, selected)
}
