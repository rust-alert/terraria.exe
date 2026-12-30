//! Terraria 运行时资源（进 `spark_ecs::World::resources`）。
//!
//! 宿主是 Spark [`spark_engine::SparkRuntime`]。这里只有游戏状态，没有主循环。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use spark_audio::AudioBus;
use spark_renderer::{DrawList, TextureId};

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
use crate::ui::{GameUi, PlayingHudUi};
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
    /// 默认关闭；只有显式设置 `TR_DEV_STATUS=1` 才周期性写调试状态。
    pub status_enabled: bool,
    /// 按会话隔离的状态文件路径；未启用时为 `None`。
    pub status_path: Option<PathBuf>,
    pub debug_hud: bool,
}

static STATUS_SEQ: AtomicU64 = AtomicU64::new(0);

pub(crate) fn session_status_path(dir: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = STATUS_SEQ.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(
        "terraria_status_{}_{}_{}.txt",
        std::process::id(),
        nanos,
        seq
    ))
}

pub(crate) fn dev_status_path() -> PathBuf {
    if let Some(path) = std::env::var_os("TR_DEV_STATUS_PATH") {
        if !path.is_empty() {
            return PathBuf::from(path);
        }
    }
    let dir = std::env::temp_dir()
        .join("TerrariaRewrite")
        .join("dev-status");
    session_status_path(&dir)
}

impl UiFlow {
    /// 默认不启用调试状态文件；环境变量显式开启时分配独立会话路径。
    fn from_env() -> Self {
        let mut ui = Self::default();
        let enabled = std::env::var("TR_DEV_STATUS")
            .map(|v| matches!(v.as_str(), "1" | "true" | "TRUE" | "True"))
            .unwrap_or(false);
        if enabled {
            ui.status_enabled = true;
            ui.status_path = Some(dev_status_path());
        }
        ui
    }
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
            status_enabled: false,
            status_path: None,
            debug_hud: false,
        }
    }
}

/// 窗口与指针（物理像素，与 `FrameCtx` / surface 一致）。
pub struct ViewMetrics {
    pub screen_w: f32,
    pub screen_h: f32,
    /// 窗口 `scale_factor`（诊断与逻辑换算；布局仍用物理像素）。
    pub dpi_scale: f32,
    pub mouse: (f32, f32),
}

impl Default for ViewMetrics {
    fn default() -> Self {
        Self {
            screen_w: 1280.0,
            screen_h: 720.0,
            dpi_scale: 1.0,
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
    /// 当前正式存档路径（.wld / .plr），仅从现有存档进入时存在。
    pub world_path: Option<PathBuf>,
    pub character_path: Option<PathBuf>,
    /// 当前世界的原版属性（正式保存时回写更新后的时间）。
    pub world_props: Option<tr_world::WldProperties>,
    /// 降级读取原因；非空时所有保存入口（自动保存、主动退出、Drop）一律拒绝写回。
    pub world_write_protected: Option<String>,
    /// 自动保存计时（秒）。
    pub autosave_t: f32,
    pub enemies: Vec<Enemy>,
    pub town_npcs: Vec<TownNpc>,
    pub houses: Vec<HouseSlot>,
    pub day_t: f32,
    /// 原版 `TileDrawing._treeWindCounter`：按风速推进的树冠相位。
    pub tree_wind_counter: f32,
    /// 原版 `LiquidRenderer._frameState`（0..16，按风速推进动态水帧）。
    pub liquid_frame_state: f32,
    /// 原版 `LiquidRenderer._waterfallFrameState`（0..16，0.5 帧/秒）。
    pub liquid_waterfall_state: f32,
    pub survived_night: bool,
    pub night_warned: bool,
    pub craft_open: bool,
    /// 原版 `Main.focusRecipe`：制作列表居中配方在 `availableRecipe` 中的下标。
    pub craft_focus: usize,
    pub bag_open: bool,
    pub shop_open: bool,
    pub chest_open: Option<(i32, i32)>,
    pub projectiles: Vec<Projectile>,
    pub damage_fx: Vec<DamageFloater>,
    pub dust_fx: Vec<DustParticle>,
    pub cursor_stack: Option<ItemStack>,
    /// 战斗掉落掷骰状态（随会话推进，原版 `Main.rand` 的本地对应物）。
    pub loot_rng: crate::loot::LootRng,
    /// 自然刷怪 60 Hz tick 累加器。
    pub spawn_acc: f32,
}

impl Default for PlayBoard {
    fn default() -> Self {
        Self {
            world: None,
            player: None,
            world_path: None,
            character_path: None,
            world_props: None,
            world_write_protected: None,
            autosave_t: 0.0,
            enemies: Vec::new(),
            town_npcs: Vec::new(),
            houses: Vec::new(),
            day_t: 40.0,
            tree_wind_counter: 0.0,
            liquid_frame_state: 0.0,
            liquid_waterfall_state: 0.0,
            survived_night: false,
            night_warned: false,
            craft_open: false,
            craft_focus: 0,
            bag_open: false,
            shop_open: false,
            chest_open: None,
            projectiles: Vec::new(),
            damage_fx: Vec::new(),
            dust_fx: Vec::new(),
            cursor_stack: None,
            loot_rng: crate::loot::LootRng::new(0),
            spawn_acc: 0.0,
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
    pub avatar_cache: crate::player::sprite::AvatarCache,
    pub npc_atlas: NpcAtlas,
    pub dust_atlas: crate::render::dust::DustAtlas,
    pub projectile_atlas: crate::render::projectile::ProjectileAtlas,
    pub grapple_atlas: crate::render::grapple::GrappleAtlas,
    pub proof_gpu: ProofGpu,
    /// 小地图动态贴图（物理像素尺寸）。
    pub minimap_tex: Option<(TextureId, u32, u32)>,
    /// 上次上传小地图贴图的输入签名：尺寸、视口中心、玩家位置、地图版本。
    pub minimap_key: Option<(u32, u32, u32, u32, u32, u64)>,
    /// 已同步的资源缓存世代号；变化时重建全部 GPU 图集。
    pub assets_generation: u64,
    /// 当前是否驻留游玩期图集；退出游玩时释放。
    pub gameplay_resident: bool,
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
            avatar_cache: crate::player::sprite::AvatarCache::default(),
            npc_atlas: NpcAtlas::new(),
            dust_atlas: crate::render::dust::DustAtlas::default(),
            projectile_atlas: crate::render::projectile::ProjectileAtlas::default(),
            grapple_atlas: crate::render::grapple::GrappleAtlas::default(),
            proof_gpu: ProofGpu::new(),
            minimap_tex: None,
            minimap_key: None,
            assets_generation: 0,
            gameplay_resident: false,
        }
    }
}

impl RenderKit {
    /// 释放仅游玩期持有的 GPU 图集（返回标题/菜单时调用），下次进入世界重新上传。
    pub fn release_gameplay(&mut self, draw: &mut DrawList) {
        self.icon_atlas.release(draw);
        self.player_atlas.release(draw);
        self.npc_atlas.release(draw);
        self.dust_atlas.release(draw);
        self.projectile_atlas.release(draw);
        self.grapple_atlas.release(draw);
        // 小地图贴图是游玩期动态资源，也是 HudChrome::minimap_map 的别名；只交还一次。
        if let Some((tex, _, _)) = self.minimap_tex.take() {
            draw.release_texture(tex);
        }
        self.hud_chrome.set_minimap_map(None);
        self.minimap_key = None;
        self.gameplay_resident = false;
    }

    /// 交还所有渲染图集 GPU 纹理并重置装载状态；用于资源热更或卸载。
    pub fn release_all(&mut self, draw: &mut DrawList) {
        self.release_gameplay(draw);
        self.hud_chrome.release(draw);
        self.avatar_cache.release(draw);
        self.title_chrome.release(draw);
        self.tile_atlas.release(draw);
        self.sky_atlas.release(draw);
        self.tree_atlas.release(draw);
        self.proof_gpu.release(draw);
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
    /// 标题屏前景世界：原版 `gameMenu` 也有一张生成好的世界，`DrawMenu` 前随菜单相机滚动绘制。
    /// 只在标题/选单屏首次进入时生成一次，进入游戏后另用 `play.world`。
    pub title_world: Option<World>,
    pub render: RenderKit,
    pub audio: AudioKit,
    pub session: GameSession,
    pub content_assets: ContentAssets,
    /// 菜单 retained UI。用 `Option` 以便帧内 `take`，避免 `Default` 每帧重建并装载字体。
    pub game_ui: Option<GameUi>,
    /// Playing 轻量 chrome。同上，禁止 `mem::take` 触发昂贵 `Default`。
    pub hud_ui: Option<PlayingHudUi>,
    /// 原版 Main.Map 小地图已探索数据。
    pub minimap: crate::minimap::MinimapMap,
}

impl TerrariaState {
    pub fn new() -> Self {
        Self {
            ui: UiFlow::from_env(),
            view: ViewMetrics::default(),
            camera: Camera::default(),
            play: PlayBoard::default(),
            title_world: None,
            render: RenderKit::default(),
            audio: AudioKit::default(),
            session: GameSession::default(),
            content_assets: ContentAssets::empty(),
            game_ui: Some(GameUi::new()),
            hud_ui: Some(PlayingHudUi::new()),
            minimap: crate::minimap::MinimapMap::new(),
        }
    }
}

impl Drop for TerrariaState {
    fn drop(&mut self) {
        // 窗口关闭/宿主销毁时兜底保存正式存档；显式“保存并退出”已清空路径后不重复写。
        if self.ui.screen == Screen::Playing
            && self.play.world.is_some()
            && self.play.world_path.is_some()
            && self.play.character_path.is_some()
        {
            if let Err(e) = self.save_play_to_disk() {
                tracing::error!(error = %e, "退出前保存正式存档失败");
            }
        }
    }
}

// GameHost 帧循环单线程持有；AudioBus 内部裸指针不跨线程分享。
unsafe impl Send for AudioKit {}
unsafe impl Sync for AudioKit {}
