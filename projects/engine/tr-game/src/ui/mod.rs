//! Terraria retained UI：菜单走 `UiRuntime`，与玩法命令解耦。

mod components;
mod hud_textures;
mod hud_ui;
pub(crate) mod item_icon;
mod menus;
mod vanilla_panels;

pub use components::{
    BagPanelSnap, ShopPanelSnap, VitalsSnap, CRAFT_ROW_CAP, heart_rows_for, vitals_from_player,
};
pub use hud_ui::{PlayingHudSnap, PlayingHudUi};
pub use item_icon::ItemIconSnap;

use spark_types::{Color, Vec2};
use spark_input::{Input, Key, MouseBtn};
use spark_renderer::UiRenderBatch;
use spark_widget::{Insets, Style, UiCommand, UiFrame, UiRuntime, WidgetBuilder, image_widget};

use crate::resources::{Screen, TerrariaState};

/// 透明底图片控件。spark-widget 的 Image 种类未覆盖背景，ackground: None 会回退主题
/// 	heme.colors.surface（不透明灰底），因此所有贴图节点都必须显式声明透明背景。
pub(crate) fn transparent_image() -> WidgetBuilder {
    image_widget().style(Style {
        background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
        ..Style::default()
    })
}

use menus::build_menu_scene;
use components::{
    ACT_BACK, ACT_CHAR_CLOUD, ACT_CHAR_DELETE, ACT_CHAR_FAV, ACT_CHAR_PLAY, ACT_CHAR_RENAME,
    ACT_CHAR_SELECT, ACT_NEW_CHARACTER, ACT_NEW_WORLD, ACT_TITLE_EXIT, ACT_TITLE_SINGLE, ACT_TITLE_STUBS, ACT_WORLD_CLOUD, ACT_WORLD_DELETE,
    ACT_WORLD_FAV, ACT_WORLD_PLAY, ACT_WORLD_RENAME, ACT_WORLD_SELECT, CMD_CHAR_CLOUD,
    CMD_CHAR_DELETE, CMD_CHAR_FAV, CMD_CHAR_PLAY_BASE, CMD_WORLD_PLAY_BASE, ROOT_STUB_KEYS,
};

/// 菜单 retained 运行时（Playing 时清空 scene）。
pub struct GameUi {
    runtime: UiRuntime,
    dirty: bool,
    last_screen: Option<Screen>,
    /// 角色/世界列表变化时强制 reconcile（尽量保留 WidgetId）。
    last_sig: u64,
}

impl Default for GameUi {
    fn default() -> Self {
        Self::new()
    }
}

// UiRuntime 内含非 Sync 的 trait 对象；帧循环单线程取出资源，与 `AudioKit` 同口径。
unsafe impl Send for GameUi {}
unsafe impl Sync for GameUi {}


impl GameUi {
    pub fn new() -> Self {
        Self {
            runtime: UiRuntime::new(),
            dirty: true,
            last_screen: None,
            last_sig: 0,
        }
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    fn content_sig(state: &TerrariaState) -> u64 {
        let mut h = 0u64;
        h ^= state.session.characters.len() as u64;
        h = h.wrapping_mul(31).wrapping_add(state.session.worlds.len() as u64);
        h = h.wrapping_mul(31).wrapping_add(state.session.selected_character.unwrap_or(usize::MAX) as u64);
        h = h.wrapping_mul(31).wrapping_add(state.session.selected_world.unwrap_or(usize::MAX) as u64);
        // toast / toast_t 由 `TitleChrome::paint_toast` 绘制，不进签名以免 remount。
        if let Some(v) = state.content_assets.install_version.as_deref() {
            for b in v.bytes() {
                h = h.wrapping_mul(31).wrapping_add(b as u64);
            }
        }
        // 语言标签变化时重挂标题文案。
        for b in state.content_assets.locale.language.bytes() {
            h = h.wrapping_mul(31).wrapping_add(b as u64);
        }
        h
    }

    fn needs_menu(screen: Screen) -> bool {
        !matches!(screen, Screen::Playing)
    }

    fn remount(&mut self, state: &TerrariaState) {
        let screen = state.ui.screen;
        let builder = if Self::needs_menu(screen) {
            build_menu_scene(state)
        } else {
            spark_widget::column().key("playing-empty")
        };
        self.runtime.reconcile_scene(builder);
        // 不在 remount 时强抢焦点：否则首项常驻金黄，且与指针 hover 抢视觉。
        // 键盘导航仍可在首次方向键 / Tab 时由 `spark-widget` 焦点系统接管。
        // `reconcile_scene` 会按 key 保留既有 hover / focus。
        self.last_screen = Some(screen);
        self.last_sig = Self::content_sig(state);
        self.dirty = false;
    }

    /// 菜单帧：必要时 reconcile → layout → 输入 → 再 layout → 消费命令。
    pub fn tick_menu(&mut self, state: &mut TerrariaState, input: &Input, dt: f32) {
        let screen = state.ui.screen;
        if !Self::needs_menu(screen) {
            return;
        }

        let sig = Self::content_sig(state);
        if self.dirty || self.last_screen != Some(screen) || self.last_sig != sig {
            self.remount(state);
        }

        // 与 `FrameCtx` 同为物理像素；`dpi_scale` 供固有尺寸 / 文本度量。
        let dpi = state.view.dpi_scale.max(0.01);
        let frame = UiFrame {
            dt,
            screen_size: Vec2::new(state.view.screen_w, state.view.screen_h),
            dpi_scale: dpi,
            ui_scale: 1.0,
            safe_area: Insets::default(),
            input,
        };

        self.runtime.begin_frame(&frame);
        // remount 后矩形为空：必须先 layout 再 hit-test，否则本帧 hover/点击全空。
        self.runtime.layout(&frame);
        self.runtime.dispatch_input(&frame);
        self.runtime.update(dt);
        self.runtime.layout(&frame);

        if input.mouse_pressed(MouseBtn::Left) {
            log_menu_pointer_hit(state, &self.runtime);
        }

        let cmds: Vec<UiCommand> = self.runtime.drain_commands().collect();
        for cmd in cmds {
            apply_menu_command(state, cmd);
            self.dirty = true;
        }

        // 键盘快捷键（与按钮并行）。
        apply_menu_keys(state, input);
        if self.dirty || self.last_screen != Some(state.ui.screen) {
            self.remount(state);
            let frame = UiFrame {
                dt,
                screen_size: Vec2::new(state.view.screen_w, state.view.screen_h),
                dpi_scale: dpi,
                ui_scale: 1.0,
                safe_area: Insets::default(),
                input,
            };
            self.runtime.layout(&frame);
        }

        self.runtime.end_frame();
    }

    /// 写入 [`UiRenderBatch`]（不经世界 `DrawList`）。
    pub fn paint_into(&mut self, batch: &mut UiRenderBatch) {
        self.runtime.paint_into(batch);
    }

    /// 菜单绘制前灌入 Heart / Mana 等纹理解析（选角卡片图标），写入 UI 批次。
    pub fn paint_with_chrome_into(
        &mut self,
        batch: &mut UiRenderBatch,
        chrome: &crate::hud_chrome::HudChrome,
        avatars: &crate::player::sprite::AvatarCache,
    ) {
        self.install_chrome_textures(chrome, avatars);
        vanilla_panels::paint_panels(&self.runtime.tree, chrome, batch);
        self.runtime.paint_into(batch);
    }

    fn install_chrome_textures(
        &mut self,
        chrome: &crate::hud_chrome::HudChrome,
        avatars: &crate::player::sprite::AvatarCache,
    ) {
        let mut textures = crate::ui::hud_textures::HudTextureResolver::new();
        for (index, tex, w, h) in avatars.iter() {
            textures.insert(
                crate::ui::hud_textures::asset_player_avatar(index),
                tex,
                spark_types::Vec2::new(w, h),
            );
        }
        if let Some(tex) = chrome.heart_tex() {
            textures.insert(
                crate::ui::hud_textures::asset_heart(),
                tex,
                spark_types::Vec2::new(22.0, 22.0),
            );
        }
        if let Some(tex) = chrome.mana_tex() {
            textures.insert(
                crate::ui::hud_textures::asset_mana(),
                tex,
                spark_types::Vec2::new(20.0, 20.0),
            );
        }
        for (asset, slot) in [
            (
                crate::ui::hud_textures::asset_btn_play(),
                chrome.btn_play(),
            ),
            (
                crate::ui::hud_textures::asset_btn_delete(),
                chrome.btn_delete(),
            ),
            (
                crate::ui::hud_textures::asset_btn_fav_off(),
                chrome.btn_favorite(false),
            ),
            (
                crate::ui::hud_textures::asset_btn_fav_on(),
                chrome.btn_favorite(true),
            ),
            (
                crate::ui::hud_textures::asset_btn_cloud_off(),
                chrome.btn_cloud(false),
            ),
            (
                crate::ui::hud_textures::asset_btn_cloud_on(),
                chrome.btn_cloud(true),
            ),
            (
                crate::ui::hud_textures::asset_btn_rename(),
                chrome.btn_rename(),
            ),
        ] {
            if let Some((tex, w, h)) = slot {
                textures.insert(asset, tex, spark_types::Vec2::new(w, h));
            }
        }
        if let Some(tex) = chrome.white_tex() {
            textures.insert(
                crate::ui::hud_textures::asset_white(),
                tex,
                spark_types::Vec2::new(4.0, 4.0),
            );
        }
        if let Some((tex, w, h)) = chrome.player_background_tex() {
            textures.insert(
                crate::ui::hud_textures::asset_player_background(),
                tex,
                spark_types::Vec2::new(w, h),
            );
        }
        if let Some((tex, w, h)) = chrome.world_icon_tex(true) {
            textures.insert(
                crate::ui::hud_textures::asset_world_icon(true),
                tex,
                spark_types::Vec2::new(w, h),
            );
        }
        if let Some((tex, w, h)) = chrome.world_icon_tex(false) {
            textures.insert(
                crate::ui::hud_textures::asset_world_icon(false),
                tex,
                spark_types::Vec2::new(w, h),
            );
        }
        self.runtime
            .set_texture_resolver(Box::new(textures));
    }
}

fn log_menu_pointer_hit(state: &TerrariaState, runtime: &UiRuntime) {
    let (mx, my) = state.view.mouse;
    let hit_key = runtime
        .state
        .hovered
        .and_then(|id| runtime.tree.node(id))
        .and_then(|n| n.key.as_deref())
        .unwrap_or("-");
    tracing::debug!(
        event = "tr.ui.menu_pointer_hit",
        screen = ?state.ui.screen,
        physical_w = state.view.screen_w,
        physical_h = state.view.screen_h,
        dpi_scale = state.view.dpi_scale,
        cursor_x = mx,
        cursor_y = my,
        hit_key,
        "menu left-click hit probe"
    );
}

fn apply_menu_keys(state: &mut TerrariaState, input: &Input) {
    match state.ui.screen {
        Screen::Title => {
            if input.key_pressed(Key::Enter) || input.key_pressed(Key::Space) {
                activate_single_player(state);
            }
        }
        Screen::CharacterSelect => {
            if input.key_pressed(Key::Escape) {
                state.ui.screen = Screen::Title;
            }
            if input.key_pressed(Key::Up) {
                nudge_character_selection(state, -1);
            }
            if input.key_pressed(Key::Down) {
                nudge_character_selection(state, 1);
            }
            if input.key_pressed(Key::Enter) || input.key_pressed(Key::Space) {
                if let Some(i) = state.session.selected_character {
                    play_character_at(state, i);
                } else if !state.session.characters.is_empty() {
                    highlight_character_at(state, 0);
                } else {
                    state.set_toast(loc_toast(state, "UI.SelectPlayer", "Select a player"));
                }
            }
        }
        Screen::CharacterCreate => {
            if input.key_pressed(Key::Escape) || input.key_pressed(Key::Enter) {
                state.session.clear_draft();
                state.ui.screen = Screen::CharacterSelect;
            }
        }
        Screen::WorldSelect => {
            if input.key_pressed(Key::Escape) {
                state.ui.screen = Screen::CharacterSelect;
            }
            if input.key_pressed(Key::Up) {
                nudge_world_selection(state, -1);
            }
            if input.key_pressed(Key::Down) {
                nudge_world_selection(state, 1);
            }
            if input.key_pressed(Key::Enter) || input.key_pressed(Key::Space) {
                if let Some(i) = state.session.selected_world {
                    play_world_at(state, i);
                } else if !state.session.worlds.is_empty() {
                    highlight_world_at(state, 0);
                } else {
                    state.set_toast(loc_toast(state, "UI.SelectWorld", "Select a world"));
                }
            }
        }
        Screen::WorldCreate => {
            if input.key_pressed(Key::Escape) || input.key_pressed(Key::Enter) {
                state.session.clear_draft();
                state.ui.screen = Screen::WorldSelect;
            }
        }
        Screen::Playing => {}
    }
}

fn loc_toast(state: &TerrariaState, key: &str, fallback: &str) -> String {
    state
        .content_assets
        .locale
        .get_or(key, fallback)
        .to_string()
}

fn highlight_character_at(state: &mut TerrariaState, index: usize) {
    if index >= state.session.characters.len() {
        return;
    }
    state.session.selected_character = Some(index);
}

fn play_character_at(state: &mut TerrariaState, index: usize) {
    if index >= state.session.characters.len() {
        return;
    }
    state.session.selected_character = Some(index);
    match state.session.refresh_worlds() {
        Ok(()) => {
            state.session.selected_world = None;
            state.ui.screen = Screen::WorldSelect;
        }
        Err(e) => state.set_toast(e),
    }
}

fn highlight_world_at(state: &mut TerrariaState, index: usize) {
    if index >= state.session.worlds.len() {
        return;
    }
    state.session.selected_world = Some(index);
}

fn play_world_at(state: &mut TerrariaState, index: usize) {
    if index >= state.session.worlds.len() {
        return;
    }
    state.session.selected_world = Some(index);
    state.start_game();
}

fn nudge_character_selection(state: &mut TerrariaState, delta: i32) {
    let n = state.session.characters.len();
    if n == 0 {
        return;
    }
    let cur = state.session.selected_character.unwrap_or(0) as i32;
    let next = (cur + delta).rem_euclid(n as i32) as usize;
    highlight_character_at(state, next);
}

fn nudge_world_selection(state: &mut TerrariaState, delta: i32) {
    let n = state.session.worlds.len();
    if n == 0 {
        return;
    }
    let cur = state.session.selected_world.unwrap_or(0) as i32;
    let next = (cur + delta).rem_euclid(n as i32) as usize;
    highlight_world_at(state, next);
}

fn activate_single_player(state: &mut TerrariaState) {
    match state.session.refresh_characters() {
        Ok(()) => {
            if state.session.selected_character.is_none() && !state.session.characters.is_empty() {
                state.session.selected_character = Some(0);
            }
            state.ui.screen = Screen::CharacterSelect;
        }
        Err(e) => state.set_toast(e),
    }
}

fn apply_menu_command(state: &mut TerrariaState, cmd: UiCommand) {
    match cmd {
        UiCommand::Action { name, payload } => apply_menu_action(state, &name, payload),
        UiCommand::Custom(id) => apply_menu_custom(state, id),
        _ => {}
    }
}

fn apply_menu_action(state: &mut TerrariaState, name: &str, payload: Option<u64>) {
    if name == ACT_TITLE_SINGLE {
        activate_single_player(state);
        return;
    }
    if name == ACT_TITLE_EXIT {
        state.ui.exit = true;
        return;
    }
    if let Some(i) = ACT_TITLE_STUBS.iter().position(|&a| a == name) {
        let lang = crate::text::GameLang::from_tag(&state.content_assets.locale.language);
        state.set_toast(crate::text::text(lang, ROOT_STUB_KEYS[i]).to_string());
        return;
    }
    if name == ACT_BACK {
        match state.ui.screen {
            Screen::CharacterSelect => state.ui.screen = Screen::Title,
            Screen::CharacterCreate => {
                state.session.clear_draft();
                state.ui.screen = Screen::CharacterSelect;
            }
            Screen::WorldSelect => state.ui.screen = Screen::CharacterSelect,
            Screen::WorldCreate => {
                state.session.clear_draft();
                state.ui.screen = Screen::WorldSelect;
            }
            _ => {}
        }
        return;
    }
    if name == ACT_NEW_CHARACTER {
        state.ui.screen = Screen::CharacterCreate;
        return;
    }
    if name == ACT_NEW_WORLD {
        state.ui.screen = Screen::WorldCreate;
        return;
    }
    if name == ACT_CHAR_FAV
        || name == ACT_CHAR_CLOUD
        || name == ACT_CHAR_RENAME
        || name == ACT_WORLD_FAV
        || name == ACT_WORLD_CLOUD
        || name == ACT_WORLD_RENAME
    {
        state.set_toast(loc_toast(
            state,
            "UI.FeatureNotImplemented",
            "Favorite / cloud save is not implemented yet",
        ));
        return;
    }
    if name == ACT_CHAR_DELETE {
        state.set_toast(loc_toast(
            state,
            "UI.DeletePlayerHint",
            "Delete characters in Terraria",
        ));
        return;
    }
    if name == ACT_WORLD_DELETE {
        state.set_toast(loc_toast(
            state,
            "UI.DeleteWorldHint",
            "Delete worlds in Terraria",
        ));
        return;
    }
    if name == ACT_CHAR_SELECT {
        if let Some(i) = payload {
            highlight_character_at(state, i as usize);
        }
        return;
    }
    if name == ACT_CHAR_PLAY {
        if let Some(i) = payload {
            play_character_at(state, i as usize);
        }
        return;
    }
    if name == ACT_WORLD_SELECT {
        if let Some(i) = payload {
            highlight_world_at(state, i as usize);
        }
        return;
    }
    if name == ACT_WORLD_PLAY {
        if let Some(i) = payload {
            play_world_at(state, i as usize);
        }
    }
}

fn apply_menu_custom(state: &mut TerrariaState, id: u64) {
    // 兼容旧 Custom 数值路径。
    if id == CMD_CHAR_FAV || id == CMD_CHAR_CLOUD {
        state.set_toast(loc_toast(
            state,
            "UI.FeatureNotImplemented",
            "Favorite / cloud save is not implemented yet",
        ));
        return;
    }
    if id == CMD_CHAR_DELETE {
        state.set_toast(loc_toast(
            state,
            "UI.DeletePlayerHint",
            "Delete characters in Terraria",
        ));
        return;
    }
    if (CMD_CHAR_PLAY_BASE..CMD_CHAR_PLAY_BASE + 10_000).contains(&id) {
        play_character_at(state, (id - CMD_CHAR_PLAY_BASE) as usize);
        return;
    }
    if (CMD_WORLD_PLAY_BASE..CMD_WORLD_PLAY_BASE + 10_000).contains(&id) {
        play_world_at(state, (id - CMD_WORLD_PLAY_BASE) as usize);
    }
}
