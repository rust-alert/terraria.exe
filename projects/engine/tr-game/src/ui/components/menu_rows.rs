//! 选角 / 选世界列表行（对齐原版选单卡片布局）。

use spark_asset::AssetId;
use spark_types::{Color, Rect, Vec2};
use spark_widget::{
    Align, Justify, Layout, LayoutSpec, Size, Style, UiCommand, UiImage, WidgetBuilder,
    button_widget, column, image_widget, label_widget, panel, row,
};

use crate::session::{SessionCharacter, SessionWorld};
use crate::ui::hud_textures::{
    asset_btn_cloud_off, asset_btn_delete, asset_btn_fav_off, asset_btn_fav_on, asset_btn_play,
    asset_btn_rename, asset_heart, asset_mana, asset_player_avatar, asset_player_background,
    asset_world_icon,
};
use tr_assets::InstallLocale;

use super::chrome::{MENU_NAME, MENU_TEXT, bordered_card};
use super::cmds::{
    ACT_CHAR_CLOUD, ACT_CHAR_DELETE, ACT_CHAR_FAV, ACT_CHAR_PLAY, ACT_CHAR_RENAME, ACT_CHAR_SELECT,
    ACT_WORLD_CLOUD, ACT_WORLD_DELETE, ACT_WORLD_FAV, ACT_WORLD_PLAY, ACT_WORLD_RENAME,
    ACT_WORLD_SELECT,
};

fn loc<'a>(locale: &'a InstallLocale, key: &str, fallback: &'a str) -> &'a str {
    locale.get_or(key, fallback)
}

fn format0(template: &str, arg0: &str) -> String {
    if template.contains("{0}") {
        template.replacen("{0}", arg0, 1)
    } else {
        format!("{template} {arg0}")
    }
}

/// 安装 UI 贴图按钮（`ButtonPlay` / `ButtonDelete` 等），禁止用字符冒充。
pub fn tex_icon_btn(asset: AssetId, cmd: UiCommand) -> WidgetBuilder {
    // 命中区略大于常见 22–30px 图标，便于点按。
    let hit = 30.0;
    let icon = 24.0;
    button_widget()
        .image(UiImage::new(asset).with_preferred_size(Vec2::new(icon, icon)))
        .on_click(cmd)
        .stop_click_propagation(true)
        .style(Style {
            background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
            corner_radius: Some(0.0),
            ..Style::default()
        })
        .layout(LayoutSpec {
            width: Size::Px(hit),
            height: Size::Px(hit),
            flex_shrink: 0.0,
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

/// 原版 `UICharacter.DrawSelf`：`Images/UI/PlayerBackground`（59×58）底板 +
/// 该角色 `.plr` 外观合成的真实站立帧（帧 0，40×56）居中叠放。
fn portrait_background(index: usize) -> WidgetBuilder {
    let back = crate::ui::transparent_image()
        .image(UiImage::new(asset_player_background()).with_preferred_size(Vec2::new(59.0, 58.0)))
        .layout(LayoutSpec {
            kind: Layout::Absolute,
            width: Size::Px(59.0),
            height: Size::Px(58.0),
            ..LayoutSpec::default()
        });
    let avatar = crate::ui::transparent_image()
        .image(
            UiImage::new(asset_player_avatar(index))
                .with_uv(Rect::new(0.0, 0.0, 1.0 / 6.0, 1.0))
                // 原版 `UICharacter.DrawSelf` 以 `characterScale = 1.5f` 绘制 40×56 原生帧
                // （调用处 `new UICharacter(..., hasBackPanel: false, 1.5f)`），
                // `GetPlayerPosition` 以面板中心 29.5×29 对齐角色中心。
                .with_preferred_size(Vec2::new(60.0, 84.0)),
        )
        .layout(LayoutSpec {
            kind: Layout::Absolute,
            width: Size::Px(60.0),
            height: Size::Px(84.0),
            offset_x: -0.5,
            offset_y: -13.0,
            ..LayoutSpec::default()
        });
    panel()
        .layout(LayoutSpec {
            kind: Layout::Absolute,
            width: Size::Px(59.0),
            height: Size::Px(58.0),
            flex_shrink: 0.0,
            ..LayoutSpec::default()
        })
        .child(back)
        .child(avatar)
}

/// 原版 `AWorldListItem.GetIconElement` 直接显示 `IconCrimson` / `IconCorruption`
/// 原生 60×58 贴图，不额外套自造白框。
fn world_icon(crimson: bool) -> WidgetBuilder {
    crate::ui::transparent_image()
        .image(
            UiImage::new(asset_world_icon(crimson)).with_preferred_size(Vec2::new(60.0, 58.0)),
        )
        .layout(LayoutSpec {
            width: Size::Px(60.0),
            height: Size::Px(58.0),
            flex_shrink: 0.0,
            ..LayoutSpec::default()
        })
}

fn heart_icon() -> WidgetBuilder {
    crate::ui::transparent_image()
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
    crate::ui::transparent_image()
        .image(UiImage::new(asset_mana()).with_preferred_size(Vec2::new(14.0, 14.0)))
        .layout(LayoutSpec {
            width: Size::Px(14.0),
            height: Size::Px(14.0),
            flex_shrink: 0.0,
            ..LayoutSpec::default()
        })
}

fn chip_style() -> Style {
    Style {
        background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
        border_color: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
        border_width: Some(0.0),
        ..Style::default()
    }
}

/// 原版列表行信息条容器：背景由 `vanilla_panels` 用 `InnerPanelBackground` 三段拉伸绘制。
fn inner_chip(key: String, width: Size, justify: Justify, inner: WidgetBuilder) -> WidgetBuilder {
    let fill = matches!(width, Size::Fill);
    row()
        .key(key)
        .style(chip_style())
        .layout(LayoutSpec {
            width,
            height: Size::Px(27.0),
            padding: spark_widget::Insets {
                left: 8.0,
                right: 8.0,
                ..spark_widget::Insets::default()
            },
            align: Align::Center,
            justify,
            gap: 4.0,
            flex_grow: if fill { 1.0 } else { 0.0 },
            flex_shrink: 1.0,
            ..LayoutSpec::horizontal()
        })
        .child(inner)
}

fn divider_line(key: String) -> WidgetBuilder {
    panel()
        .key(key)
        .style(chip_style())
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Px(4.0),
            flex_shrink: 0.0,
            ..LayoutSpec::vertical()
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
pub fn character_row(
    ch: &SessionCharacter,
    index: usize,
    selected: bool,
    locale: &InstallLocale,
) -> WidgetBuilder {
    let select = UiCommand::action_with(ACT_CHAR_SELECT, index as u64);
    let play = UiCommand::action_with(ACT_CHAR_PLAY, index as u64);

    let portrait_col = column()
        .layout(LayoutSpec {
            gap: 4.0,
            align: Align::Center,
            flex_shrink: 0.0,
            ..LayoutSpec::vertical()
        })
        .child(portrait_background(index))
        .child(
            row()
                .layout(LayoutSpec {
                    gap: 2.0,
                    align: Align::Center,
                    justify: Justify::Center,
                    ..LayoutSpec::horizontal()
                })
                .child(tex_icon_btn(asset_btn_play(), play))
                .child(tex_icon_btn(asset_btn_fav_off(), UiCommand::action(ACT_CHAR_FAV)))
                .child(tex_icon_btn(
                    asset_btn_cloud_off(),
                    UiCommand::action(ACT_CHAR_CLOUD),
                ))
                .child(tex_icon_btn(
                    asset_btn_rename(),
                    UiCommand::action(ACT_CHAR_RENAME),
                )),
        );

    let mut mid = column()
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Fill,
            gap: 4.0,
            flex_grow: 1.0,
            ..LayoutSpec::vertical()
        })
        .child(
            label_widget()
                .text(ch.name.clone())
                .style(Style {
                    foreground: Some(if selected {
                        Color::rgb(1.0, 0.92, 0.35)
                    } else {
                        MENU_TEXT
                    }),
                    font_size: Some(22.0),
                    ..Style::default()
                }),
        )
        // 原版 `UICharacterListItem.DrawSelf`：名字下方 `Divider`，
        // 随后四条 `InnerPanelBackground`（生命 200 / 魔力 140 / 难度 140 / 游玩时长余宽）。
        .child(divider_line(format!("char-divider-{index}")));

    if let Some(sum) = ch.summary.as_ref() {
        let diff = match sum.difficulty_locale_key() {
            Some(k) => loc(locale, k, sum.difficulty_fallback()).to_string(),
            None => sum.difficulty_fallback().to_string(),
        };
        mid = mid.child(
            row()
                .layout(LayoutSpec {
                    width: Size::Fill,
                    align: Align::Center,
                    justify: Justify::Start,
                    gap: 5.0,
                    ..LayoutSpec::horizontal()
                })
                .child(inner_chip(
                    format!("char-chip-{index}-0"),
                    Size::Px(200.0),
                    Justify::Start,
                    stat_chip(
                        heart_icon(),
                        format!("{}", sum.max_life),
                        Color::rgb(0.95, 0.45, 0.45),
                    ),
                ))
                .child(inner_chip(
                    format!("char-chip-{index}-1"),
                    Size::Px(140.0),
                    Justify::Start,
                    stat_chip(
                        mana_icon(),
                        format!("{}", sum.max_mana),
                        Color::rgb(0.45, 0.72, 1.0),
                    ),
                ))
                .child(inner_chip(
                    format!("char-chip-{index}-2"),
                    Size::Px(140.0),
                    Justify::Center,
                    label_widget()
                        .text(diff)
                        .style(Style {
                            foreground: Some(mode_color(sum.difficulty)),
                            font_size: Some(14.0),
                            ..Style::default()
                        }),
                ))
                .child(inner_chip(
                    format!("char-chip-{index}-3"),
                    Size::Fill,
                    Justify::Center,
                    label_widget()
                        .text(sum.playtime_hms())
                        .style(Style {
                            foreground: Some(MENU_TEXT),
                            font_size: Some(14.0),
                            ..Style::default()
                        }),
                )),
        );
    } else {
        mid = mid.child(
            label_widget()
                .text(loc(
                    locale,
                    "UI.LoadErrorCharacter",
                    "Unable to read character",
                ))
                .style(Style {
                    foreground: Some(Color::rgb(0.75, 0.55, 0.45)),
                    font_size: Some(13.0),
                    ..Style::default()
                }),
        );
    }

    let body = row()
        .on_click(select)
        .layout(LayoutSpec {
            width: Size::Fill,
            gap: 14.0,
            align: Align::Start,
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
                .child(tex_icon_btn(
                    asset_btn_delete(),
                    UiCommand::action(ACT_CHAR_DELETE),
                )),
        );

    column()
        .key(format!("char-{index}"))
        .layout(LayoutSpec {
            width: Size::Fill,
            margin: spark_widget::Insets {
                bottom: 10.0,
                ..spark_widget::Insets::default()
            },
            ..LayoutSpec::vertical()
        })
        .child(bordered_card(&format!("char-card-{index}"), body))
}

/// 世界列表一行（独立描边卡片）。
pub fn world_row(
    w: &SessionWorld,
    index: usize,
    selected: bool,
    locale: &InstallLocale,
) -> WidgetBuilder {
    let select = UiCommand::action_with(ACT_WORLD_SELECT, index as u64);
    let play = UiCommand::action_with(ACT_WORLD_PLAY, index as u64);
    let crimson = w.summary.as_ref().is_some_and(|s| s.crimson);
    let favorite = w.summary.as_ref().is_some_and(|s| s.favorite);

    let portrait_col = column()
        .layout(LayoutSpec {
            gap: 4.0,
            align: Align::Center,
            flex_shrink: 0.0,
            ..LayoutSpec::vertical()
        })
        .child(world_icon(crimson))
        .child(
            row()
                .layout(LayoutSpec {
                    gap: 2.0,
                    align: Align::Center,
                    justify: Justify::Center,
                    ..LayoutSpec::horizontal()
                })
                .child(tex_icon_btn(asset_btn_play(), play))
                .child(tex_icon_btn(
                    if favorite {
                        asset_btn_fav_on()
                    } else {
                        asset_btn_fav_off()
                    },
                    UiCommand::action(ACT_WORLD_FAV),
                ))
                .child(tex_icon_btn(
                    asset_btn_cloud_off(),
                    UiCommand::action(ACT_WORLD_CLOUD),
                ))
                .child(tex_icon_btn(
                    asset_btn_rename(),
                    UiCommand::action(ACT_WORLD_RENAME),
                ))
                .child(tex_icon_btn(
                    asset_btn_delete(),
                    UiCommand::action(ACT_WORLD_DELETE),
                )),
        );

    let mut info = column()
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Fill,
            gap: 4.0,
            flex_grow: 1.0,
            ..LayoutSpec::vertical()
        })
        .child(
            row()
                .layout(LayoutSpec {
                    width: Size::Fill,
                    align: Align::Center,
                    justify: Justify::Start,
                    gap: 10.0,
                    ..LayoutSpec::horizontal()
                })
                .child(
                    label_widget()
                        .text(w.name.clone())
                        .style(Style {
                            foreground: Some(if selected {
                                Color::rgb(1.0, 0.92, 0.35)
                            } else {
                                MENU_NAME
                            }),
                            font_size: Some(20.0),
                            ..Style::default()
                        }),
                ),
        )
        // 原版 `UIWorldListItem.DrawSelf`：名字下方 `Divider`，
        // 随后三条 `InnerPanelBackground`（难度 100 / 大小 150+中文40 / 创建日期余宽）。
        .child(divider_line(format!("world-divider-{index}")));

    if let Some(sum) = w.summary.as_ref() {
        let mode = match sum.game_mode_locale_key() {
            Some(k) => loc(locale, k, sum.game_mode_fallback()).to_string(),
            None => sum.game_mode_fallback().to_string(),
        };
        let size_word = loc(locale, sum.size_locale_key(), sum.size_fallback());
        let size = format0(
            loc(locale, "UI.WorldSizeFormat", "{0} World"),
            size_word,
        );
        let created = match sum.created_ymd() {
            Some((y, m, d)) => format0(
                loc(locale, "UI.WorldCreatedFormat", "Created: {0}"),
                &format!("{y}/{m}/{d}"),
            ),
            None => format0(
                loc(locale, "UI.WorldCreatedFormat", "Created: {0}"),
                "?",
            ),
        };
        info = info.child(
            row()
                .layout(LayoutSpec {
                    width: Size::Fill,
                    align: Align::Center,
                    justify: Justify::Start,
                    gap: 5.0,
                    ..LayoutSpec::horizontal()
                })
                .child(inner_chip(
                    format!("world-chip-{index}-0"),
                    Size::Px(100.0),
                    Justify::Center,
                    label_widget()
                        .text(mode)
                        .style(Style {
                            foreground: Some(world_mode_color(sum.game_mode)),
                            font_size: Some(14.0),
                            ..Style::default()
                        }),
                ))
                .child(inner_chip(
                    format!("world-chip-{index}-1"),
                    Size::Px(190.0),
                    Justify::Center,
                    label_widget()
                        .text(size)
                        .style(Style {
                            foreground: Some(MENU_TEXT),
                            font_size: Some(14.0),
                            ..Style::default()
                        }),
                ))
                .child(inner_chip(
                    format!("world-chip-{index}-2"),
                    Size::Fill,
                    Justify::Center,
                    label_widget()
                        .text(created)
                        .style(Style {
                            foreground: Some(MENU_TEXT),
                            font_size: Some(14.0),
                            ..Style::default()
                        }),
                )),
        );
    } else {
        info = info.child(
            label_widget()
                .text(loc(
                    locale,
                    "UI.LoadErrorWorld",
                    "Unable to read world",
                ))
                .style(Style {
                    foreground: Some(Color::rgb(0.75, 0.55, 0.45)),
                    font_size: Some(13.0),
                    ..Style::default()
                }),
        );
    }

    let body = row()
        .on_click(select)
        .layout(LayoutSpec {
            width: Size::Fill,
            gap: 12.0,
            align: Align::Start,
            ..LayoutSpec::horizontal()
        })
        .child(portrait_col)
        .child(info);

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
    character_row(ch, index, selected, &state.content_assets.locale)
}

/// 从 `TerrariaState` 构建世界行。
pub fn world_row_from_state(state: &crate::resources::TerrariaState, index: usize) -> WidgetBuilder {
    let w = &state.session.worlds[index];
    let selected = state.session.selected_world == Some(index);
    world_row(w, index, selected, &state.content_assets.locale)
}
