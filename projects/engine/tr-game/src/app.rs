//! 应用壳：状态与主循环入口。玩法/绘制拆到同目录其它模块。

use spark_audio::AudioBus;
use spark_input::Key;
use spark_renderer::{DrawList, FrameCtx, GameHost};
use tr_core::ItemId;

use crate::content_boot::ContentAssets;
use crate::enemy::{Enemy, spawn_surface_slimes};
use crate::fx::{DamageFloater, DustParticle};
use crate::housing::HouseSlot;
use crate::hud_chrome::HudChrome;
use crate::icons::IconAtlas;
use crate::npc::{NpcAtlas, TownNpc, spawn_guide};
use crate::player::{ItemStack, Player, PlayerAtlas};
use crate::proof::ProofGpu;
use crate::session::GameSession;
use crate::sfx::SfxBank;
use crate::sky::SkyAtlas;
use crate::tiles::TileAtlas;
use crate::title_chrome::TitleChrome;
use crate::trees::TreeAtlas;
use crate::weapon::Projectile;
use crate::world::{World, view_extent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    Title,
    CharacterSelect,
    CharacterCreate,
    WorldSelect,
    WorldCreate,
    Playing,
    Pause,
}

pub struct TerrariaApp {
    pub(crate) screen: Screen,
    pub(crate) exit: bool,
    pub(crate) world: Option<World>,
    pub(crate) player: Option<Player>,
    pub(crate) cam_x: f32,
    pub(crate) cam_y: f32,
    pub(crate) toast: String,
    pub(crate) toast_t: f32,
    pub(crate) screen_w: f32,
    pub(crate) screen_h: f32,
    pub(crate) mouse: (f32, f32),
    pub(crate) demo_t: f32,
    pub(crate) demo: bool,
    pub(crate) demo_phase: u8,
    pub(crate) status_acc: f32,
    /// 手搓 / 工作台面板。
    pub(crate) craft_open: bool,
    pub(crate) enemies: Vec<Enemy>,
    /// 城镇 NPC（向导等）。
    pub(crate) town_npcs: Vec<TownNpc>,
    /// 已登记合格房屋（入住分配用；不再由 H 键写入）。
    pub(crate) houses: Vec<HouseSlot>,
    /// 房屋高亮剩余时间（秒）。
    pub(crate) house_flash_t: f32,
    /// 最近一次 H 查询的室内格（只读高亮）。
    pub(crate) house_query_tiles: Vec<(i32, i32)>,
    /// 最近一次查询是否合格。
    pub(crate) house_query_ok: bool,
    /// 世界日时（秒），周期约 180s。
    pub(crate) day_t: f32,
    /// 是否已睡过一夜或熬过破晓（住所循环）。
    pub(crate) survived_night: bool,
    /// 本周期是否已提示「入夜」。
    pub(crate) night_warned: bool,
    /// I 键背包面板。
    pub(crate) bag_open: bool,
    /// 商人商店面板。
    pub(crate) shop_open: bool,
    /// M 键世界地图面板。
    pub(crate) map_open: bool,
    /// 程序化提示音（设备不可用时静默）。
    pub(crate) audio: AudioBus,
    /// Content 音效库。
    pub(crate) sfx: SfxBank,
    /// 打开的木箱格坐标。
    pub(crate) chest_open: Option<(i32, i32)>,
    /// 玩家投射物。
    pub(crate) projectiles: Vec<Projectile>,
    /// F3：调试信息叠层。
    pub(crate) debug_hud: bool,
    /// HUD 热键图标图集（程序化占位）。
    pub(crate) icon_atlas: IconAtlas,
    /// Content HUD 铬件（心 / 魔力 / 槽底）。
    pub(crate) hud_chrome: HudChrome,
    /// 标题根菜单铬件（Logo / 远景 / 指针）。
    pub(crate) title_chrome: TitleChrome,
    /// 标题屏动画时间（秒）。
    pub(crate) title_t: f32,
    /// 世界瓦片图集。
    pub(crate) tile_atlas: TileAtlas,
    /// 天空视差贴图层（PNG 优先）。
    pub(crate) sky_atlas: SkyAtlas,
    /// Content 森林树冠 / 侧枝。
    pub(crate) tree_atlas: TreeAtlas,
    /// 玩家像素条带。
    pub(crate) player_atlas: PlayerAtlas,
    /// 城镇 NPC 图集。
    pub(crate) npc_atlas: NpcAtlas,
    /// 伤害飘字。
    pub(crate) damage_fx: Vec<DamageFloater>,
    /// 落地 / 挖掘尘粒。
    pub(crate) dust_fx: Vec<DustParticle>,
    /// 内容包解析出的路径与 Content 证明贴图。
    pub(crate) content_assets: ContentAssets,
    /// Content XNB 对照条的 GPU 纹理。
    pub(crate) proof_gpu: ProofGpu,
    /// 鼠标拖着的物品堆（背包/箱子光标）。
    pub(crate) cursor_stack: Option<ItemStack>,
    /// 进程内角色 / 世界列表（不写 `.plr` / `.wld`）。
    pub(crate) session: GameSession,
}

impl TerrariaApp {
    pub fn new() -> Self {
        Self {
            screen: Screen::Title,
            exit: false,
            world: None,
            player: None,
            cam_x: 0.0,
            cam_y: 0.0,
            toast: String::new(),
            toast_t: 0.0,
            screen_w: 1280.0,
            screen_h: 720.0,
            mouse: (0.0, 0.0),
            demo_t: 0.0,
            demo: false,
            demo_phase: 0,
            status_acc: 0.0,
            craft_open: false,
            enemies: Vec::new(),
            town_npcs: Vec::new(),
            houses: Vec::new(),
            house_flash_t: 0.0,
            house_query_tiles: Vec::new(),
            house_query_ok: false,
            day_t: 40.0,
            survived_night: false,
            night_warned: false,
            bag_open: false,
            shop_open: false,
            map_open: false,
            audio: AudioBus::try_open(),
            sfx: SfxBank::new(),
            chest_open: None,
            projectiles: Vec::new(),
            debug_hud: false,
            icon_atlas: IconAtlas::new(),
            hud_chrome: HudChrome::new(),
            title_chrome: TitleChrome::new(),
            title_t: 0.0,
            tile_atlas: TileAtlas::new(),
            sky_atlas: SkyAtlas::new(),
            tree_atlas: TreeAtlas::new(),
            player_atlas: PlayerAtlas::new(),
            npc_atlas: NpcAtlas::new(),
            damage_fx: Vec::new(),
            dust_fx: Vec::new(),
            content_assets: ContentAssets::empty(),
            proof_gpu: ProofGpu::new(),
            cursor_stack: None,
            session: GameSession::default(),
        }
    }

    /// 无驱动竖切：移动 / 挖掘 / 放置后写状态文件并退出。
    pub fn boot_demo(&mut self) {
        self.demo = true;
        if let Err(e) = self.session.ensure_demo_defaults() {
            tracing::error!(%e, "demo 无法从正版存档选角/选世界");
            self.set_toast(e);
            return;
        }
        self.start_game();
    }

    /// 清掉进行中的世界，保留会话角色/世界列表。
    pub(crate) fn clear_play_session(&mut self) {
        self.world = None;
        self.player = None;
        self.enemies.clear();
        self.town_npcs.clear();
        self.houses.clear();
        self.house_flash_t = 0.0;
        self.house_query_tiles.clear();
        self.house_query_ok = false;
        self.craft_open = false;
        self.bag_open = false;
        self.shop_open = false;
        self.map_open = false;
        self.chest_open = None;
        self.cursor_stack = None;
        self.projectiles.clear();
        self.damage_fx.clear();
        self.dust_fx.clear();
    }

    pub(crate) fn start_game(&mut self) {
        let Some(character) = self.session.current_character().cloned() else {
            self.set_toast("请先选择角色");
            return;
        };
        let Some(world_entry) = self.session.current_world().cloned() else {
            self.set_toast("请先选择世界");
            return;
        };
        let wld_path = world_entry.path.clone();
        let loaded = match crate::wld_load::load_world_from_wld(&wld_path) {
            Ok(v) => v,
            Err(e) => {
                self.set_toast(format!("读取世界失败：{e}"));
                tracing::error!(error = %e, path = %wld_path.display(), "正版 .wld 读入失败");
                return;
            }
        };
        let crate::wld_load::LoadedWld {
            world,
            props,
            town_npcs: wld_npcs,
        } = loaded;
        let world_name = if props.title.is_empty() {
            world_entry.name.clone()
        } else {
            props.title.clone()
        };
        let char_name = character.name.clone();
        let (sx, sy) = world.spawn_pos();
        let mut enemies = Vec::new();
        spawn_surface_slimes(&world, &mut enemies);
        self.player = Some(Player::new(sx, sy));
        if let Some(p) = self.player.as_mut() {
            let loadout = tr_core::load_plr_loadout(&character.path).ok();
            if let Some(load) = loadout.as_ref() {
                let sum = &load.summary;
                p.max_hp = sum.max_life.max(1) as f32;
                p.hp = (sum.life as f32).clamp(1.0, p.max_hp);
                p.max_mp = sum.max_mana.max(0) as f32;
                p.mp = (sum.mana as f32).clamp(0.0, p.max_mp);
                p.inv.clear();
                let mut sel = None;
                for (i, slot) in load.inventory.iter().take(50).enumerate() {
                    let Some(id) = ItemId::from_net_id(slot.net_id) else {
                        continue;
                    };
                    let stack = crate::player::ItemStack::new(id, slot.stack.max(1) as u32);
                    if i < crate::player::HOTBAR_LEN {
                        p.inv.hotbar[i] = Some(stack);
                        if sel.is_none() {
                            sel = Some(i);
                        }
                    } else {
                        let _ = p.inv.add(id, slot.stack.max(1) as u32);
                    }
                }
                if let Some(i) = sel {
                    p.inv.hotbar_sel = i;
                }
            }
            // 若存档快捷栏没有镐，补一把铜镐以免卡开局。
            let has_pick = p.inv.hotbar.iter().flatten().any(|s| s.id.mine_power().is_some())
                || p.inv.bag.iter().flatten().any(|s| s.id.mine_power().is_some());
            if !has_pick {
                let _ = p.inv.add(ItemId::COPPER_PICK, 1);
            }
            if p.inv.hotbar.iter().all(|s| s.is_none()) {
                let _ = p.inv.add(ItemId::COPPER_PICK, 1);
                let _ = p.inv.add(ItemId::TORCH, 4);
            }
        }
        self.cam_x = sx - view_extent(1280.0) * 0.5;
        self.cam_y = sy - view_extent(720.0) * 0.5;
        self.day_t = tr_core::day_t_from_wld(props.time, props.day_time);
        self.world = Some(world);
        self.enemies = enemies;
        let mut town = Vec::new();
        for rec in &wld_npcs {
            if let Some(npc) = TownNpc::from_wld(rec) {
                town.push(npc);
            }
        }
        if town.is_empty() {
            town.push(spawn_guide(self.world.as_ref().unwrap()));
        }
        self.town_npcs = town;
        self.houses.clear();
        self.house_flash_t = 0.0;
        self.house_query_tiles.clear();
        self.house_query_ok = false;
        self.craft_open = false;
        self.bag_open = false;
        self.shop_open = false;
        self.map_open = false;
        self.survived_night = false;
        self.night_warned = false;
        self.chest_open = None;
        self.cursor_stack = None;
        self.projectiles.clear();
        self.damage_fx.clear();
        self.dust_fx.clear();
        self.screen = Screen::Playing;
        let npc_hint = if wld_npcs.is_empty() {
            "向导在附近".to_string()
        } else {
            format!("已载入 {} 名城镇 NPC", self.town_npcs.len())
        };
        self.set_toast(format!(
            "{char_name} · {world_name}（{}×{}）。{npc_hint}。Esc 开背包。",
            self.world.as_ref().map(|w| w.width()).unwrap_or(0),
            self.world.as_ref().map(|w| w.height()).unwrap_or(0),
        ));
        tracing::info!(
            x = sx,
            y = sy,
            width = self.world.as_ref().map(|w| w.width()).unwrap_or(0),
            height = self.world.as_ref().map(|w| w.height()).unwrap_or(0),
            character = %char_name,
            character_path = %character.path.display(),
            world = %world_name,
            world_path = %wld_path.display(),
            n_enemy = self.enemies.len(),
            "选角选世界后进入"
        );
    }

    pub(crate) fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = msg.into();
        self.toast_t = 4.5;
    }

    /// 镜头视口：补邻接帧 + 按需挂图集。绘制本身已只扫视口，这里同样禁止全图。
    fn prepare_viewport_tiles(&mut self, draw: &mut DrawList) {
        let sw = self.screen_w;
        let sh = self.screen_h;
        let view_w = view_extent(sw);
        let view_h = view_extent(sh);
        let pad = 2;
        let x0 = (self.cam_x / crate::world::TILE).floor() as i32 - pad;
        let y0 = (self.cam_y / crate::world::TILE).floor() as i32 - pad;
        let x1 = ((self.cam_x + view_w) / crate::world::TILE).ceil() as i32 + pad;
        let y1 = ((self.cam_y + view_h) / crate::world::TILE).ceil() as i32 + pad;

        let mut block_ids = Vec::new();
        let mut wall_ids = Vec::new();
        if let Some(world) = self.world.as_mut() {
            crate::tile_frame::stamp_region(world, x0, y0, x1, y1);
            let tx0 = x0.max(0);
            let tx1 = x1.min(world.width() - 1);
            for tx in tx0..=tx1 {
                crate::trees::stamp_column(world, tx);
            }
            let ty0 = y0.max(0);
            let ty1 = y1.min(world.height() - 1);
            for ty in ty0..=ty1 {
                for tx in tx0..=tx1 {
                    let id = world.get(tx, ty);
                    if id != tr_core::BlockId::AIR && !id.is_fluid() {
                        block_ids.push(id.0);
                    }
                    let wall = world.get_wall(tx, ty);
                    if wall != tr_core::WallId::NONE {
                        wall_ids.push(wall.0);
                    }
                }
            }
        }
        block_ids.sort_unstable();
        block_ids.dedup();
        wall_ids.sort_unstable();
        wall_ids.dedup();
        self.tile_atlas
            .ensure_visible(draw, &self.content_assets, block_ids, wall_ids);
    }
}

impl GameHost for TerrariaApp {
    fn update(&mut self, frame: &FrameCtx<'_>) {
        self.screen_w = frame.screen_w;
        self.screen_h = frame.screen_h;
        self.mouse = frame.input.mouse_pos();
        if !matches!(self.screen, Screen::Playing) && self.toast_t > 0.0 {
            self.toast_t = (self.toast_t - frame.dt).max(0.0);
        }
        if !matches!(self.screen, Screen::Playing | Screen::Pause) {
            self.title_t += frame.dt;
        }
        match self.screen {
            Screen::Title => self.ui_title(frame.input),
            Screen::CharacterSelect => self.ui_character_select(frame.input),
            Screen::CharacterCreate => self.ui_character_create(frame.input),
            Screen::WorldSelect => self.ui_world_select(frame.input),
            Screen::WorldCreate => self.ui_world_create(frame.input),
            Screen::Playing => self.update_playing(frame),
            Screen::Pause => {
                if frame.input.key_pressed(Key::Escape) {
                    self.screen = Screen::Playing;
                }
                self.ui_pause(frame.input);
            }
        }
    }

    fn draw(&mut self, draw: &mut DrawList) {
        match self.screen {
            Screen::Title => {
                self.title_chrome.ensure(draw, &self.content_assets);
                self.paint_title(draw);
            }
            Screen::CharacterSelect => {
                self.title_chrome.ensure(draw, &self.content_assets);
                self.paint_character_select(draw);
            }
            Screen::CharacterCreate => {
                self.title_chrome.ensure(draw, &self.content_assets);
                self.paint_character_create(draw);
            }
            Screen::WorldSelect => {
                self.title_chrome.ensure(draw, &self.content_assets);
                self.paint_world_select(draw);
            }
            Screen::WorldCreate => {
                self.title_chrome.ensure(draw, &self.content_assets);
                self.paint_world_create(draw);
            }
            Screen::Playing => {
                self.icon_atlas.ensure(draw, &self.content_assets);
                self.hud_chrome.ensure(draw, &self.content_assets);
                self.tile_atlas.ensure(draw, &self.content_assets);
                self.sky_atlas.ensure(draw, &self.content_assets);
                self.tree_atlas
                    .ensure(draw, self.content_assets.install_root.as_deref());
                self.player_atlas.ensure(draw, &self.content_assets);
                self.npc_atlas.ensure(draw, &self.content_assets);
                if let Some(root) = self.content_assets.install_root.as_ref() {
                    self.sfx.ensure(root);
                }
                self.prepare_viewport_tiles(draw);
                draw.begin_world();
                self.draw_world(draw);
                draw.begin_hud();
                self.paint_hud(draw);
                if self.debug_hud {
                    self.paint_boot_frames(draw);
                }
            }
            Screen::Pause => {
                self.icon_atlas.ensure(draw, &self.content_assets);
                self.hud_chrome.ensure(draw, &self.content_assets);
                self.tile_atlas.ensure(draw, &self.content_assets);
                self.sky_atlas.ensure(draw, &self.content_assets);
                self.tree_atlas
                    .ensure(draw, self.content_assets.install_root.as_deref());
                self.player_atlas.ensure(draw, &self.content_assets);
                self.npc_atlas.ensure(draw, &self.content_assets);
                if let Some(root) = self.content_assets.install_root.as_ref() {
                    self.sfx.ensure(root);
                }
                self.prepare_viewport_tiles(draw);
                draw.begin_world();
                self.draw_world(draw);
                draw.begin_hud();
                self.paint_pause(draw);
                if self.debug_hud {
                    self.paint_boot_frames(draw);
                }
            }
        }
    }

    fn should_exit(&self) -> bool {
        self.exit
    }
}
