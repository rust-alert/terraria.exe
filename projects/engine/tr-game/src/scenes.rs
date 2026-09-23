//! Terraria 场景 id 与 [`SceneManager`] 登记（逐步替代手写 [`Screen`] 状态机）。

use spark_ecs::World;
use spark_engine::{RustPhase, SceneRequests, SparkRuntime};

use crate::resources::{Screen, TerrariaState};

/// 菜单 / 流程场景 id（与 [`Screen`] 一一对应）。
pub mod id {
    /// 标题屏。
    pub const TITLE: &str = "title";
    /// 角色选择。
    pub const CHARACTER_SELECT: &str = "character_select";
    /// 角色创建。
    pub const CHARACTER_CREATE: &str = "character_create";
    /// 世界选择。
    pub const WORLD_SELECT: &str = "world_select";
    /// 世界创建。
    pub const WORLD_CREATE: &str = "world_create";
    /// 游戏中。
    pub const PLAYING: &str = "playing";
    /// 暂停菜单。
    pub const PAUSE: &str = "pause";
}

fn enter(world: &mut World, screen: Screen, scene_id: &'static str) {
    if let Some(mut state) = world.resources.get_mut::<TerrariaState>() {
        state.ui.screen = screen;
    }
    world.resources.insert(ActiveSceneId(scene_id.to_string()));
}

/// 内核确认的活动场景 id（enter 回调写入）。
#[derive(Debug, Clone, Default)]
pub struct ActiveSceneId(pub String);

/// 向运行时登记全部 Terraria 场景并请求初始标题屏。
pub fn register_terraria_scenes(runtime: &mut SparkRuntime) {
    runtime.scenes_mut().on_enter(id::TITLE, |w| enter(w, Screen::Title, id::TITLE));
    runtime
        .scenes_mut()
        .on_enter(id::CHARACTER_SELECT, |w| enter(w, Screen::CharacterSelect, id::CHARACTER_SELECT));
    runtime
        .scenes_mut()
        .on_enter(id::CHARACTER_CREATE, |w| enter(w, Screen::CharacterCreate, id::CHARACTER_CREATE));
    runtime
        .scenes_mut()
        .on_enter(id::WORLD_SELECT, |w| enter(w, Screen::WorldSelect, id::WORLD_SELECT));
    runtime
        .scenes_mut()
        .on_enter(id::WORLD_CREATE, |w| enter(w, Screen::WorldCreate, id::WORLD_CREATE));
    runtime.scenes_mut().on_enter(id::PLAYING, |w| enter(w, Screen::Playing, id::PLAYING));
    runtime.scenes_mut().on_enter(id::PAUSE, |w| enter(w, Screen::Pause, id::PAUSE));

    runtime.load_scene(id::TITLE);
    runtime.add_rust_system(RustPhase::PreUpdate, "terraria_scene_sync", sync_scene_from_screen);
}

/// UI 仍写 [`Screen`] 时，把差异同步为 [`SceneRequests`]（过渡期双写）。
fn sync_scene_from_screen(world: &mut World) {
    let Some(state) = world.resources.get::<TerrariaState>() else {
        return;
    };
    let target = screen_to_scene_id(state.ui.screen);
    let active = world.resources.get::<ActiveSceneId>().map(|a| a.0.as_str()).unwrap_or("");
    if active == target {
        return;
    }
    if let Some(req) = world.resources.get_mut::<SceneRequests>() {
        req.transition(target);
    }
}

/// [`Screen`] → 场景 id 字符串。
pub fn screen_to_scene_id(screen: Screen) -> &'static str {
    match screen {
        Screen::Title => id::TITLE,
        Screen::CharacterSelect => id::CHARACTER_SELECT,
        Screen::CharacterCreate => id::CHARACTER_CREATE,
        Screen::WorldSelect => id::WORLD_SELECT,
        Screen::WorldCreate => id::WORLD_CREATE,
        Screen::Playing => id::PLAYING,
        Screen::Pause => id::PAUSE,
    }
}
