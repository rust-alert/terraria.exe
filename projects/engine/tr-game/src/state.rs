//! 会话级状态方法（资源上的行为，不是引擎宿主）。

use std::io::Write;
use std::path::{Path, PathBuf};

use tr_content::queries::BlockQueries;

use spark_renderer::DrawList;
use tr_types::ItemId;

use crate::npc::TownNpc;
use crate::player::Player;
use crate::resources::{Screen, TerrariaState};
use crate::text::{self, GameLang};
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
        self.play.world_write_protected = None;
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
        if let Err(e) = recover_pending_bundle(&wld_path) {
            self.set_toast(text::text(lang, "world_load_failed"));
            tracing::error!(error = %e, path = %wld_path.display(), "未完成保存事务恢复失败");
            return;
        }
        let loaded = match tr_world::load_world_from_wld(&wld_path) {
            Ok(v) => v,
            Err(e) => {
                self.set_toast(text::text(lang, "world_load_failed"));
                tracing::error!(error = %e, path = %wld_path.display(), ".wld 读入失败");
                return;
            }
        };
        let tr_world::LoadedWld {
            world,
            props,
            town_npcs: wld_npcs,
            degraded_sections,
        } = loaded;
        if degraded_sections.is_empty() {
            self.play.world_write_protected = None;
        } else {
            let reason = format!("世界数据段读取不完整：{}", degraded_sections.join(", "));
            tracing::warn!(%reason, path = %wld_path.display(), "降级读取：本会话禁止写回该世界");
            self.set_toast(reason.clone());
            self.play.world_write_protected = Some(reason);
        }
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
                // 原版 `.plr` `inventory[0..58]`：0..10 热栏、10..50 口袋、50..54 钱币、54..58 弹药。
                for (i, slot) in load.inventory.iter().take(crate::player::TOTAL_INV_SLOTS).enumerate() {
                    let stack = ItemId::from_net_id(slot.net_id).map(|id| {
                        crate::player::ItemStack::with_metadata(
                            id,
                            slot.stack.max(1) as u32,
                            slot.prefix,
                            slot.favorite,
                        )
                    });
                    if let Some(cell) = p.inv.slot_mut_at(i) {
                        *cell = stack;
                    }
                }
                for (i, slot) in load.armor_slots.iter().take(3).enumerate() {
                    p.inv.armor[i] = ItemId::from_net_id(slot.net_id).map(|id| {
                        crate::player::ItemStack::with_metadata(
                            id,
                            slot.stack.max(1) as u32,
                            slot.prefix,
                            slot.favorite,
                        )
                    });
                }
                if let Some(slot) = load.armor_slots.get(3) {
                    p.inv.accessory = ItemId::from_net_id(slot.net_id).map(|id| {
                        crate::player::ItemStack::with_metadata(
                            id,
                            slot.stack.max(1) as u32,
                            slot.prefix,
                            slot.favorite,
                        )
                    });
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
        self.play.world_path = Some(wld_path.clone());
        self.play.character_path = Some(character.path.clone());
        self.play.world_props = Some(props);
        self.play.autosave_t = 0.0;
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

    /// 把当前游玩状态正式写回 `.plr` 与 `.wld`（不触碰 F5/F9 开发快照）。
    pub(crate) fn save_play_to_disk(&mut self) -> Result<(), String> {
        if let Some(reason) = self.play.world_write_protected.clone() {
            return Err(format!("世界为降级读取，已禁止写回：{reason}"));
        }
        let Some(world_path) = self.play.world_path.clone() else {
            return Ok(());
        };
        let Some(char_path) = self.play.character_path.clone() else {
            return Err("Character path missing".into());
        };
        // 光标持物属于待提交状态：只在副本上结算并生成待提交数据，提交成功前不改当前会话。
        let mut settled_inv = None;
        if self.play.cursor_stack.is_some() {
            let Some(player) = self.play.player.as_ref() else {
                return Ok(());
            };
            let mut preview = player.inv.clone();
            let mut pending = self.play.cursor_stack.clone();
            if crate::container::absorb_cursor(&mut preview, &mut pending).is_some() {
                return Err("光标持物无法在保存前完整放回背包，保存已取消".into());
            }
            if pending.is_some() {
                return Err("光标持物结算后仍有余量，保存已取消".into());
            }
            settled_inv = Some(preview);
        }
        let had_cursor = self.play.cursor_stack.is_some();
        let Some(world) = self.play.world.as_ref() else {
            return Ok(());
        };
        let Some(player) = self.play.player.as_ref() else {
            return Ok(());
        };
        let inv_ref = settled_inv.as_ref().unwrap_or(&player.inv);
        // 角色：从现有存档取基础字段（未知字段由 write_plr_loadout_plain 原样保留）。
        let base = tr_world::load_plr_loadout(&char_path).ok();
        let mut loadout = match base {
            Some(b) => b,
            None => return Err("Character loadout missing".into()),
        };
        loadout.summary.life = player.hp.round().max(1.0) as i32;
        loadout.summary.max_life = player.max_hp.round().max(1.0) as i32;
        loadout.summary.mana = player.mp.round().max(0.0) as i32;
        loadout.summary.max_mana = player.max_mp.round().max(0.0) as i32;
        let mut inv = vec![tr_world::PlrItemSlot { net_id: 0, stack: 0, prefix: 0, favorite: false }; 58];
        for i in 0..crate::player::TOTAL_INV_SLOTS {
            if let Some(s) = inv_ref.slot_ref(i).and_then(|slot| slot.as_ref()) {
                inv[i] = tr_world::PlrItemSlot {
                    net_id: s.id.0 as i32,
                    stack: s.count.max(1) as i32,
                    prefix: s.prefix,
                    favorite: s.favorite,
                };
            }
        }
        loadout.inventory = inv;
        if loadout.armor_slots.len() < 20 {
            loadout.armor_slots.resize(
                20,
                tr_world::PlrItemSlot {
                    net_id: 0,
                    stack: 0,
                    prefix: 0,
                    favorite: false,
                },
            );
        }
        for (i, stack) in inv_ref.armor.iter().enumerate() {
            loadout.armor_slots[i] = match stack {
                Some(s) => tr_world::PlrItemSlot {
                    net_id: s.id.0 as i32,
                    stack: s.count.max(1) as i32,
                    prefix: s.prefix,
                    favorite: s.favorite,
                },
                None => tr_world::PlrItemSlot {
                    net_id: 0,
                    stack: 0,
                    prefix: 0,
                    favorite: false,
                },
            };
        }
        loadout.armor_slots[3] = match &inv_ref.accessory {
            Some(s) => tr_world::PlrItemSlot {
                net_id: s.id.0 as i32,
                stack: s.count.max(1) as i32,
                prefix: s.prefix,
                favorite: s.favorite,
            },
            None => tr_world::PlrItemSlot {
                net_id: 0,
                stack: 0,
                prefix: 0,
                favorite: false,
            },
        };
        loadout.hair_style = player.appearance.hair_style;
        loadout.skin_variant = player.appearance.skin_variant;
        loadout.colors = tr_world::PlrColors {
            hair: player.appearance.hair,
            skin: player.appearance.skin,
            eye: player.appearance.eye,
            shirt: player.appearance.shirt,
            undershirt: player.appearance.undershirt,
            pants: player.appearance.pants,
            shoe: player.appearance.shoe,
        };
        // 世界：时间先同步进原版属性，再生成两代待提交字节。
        let Some(mut props) = self.play.world_props.clone() else {
            return Err("World properties missing".into());
        };
        sync_props_time(&mut props, self.play.day_t);
        let plr_bytes = tr_world::encode_plr_loadout(
            &char_path,
            &loadout,
            tr_world::OptionalFavorite::Keep,
        )
        .map_err(|e| e.to_string())?;
        let wld_bytes = tr_world::encode_world_to_wld(&world_path, world, &props, None)?;
        verify_staged_formal_save(&plr_bytes, &loadout, &wld_bytes, &props)?;
        commit_save_bundle(
            &world_path,
            &[
                (char_path.clone(), plr_bytes),
                (world_path.clone(), wld_bytes),
            ],
        )?;
        if let Some(p) = self.play.world_props.as_mut() {
            *p = props;
        }
        if had_cursor {
            if let (Some(player), Some(inv)) =
                (self.play.player.as_mut(), settled_inv.take())
            {
                player.inv = inv;
            }
            self.play.cursor_stack = None;
        }
        Ok(())
    }

    /// 保存并返回标题菜单。保存失败时保留当前游玩状态；提交成功后列表刷新失败单独报告。
    pub(crate) fn save_play_and_exit(&mut self) -> Result<SaveExitOutcome, String> {
        self.save_play_and_exit_with(|session| {
            let mut refresh_err = None;
            if let Err(e) = session.refresh_characters() {
                refresh_err = Some(e);
            }
            if let Err(e) = session.refresh_worlds() {
                refresh_err.get_or_insert(e);
            }
            match refresh_err {
                Some(e) => Err(e),
                None => Ok(()),
            }
        })
    }

    fn save_play_and_exit_with<F>(&mut self, refresh: F) -> Result<SaveExitOutcome, String>
    where
        F: FnOnce(&mut crate::session::GameSession) -> Result<(), String>,
    {
        self.save_play_to_disk()?;
        self.clear_play_session();
        self.play.world_path = None;
        self.play.character_path = None;
        self.play.world_props = None;
        self.ui.screen = Screen::Title;
        match refresh(&mut self.session) {
            Ok(()) => Ok(SaveExitOutcome::Saved),
            Err(e) => Ok(SaveExitOutcome::SavedRefreshFailed(e)),
        }
    }

    pub(crate) fn set_toast(&mut self, msg: impl Into<String>) {
        self.ui.toast = msg.into();
        self.ui.toast_t = 4.5;
    }

    /// 固定模拟步：为当前镜头视口补齐地形/树帧（权威世界帧只由模拟路径写入）。
    pub(crate) fn stamp_viewport_authority(&mut self) {
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        let view_w = view_extent(sw);
        let view_h = view_extent(sh);
        let pad = 2;
        let x0 = (self.camera.x / tr_world::TILE).floor() as i32 - pad;
        let y0 = (self.camera.y / tr_world::TILE).floor() as i32 - pad;
        let x1 = ((self.camera.x + view_w) / tr_world::TILE).ceil() as i32 + pad;
        let y1 = ((self.camera.y + view_h) / tr_world::TILE).ceil() as i32 + pad;
        if let Some(world) = self.play.world.as_mut() {
            tr_world::stamp_region(world, x0, y0, x1, y1);
            let tx0 = x0.max(0);
            let tx1 = x1.min(world.width() - 1);
            for tx in tx0..=tx1 {
                tr_world::stamp_column(world, tx);
            }
        }
    }

    /// 镜头视口：只读取已补齐的帧并按需挂图集；严禁在绘制阶段改写权威世界。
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
        if let Some(world) = self.play.world.as_ref() {
            let tx0 = x0.max(0);
            let tx1 = x1.min(world.width() - 1);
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

/// 提交前用独立读取路径校验两代待提交字节；校验失败时磁盘原文件保持不动。
fn verify_staged_formal_save(
    plr_bytes: &[u8],
    expected_plr: &tr_world::PlrLoadout,
    wld_bytes: &[u8],
    expected_props: &tr_world::WldProperties,
) -> Result<(), String> {
    let plain = tr_world::decrypt_plr(plr_bytes).map_err(|e| format!("待提交角色字节无法解密：{e}"))?;
    let parsed = tr_world::read_plr_loadout(&plain).map_err(|e| format!("待提交角色字节无法读回：{e}"))?;
    if parsed.summary.life != expected_plr.summary.life
        || parsed.summary.max_life != expected_plr.summary.max_life
        || parsed.summary.mana != expected_plr.summary.mana
        || parsed.summary.max_mana != expected_plr.summary.max_mana
        || parsed.inventory != expected_plr.inventory
        || parsed.armor_slots != expected_plr.armor_slots
        || parsed.dye_slots != expected_plr.dye_slots
    {
        return Err("待提交角色字节读回与待保存对象不一致".into());
    }
    let (header, header_len) =
        tr_world::read_file_header(wld_bytes).map_err(|e| format!("待提交世界字节头无效：{e}"))?;
    if header.version != tr_world::WORLD_VERSION_1_4_5_8 {
        return Err(format!("待提交世界版本异常：{}", header.version));
    }
    let (parsed_props, _) = tr_world::read_world_properties(&wld_bytes[header_len..], header.version)
        .map_err(|e| format!("待提交世界属性无法读回：{e}"))?;
    if parsed_props.tiles_wide != expected_props.tiles_wide
        || parsed_props.tiles_high != expected_props.tiles_high
        || (parsed_props.time - expected_props.time).abs() > 1e-6
        || parsed_props.day_time != expected_props.day_time
    {
        return Err("待提交世界属性读回与权威时间/尺寸不一致".into());
    }
    Ok(())
}

/// 保存并退出的结果：提交成功和提交后列表刷新失败必须分开报告。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SaveExitOutcome {
    Saved,
    SavedRefreshFailed(String),
}

/// 把游戏内 `day_t`（0..180）换回原版 `time` / `day_time`。
fn sync_props_time(props: &mut tr_world::WldProperties, day_t: f32) {
    let t = day_t.rem_euclid(180.0);
    if (33.75..=146.25).contains(&t) {
        props.day_time = true;
        props.time = ((t - 33.75) / 112.5 * 54000.0) as f64;
    } else {
        props.day_time = false;
        let rel = if t >= 146.25 { t - 146.25 } else { t + 33.75 };
        props.time = (rel / 67.5 * 32400.0) as f64;
    }
}

#[derive(Clone)]
struct BundleEntry {
    target: PathBuf,
    tmp: PathBuf,
    old: PathBuf,
    backup: PathBuf,
    existed: bool,
}

fn sidecar(path: &Path, tag: &str) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("save");
    path.with_file_name(format!(".{name}.{tag}"))
}

fn backup_path(path: &Path) -> PathBuf {
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("save");
    path.with_extension(format!("{ext}.bak"))
}

fn journal_path(world_path: &Path) -> PathBuf {
    sidecar(world_path, "tr-save-journal")
}

fn write_synced(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut f = std::fs::File::create(path).map_err(|e| format!("创建暂存文件失败：{e}"))?;
    f.write_all(bytes).map_err(|e| format!("写入暂存文件失败：{e}"))?;
    f.sync_all().map_err(|e| format!("同步暂存文件失败：{e}"))
}

fn write_journal(path: &Path, status: &str, entries: &[BundleEntry]) -> Result<(), String> {
    let rows: Vec<_> = entries
        .iter()
        .map(|e| {
            serde_json::json!({
                "target": e.target.to_string_lossy(),
                "tmp": e.tmp.to_string_lossy(),
                "old": e.old.to_string_lossy(),
                "backup": e.backup.to_string_lossy(),
                "existed": e.existed,
            })
        })
        .collect();
    let value = serde_json::json!({ "status": status, "entries": rows });
    let bytes = serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?;
    let tmp = path.with_file_name(format!(
        ".{}.tmp.{}",
        path.file_name().and_then(|s| s.to_str()).unwrap_or("tr-save-journal"),
        std::process::id()
    ));
    write_synced(&tmp, &bytes)?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("提交保存事务日志失败：{e}")
    })
}

fn read_journal(path: &Path) -> Result<(String, Vec<BundleEntry>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读取保存事务日志失败：{e}"))?;
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|e| format!("解析保存事务日志失败：{e}"))?;
    let status = value
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("prepared")
        .to_string();
    let rows = value
        .get("entries")
        .and_then(|v| v.as_array())
        .ok_or("保存事务日志缺少 entries")?;
    let mut entries = Vec::with_capacity(rows.len());
    for row in rows {
        let get = |key: &str| -> Result<String, String> {
            row.get(key)
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .ok_or_else(|| format!("保存事务日志字段缺失：{key}"))
        };
        entries.push(BundleEntry {
            target: PathBuf::from(get("target")?),
            tmp: PathBuf::from(get("tmp")?),
            old: PathBuf::from(get("old")?),
            backup: PathBuf::from(get("backup")?),
            existed: row
                .get("existed")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
        });
    }
    Ok((status, entries))
}

/// 去重并返回侧车清理失败（阶段名 + 路径 + 原因）；`NotFound` 视为已清理。
fn remove_sidecar_checked(path: &Path, failures: &mut Vec<String>, stage: &str) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => failures.push(format!("{stage}：删除 {} 失败：{err}", path.display())),
    }
}

fn cleanup_bundle_sidecars(entries: &[BundleEntry], stage: &str) -> Vec<String> {
    let mut failures = Vec::new();
    for e in entries {
        remove_sidecar_checked(&e.tmp, &mut failures, stage);
        remove_sidecar_checked(&e.old, &mut failures, stage);
    }
    failures
}

/// 保存事务恢复结果（TR-9D）：提交与清理分开表达，不再用单一 `Ok(())` 吞掉差异。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RecoveryOutcome {
    /// 无待恢复事务，或已恢复旧代并清理完毕。
    Clean,
    /// 已提交的新代保留，但侧车/日志清理未完成，下次列表刷新重试清理。
    CommittedCleanupPending(String),
}

/// 整组可恢复性预检：在改动任何正式文件前确认每份应存在的备份可用、目标父目录可建可用。
fn precheck_bundle_recovery(entries: &[BundleEntry]) -> Result<(), String> {
    for e in entries {
        if e.existed {
            let meta = std::fs::metadata(&e.backup)
                .map_err(|err| format!("恢复预检失败（缺少备份）：{} 不可用：{err}", e.backup.display()))?;
            if !meta.is_file() {
                return Err(format!("恢复预检失败（备份不是文件）：{}", e.backup.display()));
            }
        }
        if let Some(parent) = e.target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("恢复预检失败（目标目录不可用）：{}：{err}", parent.display()))?;
            if !parent.is_dir() {
                return Err(format!("恢复预检失败（目标目录不可用）：{} 不是目录", parent.display()));
            }
        }
    }
    Ok(())
}

fn restore_bundle_backups(entries: &[BundleEntry], journal: &Path) -> Result<(), String> {
    precheck_bundle_recovery(entries)?;
    for e in entries {
        if e.existed {
            std::fs::copy(&e.backup, &e.target)
                .map_err(|err| format!("恢复阶段（替换正式文件）失败：{}：{err}", e.target.display()))?;
        } else if e.target.exists() {
            std::fs::remove_file(&e.target)
                .map_err(|err| format!("恢复阶段（删除新文件）失败：{}：{err}", e.target.display()))?;
        }
    }
    let failures = cleanup_bundle_sidecars(entries, "恢复清理阶段");
    if !failures.is_empty() {
        return Err(format!("恢复未完成，仍需恢复（正式文件已回到旧代，侧车清理失败）：{}", failures.join("; ")));
    }
    match std::fs::remove_file(journal) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(format!("恢复清理阶段（移除日志）失败：{}：{err}", journal.display())),
    }
    Ok(())
}

/// 清理没有日志引用的孤儿侧车（提交点后删日志、清理前硬退出留下的文件）。
fn cleanup_orphan_sidecars(dir: &Path) -> Result<(), String> {
    let rd = std::fs::read_dir(dir).map_err(|err| format!("清理阶段（扫描目录）失败：{}：{err}", dir.display()))?;
    let mut failures = Vec::new();
    for entry in rd {
        let entry = entry.map_err(|err| format!("清理阶段（读取目录项）失败：{}：{err}", dir.display()))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let orphan = name.starts_with('.') && (name.contains(".tr-save.tmp.") || name.contains(".tr-save.old."));
        if orphan {
            remove_sidecar_checked(&entry.path(), &mut failures, "清理阶段");
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(format!("清理阶段（孤儿侧车清理）失败：{}", failures.join("; ")))
    }
}

fn cleanup_committed_transaction(journal: &Path, entries: &[BundleEntry]) -> Result<RecoveryOutcome, String> {
    let failures = cleanup_bundle_sidecars(entries, "提交后清理阶段");
    if !failures.is_empty() {
        return Ok(RecoveryOutcome::CommittedCleanupPending(format!(
            "已提交，清理待重试：{}",
            failures.join("; ")
        )));
    }
    match std::fs::remove_file(journal) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            return Ok(RecoveryOutcome::CommittedCleanupPending(format!(
                "已提交，清理待重试（移除日志失败）：{}：{err}",
                journal.display()
            )));
        }
    }
    Ok(RecoveryOutcome::Clean)
}

/// 恢复单个保存事务日志：prepared 且尚未全部换入 → 回滚完整旧代；
/// 提交点 = 全部正式文件已换入（第二份替换完成）。日志仍为 prepared 但 tmp 侧车都已
/// 消耗、目标齐全，说明在写 committed 标记前中断，按已提交保留新代并补清理。
fn recover_journal_file(journal: &Path) -> Result<RecoveryOutcome, String> {
    let (status, entries) = read_journal(journal)?;
    if status == "committed" {
        cleanup_committed_transaction(journal, &entries)
    } else if status == "prepared" {
        let fully_installed = !entries.is_empty()
            && entries.iter().all(|e| !e.tmp.exists() && e.target.exists());
        if fully_installed {
            write_journal(journal, "committed", &entries)?;
            cleanup_committed_transaction(journal, &entries)
        } else {
            restore_bundle_backups(&entries, journal)?;
            Ok(RecoveryOutcome::Clean)
        }
    } else {
        Err(format!("恢复预检失败（未知事务日志状态 `{status}`）：{}", journal.display()))
    }
}

/// 启动/列表刷新前扫描目录中的保存事务日志，先恢复完整代次，再枚举正式角色/世界文件。
///
/// 目录不存在视为没有待恢复事务；目录存在但不可读必须报出具体阶段，不得静默按空目录处理。
pub(crate) fn recover_pending_bundles_in_report(dir: &Path) -> Result<Vec<(PathBuf, RecoveryOutcome)>, String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(format!("恢复扫描阶段（目录不可读）失败：{}：{err}", dir.display())),
    };
    let mut reports = Vec::new();
    let mut had_journal = false;
    for entry in entries {
        let entry = entry.map_err(|err| format!("恢复扫描阶段（读取目录项）失败：{}：{err}", dir.display()))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') && name.ends_with(".tr-save-journal") {
            had_journal = true;
            let outcome = recover_journal_file(&entry.path())?;
            reports.push((entry.path(), outcome));
        }
    }
    if !had_journal {
        // 提交点后日志已删除、但清理前中断：清掉孤儿侧车；正式文件保持已提交新代。
        cleanup_orphan_sidecars(dir)?;
    }
    Ok(reports)
}

/// 生产入口：恢复未完成（`Err`）时拒绝开放会话；已提交仅清理待重试时保持可打开。
pub(crate) fn recover_pending_bundles_in(dir: &Path) -> Result<(), String> {
    recover_pending_bundles_in_report(dir).map(|_| ())
}

/// 上次提交被中断时，恢复或清理同一代文件，避免把半代数据带入下一次保存/进档。
fn recover_pending_bundle(world_path: &Path) -> Result<(), String> {
    let journal = journal_path(world_path);
    if !journal.exists() {
        return Ok(());
    }
    recover_journal_file(&journal).map(|_| ())
}

/// 仅测试编译存在的保存中断注入点；正式库与绑定产物不包含此路径。
#[cfg(test)]
fn save_interrupt_point(name: &str) {
    if std::env::var("TR_SAVE_INTERRUPT_POINT").as_deref() == Ok(name) {
        eprintln!("TR_SAVE_INTERRUPT_TRIGGERED point={name} pid={}", std::process::id());
        std::process::exit(137);
    }
}

#[cfg(not(test))]
fn save_interrupt_point(_name: &str) {}

fn commit_save_bundle(world_path: &Path, files: &[(PathBuf, Vec<u8>)]) -> Result<(), String> {
    recover_pending_bundle(world_path)?;
    let journal = journal_path(world_path);
    let pid = std::process::id();
    let staged: Result<Vec<BundleEntry>, String> = (|| {
        let mut entries: Vec<BundleEntry> = Vec::with_capacity(files.len());
        for (target, bytes) in files {
            let parent = target
                .parent()
                .ok_or_else(|| format!("保存路径缺少父目录：{}", target.display()))?;
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            let tmp = sidecar(target, &format!("tr-save.tmp.{pid}"));
            let old = sidecar(target, &format!("tr-save.old.{pid}"));
            let backup = backup_path(target);
            let existed = target.exists();
            if let Err(err) = write_synced(&tmp, bytes) {
                let _ = std::fs::remove_file(&tmp);
                for e in &entries {
                    let _ = std::fs::remove_file(&e.tmp);
                }
                return Err(err);
            }
            entries.push(BundleEntry {
                target: target.clone(),
                tmp,
                old,
                backup: backup.clone(),
                existed,
            });
            let prep: Result<(), String> = (|| {
                if existed {
                    std::fs::copy(target, &backup)
                        .map_err(|e| format!("备份 {} 失败：{e}", target.display()))?;
                    std::fs::OpenOptions::new()
                        .write(true)
                        .open(&backup)
                        .and_then(|f| f.sync_all())
                        .map_err(|e| format!("同步备份 {} 失败：{e}", backup.display()))
                } else {
                    let _ = std::fs::remove_file(&backup);
                    Ok(())
                }
            })();
            if let Err(err) = prep {
                let _ = cleanup_bundle_sidecars(&entries, "准备阶段清理");
                return Err(err);
            }
        }
        Ok(entries)
    })();
    let entries = match staged {
        Ok(entries) => entries,
        Err(err) => return Err(err),
    };
    if let Err(err) = write_journal(&journal, "prepared", &entries) {
        let _ = cleanup_bundle_sidecars(&entries, "写日志失败清理");
        return Err(err);
    }
    save_interrupt_point("after_journal_written");
    let mut installed = 0usize;
    for (idx, e) in entries.iter().enumerate() {
        if let Some(parent) = e.target.parent() {
            if let Err(err) = std::fs::create_dir_all(parent) {
                let _ = restore_bundle_backups(&entries, &journal);
                return Err(format!("[commit-failed] 创建目标目录 {} 失败：{err}", parent.display()));
            }
        }
        if let Err(err) = std::fs::remove_file(&e.old) {
            if err.kind() != std::io::ErrorKind::NotFound {
                let _ = restore_bundle_backups(&entries, &journal);
                return Err(format!("[commit-failed] 清理旧侧车 {} 失败：{err}", e.old.display()));
            }
        }
        if e.existed {
            if let Err(err) = std::fs::rename(&e.target, &e.old) {
                let rollback = restore_bundle_backups(&entries, &journal);
                return Err(match rollback {
                    Ok(()) => format!("[commit-failed] 暂存原文件 {} 失败：{err}（已回滚旧代）", e.target.display()),
                    Err(re) => format!("[needs-recovery] 暂存原文件 {} 失败：{err}；且回滚未完成：{re}", e.target.display()),
                });
            }
        }
        save_interrupt_point(&format!("after_old_move_{idx}"));
        if let Err(err) = std::fs::rename(&e.tmp, &e.target) {
            if e.existed {
                if let Err(re) = std::fs::rename(&e.old, &e.target) {
                    let rollback = restore_bundle_backups(&entries, &journal);
                    return Err(match rollback {
                        Ok(()) => format!("[commit-failed] 提交文件 {} 失败：{err}（还原旧文件失败：{re}，已按备份回滚）", e.target.display()),
                        Err(rb) => format!("[needs-recovery] 提交文件 {} 失败：{err}；还原失败：{re}；回滚未完成：{rb}", e.target.display()),
                    });
                }
            }
            let rollback = restore_bundle_backups(&entries, &journal);
            return Err(match rollback {
                Ok(()) => format!("[commit-failed] 提交文件 {} 失败：{err}（已回滚旧代）", e.target.display()),
                Err(re) => format!("[needs-recovery] 提交文件 {} 失败：{err}；且回滚未完成：{re}", e.target.display()),
            });
        }
        installed += 1;
        save_interrupt_point(&format!("after_new_install_{idx}"));
    }
    // 事务提交点 = 第二个（全部）正式文件已替换完成：先把日志状态同步落为 committed，
    // 再清理侧车并删除日志。提交点前中断按 prepared 回滚完整旧代；提交点后（含清理中）
    // 中断重启保留完整新代，只补做清理，绝不反向回滚已提交的新代。
    if installed != entries.len() {
        return Err("[needs-recovery] 提交阶段内部计数不一致，尚未记录提交状态".into());
    }
    if let Err(err) = write_journal(&journal, "committed", &entries) {
        return Err(format!("[needs-recovery] 正式文件已全部替换但提交状态落盘失败，仍需恢复：{err}"));
    }
    save_interrupt_point("after_commit_mark");
    let mut cleanup_failures = Vec::new();
    for (idx, e) in entries.iter().enumerate() {
        remove_sidecar_checked(&e.tmp, &mut cleanup_failures, "提交后清理阶段");
        remove_sidecar_checked(&e.old, &mut cleanup_failures, "提交后清理阶段");
        if idx == 0 {
            save_interrupt_point("during_cleanup");
        }
    }
    if !cleanup_failures.is_empty() {
        // 保留 committed 日志作为待清理标记，下一次正常刷新重试清理；新代已完整可读。
        return Err(format!("[committed-cleanup-pending] 已提交，清理待重试：{}", cleanup_failures.join("; ")));
    }
    save_interrupt_point("before_journal_delete");
    match std::fs::remove_file(&journal) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            return Err(format!("[committed-cleanup-pending] 已提交，清理待重试（移除日志失败）：{err}"));
        }
    }
    save_interrupt_point("after_journal_delete");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tr-save-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn save_bundle_commits_both_generations_and_cleans_sidecars() {
        let dir = test_dir("commit");
        let world = dir.join("world.wld");
        let plr = dir.join("player.plr");
        std::fs::write(&world, b"old-world").unwrap();
        std::fs::write(&plr, b"old-player").unwrap();
        commit_save_bundle(
            &world,
            &[
                (plr.clone(), b"new-player".to_vec()),
                (world.clone(), b"new-world".to_vec()),
            ],
        )
        .unwrap();
        assert_eq!(std::fs::read(&world).unwrap(), b"new-world");
        assert_eq!(std::fs::read(&plr).unwrap(), b"new-player");
        assert_eq!(std::fs::read(backup_path(&world)).unwrap(), b"old-world");
        assert_eq!(std::fs::read(backup_path(&plr)).unwrap(), b"old-player");
        assert!(!journal_path(&world).exists());
        assert!(!sidecar(&world, &format!("tr-save.tmp.{}", std::process::id())).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prepared_journal_restores_previous_generation() {
        let dir = test_dir("recover");
        let world = dir.join("world.wld");
        let plr = dir.join("player.plr");
        std::fs::write(&world, b"old-world").unwrap();
        std::fs::write(&plr, b"old-player").unwrap();
        let pid = std::process::id();
        let entries = vec![
            BundleEntry {
                target: plr.clone(),
                tmp: sidecar(&plr, &format!("tr-save.tmp.{pid}")),
                old: sidecar(&plr, &format!("tr-save.old.{pid}")),
                backup: backup_path(&plr),
                existed: true,
            },
            BundleEntry {
                target: world.clone(),
                tmp: sidecar(&world, &format!("tr-save.tmp.{pid}")),
                old: sidecar(&world, &format!("tr-save.old.{pid}")),
                backup: backup_path(&world),
                existed: true,
            },
        ];
        for e in &entries {
            write_synced(&e.tmp, b"new-generation").unwrap();
            std::fs::copy(&e.target, &e.backup).unwrap();
        }
        write_journal(&journal_path(&world), "prepared", &entries).unwrap();
        std::fs::copy(&entries[0].tmp, &entries[0].target).unwrap();
        std::fs::rename(&entries[1].target, &entries[1].old).unwrap();
        let _ = recover_pending_bundle(&world).unwrap();
        assert_eq!(std::fs::read(&world).unwrap(), b"old-world");
        assert_eq!(std::fs::read(&plr).unwrap(), b"old-player");
        assert!(!journal_path(&world).exists());
        assert!(!entries[0].tmp.exists());
        assert!(!entries[1].old.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_staging_leaves_existing_files_untouched() {
        let dir = test_dir("fail");
        let world = dir.join("world.wld");
        std::fs::write(&world, b"keep-world").unwrap();
        let missing_parent_as_file = dir.join("not-a-dir");
        std::fs::write(&missing_parent_as_file, b"blocker").unwrap();
        let second = missing_parent_as_file.join("child.plr");
        let result = commit_save_bundle(
            &world,
            &[(world.clone(), b"next-world".to_vec()), (second, vec![1])],
        );
        assert!(result.is_err());
        assert_eq!(std::fs::read(&world).unwrap(), b"keep-world");
        assert!(!journal_path(&world).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// S22：备份暂存失败（目标备份路径不可写）不得改正式文件、不得写日志或遗留临时件。
    #[test]
    fn s22_backup_staging_failure_leaves_formal_file_and_no_journal() {
        let dir = test_dir("s22");
        let world = dir.join("World.wld");
        std::fs::write(&world, b"old-world").unwrap();
        std::fs::create_dir_all(backup_path(&world)).unwrap();
        let result = commit_save_bundle(&world, &[(world.clone(), b"new-world".to_vec())]);
        assert!(result.is_err(), "备份路径为目录时暂存必须失败");
        assert_eq!(std::fs::read(&world).unwrap(), b"old-world");
        assert!(!journal_path(&world).exists(), "暂存失败不得留下事务日志");
        assert!(
            !sidecar(&world, &format!("tr-save.tmp.{}", std::process::id())).exists(),
            "暂存失败必须清理临时文件"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// S23：恢复时缺少备份必须报错并保留日志与正式文件；补齐备份后重试恢复成功。
    #[test]
    fn s23_missing_backup_blocks_recovery_until_restored_then_retries() {
        let dir = test_dir("s23");
        let world = dir.join("World.wld");
        std::fs::write(&world, b"old-world").unwrap();
        let pid = std::process::id();
        let entry = BundleEntry {
            target: world.clone(),
            tmp: sidecar(&world, &format!("tr-save.tmp.{pid}")),
            old: sidecar(&world, &format!("tr-save.old.{pid}")),
            backup: backup_path(&world),
            existed: true,
        };
        write_synced(&entry.tmp, b"new-world").unwrap();
        write_journal(&journal_path(&world), "prepared", std::slice::from_ref(&entry)).unwrap();
        let err = recover_pending_bundles_in(&dir).expect_err("缺少备份必须拒绝恢复");
        assert!(err.contains("缺少备份"), "{err}");
        assert_eq!(std::fs::read(&world).unwrap(), b"old-world", "失败恢复不得破坏正式文件");
        assert!(journal_path(&world).exists(), "恢复失败必须保留日志以便重试");
        std::fs::copy(&world, &entry.backup).unwrap();
        recover_pending_bundles_in(&dir).expect("补齐备份后恢复成功");
        assert_eq!(std::fs::read(&world).unwrap(), b"old-world");
        assert!(!journal_path(&world).exists());
        assert!(!entry.tmp.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// S24：截断/损坏的事务日志必须显式报错，不得静默删除日志或改动正式文件。
    #[test]
    fn s24_corrupt_journal_fails_without_touching_formal_files() {
        let dir = test_dir("s24");
        let world = dir.join("World.wld");
        std::fs::write(&world, b"old-world").unwrap();
        let journal = journal_path(&world);
        std::fs::write(&journal, b"{\"status\":\"prepared\",\"entries\":[").unwrap();
        let err = recover_pending_bundles_in(&dir).expect_err("损坏日志必须报错");
        assert!(!err.is_empty());
        assert_eq!(std::fs::read(&world).unwrap(), b"old-world");
        assert!(journal.exists(), "损坏日志必须保留供诊断");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 独立进程崩溃辅助入口：写出 prepared 事务后不复位、不清理直接硬退出，模拟保存中断。
    #[test]
    #[ignore]
    fn save_crash_helper() {
        let Ok(dir) = std::env::var("TR_SAVE_CRASH_DIR") else { return; };
        let dir = PathBuf::from(dir);
        let world = dir.join("World.wld");
        std::fs::write(&world, b"old-world").unwrap();
        let pid = std::process::id();
        let entry = BundleEntry {
            target: world.clone(),
            tmp: sidecar(&world, &format!("tr-save.tmp.{pid}")),
            old: sidecar(&world, &format!("tr-save.old.{pid}")),
            backup: backup_path(&world),
            existed: true,
        };
        write_synced(&entry.tmp, b"new-world").unwrap();
        std::fs::copy(&world, &entry.backup).unwrap();
        write_journal(&journal_path(&world), "prepared", std::slice::from_ref(&entry)).unwrap();
        std::process::exit(137);
    }

    /// S28：保存事务中途独立进程硬退出后，新进程走生产目录恢复路径必须回到完整旧代。
    #[test]
    fn s28_independent_process_crash_recovers_old_generation() {
        let dir = test_dir("s28");
        let exe = std::env::current_exe().expect("test exe");
        let output = std::process::Command::new(exe)
            .args(["--exact", "state::tests::save_crash_helper", "--ignored", "--nocapture"])
            .env("TR_SAVE_CRASH_DIR", &dir)
            .output()
            .expect("spawn crash helper");
        assert!(!output.status.success(), "中断子进程必须以异常状态退出: {:?}", output.status);
        assert_eq!(output.status.code(), Some(137), "硬退出码应保留 137: {:?}", output.status);
        let journal = journal_path(&dir.join("World.wld"));
        assert!(journal.exists(), "硬退出必须留下 prepared 事务日志");
        assert_eq!(std::fs::read(dir.join("World.wld")).unwrap(), b"old-world");
        recover_pending_bundles_in(&dir).expect("新进程启动恢复必须成功");
        assert_eq!(std::fs::read(dir.join("World.wld")).unwrap(), b"old-world", "恢复必须回到完整旧代");
        assert!(!journal.exists(), "恢复完成后必须清掉事务日志");
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter_map(|e| e.file_name().to_string_lossy().into_owned().into())
            .filter(|name: &String| name.contains("tr-save.tmp.") || name.contains("tr-save.old."))
            .collect();
        assert!(leftovers.is_empty(), "恢复后不得遗留临时/旧文件: {leftovers:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn formal_save_roundtrip_preserves_slots_equipment_unknown_tail_and_time() {
        use crate::player::{Inventory, ItemStack, Player};
        use crate::resources::{AudioKit, Screen, TerrariaState};
        use tr_types::ItemId;
        let dir = test_dir("formal-roundtrip");
        let plr_path = dir.join("Hero.plr");
        let wld_path = dir.join("World.wld");
        let world = tr_world::World::generate(7);
        let props = tr_world::WldProperties {
            title: "World".into(),
            seed: "7".into(),
            world_gen_version: 0,
            world_id: 7,
            left_world: 0,
            right_world: world.width() * 16,
            top_world: 0,
            bottom_world: world.height() * 16,
            tiles_high: world.height(),
            tiles_wide: world.width(),
            game_mode: 0,
            seeds: Default::default(),
            creation_ticks: 123456789,
            spawn_x: world.spawn_tx,
            spawn_y: world.spawn_ty,
            ground_level: world.surface_level as f64,
            rock_level: world.rock_level as f64,
            time: 0.0,
            day_time: true,
            crimson: false,
        };
        tr_world::create_world_file(&wld_path, &world, &props).unwrap();
        let mut wld_bytes = std::fs::read(&wld_path).unwrap();
        wld_bytes.extend_from_slice(b"UNKNOWN_WLD_TAIL");
        std::fs::write(&wld_path, wld_bytes).unwrap();

        let mut base_inv = vec![tr_world::PlrItemSlot { net_id: 0, stack: 0, prefix: 0, favorite: false }; 58];
        base_inv[1] = tr_world::PlrItemSlot { net_id: 14, stack: 20, prefix: 0, favorite: false };
        let mut base_armor = vec![tr_world::PlrItemSlot { net_id: 0, stack: 0, prefix: 0, favorite: false }; 20];
        base_armor[3] = tr_world::PlrItemSlot { net_id: 285, stack: 1, prefix: 0, favorite: false };
        base_armor[8] = tr_world::PlrItemSlot { net_id: 91, stack: 1, prefix: 3, favorite: true };
        let mut base_dye = vec![tr_world::PlrItemSlot { net_id: 0, stack: 0, prefix: 0, favorite: false }; 10];
        base_dye[2] = tr_world::PlrItemSlot { net_id: 1052, stack: 1, prefix: 0, favorite: true };
        let loadout = tr_world::PlrLoadout {
            summary: tr_world::PlrSummary { name: "Hero".into(), difficulty: 1, playtime_ticks: 42, life: 100, max_life: 100, mana: 20, max_mana: 20, favorite: false },
            inventory: base_inv,
            armor_slots: base_armor,
            dye_slots: base_dye,
            hair_style: 1,
            skin_variant: 0,
            colors: Default::default(),
        };
        let mut plain = tr_world::new_plr_plain(&loadout, false).unwrap();
        plain.extend_from_slice(b"UNKNOWN_PLR_TAIL");
        std::fs::write(&plr_path, tr_world::encrypt_plr(&plain).unwrap()).unwrap();

        let mut inv = Inventory::default();
        inv.hotbar[0] = Some(ItemStack::with_metadata(ItemId::COPPER_SWORD, 1, 5, true));
        inv.hotbar[2] = Some(ItemStack::with_metadata(ItemId(14), 7, 0, false));
        inv.bag[1] = Some(ItemStack::with_metadata(ItemId(14), 9, 2, true));
        inv.bag[3] = Some(ItemStack::with_metadata(ItemId(14), 4, 0, false));
        inv.armor[0] = Some(ItemStack::with_metadata(ItemId(90), 1, 4, true));
        inv.armor[2] = Some(ItemStack::with_metadata(ItemId(92), 1, 0, false));
        inv.accessory = Some(ItemStack::with_metadata(ItemId(285), 1, 6, true));
        let mut player = Player::new(100.0, 200.0);
        player.inv = inv;
        let mut state = TerrariaState {
            ui: Default::default(), view: Default::default(), camera: Default::default(), play: Default::default(),
            title_world: None, render: Default::default(),
            audio: AudioKit { audio: spark_audio::AudioBus::silent(), sfx: crate::sfx::SfxBank::new() },
            session: Default::default(), content_assets: tr_assets::content_boot::ContentAssets::empty(),
            game_ui: None, hud_ui: None, minimap: Default::default(),
        };
        state.ui.screen = Screen::Playing;
        state.play.world = Some(world);
        state.play.player = Some(player);
        state.play.world_path = Some(wld_path.clone());
        state.play.character_path = Some(plr_path.clone());
        state.play.world_props = Some(props);
        state.play.day_t = 150.0;

        // 失败路径：光标物品无法放回背包时取消保存，磁盘两文件与会话都不变。
        let before_wld = std::fs::read(&wld_path).unwrap();
        let before_plr = std::fs::read(&plr_path).unwrap();
        {
            let p = state.play.player.as_mut().unwrap();
            for slot in p.inv.all_slots_mut() { *slot = Some(ItemStack::new(ItemId(3), 1)); }
            p.inv.accessory = Some(ItemStack::new(ItemId(285), 1));
            p.inv.armor = [None, None, None];
            state.play.cursor_stack = Some(ItemStack::new(ItemId::COPPER_SWORD, 1));
        }
        let err = state.save_play_to_disk().expect_err("满背包必须拒绝保存");
        assert!(err.contains("光标"), "{err}");
        assert_eq!(std::fs::read(&wld_path).unwrap(), before_wld);
        assert_eq!(std::fs::read(&plr_path).unwrap(), before_plr);
        assert!(state.play.cursor_stack.is_some(), "失败不得清空光标持物");

        // 正常路径：恢复槽位内容并结算光标持物。
        {
            let p = state.play.player.as_mut().unwrap();
            let mut inv = Inventory::default();
            inv.hotbar[0] = Some(ItemStack::with_metadata(ItemId::COPPER_SWORD, 1, 5, true));
            inv.hotbar[2] = Some(ItemStack::with_metadata(ItemId(14), 7, 0, false));
            inv.bag[1] = Some(ItemStack::with_metadata(ItemId(14), 9, 2, true));
            inv.bag[3] = Some(ItemStack::with_metadata(ItemId(14), 4, 0, false));
            inv.armor[0] = Some(ItemStack::with_metadata(ItemId(90), 1, 4, true));
            inv.armor[2] = Some(ItemStack::with_metadata(ItemId(92), 1, 0, false));
            inv.accessory = Some(ItemStack::with_metadata(ItemId(285), 1, 6, true));
            p.inv = inv;
            state.play.cursor_stack = Some(ItemStack::with_metadata(ItemId(14), 3, 0, false));
        }
        state.save_play_to_disk().unwrap();
        assert!(state.play.cursor_stack.is_none(), "提交成功后清空已结算光标");
        assert_eq!(state.play.player.as_ref().unwrap().inv.get(ItemId(14)), 7 + 9 + 4 + 3);

        // 独立读回：`load_plr_loadout` + `load_world_from_wld`，不依赖产品读函数。
        let loaded = tr_world::load_plr_loadout(&plr_path).unwrap();
        assert_eq!(loaded.inventory[0], tr_world::PlrItemSlot { net_id: ItemId::COPPER_SWORD.0 as i32, stack: 1, prefix: 5, favorite: true });
        assert_eq!(loaded.inventory[2], tr_world::PlrItemSlot { net_id: 14, stack: 10, prefix: 0, favorite: false }, "光标持物结算进同词缀堆");
        assert_eq!(loaded.inventory[11], tr_world::PlrItemSlot { net_id: 14, stack: 9, prefix: 2, favorite: true });
        assert_eq!(loaded.inventory[13], tr_world::PlrItemSlot { net_id: 14, stack: 4, prefix: 0, favorite: false });
        assert_eq!(loaded.inventory[14], loadout.inventory[14], "未修改空槽必须保持");
        assert_eq!(loaded.armor_slots[0], tr_world::PlrItemSlot { net_id: 90, stack: 1, prefix: 4, favorite: true });
        assert_eq!(loaded.armor_slots[2], tr_world::PlrItemSlot { net_id: 92, stack: 1, prefix: 0, favorite: false });
        assert_eq!(loaded.armor_slots[3], tr_world::PlrItemSlot { net_id: 285, stack: 1, prefix: 6, favorite: true });
        assert_eq!(loaded.armor_slots[8], loadout.armor_slots[8], "未改的时装箱必须保留");
        assert_eq!(loaded.dye_slots[2], loadout.dye_slots[2], "未改的染料槽必须保留");
        let plr_plain = tr_world::decrypt_plr(&std::fs::read(&plr_path).unwrap()).unwrap();
        assert!(plr_plain.windows(b"UNKNOWN_PLR_TAIL".len()).any(|w| w == b"UNKNOWN_PLR_TAIL"));
        let wld = tr_world::load_world_from_wld(&wld_path).unwrap();
        assert!((wld.props.time - 1800.0).abs() < 1e-3, "time={} day={}", wld.props.time, wld.props.day_time);
        assert!(!wld.props.day_time, "150 应为夜间");
        assert!(std::fs::read(&wld_path).unwrap().ends_with(b"UNKNOWN_WLD_TAIL"));

        // S04：同 ID、不同前缀/收藏标记的两堆交换槽位后保存，槽位与物品属性一起移动。
        {
            let p = state.play.player.as_mut().unwrap();
            p.inv.bag[1] = Some(ItemStack::with_metadata(ItemId(14), 11, 3, true));
            p.inv.bag[3] = Some(ItemStack::with_metadata(ItemId(14), 12, 7, false));
            p.inv.bag.swap(1, 3);
        }
        state.save_play_to_disk().unwrap();
        let swapped = tr_world::load_plr_loadout(&plr_path).unwrap();
        assert_eq!(swapped.inventory[11], tr_world::PlrItemSlot { net_id: 14, stack: 12, prefix: 7, favorite: false }, "原 bag[3] 应连同词缀/收藏标记移到 bag[1]");
        assert_eq!(swapped.inventory[13], tr_world::PlrItemSlot { net_id: 14, stack: 11, prefix: 3, favorite: true }, "原 bag[1] 应连同词缀/收藏标记移到 bag[3]");
        assert_eq!(swapped.inventory[11].net_id, swapped.inventory[13].net_id, "交换后仍是同一物品 ID 的两堆");

        // S13：自动保存刚落盘后立刻退出，退出保存必须写最新状态而不是复用自动保存快照。
        state.play.player.as_mut().unwrap().inv.hotbar[2] = Some(ItemStack::with_metadata(ItemId(14), 42, 0, false));
        state.play.day_t = 100.0;
        state.save_play_to_disk().unwrap();
        assert_eq!(tr_world::load_plr_loadout(&plr_path).unwrap().inventory[2].stack, 42);
        state.play.player.as_mut().unwrap().inv.hotbar[2] = Some(ItemStack::with_metadata(ItemId(14), 43, 0, false));
        state.play.day_t = 101.0;
        assert_eq!(state.save_play_and_exit_with(|_| Ok(())).unwrap(), SaveExitOutcome::Saved);
        let after_adjacent_exit = tr_world::load_plr_loadout(&plr_path).unwrap();
        assert_eq!(after_adjacent_exit.inventory[2].stack, 43, "自动保存紧邻退出后退出保存必须写 43 而非旧快照 42");
        let world_after = tr_world::load_world_from_wld(&wld_path).unwrap();
        let expected_time = (101.0 - 33.75) / 112.5 * 54000.0;
        assert!((world_after.props.time - expected_time).abs() < 1e-3, "time={} expected={}", world_after.props.time, expected_time);
        assert!(world_after.props.day_time, "101 应为白天");
        assert_eq!(state.ui.screen, Screen::Title);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn saved_refresh_failure_is_reported_separately_from_save_failure() {
        use crate::resources::{AudioKit, Screen, TerrariaState};
        fn headless_state() -> TerrariaState {
            TerrariaState {
                ui: Default::default(),
                view: Default::default(),
                camera: Default::default(),
                play: Default::default(),
                title_world: None,
                render: Default::default(),
                audio: AudioKit {
                    audio: spark_audio::AudioBus::silent(),
                    sfx: crate::sfx::SfxBank::new(),
                },
                session: Default::default(),
                content_assets: tr_assets::content_boot::ContentAssets::empty(),
                game_ui: None,
                hud_ui: None,
                minimap: Default::default(),
            }
        }
        let mut state = headless_state();
        state.ui.screen = Screen::Playing;
        let outcome = state.save_play_and_exit_with(|_| Err("list disk unavailable".into())).unwrap();
        assert_eq!(outcome, SaveExitOutcome::SavedRefreshFailed("list disk unavailable".into()));
        assert_eq!(state.ui.screen, Screen::Title, "提交成功后刷新失败仍应进入标题页");
        let mut state = headless_state();
        state.ui.screen = Screen::Playing;
        assert_eq!(state.save_play_and_exit_with(|_| Ok(())).unwrap(), SaveExitOutcome::Saved);
    }
}
#[cfg(test)]
mod save_matrix;

