//! Terraria retained UI：菜单走 `UiRuntime`，与玩法命令解耦。

mod components;
mod hud_textures;
mod hud_ui;
mod item_icon;
mod menus;

pub use components::{
    BagPanelSnap, MapPanelSnap, ShopPanelSnap, VitalsSnap, CRAFT_ROW_CAP, heart_rows_for,
    vitals_from_player,
};
pub use hud_ui::{PlayingHudSnap, PlayingHudUi};
pub use item_icon::ItemIconSnap;

use spark_types::Vec2;
use spark_input::{Input, Key, MouseBtn};
use spark_renderer::DrawList;
use spark_widget::{Insets, UiCommand, UiFrame, UiRuntime};

use crate::resources::{Screen, TerrariaState};

use menus::build_menu_scene;
use components::{
    CMD_BACK, CMD_CHAR_CLOUD, CMD_CHAR_DELETE, CMD_CHAR_FAV, CMD_CHAR_PLAY_BASE, CMD_NEW_CHARACTER,
    CMD_NEW_WORLD, CMD_PAUSE_QUIT, CMD_PAUSE_RESUME, CMD_TITLE_EXIT, CMD_TITLE_SINGLE, CMD_TITLE_STUB_BASE,
    CMD_WORLD_PLAY_BASE, ROOT_STUBS,
};

/// 菜单 retained 运行时（Playing 时清空 scene）。
pub struct GameUi {
    runtime: UiRuntime,
    dirty: bool,
    last_screen: Option<Screen>,
    /// 角色/世界列表与 toast 变化时强制 remount。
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
        h = h.wrapping_mul(31).wrapping_add(state.ui.toast_t.to_bits() as u64);
        for b in state.ui.toast.bytes() {
            h = h.wrapping_mul(31).wrapping_add(b as u64);
        }
        if let Some(v) = state.content_assets.install_version.as_deref() {
            for b in v.bytes() {
                h = h.wrapping_mul(31).wrapping_add(b as u64);
            }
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
        self.runtime.mount_scene(builder);
        // 菜单 remount 后把焦点落到第一个可聚焦按钮，便于键盘上下/Enter。
        if let Some(first) = spark_widget::collect_focusable(&self.runtime.tree).first().copied() {
            self.runtime.focus.request(first);
            for id in self.runtime.tree.ids() {
                if let Some(node) = self.runtime.tree.node_mut(id) {
                    node.state.focused = Some(id) == self.runtime.focus.focused;
                }
            }
        }
        self.last_screen = Some(screen);
        self.last_sig = Self::content_sig(state);
        self.dirty = false;
    }

    /// 菜单帧：remount → 输入 → 布局 → 消费命令。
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

    pub fn paint(&mut self, draw: &mut DrawList) {
        self.runtime.paint(draw);
    }

    /// 菜单绘制前灌入 Heart / Mana 等纹理解析（选角卡片图标）。
    pub fn paint_with_chrome(
        &mut self,
        draw: &mut DrawList,
        chrome: &crate::hud_chrome::HudChrome,
    ) {
        let mut textures = crate::ui::hud_textures::HudTextureResolver::new();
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
        self.runtime
            .set_texture_resolver(Box::new(textures));
        self.runtime.paint(draw);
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
            if input.key_pressed(Key::Enter) {
                if state.session.selected_world.is_some() {
                    state.start_game();
                } else {
                    state.set_toast("请先选择世界");
                }
            }
        }
        Screen::WorldCreate => {
            if input.key_pressed(Key::Escape) || input.key_pressed(Key::Enter) {
                state.session.clear_draft();
                state.ui.screen = Screen::WorldSelect;
            }
        }
        Screen::Pause => {
            if input.key_pressed(Key::Escape) {
                state.ui.screen = Screen::Playing;
            }
        }
        Screen::Playing => {}
    }
}

fn activate_single_player(state: &mut TerrariaState) {
    match state.session.refresh_characters() {
        Ok(()) => state.ui.screen = Screen::CharacterSelect,
        Err(e) => state.set_toast(e),
    }
}

fn apply_menu_command(state: &mut TerrariaState, cmd: UiCommand) {
    let UiCommand::Custom(id) = cmd else {
        return;
    };

    if id == CMD_TITLE_SINGLE {
        activate_single_player(state);
        return;
    }
    if id == CMD_TITLE_EXIT {
        state.ui.exit = true;
        return;
    }
    if (CMD_TITLE_STUB_BASE..CMD_TITLE_STUB_BASE + ROOT_STUBS.len() as u64).contains(&id) {
        let i = (id - CMD_TITLE_STUB_BASE) as usize;
        state.set_toast(ROOT_STUBS[i]);
        return;
    }
    if id == CMD_BACK {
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
    if id == CMD_NEW_CHARACTER {
        state.set_toast("新建角色尚未实现。请用 Terraria 创建");
        return;
    }
    if id == CMD_NEW_WORLD {
        state.set_toast("新建世界尚未实现。请用 Terraria 创建");
        return;
    }
    if id == CMD_PAUSE_RESUME {
        state.ui.screen = Screen::Playing;
        return;
    }
    if id == CMD_PAUSE_QUIT {
        state.clear_play_session();
        state.ui.screen = Screen::Title;
        return;
    }
    if id == CMD_CHAR_FAV || id == CMD_CHAR_CLOUD {
        state.set_toast("收藏 / 云存档尚未实装");
        return;
    }
    if id == CMD_CHAR_DELETE {
        state.set_toast("请在 Terraria 中删除角色");
        return;
    }
    if (CMD_CHAR_PLAY_BASE..CMD_CHAR_PLAY_BASE + 10_000).contains(&id) {
        let i = (id - CMD_CHAR_PLAY_BASE) as usize;
        if i < state.session.characters.len() {
            state.session.selected_character = Some(i);
            match state.session.refresh_worlds() {
                Ok(()) => {
                    state.session.selected_world = None;
                    state.ui.screen = Screen::WorldSelect;
                }
                Err(e) => state.set_toast(e),
            }
        }
        return;
    }
    if (CMD_WORLD_PLAY_BASE..CMD_WORLD_PLAY_BASE + 10_000).contains(&id) {
        let i = (id - CMD_WORLD_PLAY_BASE) as usize;
        if i < state.session.worlds.len() {
            state.session.selected_world = Some(i);
            state.start_game();
        }
    }
}
