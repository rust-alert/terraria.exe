//! Terraria 插件：只向 Spark [`SparkApp`] 登记系统和绘制。
//!
//! 不实现 `GameHost`，不持有主循环。

use spark_ecs::World;
use spark_engine::{AppExit, FrameSnapshot, SparkApp, SparkPlugin};
use spark_renderer::{DrawList, FrameCtx};

use crate::resources::{Screen, TerrariaState};

/// Terraria 玩法与绘制登记。资源由调用方在 `build` 前写入。
pub struct TerrariaPlugin;

impl SparkPlugin for TerrariaPlugin {
    fn build(&self, app: &mut SparkApp) {
        app.add_system("terraria_update", terraria_update);
        app.add_render_fn("terraria_draw", terraria_draw);
    }
}

fn terraria_update(world: &mut World) {
    let Some(snap) = world.resources.get::<FrameSnapshot>().cloned() else {
        return;
    };
    let Some(mut state) = world.resources.remove::<TerrariaState>() else {
        return;
    };

    let frame = FrameCtx {
        input: &snap.input,
        dt: snap.dt,
        screen_w: snap.screen_w,
        screen_h: snap.screen_h,
        timing: Default::default(),
    };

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
        Screen::Title
        | Screen::CharacterSelect
        | Screen::CharacterCreate
        | Screen::WorldSelect
        | Screen::WorldCreate
        | Screen::Pause => {
            let mut game_ui = std::mem::take(&mut state.game_ui);
            game_ui.tick_menu(&mut state, frame.input, frame.dt);
            state.game_ui = game_ui;
        }
        Screen::Playing => {
            state.update_playing(&frame);
            let toast = state.ui.toast.clone();
            let toast_t = state.ui.toast_t;
            let sw = state.view.screen_w;
            let sh = state.view.screen_h;
            let mut hud_ui = std::mem::take(&mut state.hud_ui);
            hud_ui.sync(sw, sh, &toast, toast_t);
            hud_ui.tick(frame.input, frame.dt, sw, sh);
            state.hud_ui = hud_ui;
        }
    }

    if state.ui.exit {
        if let Some(exit) = world.resources.get_mut::<AppExit>() {
            exit.request();
        }
    }
    world.resources.insert(state);
}

fn terraria_draw(world: &mut World, _frame: &spark_engine::RenderFrame2d, draw: &mut DrawList) {
    let Some(mut state) = world.resources.remove::<TerrariaState>() else {
        return;
    };
    match state.ui.screen {
        Screen::Title
        | Screen::CharacterSelect
        | Screen::CharacterCreate
        | Screen::WorldSelect
        | Screen::WorldCreate => {
            state
                .render
                .title_chrome
                .ensure(draw, &state.content_assets);
            state.paint_menu_screen(draw);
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
            let mut hud_ui = std::mem::take(&mut state.hud_ui);
            hud_ui.paint(draw);
            state.hud_ui = hud_ui;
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
            state.paint_menu_screen(draw);
            if state.ui.debug_hud {
                state.paint_boot_frames(draw);
            }
        }
    }
    world.resources.insert(state);
}
