//! 用 Spark [`EcsHost2d`] 启动 Terraria。
//!
//! 本模块不实现主循环、窗口泵或 GPU 提交。只注册资源、仿真系统与绘制回退。

use spark_ecs::{Schedule, World};
use spark_engine::{AppExit, EcsHost2d, FrameSnapshot};
use spark_input::Key;
use spark_renderer::{DrawList, FrameCtx};

use tr_assets::content_boot::ContentAssets;

use crate::resources::{Screen, TerrariaState};

/// 组装 Spark 2D ECS 宿主。
pub fn build_host(assets: ContentAssets) -> EcsHost2d {
    let mut world = World::new();
    let mut state = TerrariaState::new();
    state.content_assets = assets;
    world.resources.insert(state);
    world.resources.insert(AppExit::default());

    let mut schedule = Schedule::new();
    schedule.add_fn("terraria_update", terraria_update);

    EcsHost2d::new(world, schedule).with_draw_fallback(terraria_draw)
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
        Screen::Title => state.ui_title(frame.input),
        Screen::CharacterSelect => state.ui_character_select(frame.input),
        Screen::CharacterCreate => state.ui_character_create(frame.input),
        Screen::WorldSelect => state.ui_world_select(frame.input),
        Screen::WorldCreate => state.ui_world_create(frame.input),
        Screen::Playing => state.update_playing(&frame),
        Screen::Pause => {
            if frame.input.key_pressed(Key::Escape) {
                state.ui.screen = Screen::Playing;
            }
            state.ui_pause(frame.input);
        }
    }

    if state.ui.exit {
        if let Some(exit) = world.resources.get_mut::<AppExit>() {
            exit.request();
        }
    }
    world.resources.insert(state);
}

fn terraria_draw(world: &mut World, draw: &mut DrawList) {
    let Some(mut state) = world.resources.remove::<TerrariaState>() else {
        return;
    };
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
    world.resources.insert(state);
}
