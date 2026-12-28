//! 角色 / 世界创建表单与列表重命名条（全部文案走安装本地化）。

use spark_types::Color;
use spark_widget::{
    Align, Justify, LayoutSpec, Size, Style, UiCommand, WidgetBuilder, column, label_widget, row,
};

use crate::resources::{Screen, TerrariaState};
use crate::session::SaveKind;

use super::components::{
    ACT_BACK, ACT_CHAR_OPT, ACT_CREATE_CONFIRM, ACT_RENAME_CANCEL, ACT_RENAME_CONFIRM,
    ACT_WORLD_OPT, chrome_btn_sized,
};

fn loc(state: &TerrariaState, key: &str, _fallback: &str) -> String {
    let lang = crate::text::GameLang::from_tag(&state.content_assets.locale.language);
    crate::text::text(lang, key).to_string()
}

fn label_style(fg: Color, size: f32) -> Style {
    Style {
        foreground: Some(fg),
        font_size: Some(size),
        ..Style::default()
    }
}

fn option_row(
    state: &TerrariaState,
    label_key: &str,
    label_fb: &str,
    value: String,
    cmd: UiCommand,
) -> WidgetBuilder {
    let lbl = loc(state, label_key, label_fb);
    row()
        .layout(LayoutSpec {
            width: Size::Px(680.0),
            gap: 16.0,
            align: Align::Center,
            justify: Justify::Center,
            ..LayoutSpec::horizontal()
        })
        .child(
            label_widget()
                .text(format!("{lbl}: {value}"))
                .style(label_style(Color::rgb(0.92, 0.95, 1.0), 20.0)),
        )
        .child(chrome_btn_sized("< >", cmd, 96.0, 42.0))
}

fn form_shell(
    state: &TerrariaState,
    key: &str,
    title_key: &str,
    title_fb: &str,
    body: Vec<WidgetBuilder>,
    confirm_cmd: UiCommand,
) -> WidgetBuilder {
    let title = loc(state, title_key, title_fb);
    let confirm_lbl = loc(state, "UI.Create", "Create");
    let back = loc(state, "UI.Back", "Back");
    let mut col = column()
        .key(key)
        .style(Style {
            background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
            ..Style::default()
        })
        .layout(LayoutSpec {
            width: Size::Fill,
            height: Size::Fill,
            align: Align::Center,
            justify: Justify::Center,
            gap: 14.0,
            ..LayoutSpec::vertical()
        })
        .child(
            label_widget()
                .text(title)
                .style(label_style(Color::rgb(1.0, 0.92, 0.45), 30.0)),
        );
    for w in body {
        col = col.child(w);
    }
    col.child(
        row()
            .layout(LayoutSpec {
                gap: 18.0,
                align: Align::Center,
                justify: Justify::Center,
                ..LayoutSpec::horizontal()
            })
            .child(
                chrome_btn_sized(&confirm_lbl, confirm_cmd, 240.0, 50.0)
                    .key(format!("{key}-confirm")),
            )
            .child(
                chrome_btn_sized(&back, UiCommand::action(ACT_BACK), 240.0, 50.0)
                    .key(format!("{key}-back")),
            ),
    )
}

/// 角色创建真实表单：名字、难度、发型、肤色、配色。
pub fn build_character_create(state: &TerrariaState) -> WidgetBuilder {
    let s = &state.session;
    let name_hint = loc(
        state,
        "UI.CreatePlayerNameHint",
        "Type name (letters, digits, space; Backspace)",
    );
    let name_val = if s.name_draft.is_empty() {
        loc(state, "UI.NameEmptyPlaceholder", "New Player")
    } else {
        s.name_draft.clone()
    };
    let name_row = column()
        .layout(LayoutSpec {
            gap: 4.0,
            align: Align::Center,
            ..LayoutSpec::vertical()
        })
        .child(label_widget().text(name_hint).style(label_style(
            Color::rgb(0.72, 0.80, 0.92),
            17.0,
        )))
        .child(
            label_widget()
                .text(format!("> {name_val} <"))
                .style(label_style(Color::rgb(1.0, 1.0, 1.0), 26.0)),
        );
    let diff_keys = ["UI.Normal", "UI.Mediumcore", "UI.Hardcore", "UI.Creative"];
    let diff_fb = ["Classic", "Mediumcore", "Hardcore", "Journey"];
    let di = (s.char_difficulty as usize).min(3);
    let hair = format!("{}", s.char_hair + 1);
    let skin = format!("{}", s.char_skin + 1);
    let colors = format!("{}", s.char_colors + 1);
    let body = vec![
        name_row,
        option_row(
            state,
            "UI.Difficulty",
            "Difficulty",
            loc(state, diff_keys[di], diff_fb[di]),
            UiCommand::action_with(ACT_CHAR_OPT, 0),
        ),
        option_row(
            state,
            "UI.Hair",
            "Hair",
            hair,
            UiCommand::action_with(ACT_CHAR_OPT, 1),
        ),
        option_row(
            state,
            "UI.Skin",
            "Skin",
            skin,
            UiCommand::action_with(ACT_CHAR_OPT, 2),
        ),
        option_row(
            state,
            "UI.Colors",
            "Colors",
            colors,
            UiCommand::action_with(ACT_CHAR_OPT, 3),
        ),
    ];
    form_shell(
        state,
        "character-create",
        "UI.CreatePlayer",
        "Create Player",
        body,
        UiCommand::action(ACT_CREATE_CONFIRM),
    )
}

/// 世界创建真实表单：名字、种子、尺寸、难度、腐化/猩红。
pub fn build_world_create(state: &TerrariaState) -> WidgetBuilder {
    let s = &state.session;
    let name_hint = loc(
        state,
        "UI.CreateWorldNameHint",
        "Type world name (Tab switches to seed)",
    );
    let name_val = if s.name_draft.is_empty() {
        loc(state, "UI.NameEmptyPlaceholder", "New World")
    } else {
        s.name_draft.clone()
    };
    let seed_val = if s.seed_draft.trim().is_empty() {
        loc(state, "UI.SeedRandom", "Random")
    } else {
        s.seed_draft.clone()
    };
    let name_mark = if s.edit_seed { "  " } else { "> " };
    let seed_mark = if s.edit_seed { "> " } else { "  " };
    let fields = row()
        .layout(LayoutSpec {
            gap: 28.0,
            align: Align::Center,
            justify: Justify::Center,
            ..LayoutSpec::horizontal()
        })
        .child(
            column()
                .layout(LayoutSpec {
                    gap: 4.0,
                    align: Align::Center,
                    ..LayoutSpec::vertical()
                })
                .child(label_widget().text(name_hint).style(label_style(
                    Color::rgb(0.72, 0.80, 0.92),
                    16.0,
                )))
                .child(
                    label_widget()
                        .text(format!("{name_mark}{name_val}"))
                        .style(label_style(Color::rgb(1.0, 1.0, 1.0), 24.0)),
                ),
        )
        .child(
            column()
                .layout(LayoutSpec {
                    gap: 4.0,
                    align: Align::Center,
                    ..LayoutSpec::vertical()
                })
                .child(
                    label_widget()
                        .text(loc(state, "UI.Seed", "Seed"))
                        .style(label_style(Color::rgb(0.72, 0.80, 0.92), 16.0)),
                )
                .child(
                    label_widget()
                        .text(format!("{seed_mark}{seed_val}"))
                        .style(label_style(Color::rgb(1.0, 1.0, 1.0), 24.0)),
                ),
        );
    let size_lbl = match s.world_size {
        1 => loc(state, "UI.SizeMedium", "Medium"),
        2 => loc(state, "UI.SizeLarge", "Large"),
        _ => loc(state, "UI.SizeSmall", "Small"),
    };
    let mode_keys = ["UI.Normal", "UI.Expert", "UI.Master", "UI.Creative"];
    let mode_fb = ["Classic", "Expert", "Master", "Journey"];
    let mi = (s.world_mode as usize).min(3);
    let evil = if s.world_crimson {
        loc(state, "UI.Crimson", "Crimson")
    } else {
        loc(state, "UI.Corruption", "Corruption")
    };
    let body = vec![
        fields,
        option_row(
            state,
            "UI.WorldSize",
            "Size",
            size_lbl,
            UiCommand::action_with(ACT_WORLD_OPT, 0),
        ),
        option_row(
            state,
            "UI.Difficulty",
            "Difficulty",
            loc(state, mode_keys[mi], mode_fb[mi]),
            UiCommand::action_with(ACT_WORLD_OPT, 1),
        ),
        option_row(
            state,
            "UI.Evil",
            "Evil",
            evil,
            UiCommand::action_with(ACT_WORLD_OPT, 2),
        ),
        option_row(
            state,
            "UI.Seed",
            "Seed",
            loc(state, "UI.SeedCardinal", "Enter with Tab"),
            UiCommand::action_with(ACT_WORLD_OPT, 3),
        ),
    ];
    form_shell(
        state,
        "world-create",
        "UI.CreateWorld",
        "Create World",
        body,
        UiCommand::action(ACT_CREATE_CONFIRM),
    )
}

/// 列表重命名条：仅当 `rename_target` 指向当前界面时显示。
pub fn rename_bar(state: &TerrariaState, kind: SaveKind) -> Option<WidgetBuilder> {
    let (target_kind, _) = state.session.rename_target?;
    if target_kind != kind {
        return None;
    }
    let prompt = loc(state, "UI.RenamePrompt", "New name");
    let ok = loc(state, "UI.RenameConfirm", "Confirm");
    let cancel = loc(state, "UI.RenameCancel", "Cancel");
    let row_w = row();
    Some(
        row_w
            .key("rename-bar")
            .layout(LayoutSpec {
                width: Size::Fill,
                gap: 12.0,
                align: Align::Center,
                justify: Justify::Center,
                ..LayoutSpec::horizontal()
            })
            .child(
                label_widget()
                    .text(format!("{prompt}: {}", state.session.name_draft))
                    .style(label_style(Color::rgb(1.0, 0.95, 0.55), 20.0)),
            )
            .child(chrome_btn_sized(&ok, UiCommand::action(ACT_RENAME_CONFIRM), 150.0, 42.0))
            .child(chrome_btn_sized(&cancel, UiCommand::action(ACT_RENAME_CANCEL), 150.0, 42.0)),
    )
}

/// 屏幕统一入口：避免业务侧再引用旧占位名。
pub fn is_create_screen(screen: Screen) -> bool {
    matches!(screen, Screen::CharacterCreate | Screen::WorldCreate)
}