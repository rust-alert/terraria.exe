//! 游玩帧更新。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use spark_types::{Rect, Vec2};
use spark_input::{Key, MouseBtn};
use spark_renderer::FrameCtx;

use crate::enemy::{tick_natural_spawns, update_enemies};
use crate::player::Player;
use crate::save::{SessionExtra, load_session_bound, save_session_bound};
use crate::sfx;
use crate::text::{self, GameLang, fmt};
use tr_world::{TILE, World, view_extent, world_of_screen, wrap_delta_x};

use crate::resources::{Screen, TerrariaState};

impl TerrariaState {
    pub(crate) fn update_playing(&mut self, frame: &FrameCtx<'_>) {
        let lang = GameLang::from_tag(&self.content_assets.locale.language);
        // 正式存档定时自动落盘（与 F5/F9 开发快照分开；失败不打断游玩）。
        self.play.autosave_t += frame.dt;
        if self.play.autosave_t >= 60.0 {
            self.play.autosave_t = 0.0;
            if let Err(e) = self.save_play_to_disk() {
                tracing::error!(error = %e, "自动保存失败");
            }
        }
        if self.ui.demo {
            self.tick_demo(frame.dt);
        }

        if frame.input.key_pressed(Key::Escape) {
            if self.play.shop_open {
                self.play.shop_open = false;
            } else if self.play.chest_open.is_some() {
                self.play.chest_open = None;
                self.flush_cursor_to_inv();
            } else if self.play.craft_open {
                self.play.craft_open = false;
            } else if self.play.bag_open {
                self.play.bag_open = false;
                self.flush_cursor_to_inv();
            } else if self.play.cursor_stack.is_some() {
                self.flush_cursor_to_inv();
            } else {
                // 原版 PC 的 Inventory 默认键即 Esc：无面板时打开背包（`Main.playerInventory`），
                // 不弹出独立的暂停菜单；再按一次 Esc 由上面的 `bag_open` 分支关闭。
                self.toggle_bag();
            }
            return;
        }

        if frame.input.key_pressed(Key::H) {
            if let Some(player) = self.play.player.as_mut() {
                let msg = player.quick_heal();
                self.set_toast(msg);
            }
        }
        if frame.input.key_pressed(Key::J) {
            if let Some(player) = self.play.player.as_mut() {
                let msg = player.quick_mana();
                self.set_toast(msg);
            }
        }
        if frame.input.key_pressed(Key::B) {
            if let Some(player) = self.play.player.as_mut() {
                let msg = player.quick_buff();
                self.set_toast(msg);
            }
        }
        if frame.input.key_pressed(Key::F3) {
            self.ui.debug_hud = !self.ui.debug_hud;
        }

        // 快捷栏 1-9 / 0；背包/商店打开时不抢数字键。
        if !self.play.bag_open && !self.play.shop_open {
            for (i, key) in [
                Key::Digit1,
                Key::Digit2,
                Key::Digit3,
                Key::Digit4,
                Key::Digit5,
                Key::Digit6,
                Key::Digit7,
                Key::Digit8,
                Key::Digit9,
                Key::Digit0,
            ]
            .iter()
            .enumerate()
            {
                if frame.input.key_pressed(*key) {
                    if let Some(p) = self.play.player.as_mut() {
                        p.select_hotbar(i);
                    }
                }
            }
        }

        // 滚轮切快捷栏（制作/背包/箱子打开时不切，避免误触）。
        if !self.play.craft_open && !self.play.bag_open && !self.play.shop_open && self.play.chest_open.is_none() {
            let wheel = frame.input.wheel();
            if wheel.abs() > 0.01 {
                if let Some(p) = self.play.player.as_mut() {
                    let len = crate::player::HOTBAR_LEN;
                    let cur = p.inv.hotbar_sel % len;
                    let next = if wheel > 0.0 {
                        cur.checked_sub(1).unwrap_or(len - 1)
                    } else {
                        (cur + 1) % len
                    };
                    p.select_hotbar(next);
                }
            }
        }

        // 开发会话快照：仅 F3 调试叠层开启时可用。
        if self.ui.debug_hud && frame.input.key_pressed(Key::F5) {
            let paths = (
                self.play.character_path.clone(),
                self.play.world_path.clone(),
            );
            if let (Some(cp), Some(wp), Some(world), Some(player)) = (
                paths.0,
                paths.1,
                self.play.world.as_ref(),
                self.play.player.as_ref(),
            ) {
                let extra = SessionExtra {
                    day_t: self.play.day_t,
                    survived_night: self.play.survived_night,
                };
                match save_session_bound(&cp, &wp, world, player, &self.play.enemies, extra) {
                    Ok(p) => self.set_toast(fmt(lang, "snapshot_saved", &[&p.display().to_string()])),
                    Err(e) => {
                        tracing::error!(error = %e, "开发会话快照写入失败");
                        self.set_toast(text::text(lang, "snapshot_failed"));
                    }
                }
            } else {
                self.set_toast(text::text(lang, "snapshot_failed"));
            }
        }
        if self.ui.debug_hud && frame.input.key_pressed(Key::F9) {
            let paths = (
                self.play.character_path.clone(),
                self.play.world_path.clone(),
            );
            if let (Some(cp), Some(wp), Some(world), Some(player)) = (
                paths.0,
                paths.1,
                self.play.world.as_mut(),
                self.play.player.as_mut(),
            ) {
                let mut extra = SessionExtra {
                    day_t: self.play.day_t,
                    survived_night: self.play.survived_night,
                };
                match load_session_bound(&cp, &wp, world, player, &mut self.play.enemies, &mut extra) {
                    Ok(()) => {
                        self.play.day_t = extra.day_t;
                        self.play.survived_night = extra.survived_night;
                        self.set_toast(text::text(lang, "snapshot_loaded"));
                    }
                    Err(e) => {
                        tracing::error!(error = %e, "读取开发会话快照失败");
                        self.set_toast(text::text(lang, "snapshot_load_failed"));
                    }
                }
            } else {
                self.set_toast(text::text(lang, "snapshot_load_failed"));
            }
        }

        let mut toast: Option<String> = None;
        let (mx, my) = frame.input.mouse_pos();
        let shift = frame.input.key_down(Key::LShift) || frame.input.key_down(Key::RShift);
        let mut hud_consumed = false;
        if frame.input.mouse_pressed(MouseBtn::Left) {
            let (hit, msg) = self.handle_hud_button(mx, my, true, shift);
            hud_consumed = hit;
            if let Some(msg) = msg {
                toast = Some(msg);
            }
        } else if frame.input.mouse_pressed(MouseBtn::Right)
            && (self.play.bag_open || self.play.chest_open.is_some())
        {
            let (hit, msg) = self.handle_hud_button(mx, my, false, false);
            hud_consumed = hit;
            if let Some(msg) = msg {
                toast = Some(msg);
            }
        }
        let over_hud = hud_consumed || self.hud_pointer_at(mx, my) != crate::render::hud::HudPointer::None;

        {
            let Some(world) = self.play.world.as_mut() else {
                return;
            };
            let Some(player) = self.play.player.as_mut() else {
                return;
            };

            player.set_language(lang);
            player.update(world, frame.input, frame.dt);
            if player.just_landed {
                let impact = 0.4 + (player.vx.abs() * 0.002).min(0.45);
                crate::fx::burst_dust(
                    &mut self.play.dust_fx,
                    player.x + crate::player::HIT_W * 0.5,
                    player.y + crate::player::HIT_H,
                    impact,
                );
            }
            let prev_phase = (self.play.day_t / 180.0).rem_euclid(1.0);
            self.play.day_t = (self.play.day_t + frame.dt * 0.125) % 180.0;
            let phase = (self.play.day_t / 180.0).rem_euclid(1.0);
            // 原版 `TileDrawing.Update`：`_treeWindCounter += 1/240 + 1/240 * t * 2`，
            // 其中 `t = GetLerpValue(0.08, 1.2, |WindForVisuals|)`。
            let wind = self.render.sky_atlas.wind_current();
            let wind_abs = wind.abs();
            let wind_t = ((wind_abs - 0.08) / (1.2 - 0.08)).clamp(0.0, 1.0);
            self.play.tree_wind_counter +=
                (frame.dt * 60.0) * (1.0 / 240.0 + (1.0 / 240.0) * wind_t * 2.0);
            // 原版 `LiquidRenderer.Update`：_frameState += (wind*25 ± 6) * dt，
            // _waterfallFrameState += 0.5 * dt，两者均在 0..16 循环。
            crate::render::liquid::advance_liquid_animation(
                &mut self.play.liquid_frame_state,
                &mut self.play.liquid_waterfall_state,
                wind,
                frame.dt,
            );
            let night = night_factor(self.play.day_t);
            // 用权威时间相位识别“刚入夜”；不能由亮度反推，否则日出与日落同亮度会误报夜幕。
            if prev_phase < 0.75 && (0.75..1.0).contains(&phase) && !self.play.night_warned {
                self.play.night_warned = true;
                toast = Some(text::text(lang, "night_hint").into());
            }
            if (0.25..0.75).contains(&phase) {
                self.play.night_warned = false;
            }
            world.tick_drops(frame.dt);
            world.tick_growth(frame.dt);
            // 流体步进已冻结：当前为未经验证的水位模型，待后续 0..=255 液量替换。
            tick_natural_spawns(
                world,
                &mut self.play.enemies,
                &mut self.play.loot_rng,
                player,
                night,
                frame.dt,
                &mut self.play.spawn_acc,
            );
            update_enemies(
                world,
                &mut self.play.enemies,
                player,
                frame.dt,
                night,
                &self.audio.sfx,
                &self.audio.audio,
            );
            for npc in &mut self.play.town_npcs {
                npc.tick(frame.dt);
            }
            crate::fx::tick_floaters(&mut self.play.damage_fx, frame.dt);
            crate::fx::tick_dust(&mut self.play.dust_fx, frame.dt);
            crate::render::trees::emit_falling_leaves(
                world,
                &mut self.play.dust_fx,
                self.camera.x,
                self.camera.y,
                tr_world::view_extent(self.view.screen_w),
                tr_world::view_extent(self.view.screen_h),
                self.play.tree_wind_counter,
                wind,
                frame.dt,
            );
            if let Some(msg) = crate::weapon::update_projectiles(
                world,
                player,
                &mut self.play.projectiles,
                &mut self.play.enemies,
                &mut self.play.damage_fx,
                &mut self.play.dust_fx,
                &mut self.play.loot_rng,
                frame.dt,
            ) {
                toast = Some(msg);
            }
            if player.pending_respawn {
                let (sx, sy) = player.home_spawn.unwrap_or_else(|| world.spawn_pos());
                player.respawn_at(sx, sy);
                toast = Some(if player.home_spawn.is_some() {
                    text::text(lang, "wake_bed").into()
                } else {
                    text::text(lang, "wake_spawn").into()
                });
            }
            if let Some(result) = player.pickup_nearby_result(world) {
                if result.picked_up(tr_types::ItemId::COPPER_COIN) {
                    sfx::coins(&self.audio.sfx, &self.audio.audio);
                } else {
                    sfx::pickup(&self.audio.sfx, &self.audio.audio);
                }
                toast = Some(result.message(lang));
            }

            let mut flush_cursor = false;
            let e_pressed = frame.input.key_pressed(Key::E);
            let (px, py, pw, ph) = player.hitbox();
            let chest_here = world.near_chest(px, py, pw, ph);
            let sign_here = world.near_sign(px, py, pw, ph);
            let bed_here = world.near_bed(px, py, pw, ph);
            let station_here =
                world.near_workbench(px, py, pw, ph) || world.near_furnace(px, py, pw, ph);
            let guide_i = self.play.town_npcs
                .iter()
                .position(|n| n.near_player(px, py, pw, ph));
            if e_pressed {
                if let Some(i) = guide_i {
                    let kind = self.play.town_npcs[i].kind;
                    if kind == crate::npc::TownKind::Merchant {
                        self.play.shop_open = !self.play.shop_open;
                        if self.play.shop_open {
                            self.play.craft_open = false;
                            self.play.bag_open = false;
                            self.play.chest_open = None;
                            if let Some(left) = crate::container::absorb_cursor(
                                &mut player.inv,
                                &mut self.play.cursor_stack,
                            ) {
                                let tx = world.wrap_tx(
                                    ((player.x + crate::player::HIT_W * 0.5) / TILE).floor() as i32,
                                );
                                let ty =
                                    ((player.y + crate::player::HIT_H * 0.5) / TILE).floor() as i32;
                                world.spawn_drop_at_tile(tx, ty, left.id, left.count);
                            }
                        }
                        sfx::chat(&self.audio.sfx, &self.audio.audio);
                        toast = Some(if self.play.shop_open {
                            text::text(lang, "shop_open").into()
                        } else {
                            text::text(lang, "shop_close").into()
                        });
                    } else {
                        let line = self.play.town_npcs[i].talk_next_lang(lang);
                        let name = kind.label_lang(lang);
                        sfx::chat(&self.audio.sfx, &self.audio.audio);
                        toast = Some(fmt(lang, "npc_line", &[name, line]));
                    }
                } else if let Some(pos) = chest_here {
                    if self.play.chest_open == Some(pos) {
                        self.play.chest_open = None;
                        flush_cursor = true;
                    } else {
                        self.play.chest_open = Some(pos);
                        self.play.craft_open = false;
                        self.play.bag_open = true;
                        self.play.shop_open = false;
                        toast = Some(text::text(lang, "chest_hint").into());
                    }
                } else if let Some((sx, sy)) = sign_here {
                    let text = world
                        .sign_text(sx, sy)
                        .filter(|t| !t.trim().is_empty())
                        .unwrap_or(text::text(lang, "sign_empty"));
                    sfx::chat(&self.audio.sfx, &self.audio.audio);
                    toast = Some(fmt(lang, "sign_text", &[text]));
                } else if let Some((dx, dy)) = world.near_door(px, py, pw, ph) {
                    match world.toggle_door_at(dx, dy) {
                        Some(true) => {
                            sfx::chat(&self.audio.sfx, &self.audio.audio);
                            toast = Some(text::text(lang, "door_open").into());
                        }
                        Some(false) => {
                            sfx::chat(&self.audio.sfx, &self.audio.audio);
                            toast = Some(text::text(lang, "door_close").into());
                        }
                        None => {}
                    }
                } else if bed_here.is_some() {
                    let night = night_factor(self.play.day_t);
                    let (msg, slept) = try_rest(lang, night, true, &mut self.play.day_t, player, world);
                    if slept {
                        self.play.survived_night = true;
                    }
                    toast = Some(msg);
                } else if station_here {
                    self.play.craft_open = !self.play.craft_open;
                    if self.play.craft_open {
                        self.play.bag_open = false;
                        self.play.chest_open = None;
                        self.play.shop_open = false;
                        toast = Some(text::text(lang, "craft_open").into());
                    } else {
                        toast = Some(text::text(lang, "craft_close").into());
                    }
                } else {
                    toast = Some(text::text(lang, "no_facility").into());
                }
            }

            if let Some((cx, cy)) = self.play.chest_open {
                if world.get(cx, cy).interact() != Some(tr_content::InteractKind::Chest) {
                    self.play.chest_open = None;
                    flush_cursor = true;
                }
            }

            if flush_cursor {
                if let Some(left) =
                    crate::container::absorb_cursor(&mut player.inv, &mut self.play.cursor_stack)
                {
                    let tx = world.wrap_tx(
                        ((player.x + crate::player::HIT_W * 0.5) / TILE).floor() as i32,
                    );
                    let ty = ((player.y + crate::player::HIT_H * 0.5) / TILE).floor() as i32;
                    world.spawn_drop_at_tile(tx, ty, left.id, left.count);
                }
            }

            if frame.input.key_pressed(Key::Q) {
                if player.grapple.is_some() {
                    player.grapple = None;
                    toast = Some(text::text(lang, "grapple_retract").into());
                } else if player.selected_item().is_grapple() && player.can_swing() {
                    let aim_x = world_of_screen(mx, self.camera.x);
                    let aim_y = world_of_screen(my, self.camera.y);
                    if let Some(outcome) = crate::grapple::try_use_result(player, aim_x, aim_y) {
                        if outcome == crate::grapple::GrappleOutcome::Thrown {
                            sfx::place(&self.audio.sfx, &self.audio.audio);
                        }
                        toast = Some(outcome.message(lang));
                    }
                }
            }

            let tx = (world_of_screen(mx, self.camera.x) / TILE).floor() as i32;
            let ty = (world_of_screen(my, self.camera.y) / TILE).floor() as i32;

            if !over_hud
                && !self.play.craft_open
                && !self.play.bag_open
                && !self.play.shop_open
                && self.play.chest_open.is_none()
            {
                let pressed = frame.input.mouse_pressed(MouseBtn::Left);
                let held = frame.input.mouse_down(MouseBtn::Left);
                if pressed || held {
                    let aim_x = world_of_screen(mx, self.camera.x);
                    let aim_y = world_of_screen(my, self.camera.y);
                    if let Some(out) = crate::use_item::primary_use(
                        player,
                        world,
                        &mut self.play.enemies,
                        &mut self.play.damage_fx,
                        &mut self.play.dust_fx,
                        &mut self.play.projectiles,
                        &mut self.play.loot_rng,
                        tx,
                        ty,
                        aim_x,
                        aim_y,
                        pressed,
                        held,
                    ) {
                        apply_primary(lang, &self.audio.sfx, &self.audio.audio, &mut self.play.dust_fx, &mut toast, out);
                    }
                }
                if frame.input.mouse_pressed(MouseBtn::Right) {
                    if let Some(outcome) = crate::use_item::secondary_use_result(player, world, tx, ty) {
                        if outcome.is_success() {
                            sfx::place(&self.audio.sfx, &self.audio.audio);
                        }
                        toast = Some(outcome.message(lang));
                    }
                }
            }

            let (px, py, pw, ph) = player.hitbox();
            let view_w = view_extent(frame.screen_w);
            let view_h = view_extent(frame.screen_h);
            let target_x = px + pw * 0.5 - view_w * 0.5;
            let target_y = py + ph * 0.5 - view_h * 0.5;
            let dx = wrap_delta_x(self.camera.x, target_x);
            self.camera.x = world.wrap_xf(self.camera.x + dx * (1.0 - (-8.0 * frame.dt).exp()));
            self.camera.y += (target_y - self.camera.y) * (1.0 - (-8.0 * frame.dt).exp());
            let max_y = world.height() as f32 * TILE - view_h;
            self.camera.y = self.camera.y.clamp(0.0, max_y.max(0.0));
        }
        // 探索属于固定模拟步，不随绘制频率/是否绘制变化。
        self.update_exploration(frame.screen_w, frame.screen_h);

        if let Some(msg) = toast {
            self.set_toast(msg);
        }
        if self.ui.toast_t > 0.0 {
            self.ui.toast_t -= frame.dt;
        }

        if self.ui.status_enabled {
            self.ui.status_acc += frame.dt;
            if self.ui.status_acc >= 0.5 {
                self.ui.status_acc = 0.0;
                self.write_status();
            }
        }
    }
}

fn try_rest(
    lang: GameLang,
    night: f32,
    near_bed: bool,
    day_t: &mut f32,
    player: &mut Player,
    world: &World,
) -> (String, bool) {
    if night <= 0.35 {
        return (text::text(lang, "sleep_day").into(), false);
    }
 *day_t = 45.0;
    player.refill_vitals();
    player.iframes = 1.0;
    if near_bed {
        let (px, py, pw, ph) = player.hitbox();
        if let Some((bx, by)) = world.near_bed(px, py, pw, ph) {
            let hx = bx as f32 * TILE + TILE * 0.5;
            let hy = by as f32 * TILE - crate::player::HIT_H;
            player.home_spawn = Some((hx, hy));
        }
        (text::text(lang, "sleep_home").into(), true)
    } else {
        (text::text(lang, "sleep_dawn").into(), true)
    }
}

/// 0 白昼，1 深夜。周期 180s，约后 70s 入夜。
fn night_factor(day_t: f32) -> f32 {
    let phase = (day_t / 180.0).rem_euclid(1.0);
    1.0 - crate::render::world_view::dayness_for_phase(phase)
}

fn apply_primary(
    lang: GameLang,
    bank: &crate::sfx::SfxBank,
    audio: &spark_audio::AudioBus,
    dust: &mut Vec<crate::fx::DustParticle>,
    toast: &mut Option<String>,
    out: crate::use_item::PrimaryOutcome,
) {
    use crate::use_item::PrimaryOutcome;
    match out {
        PrimaryOutcome::Eat(outcome) => {
            if outcome.consumed() {
                sfx::pickup(bank, audio);
            }
            *toast = Some(outcome.message(lang));
        }
        PrimaryOutcome::Teleport => {
            sfx::pickup(bank, audio);
            *toast = Some(text::text(lang, "teleport_home").into());
        }
        PrimaryOutcome::Place { outcome, tx, ty } => {
            if outcome.is_success() {
                sfx::place(bank, audio);
                crate::fx::burst_dust(
                    dust,
                    tx as f32 * TILE + TILE * 0.5,
                    ty as f32 * TILE + TILE,
                    0.4,
                );
            }
            let msg = outcome.message(lang);
            *toast = Some(fmt(lang, "place_result", &[&msg]));
        }
        PrimaryOutcome::Dig { outcome, tx, ty } => {
            cue_dig_fx(lang, bank, audio, dust, tx, ty, outcome);
            *toast = Some(outcome.message(lang));
        }
        PrimaryOutcome::Melee(msg) => {
            sfx::melee_hit(bank, audio);
            *toast = Some(msg);
        }
        PrimaryOutcome::Ranged(fire) => {
            if fire.is_fired() {
                sfx::melee_hit(bank, audio);
            }
            *toast = fire.message(lang);
        }
    }
}

fn cue_dig_fx(
    _lang: GameLang,
    bank: &crate::sfx::SfxBank,
    audio: &spark_audio::AudioBus,
    dust: &mut Vec<crate::fx::DustParticle>,
    tx: i32,
    ty: i32,
    outcome: crate::player::DigOutcome,
) {
    use crate::player::{DigOutcome, DigTarget};
    match outcome {
        DigOutcome::TooFar => {}
        DigOutcome::Dropped { .. }
        | DigOutcome::Broke { .. }
        | DigOutcome::TreeFelled { .. }
        | DigOutcome::BranchDropped => {
            sfx::dig_break(bank, audio);
            let x = tx as f32 * TILE + TILE * 0.5;
            let y = ty as f32 * TILE + TILE * 0.5;
            crate::fx::burst_chips(dust, x, y);
            crate::fx::burst_dust(dust, x, y + TILE * 0.25, 0.7);
        }
        DigOutcome::Progress {
            target: DigTarget::Block(block),
            ..
        }
        | DigOutcome::NeedPick { block, .. } => {
            if matches!(
                block,
                tr_types::BlockId::STONE
                    | tr_types::BlockId::IRON_ORE
                    | tr_types::BlockId::COPPER_ORE
            ) {
                sfx::dig_tink(bank, audio);
            } else {
                sfx::dig_chip(bank, audio);
            }
            let x = tx as f32 * TILE + TILE * 0.5;
            let y = ty as f32 * TILE + TILE * 0.5;
            crate::fx::burst_dust(dust, x, y, 0.35);
        }
        DigOutcome::Progress {
            target: DigTarget::Wall(_),
            ..
        } => {
            sfx::dig_chip(bank, audio);
            let x = tx as f32 * TILE + TILE * 0.5;
            let y = ty as f32 * TILE + TILE * 0.5;
            crate::fx::burst_dust(dust, x, y, 0.35);
        }
    }
}

// 自然刷怪已由 `enemy::tick_natural_spawns` 按原版 NPC.Spawner 规则接管。
