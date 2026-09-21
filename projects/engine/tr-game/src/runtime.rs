//! Terraria 运行时宿主：只桥接 Spark `GameHost` 与 ECS 资源。
//!
//! 主循环、窗口泵、GPU 提交属于 Spark。这里不重新实现引擎。

use spark_ecs::World;
use spark_input::Key;
use spark_renderer::{DrawList, FrameCtx, GameHost};

use crate::resources::{Screen, TerrariaState};

/// 薄宿主：持有 ECS `World`，帧相位读写资源。
pub struct TerrariaRuntime {
    ecs: World,
}

impl TerrariaRuntime {
    pub fn new() -> Self {
        let mut ecs = World::new();
        ecs.resources.insert(TerrariaState::new());
        Self { ecs }
    }

    pub fn state(&self) -> &TerrariaState {
        self.ecs
            .resources
            .get::<TerrariaState>()
            .expect("TerrariaState")
    }

    pub fn state_mut(&mut self) -> &mut TerrariaState {
        self.ecs
            .resources
            .get_mut::<TerrariaState>()
            .expect("TerrariaState")
    }

    pub fn set_content_assets(&mut self, assets: tr_assets::content_boot::ContentAssets) {
        self.state_mut().content_assets = assets;
    }

    pub fn boot_demo(&mut self) {
        self.state_mut().boot_demo();
    }
}

impl GameHost for TerrariaRuntime {
    fn update(&mut self, frame: &FrameCtx<'_>) {
        let state = self.state_mut();
        state.view.screen_w = frame.screen_w;
        state.view.screen_h = frame.screen_h;
        state.view.mouse = frame.input.mouse_pos();
        if !matches!(state.ui.screen, Screen::Playing) && state.ui.toast_t > 0.0 {
            state.ui.toast_t = (state.ui.toast_t - frame.dt).max(0.0);
        }
        if !matches!(state.ui.screen, Screen::Playing | Screen::Pause) {
            state.ui.title_t += frame.dt;
        }
        match state.ui.screen {
            Screen::Title => state.ui_title(frame.input),
            Screen::CharacterSelect => state.ui_character_select(frame.input),
            Screen::CharacterCreate => state.ui_character_create(frame.input),
            Screen::WorldSelect => state.ui_world_select(frame.input),
            Screen::WorldCreate => state.ui_world_create(frame.input),
            Screen::Playing => state.update_playing(frame),
            Screen::Pause => {
                if frame.input.key_pressed(Key::Escape) {
                    state.ui.screen = Screen::Playing;
                }
                state.ui_pause(frame.input);
            }
        }
    }

    fn draw(&mut self, draw: &mut DrawList) {
        let state = self.state_mut();
        match state.ui.screen {
            Screen::Title => {
                state
                    .render
                    .title_chrome
                    .ensure(draw, &state.content_assets);
                state.paint_title(draw);
            }
            Screen::CharacterSelect => {
                state
                    .render
                    .title_chrome
                    .ensure(draw, &state.content_assets);
                state.paint_character_select(draw);
            }
            Screen::CharacterCreate => {
                state
                    .render
                    .title_chrome
                    .ensure(draw, &state.content_assets);
                state.paint_character_create(draw);
            }
            Screen::WorldSelect => {
                state
                    .render
                    .title_chrome
                    .ensure(draw, &state.content_assets);
                state.paint_world_select(draw);
            }
            Screen::WorldCreate => {
                state
                    .render
                    .title_chrome
                    .ensure(draw, &state.content_assets);
                state.paint_world_create(draw);
            }
            Screen::Playing => {
                state.render.icon_atlas.ensure(draw, &state.content_assets);
                state.render.hud_chrome.ensure(draw, &state.content_assets);
                state.render.tile_atlas.ensure(draw, &state.content_assets);
                state.render.sky_atlas.ensure(draw, &state.content_assets);
                state
                    .render
                    .tree_atlas
                    .ensure(draw, state.content_assets.install_root.as_deref());
                state
                    .render
                    .player_atlas
                    .ensure(draw, &state.content_assets);
                state.render.npc_atlas.ensure(draw, &state.content_assets);
                if let Some(root) = state.content_assets.install_root.as_ref() {
                    state.audio.sfx.ensure(root);
                }
                state.prepare_viewport_tiles(draw);
                draw.begin_world();
                state.draw_world(draw);
                draw.begin_hud();
                state.paint_hud(draw);
                if state.ui.debug_hud {
                    state.paint_boot_frames(draw);
                }
            }
            Screen::Pause => {
                state.render.icon_atlas.ensure(draw, &state.content_assets);
                state.render.hud_chrome.ensure(draw, &state.content_assets);
                state.render.tile_atlas.ensure(draw, &state.content_assets);
                state.render.sky_atlas.ensure(draw, &state.content_assets);
                state
                    .render
                    .tree_atlas
                    .ensure(draw, state.content_assets.install_root.as_deref());
                state
                    .render
                    .player_atlas
                    .ensure(draw, &state.content_assets);
                state.render.npc_atlas.ensure(draw, &state.content_assets);
                if let Some(root) = state.content_assets.install_root.as_ref() {
                    state.audio.sfx.ensure(root);
                }
                state.prepare_viewport_tiles(draw);
                draw.begin_world();
                state.draw_world(draw);
                draw.begin_hud();
                state.paint_pause(draw);
                if state.ui.debug_hud {
                    state.paint_boot_frames(draw);
                }
            }
        }
    }

    fn should_exit(&self) -> bool {
        self.state().ui.exit
    }
}
