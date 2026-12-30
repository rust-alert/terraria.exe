//! Terraria Rust 域插件：向 [`SparkRuntime`] 登记系统与绘制。
//!
//! 不实现 `GameHost`，不持有主循环。

use std::sync::atomic::{AtomicBool, Ordering};

use spark_ecs::World;
use spark_engine::{AppExit, FrameSnapshot, NativeGamePlugin, OsCursorVisible, RustPhase, SparkRuntime, UiBuffer2d};
use spark_renderer::{DrawList, FrameCtx, UiRenderBatch};
use tr_content::queries::ItemQueries;

use crate::resources::{Screen, TerrariaState};

/// Terraria 玩法与绘制登记。资源由调用方在 `build` 前写入。
pub struct TerrariaNativePlugin;

impl NativeGamePlugin for TerrariaNativePlugin {
    fn build(&self, runtime: &mut SparkRuntime) {
        runtime.add_system(RustPhase::Update, "terraria_update", terraria_update);
        runtime.add_render_fn("terraria_draw", terraria_draw);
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
        dt_ns: snap.dt_ns,
        screen_w: snap.screen_w,
        screen_h: snap.screen_h,
        dpi_scale: snap.dpi_scale,
        timing: Default::default(),
    };

    state.view.screen_w = frame.screen_w;
    state.view.screen_h = frame.screen_h;
    state.view.dpi_scale = frame.dpi_scale.max(0.01);
    state.view.mouse = frame.input.mouse_pos();
    if !matches!(state.ui.screen, Screen::Playing) && state.ui.toast_t > 0.0 {
        state.ui.toast_t = (state.ui.toast_t - frame.dt).max(0.0);
    }
    if !matches!(state.ui.screen, Screen::Playing) {
        state.ui.title_t += frame.dt;
    }
    match state.ui.screen {
        Screen::Title
        | Screen::CharacterSelect
        | Screen::CharacterCreate
        | Screen::WorldSelect
        | Screen::WorldCreate => {
            let mut game_ui = state
                .game_ui
                .take()
                .unwrap_or_else(crate::ui::GameUi::new);
            game_ui.tick_menu(&mut state, frame.input, frame.dt);
            state.game_ui = Some(game_ui);
        }
        Screen::Playing => {
            state.update_playing(&frame);
            let toast = state.ui.toast.clone();
            let toast_t = state.ui.toast_t;
            let sw = state.view.screen_w;
            let sh = state.view.screen_h;
            let hotbar_sel = playing_hotbar_sel(&state);
            let hotbar_items = playing_hotbar_items(&state);
            let bag_owned = playing_bag_owned(&state, sw, sh);
            let shop_owned = playing_shop_owned(&state);
            let mut hud_ui = state
                .hud_ui
                .take()
                .unwrap_or_else(crate::ui::PlayingHudUi::new);
            let dpi = crate::render::hud::hud_ui_k(
                sh,
                state.view.dpi_scale.max(0.01),
            );
            let bag_snap = bag_owned.as_ref().map(|b| crate::ui::BagPanelSnap {
                lang: crate::text::GameLang::from_tag(&state.content_assets.locale.language),
                open: true,
                screen_w: sw,
                screen_h: sh,
                dpi_scale: dpi,
                bag_n: b.bag_n,
                chest_open: b.chest_open,
                chest_filled: b.chest_filled,
                hotbar_items: &hotbar_items,
                hotbar_sel,
                craft_items: &b.craft_items,
                craft_focus: b.craft_focus,
                craft_ingredients: &b.craft_ingredients,
                bag_items: &b.bag_items,
                chest_items: &b.chest_items,
                armor: &b.armor,
                accessory: b.accessory,
                coins: &b.coins,
                ammo: &b.ammo,
                trash: b.trash,
            });
            let shop_snap = shop_owned.as_ref().map(|s| crate::ui::ShopPanelSnap {
                lang: crate::text::GameLang::from_tag(&state.content_assets.locale.language),
                open: true,
                screen_w: sw,
                screen_h: sh,
                dpi_scale: dpi,
                subtitle: s.subtitle.as_str(),
                rows: &s.rows,
            });
            let hud_lang = crate::text::GameLang::from_tag(&state.content_assets.locale.language);
            let save_exit_label = crate::text::text(hud_lang, "UI.SaveExit").to_string();
            hud_ui.sync(&crate::ui::PlayingHudSnap {
                screen_w: sw,
                screen_h: sh,
                dpi_scale: dpi,
                lang: crate::text::GameLang::from_tag(&state.content_assets.locale.language),
                toast: &toast,
                toast_t,
                hotbar_sel,
                hotbar_items: &hotbar_items,
                bag: bag_snap,
                shop: shop_snap,
                vitals: playing_vitals(&state, sw, dpi),
                save_exit_label: &save_exit_label,
            });
            hud_ui.tick(frame.input, frame.dt, sw, sh, state.view.dpi_scale);
            let cmds = hud_ui.drain_commands();
            state.hud_ui = Some(hud_ui);
            for cmd in cmds {
                if let spark_widget::UiCommand::Action { name, .. } = cmd {
                    if name == crate::ui::ACT_SAVE_EXIT {
                        match state.save_play_and_exit() {
                            Ok(crate::state::SaveExitOutcome::Saved) => {
                                let msg = crate::text::text(hud_lang, "UI.SavedAndExited").to_string();
                                state.set_toast(msg);
                            }
                            Ok(crate::state::SaveExitOutcome::SavedRefreshFailed(e)) => {
                                tracing::warn!(error = %e, "存档已提交，但列表刷新失败");
                                state.set_toast(format!("存档已提交，仅列表刷新失败：{e}"));
                            }
                            Err(e) => {
                                tracing::error!(error = %e, "保存并退出失败");
                                let msg = crate::text::text(hud_lang, "UI.SaveFailed").to_string();
                                state.set_toast(msg);
                            }
                        }
                    }
                }
            }
        }
    }

    if state.ui.exit {
        if let Some(exit) = world.resources.get_mut::<AppExit>() {
            exit.request();
        }
    }

    // 菜单屏且具备自绘光标时隐藏 OS 指针；不 grab。
    let custom = matches!(
        state.ui.screen,
        Screen::Title
            | Screen::CharacterSelect
            | Screen::CharacterCreate
            | Screen::WorldSelect
            | Screen::WorldCreate
    ) && state.render.title_chrome.is_healthy()
        && state.render.title_chrome.wants_custom_cursor();
    world
        .resources
        .insert(OsCursorVisible(!custom));

    world.resources.insert(state);
}

fn terraria_draw(world: &mut World, _frame: &spark_engine::RenderFrame2d, draw: &mut DrawList) {
    let Some(mut state) = world.resources.remove::<TerrariaState>() else {
        return;
    };
    // 资源生命周期：轮询安装贴图变化 -> 交还全部 GPU 纹理并清空解码缓存，下一帧按新文件重建。
    let reload_polled = state.content_assets.poll_resource_changes_throttled();
    let cache_generation = state.content_assets.resource_generation();
    if reload_polled || state.render.assets_generation != cache_generation {
        let before = state.content_assets.resource_stats();
        state.render.release_all(draw);
        let freed = state.content_assets.release_decoded_resources();
        state.render.assets_generation = state.content_assets.resource_generation();
        tracing::info!(
            event = "tr.resource.hot_reload",
            previous_entries = before.entries,
            freed_bytes = freed,
            generation = state.render.assets_generation,
            "资源发生变化，已释放 GPU 图集与 CPU 解码缓存"
        );
    }
    let is_playing = matches!(state.ui.screen, Screen::Playing);
    if !is_playing && state.render.gameplay_resident {
        state.render.release_gameplay(draw);
        let stats = state.content_assets.resource_stats();
        tracing::info!(
            event = "tr.resource.unload",
            entries = stats.entries,
            bytes = stats.bytes,
            "退出游玩，已释放游玩期 GPU 图集"
        );
    }
    if is_playing {
        state.render.gameplay_resident = true;
    }
    let mut ui_batch = UiRenderBatch::new();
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
            state.render.sky_atlas.ensure(draw, &state.content_assets);
            state.render.tile_atlas.ensure(draw, &state.content_assets);
            state
                .render
                .tree_atlas
                .ensure(draw, &state.content_assets);
            if state.title_world.is_none() {
                state.title_world = Some(tr_world::World::generate(7));
            }
            // 标题远景的视差公式按原版小世界量级标定（worldSurface≈150、height=1200）。
            // title_world 只是 420×180 的缩样世界，直接喂真实地表（约 45 格）会让
            // celestial_scene_bg_top 的分母落到 600px 附近，天空被推到屏幕中段露底色。
            crate::render::sky::paint_title_backdrop(
                draw,
                &state.render.sky_atlas,
                state.view.screen_w,
                state.view.screen_h,
                state.ui.title_t,
                150,
                1200,
            );
            state.draw_title_world(draw);
            state.render.avatar_cache.sync(
                draw,
                &state.content_assets,
                &state.session.characters,
            );
            state.paint_menu_screen(draw, &mut ui_batch);
            log_title_draw_once(&state, draw, &ui_batch);
        }
        Screen::Playing => {
            state.render.icon_atlas.ensure(draw, &state.content_assets);
            state.render.hud_chrome.ensure(draw, &state.content_assets);
            state.render.tile_atlas.ensure(draw, &state.content_assets);
            state.render.sky_atlas.ensure(draw, &state.content_assets);
            state
                .render
                .tree_atlas
                .ensure(draw, &state.content_assets);
            if let Some(p) = state.play.player.as_ref() {
                let inv_ids = p
                    .inv
                    .all_slots()
                    .chain(p.inv.armor.iter())
                    .chain(std::iter::once(&p.inv.accessory))
                    .flatten()
                    .map(|s| s.id.0);
                let drop_ids = state
                    .play
                    .world
                    .as_ref()
                    .into_iter()
                    .flat_map(|w| w.drops.iter().map(|d| d.item.0));
                state.render.icon_atlas.ensure_net_ids(
                    draw,
                    &state.content_assets,
                    inv_ids.chain(drop_ids),
                );
                state
                    .render
                    .player_atlas
                    .ensure_for(draw, &state.content_assets, &p.appearance);
            }
            state.render.npc_atlas.ensure(draw, &state.content_assets);
            state
                .render
                .dust_atlas
                .ensure(draw, &state.content_assets);
            for p in state.play.projectiles.iter() {
                state.render.projectile_atlas.ensure(
                    draw,
                    &state.content_assets,
                    p.type_id,
                );
            }
            state
                .render
                .grapple_atlas
                .ensure(draw, &state.content_assets);
            if state
                .play
                .player
                .as_ref()
                .is_some_and(|p| p.grapple.is_some())
            {
                state.render.projectile_atlas.ensure(
                    draw,
                    &state.content_assets,
                    13,
                );
            }
            if let Some(root) = state.content_assets.install_root.as_ref() {
                state.audio.sfx.ensure(root);
            }
            state.prepare_viewport_tiles(draw);
            draw.begin_world();
            state.draw_world(draw);
            state.sync_minimap_texture(draw);
            // retained chrome + 叠绘装饰全部进 UI 批次，不再写 DrawList::hud_*。
            let mut hud_ui = state
                .hud_ui
                .take()
                .unwrap_or_else(crate::ui::PlayingHudUi::new);
            hud_ui.install_textures(&state.render.icon_atlas, &state.render.hud_chrome);
            hud_ui.paint_into(&mut ui_batch);
            state.hud_ui = Some(hud_ui);
            state.paint_hud(&mut ui_batch);
            if state.ui.debug_hud {
                state.paint_boot_frames(draw, &mut ui_batch);
            }
        }
    }
    world.resources.insert(UiBuffer2d {
        batch: Some(ui_batch),
    });
    world.resources.insert(state);
}

fn playing_hotbar_sel(state: &TerrariaState) -> usize {
    state
        .play
        .player
        .as_ref()
        .map(|p| p.inv.hotbar_sel)
        .unwrap_or(0)
}

struct BagOwned {
    bag_n: usize,
    chest_open: bool,
    chest_filled: usize,
    /// 可见配方产物的图标（原版 `availableRecipe` 顺序）。
    craft_items: Vec<Option<crate::ui::ItemIconSnap>>,
    craft_focus: usize,
    /// 居中配方（focus）的材料图标，对应原版 `CraftingUI.DrawRecipesList` 的材料行。
    craft_ingredients: Vec<Option<crate::ui::ItemIconSnap>>,
    bag_items: Vec<Option<crate::ui::ItemIconSnap>>,
    chest_items: Vec<Option<crate::ui::ItemIconSnap>>,
    armor: Vec<Option<crate::ui::ItemIconSnap>>,
    accessory: Option<crate::ui::ItemIconSnap>,
    coins: Vec<Option<crate::ui::ItemIconSnap>>,
    ammo: Vec<Option<crate::ui::ItemIconSnap>>,
    trash: Option<crate::ui::ItemIconSnap>,
}

fn playing_hotbar_items(state: &TerrariaState) -> Vec<Option<crate::ui::ItemIconSnap>> {
    let atlas = &state.render.icon_atlas;
    let Some(player) = state.play.player.as_ref() else {
        return vec![None; crate::player::HOTBAR_LEN];
    };
    player
        .inv
        .hotbar
        .iter()
        .map(|slot| slot.as_ref().map(|s| crate::ui::ItemIconSnap::from_stack(atlas, s)))
        .collect()
}

fn playing_bag_owned(state: &TerrariaState, _sw: f32, _sh: f32) -> Option<BagOwned> {
    if !state.play.bag_open {
        return None;
    }
    let player = state.play.player.as_ref()?;
    let world = state.play.world.as_ref()?;
    let atlas = &state.render.icon_atlas;
    let bag_n = player.inv.bag.len();
    let chest_open = state.play.chest_open.is_some();
    let chest_contents = state
        .play
        .chest_open
        .and_then(|(cx, cy)| world.chests.get(&(cx, cy)));
    let chest_filled = chest_contents.map(|c| c.non_empty()).unwrap_or(0);
    let stations = player.craft_stations_now(world);
    let vis = crate::craft::visible_indices_near(&stations);
    let craft_focus = state.play.craft_focus.min(vis.len().saturating_sub(1));
    let craft_items: Vec<_> = vis
        .iter()
        .map(|&ri| {
            crate::craft::recipes().get(ri).map(|recipe| {
                crate::ui::ItemIconSnap::from_entry(atlas, recipe.output, recipe.output_count)
            })
        })
        .collect();
    let craft_ingredients: Vec<_> = vis
        .get(craft_focus)
        .and_then(|&ri| crate::craft::recipes().get(ri))
        .map(|recipe| {
            recipe
                .inputs
                .iter()
                .map(|(id, count)| Some(crate::ui::ItemIconSnap::from_entry(atlas, *id, *count)))
                .collect()
        })
        .unwrap_or_default();

    let bag_items: Vec<_> = player
        .inv
        .bag
        .iter()
        .map(|slot| slot.as_ref().map(|s| crate::ui::ItemIconSnap::from_stack(atlas, s)))
        .collect();
    let chest_items: Vec<_> = chest_contents
        .map(|contents| {
            contents
                .slots
                .iter()
                .map(|slot| {
                    let item = slot.as_ref()?;
                    if item.count == 0 {
                        return None;
                    }
                    let id = item.id?;
                    Some(crate::ui::ItemIconSnap::from_stack(
                        atlas,
                        &crate::player::ItemStack::with_metadata(id, item.count, item.prefix, false),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let armor = player
        .inv
        .armor
        .iter()
        .map(|slot| slot.as_ref().map(|s| crate::ui::ItemIconSnap::from_stack(atlas, s)))
        .collect();
    let accessory = player
        .inv
        .accessory
        .as_ref()
        .map(|s| crate::ui::ItemIconSnap::from_stack(atlas, s));
    // 原版固定 4 钱币槽 `inventory[50..54]` + 4 弹药槽 `inventory[54..58]`。
    let coins: Vec<_> = player
        .inv
        .coins
        .iter()
        .map(|s| s.as_ref().map(|s| crate::ui::ItemIconSnap::from_stack(atlas, s)))
        .collect();
    let ammo: Vec<_> = player
        .inv
        .ammo
        .iter()
        .map(|s| s.as_ref().map(|s| crate::ui::ItemIconSnap::from_stack(atlas, s)))
        .collect();

    Some(BagOwned {
        bag_n,
        chest_open,
        chest_filled,
        craft_items,
        craft_focus,
        craft_ingredients,
        bag_items,
        chest_items,
        armor,
        accessory,
        coins,
        ammo,
        // 原版 `Player.trashItem`：仅在当前世界会话内存在，不写入 `.plr`。
        trash: player
            .inv
            .trash
            .as_ref()
            .map(|s| crate::ui::ItemIconSnap::from_stack(atlas, s)),
    })
}

struct ShopOwned {
    subtitle: String,
    rows: Vec<(bool, String, String)>,
}

fn playing_shop_owned(state: &TerrariaState) -> Option<ShopOwned> {
    if !state.play.shop_open {
        return None;
    }
    let player = state.play.player.as_ref()?;
    let coins = crate::shop::coins_total(&player.inv);
    let lang = crate::text::GameLang::from_tag(&state.content_assets.locale.language);
    let subtitle = crate::text::fmt(
        lang,
        "shop_subtitle",
        &[&crate::coin::format_coins_lang(coins, lang)],
    );
    let rows = crate::shop::MERCHANT_OFFERS
        .iter()
        .map(|offer| {
            let can = coins >= offer.price;
            let label = crate::text::item_name(lang, offer.item);
            (can, label, crate::coin::format_coins_lang(offer.price, lang))
        })
        .collect();
    Some(ShopOwned { subtitle, rows })
}

fn playing_vitals(state: &TerrariaState, screen_w: f32, dpi_scale: f32) -> Option<crate::ui::VitalsSnap> {
    let player = state.play.player.as_ref()?;
    Some(crate::ui::vitals_from_player(
        screen_w,
        dpi_scale,
        player.hp,
        player.max_hp,
        player.mp,
        player.max_mp,
    ))
}

static TITLE_DRAW_LOGGED: AtomicBool = AtomicBool::new(false);

/// 首帧标题绘制后打一次计数：世界层看 `DrawList`，屏幕层看 `UiRenderBatch`。
fn log_title_draw_once(state: &TerrariaState, draw: &DrawList, ui: &UiRenderBatch) {
    if TITLE_DRAW_LOGGED.swap(true, Ordering::Relaxed) {
        return;
    }
    tracing::info!(
        event = "tr.title.draw_metrics",
        screen = ?state.ui.screen,
        healthy = state.render.title_chrome.is_healthy(),
        uploads = draw.texture_uploads.len(),
        world_quads = draw.quads.len(),
        world_tex = draw.tex_quads.len(),
        ui_quads = ui.quads.len(),
        ui_tex = ui.tex_quads.len(),
        ui_texts = ui.texts.len(),
        draw_hud_quads = draw.hud_quads.len(),
        draw_hud_tex = draw.hud_tex_quads.len(),
        "title frame counts after ensure+paint (UI on batch)"
    );
}
