//! 会话级状态方法（资源上的行为，不是引擎宿主）。

use tr_content::queries::BlockQueries;

use spark_renderer::DrawList;
use tr_types::ItemId;

use crate::npc::TownNpc;
use crate::player::Player;
use crate::resources::{Screen, TerrariaState};
use crate::text::{self, GameLang, fmt};
use tr_world::view_extent;

impl TerrariaState {
    /// 无驱动竖切：移动 / 挖掘 / 放置后写状态文件并退出。
    pub fn boot_demo(&mut self) {
        self.ui.demo = true;
        if let Err(e) = self.session.ensure_demo_defaults() {
            tracing::error!(%e, "demo 无法从用户存档选角/选世界");
            self.set_toast(e);
            return;
        }
        self.start_game();
    }

    /// 清掉进行中的世界，保留会话角色/世界列表。
    pub(crate) fn clear_play_session(&mut self) {
        self.play.world = None;
        self.minimap = Default::default();
        self.render.minimap_key = None;
        self.play.player = None;
        self.play.enemies.clear();
        self.play.town_npcs.clear();
        self.play.houses.clear();
        self.play.craft_open = false;
        self.play.bag_open = false;
        self.play.shop_open = false;
        self.play.chest_open = None;
        self.play.cursor_stack = None;
        self.play.projectiles.clear();
        self.play.damage_fx.clear();
        self.play.dust_fx.clear();
    }

    pub(crate) fn start_game(&mut self) {
        let lang = GameLang::from_tag(&self.content_assets.locale.language);
        let Some(character) = self.session.current_character().cloned() else {
            self.set_toast(text::text(lang, "choose_character"));
            return;
        };
        let Some(world_entry) = self.session.current_world().cloned() else {
            self.set_toast(text::text(lang, "choose_world"));
            return;
        };
        let wld_path = world_entry.path.clone();
        let loaded = match tr_world::load_world_from_wld(&wld_path) {
            Ok(v) => v,
            Err(e) => {
                self.set_toast(fmt(lang, "world_load_failed", &[&e.to_string()]));
                tracing::error!(error = %e, path = %wld_path.display(), ".wld 读入失败");
                return;
            }
        };
        let tr_world::LoadedWld {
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
        let enemies = Vec::new();
        self.play.spawn_acc = 0.0;
        self.play.player = Some(Player::new(sx, sy));
        if let Some(p) = self.play.player.as_mut() {
            p.set_language(lang);
        }
        let mut loaded_inventory = false;
        if let Some(p) = self.play.player.as_mut() {
            let loadout = tr_world::load_plr_loadout(&character.path).ok();
            if let Some(load) = loadout.as_ref() {
                loaded_inventory = true;
                let sum = &load.summary;
                p.max_hp = sum.max_life.max(1) as f32;
                p.hp = (sum.life as f32).clamp(1.0, p.max_hp);
                p.max_mp = sum.max_mana.max(0) as f32;
                p.mp = (sum.mana as f32).clamp(0.0, p.max_mp);
                p.appearance = crate::player::sprite::PlayerAppearance::from_loadout(load);
                p.inv.clear();
                // 原版 0..9 快捷栏，10..57 背包格（主背包共 58 槽）；空槽保留为 None，绝不改序或补假物品。
                let hotbar_n = crate::player::HOTBAR_LEN;
                let bag_need = load.inventory.len().saturating_sub(hotbar_n);
                while p.inv.bag.len() < bag_need {
                    p.inv.bag.push(None);
                }
                for (i, slot) in load.inventory.iter().enumerate() {
                    let stack = ItemId::from_net_id(slot.net_id).map(|id| {
                        crate::player::ItemStack::new(id, slot.stack.max(1) as u32)
                    });
                    if i < hotbar_n {
                        p.inv.hotbar[i] = stack;
                    } else if let Some(b) = p.inv.bag.get_mut(i - hotbar_n) {
                        *b = stack;
                    }
                }
                p.inv.hotbar_sel = 0;
            }
        }
        if !loaded_inventory {
            if let Some(p) = self.play.player.as_mut() {
                p.inv.give_starter_kit();
            }
        }
        self.camera.x = sx - view_extent(1280.0) * 0.5;
        self.camera.y = sy - view_extent(720.0) * 0.5;
        self.play.day_t = tr_world::day_t_from_wld(props.time, props.day_time);
        self.play.liquid_frame_state = 0.0;
        self.play.liquid_waterfall_state = 0.0;
        self.play.loot_rng = crate::loot::LootRng::new(world.seed);
        self.minimap = Default::default();
        self.render.minimap_key = None;
        self.play.world = Some(world);
        self.play.enemies = enemies;
        let mut town = Vec::new();
        for rec in &wld_npcs {
            if let Some(npc) = TownNpc::from_wld(rec) {
                town.push(npc);
            }
        }
        self.play.town_npcs = town;
        self.play.houses.clear();
        self.play.craft_open = false;
        self.play.bag_open = false;
        self.play.shop_open = false;
        self.play.survived_night = false;
        self.play.night_warned = false;
        self.play.chest_open = None;
        self.play.cursor_stack = None;
        self.play.projectiles.clear();
        self.play.damage_fx.clear();
        self.play.dust_fx.clear();
        self.ui.screen = Screen::Playing;
        let _ = (&world_name, &char_name);
        tracing::info!(
            x = sx,
            y = sy,
            width = self.play.world.as_ref().map(|w| w.width()).unwrap_or(0),
            height = self.play.world.as_ref().map(|w| w.height()).unwrap_or(0),
            character = %char_name,
            character_path = %character.path.display(),
            world = %world_name,
            world_path = %wld_path.display(),
            n_enemy = self.play.enemies.len(),
            "选角选世界后进入"
        );
    }

    pub(crate) fn set_toast(&mut self, msg: impl Into<String>) {
        self.ui.toast = msg.into();
        self.ui.toast_t = 4.5;
    }

    /// 镜头视口：补邻接帧 + 按需挂图集。绘制本身已只扫视口，这里同样禁止全图。
    pub(crate) fn prepare_viewport_tiles(&mut self, draw: &mut DrawList) {
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        let view_w = view_extent(sw);
        let view_h = view_extent(sh);
        let pad = 2;
        let x0 = (self.camera.x / tr_world::TILE).floor() as i32 - pad;
        let y0 = (self.camera.y / tr_world::TILE).floor() as i32 - pad;
        let x1 = ((self.camera.x + view_w) / tr_world::TILE).ceil() as i32 + pad;
        let y1 = ((self.camera.y + view_h) / tr_world::TILE).ceil() as i32 + pad;

        let mut block_ids = Vec::new();
        let mut wall_ids = Vec::new();
        if let Some(world) = self.play.world.as_mut() {
            tr_world::stamp_region(world, x0, y0, x1, y1);
            let tx0 = x0.max(0);
            let tx1 = x1.min(world.width() - 1);
            for tx in tx0..=tx1 {
                tr_world::stamp_column(world, tx);
            }
            let ty0 = y0.max(0);
            let ty1 = y1.min(world.height() - 1);
            for ty in ty0..=ty1 {
                for tx in tx0..=tx1 {
                    let id = world.get(tx, ty);
                    if id != tr_types::BlockId::AIR && !id.is_fluid() {
                        block_ids.push(id.0);
                    }
                    let wall = world.get_wall(tx, ty);
                    if wall != tr_types::WallId::NONE {
                        wall_ids.push(wall.0);
                    }
                }
            }
        }
        block_ids.sort_unstable();
        block_ids.dedup();
        wall_ids.sort_unstable();
        wall_ids.dedup();
        self.render.tile_atlas
            .ensure_visible(draw, &self.content_assets, block_ids, wall_ids);
    }
}
