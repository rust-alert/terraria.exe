#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""删掉 TerrariaApp：拆成 ECS 资源 + 薄 TerrariaRuntime。"""

from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GAME = ROOT / "projects" / "engine" / "tr-game" / "src"


RESOURCES_RS = r'''//! Terraria 运行时资源（进 `spark_ecs::World::resources`）。
//!
//! 宿主是 [`crate::runtime::TerrariaRuntime`]。这里只有游戏状态，没有主循环。

use spark_audio::AudioBus;

use tr_assets::content_boot::ContentAssets;
use tr_world::{HouseSlot, World};

use crate::enemy::Enemy;
use crate::fx::{DamageFloater, DustParticle};
use crate::hud_chrome::HudChrome;
use crate::icons::IconAtlas;
use crate::npc::{NpcAtlas, TownNpc};
use crate::player::{ItemStack, Player, PlayerAtlas};
use crate::proof::ProofGpu;
use crate::render::sky::SkyAtlas;
use crate::render::trees::TreeAtlas;
use crate::session::GameSession;
use crate::sfx::SfxBank;
use crate::tiles::TileAtlas;
use crate::title_chrome::TitleChrome;
use crate::weapon::Projectile;

/// 菜单 / 暂停流。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Title,
    CharacterSelect,
    CharacterCreate,
    WorldSelect,
    WorldCreate,
    Playing,
    Pause,
}

/// 界面流与进程级开关。
pub struct UiFlow {
    pub screen: Screen,
    pub exit: bool,
    pub toast: String,
    pub toast_t: f32,
    pub title_t: f32,
    pub demo: bool,
    pub demo_t: f32,
    pub demo_phase: u8,
    pub status_acc: f32,
    pub debug_hud: bool,
}

impl Default for UiFlow {
    fn default() -> Self {
        Self {
            screen: Screen::Title,
            exit: false,
            toast: String::new(),
            toast_t: 0.0,
            title_t: 0.0,
            demo: false,
            demo_t: 0.0,
            demo_phase: 0,
            status_acc: 0.0,
            debug_hud: false,
        }
    }
}

/// 窗口与指针。
pub struct ViewMetrics {
    pub screen_w: f32,
    pub screen_h: f32,
    pub mouse: (f32, f32),
}

impl Default for ViewMetrics {
    fn default() -> Self {
        Self {
            screen_w: 1280.0,
            screen_h: 720.0,
            mouse: (0.0, 0.0),
        }
    }
}

/// 世界相机（像素）。
pub struct Camera {
    pub x: f32,
    pub y: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self { x: 0.0, y: 0.0 }
    }
}

/// 进行中的世界与角色权威状态。
pub struct PlayBoard {
    pub world: Option<World>,
    pub player: Option<Player>,
    pub enemies: Vec<Enemy>,
    pub town_npcs: Vec<TownNpc>,
    pub houses: Vec<HouseSlot>,
    pub house_flash_t: f32,
    pub house_query_tiles: Vec<(i32, i32)>,
    pub house_query_ok: bool,
    pub day_t: f32,
    pub survived_night: bool,
    pub night_warned: bool,
    pub craft_open: bool,
    pub bag_open: bool,
    pub shop_open: bool,
    pub map_open: bool,
    pub chest_open: Option<(i32, i32)>,
    pub projectiles: Vec<Projectile>,
    pub damage_fx: Vec<DamageFloater>,
    pub dust_fx: Vec<DustParticle>,
    pub cursor_stack: Option<ItemStack>,
}

impl Default for PlayBoard {
    fn default() -> Self {
        Self {
            world: None,
            player: None,
            enemies: Vec::new(),
            town_npcs: Vec::new(),
            houses: Vec::new(),
            house_flash_t: 0.0,
            house_query_tiles: Vec::new(),
            house_query_ok: false,
            day_t: 40.0,
            survived_night: false,
            night_warned: false,
            craft_open: false,
            bag_open: false,
            shop_open: false,
            map_open: false,
            chest_open: None,
            projectiles: Vec::new(),
            damage_fx: Vec::new(),
            dust_fx: Vec::new(),
            cursor_stack: None,
        }
    }
}

/// GPU / 图集侧（仍由游戏决定画什么；上传走 Spark DrawList）。
pub struct RenderKit {
    pub icon_atlas: IconAtlas,
    pub hud_chrome: HudChrome,
    pub title_chrome: TitleChrome,
    pub tile_atlas: TileAtlas,
    pub sky_atlas: SkyAtlas,
    pub tree_atlas: TreeAtlas,
    pub player_atlas: PlayerAtlas,
    pub npc_atlas: NpcAtlas,
    pub proof_gpu: ProofGpu,
}

impl Default for RenderKit {
    fn default() -> Self {
        Self {
            icon_atlas: IconAtlas::new(),
            hud_chrome: HudChrome::new(),
            title_chrome: TitleChrome::new(),
            tile_atlas: TileAtlas::new(),
            sky_atlas: SkyAtlas::new(),
            tree_atlas: TreeAtlas::new(),
            player_atlas: PlayerAtlas::new(),
            npc_atlas: NpcAtlas::new(),
            proof_gpu: ProofGpu::new(),
        }
    }
}

/// 音频。
pub struct AudioKit {
    pub audio: AudioBus,
    pub sfx: SfxBank,
}

impl Default for AudioKit {
    fn default() -> Self {
        Self {
            audio: AudioBus::try_open(),
            sfx: SfxBank::new(),
        }
    }
}

/// 聚合资源：本帧系统可整体取出，避免资源表多重借用。
///
/// 字段已按职责分组。宿主不得再把这些塞回自己的 struct。
pub struct TerrariaState {
    pub ui: UiFlow,
    pub view: ViewMetrics,
    pub camera: Camera,
    pub play: PlayBoard,
    pub render: RenderKit,
    pub audio: AudioKit,
    pub session: GameSession,
    pub content_assets: ContentAssets,
}

impl TerrariaState {
    pub fn new() -> Self {
        Self {
            ui: UiFlow::default(),
            view: ViewMetrics::default(),
            camera: Camera::default(),
            play: PlayBoard::default(),
            render: RenderKit::default(),
            audio: AudioKit::default(),
            session: GameSession::default(),
            content_assets: ContentAssets::empty(),
        }
    }

    pub fn set_toast(&mut self, msg: impl Into<String>) {
        self.ui.toast = msg.into();
        self.ui.toast_t = 4.5;
    }
}
'''

RUNTIME_RS = r'''//! Terraria 运行时宿主：只桥接 Spark `GameHost` 与 ECS 资源。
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
'''

# self.FIELD -> self.GROUP.FIELD (order matters: longer names first)
FIELD_MAP = [
    ("house_query_tiles", "play.house_query_tiles"),
    ("house_query_ok", "play.house_query_ok"),
    ("house_flash_t", "play.house_flash_t"),
    ("survived_night", "play.survived_night"),
    ("night_warned", "play.night_warned"),
    ("content_assets", "content_assets"),
    ("player_atlas", "render.player_atlas"),
    ("title_chrome", "render.title_chrome"),
    ("hud_chrome", "render.hud_chrome"),
    ("icon_atlas", "render.icon_atlas"),
    ("tile_atlas", "render.tile_atlas"),
    ("tree_atlas", "render.tree_atlas"),
    ("npc_atlas", "render.npc_atlas"),
    ("sky_atlas", "render.sky_atlas"),
    ("proof_gpu", "render.proof_gpu"),
    ("cursor_stack", "play.cursor_stack"),
    ("projectiles", "play.projectiles"),
    ("chest_open", "play.chest_open"),
    ("craft_open", "play.craft_open"),
    ("shop_open", "play.shop_open"),
    ("bag_open", "play.bag_open"),
    ("map_open", "play.map_open"),
    ("town_npcs", "play.town_npcs"),
    ("damage_fx", "play.damage_fx"),
    ("dust_fx", "play.dust_fx"),
    ("demo_phase", "ui.demo_phase"),
    ("status_acc", "ui.status_acc"),
    ("debug_hud", "ui.debug_hud"),
    ("screen_w", "view.screen_w"),
    ("screen_h", "view.screen_h"),
    ("title_t", "ui.title_t"),
    ("toast_t", "ui.toast_t"),
    ("demo_t", "ui.demo_t"),
    ("enemies", "play.enemies"),
    ("houses", "play.houses"),
    ("day_t", "play.day_t"),
    ("player", "play.player"),
    ("world", "play.world"),
    ("cam_x", "camera.x"),
    ("cam_y", "camera.y"),
    ("mouse", "view.mouse"),
    ("toast", "ui.toast"),
    ("screen", "ui.screen"),
    ("audio", "audio.audio"),
    ("sfx", "audio.sfx"),
    ("demo", "ui.demo"),
    ("exit", "ui.exit"),
    ("session", "session"),
]


def rewrite_self_fields(text: str) -> str:
    for old, new in FIELD_MAP:
        text = re.sub(rf"\bself\.{old}\b", f"self.{new}", text)
    return text


def strip_god_struct_and_host(app_text: str) -> str:
    """Keep TerrariaState methods that lived on TerrariaApp (non-GameHost)."""
    # Remove imports that move to resources/runtime
    # Replace whole file body for methods: from `impl TerrariaApp` start_game etc.
    # Easier: extract method impls between `impl TerrariaApp {` after new() and before `impl GameHost`

    # Find first impl TerrariaApp
    m = re.search(r"impl TerrariaApp \{", app_text)
    if not m:
        raise SystemExit("no impl TerrariaApp")
    # Find GameHost impl and cut it
    g = re.search(r"\nimpl GameHost for TerrariaApp \{", app_text)
    methods = app_text[m.end() :]
    if g:
        methods = app_text[m.end() : g.start()]
    # methods starts after `{` of impl - includes new() and fields usage
    # Drop `pub fn new` through closing of new - state construction is in resources
    methods = re.sub(
        r"^\s*pub fn new\(\) -> Self \{.*?\n    \}\n\n",
        "",
        methods,
        count=1,
        flags=re.S,
    )
    # Close brace at end of methods may remain
    methods = methods.rstrip()
    if methods.endswith("}"):
        methods = methods[:-1].rstrip() + "\n"

    methods = rewrite_self_fields(methods)
    methods = methods.replace("Screen::", "crate::resources::Screen::")
    # Screen is used as Screen:: - already pub use

    out = '''//! 会话级状态方法（资源上的行为，不是引擎宿主）。

use tr_content::queries::{BlockQueries, ItemQueries};

use spark_renderer::DrawList;
use tr_types::ItemId;

use crate::enemy::spawn_surface_slimes;
use crate::npc::{TownNpc, spawn_guide};
use crate::player::Player;
use crate::resources::{Screen, TerrariaState};
use tr_world::view_extent;

impl TerrariaState {
'''
    out += methods
    if not out.rstrip().endswith("}"):
        out += "}\n"
    else:
        # methods already included closing from original? we stripped one
        out += "}\n"
    return out


def patch_file(path: Path) -> None:
    text = path.read_text(encoding="utf-8")
    orig = text
    text = text.replace("TerrariaApp", "TerrariaState")
    text = text.replace(
        "use crate::app::{Screen, TerrariaState};",
        "use crate::resources::{Screen, TerrariaState};",
    )
    text = text.replace(
        "use crate::app::TerrariaState;",
        "use crate::resources::TerrariaState;",
    )
    text = text.replace(
        "use crate::app::{Screen, TerrariaApp};",
        "use crate::resources::{Screen, TerrariaState};",
    )
    text = text.replace("use crate::app::TerrariaApp;", "use crate::resources::TerrariaState;")
    text = rewrite_self_fields(text)
    if text != orig:
        path.write_text(text, encoding="utf-8")
        print("patch", path.relative_to(ROOT))


def main() -> None:
    app_path = GAME / "app.rs"
    app_text = app_path.read_text(encoding="utf-8")

    (GAME / "resources.rs").write_text(RESOURCES_RS, encoding="utf-8")
    print("write resources.rs")
    (GAME / "runtime.rs").write_text(RUNTIME_RS, encoding="utf-8")
    print("write runtime.rs")

    state_rs = strip_god_struct_and_host(app_text)
    # Fix duplicate closing / Screen path
    state_rs = state_rs.replace("crate::resources::Screen::", "Screen::")
    (GAME / "state.rs").write_text(state_rs, encoding="utf-8")
    print("write state.rs")
    app_path.unlink()
    print("delete app.rs")

    # Patch other files
    for p in GAME.rglob("*.rs"):
        if p.name in ("resources.rs", "runtime.rs", "state.rs"):
            continue
        patch_file(p)

    # lib.rs mods
    lib = (GAME / "lib.rs").read_text(encoding="utf-8")
    lib = lib.replace("mod app;\n", "mod resources;\nmod runtime;\nmod state;\n")
    lib = lib.replace(
        "use crate::app::TerrariaState;",
        "use crate::runtime::TerrariaRuntime;",
    )
    lib = lib.replace(
        "use crate::app::TerrariaApp;",
        "use crate::runtime::TerrariaRuntime;",
    )
    lib = lib.replace("TerrariaApp::new()", "TerrariaRuntime::new()")
    lib = lib.replace("TerrariaState::new()", "TerrariaRuntime::new()")
    lib = lib.replace(
        "let mut host = TerrariaRuntime::new();\n    host.content_assets = assets;",
        "let mut host = TerrariaRuntime::new();\n    host.set_content_assets(assets);",
    )
    (GAME / "lib.rs").write_text(lib, encoding="utf-8")
    print("patch lib.rs")

    # Cargo spark-ecs
    cargo = (ROOT / "projects/engine/tr-game/Cargo.toml").read_text(encoding="utf-8")
    if "spark-ecs" not in cargo:
        cargo = cargo.replace(
            "spark-core = { workspace = true }\n",
            "spark-core = { workspace = true }\nspark-ecs = { workspace = true }\n",
        )
        (ROOT / "projects/engine/tr-game/Cargo.toml").write_text(cargo, encoding="utf-8")
        print("patch Cargo.toml")

    print("done")


if __name__ == "__main__":
    main()
