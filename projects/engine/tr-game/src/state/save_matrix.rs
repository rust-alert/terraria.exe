//! TR-1 存档验收矩阵（S01–S14）中需要独立判定的部分。
//!
//! 所有文件级结论都由仓库外的 `tools/save_oracle` 给出：它不依赖 `tr-world`/`tr-game`
//! 的解析器或写入器。缺少 oracle 时测试必须失败（不得跳过）。

use super::*;
use crate::player::ItemStack;
use crate::resources::{AudioKit, Screen};
use crate::session::{GameSession, SessionCharacter, SessionWorld};
use std::path::{Path, PathBuf};
use std::process::Command;
use tr_types::{BlockId, ItemId};
use tr_world::{
    ChestContents, ChestItem, PlrColors, PlrItemSlot, PlrLoadout, PlrSummary, WldProperties, World,
};

// ---------------------------------------------------------------- oracle 接入

fn oracle_bin() -> String {
    std::env::var("TR_SAVE_ORACLE")
        .expect("必须设置 TR_SAVE_ORACLE 指向 tools/save_oracle 构建产物；缺 oracle 不得视为通过")
}

fn run_oracle(cmd: &str, paths: &[&Path]) -> String {
    let mut c = Command::new(oracle_bin());
    c.arg(cmd);
    for p in paths {
        c.arg(p);
    }
    let out = c.output().expect("启动 save_oracle 失败");
    assert!(
        out.status.success(),
        "save_oracle {cmd} {paths:?} 失败: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim_end().to_string()
}

fn after<'a>(s: &'a str, marker: &str) -> &'a str {
    let i = s
        .find(marker)
        .unwrap_or_else(|| panic!("oracle 输出缺少 `{marker}`: {s}"))
        + marker.len();
    &s[i..]
}

fn num_until_delim(s: &str) -> f64 {
    let end = s
        .find(|c: char| matches!(c, ',' | '}' | ']'))
        .unwrap_or(s.len());
    s[..end]
        .trim()
        .parse::<f64>()
        .unwrap_or_else(|_| panic!("oracle 数字非法: `{}`", &s[..end]))
}

fn jnum(json: &str, key: &str) -> f64 {
    num_until_delim(after(json, &format!("\"{key}\":")))
}

fn jbool(json: &str, key: &str) -> bool {
    after(json, &format!("\"{key}\":")).starts_with("true")
}

fn jstr(json: &str, key: &str) -> String {
    let rest = after(json, &format!("\"{key}\":\""));
    rest[..rest.find('"').unwrap()].to_string()
}

/// 主背包槽：`(id, count, prefix, favorite)`。
fn inv_slot(plr_json: &str, slot: usize) -> (i32, i32, u8, bool) {
    let body = after(plr_json, &format!("{{\"slot\":{slot},\"id\":"));
    let id = num_until_delim(body) as i32;
    let count = num_until_delim(after(body, "\"count\":")) as i32;
    let prefix = num_until_delim(after(body, "\"prefix\":")) as u8;
    let fav = after(body, "\"fav\":").starts_with("true");
    (id, count, prefix, fav)
}

/// 装备/染料槽：`(id, prefix, favorite)`。
fn equip_slot(json: &str, key: &str, slot: usize) -> (i32, u8, bool) {
    let section = after(json, &format!("\"{key}\":["));
    let body = after(section, &format!("\"slot\":{slot},\"id\":"));
    let id = num_until_delim(body) as i32;
    let prefix = num_until_delim(after(body, "\"prefix\":")) as u8;
    let fav = after(body, "\"fav\":").starts_with("true");
    (id, prefix, fav)
}

/// 指定坐标箱子的非空槽列表：`(slot, id, stack, prefix)`。
fn chest_slots(wld_json: &str, x: i32, y: i32) -> Vec<(usize, i32, i32, u8)> {
    let cs = after(wld_json, "\"chests\":[");
    let ce = cs.find("],\"signs_count\"").expect("chests 区段格式变化");
    let region = &cs[..ce];
    let head = format!("\"x\":{x},\"y\":{y},");
    let rest = after(region, &head);
    let end = rest.find("]}").expect("chest 对象未闭合");
    let mut out = Vec::new();
    let mut rest = &rest[..end];
    while let Some(p) = rest.find("{\"slot\":") {
        let body = after(&rest[p..], "{\"slot\":");
        let slot = num_until_delim(body) as usize;
        let id = num_until_delim(after(body, "\"id\":")) as i32;
        let stack = num_until_delim(after(body, "\"stack\":")) as i32;
        let prefix = num_until_delim(after(body, "\"prefix\":")) as u8;
        out.push((slot, id, stack, prefix));
        rest = after(body, "}");
    }
    out
}

// ---------------------------------------------------------------- 夹具

struct Env {
    dir: PathBuf,
    wld: PathBuf,
    plr: PathBuf,
    chest: std::cell::Cell<(i32, i32)>,
}

impl Env {
    fn new(tag: &str) -> Self {
        static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("tr-matrix-{tag}-{}-{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let wld = dir.join("World.wld");
        let plr = dir.join("Hero.plr");
        Self { dir, wld, plr, chest: std::cell::Cell::new((0, 0)) }
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[derive(Clone, Copy)]
struct Spec {
    slot: usize,
    id: i32,
    count: i32,
    prefix: u8,
    fav: bool,
}

fn s(slot: usize, id: i32, count: i32, prefix: u8) -> Spec {
    Spec { slot, id, count, prefix, fav: false }
}

fn sf(slot: usize, id: i32, count: i32, prefix: u8, fav: bool) -> Spec {
    Spec { slot, id, count, prefix, fav }
}

fn empty_cell() -> PlrItemSlot {
    PlrItemSlot { net_id: 0, stack: 0, prefix: 0, favorite: false }
}

fn base_props(world: &World) -> WldProperties {
    WldProperties {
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
    }
}

/// 用产品写入器生成初始 `.wld`/`.plr`（仅作为输入；判定用 oracle）。
/// 返回箱子格坐标。
fn write_base(
    env: &Env,
    chest: &[Spec],
    inv: &[Spec],
    armor: &[Spec],
    dye: &[Spec],
    tails: bool,
) -> (i32, i32) {
    let mut world = World::generate(7);
    // 放一只有真实 CHEST 方块的本箱，远离世界生成自带的补给箱。
    let cx = world.spawn_tx + 10;
    let cy = world.surface_at(cx) - 2;
    if !chest.is_empty() {
        world.set(cx, cy, BlockId::CHEST);
        let mut contents = ChestContents::empty();
        contents.name = "box".into();
        for it in chest {
            contents.slots[it.slot] = Some(ChestItem {
                net_id: it.id,
                id: ItemId::from_net_id(it.id),
                count: it.count as u32,
                prefix: it.prefix,
            });
        }
        world.chests.insert((cx, cy), contents);
    }
    env.chest.set((cx, cy));
    let props = base_props(&world);
    tr_world::create_world_file(&env.wld, &world, &props).unwrap();
    if tails {
        let mut bytes = std::fs::read(&env.wld).unwrap();
        bytes.extend_from_slice(b"UNKNOWN_WLD_TAIL");
        std::fs::write(&env.wld, bytes).unwrap();
    }
    let mut inventory = vec![empty_cell(); 58];
    for it in inv {
        inventory[it.slot] = PlrItemSlot {
            net_id: it.id,
            stack: it.count.max(1),
            prefix: it.prefix,
            favorite: it.fav,
        };
    }
    let mut armor_slots = vec![empty_cell(); 20];
    for it in armor {
        armor_slots[it.slot] = PlrItemSlot {
            net_id: it.id,
            stack: it.count.max(1),
            prefix: it.prefix,
            favorite: it.fav,
        };
    }
    let mut dye_slots = vec![empty_cell(); 10];
    for it in dye {
        dye_slots[it.slot] = PlrItemSlot {
            net_id: it.id,
            stack: it.count.max(1),
            prefix: it.prefix,
            favorite: it.fav,
        };
    }
    let loadout = PlrLoadout {
        summary: PlrSummary {
            name: "Hero".into(),
            difficulty: 1,
            playtime_ticks: 42,
            life: 100,
            max_life: 100,
            mana: 20,
            max_mana: 20,
            favorite: false,
        },
        inventory,
        armor_slots,
        dye_slots,
        hair_style: 1,
        skin_variant: 0,
        colors: PlrColors::default(),
    };
    let mut plain = tr_world::new_plr_plain(&loadout, false).unwrap();
    if tails {
        plain.extend_from_slice(b"UNKNOWN_PLR_TAIL");
    }
    std::fs::write(&env.plr, tr_world::encrypt_plr(&plain).unwrap()).unwrap();
    (cx, cy)
}

fn state_for(env: &Env) -> TerrariaState {
    let mut state = TerrariaState {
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
        session: GameSession {
            characters: vec![SessionCharacter {
                name: "Hero".into(),
                path: env.plr.clone(),
                summary: None,
            }],
            worlds: vec![SessionWorld {
                name: "World".into(),
                path: env.wld.clone(),
                summary: None,
            }],
            selected_character: Some(0),
            selected_world: Some(0),
            ..Default::default()
        },
        content_assets: tr_assets::content_boot::ContentAssets::empty(),
        game_ui: None,
        hud_ui: None,
        minimap: Default::default(),
    };
    state.start_game();
    assert_eq!(state.ui.screen, Screen::Playing, "进入游玩失败: toast={}", state.ui.toast);
    state
}

fn standard_case(tails: bool) -> Env {
    let env = Env::new("std");
    // 单箱内：同 ID 不同词缀、空槽间隔（槽 1、4 空）。
    write_base(
        &env,
        &[s(0, 23, 3, 0), s(2, 23, 5, 2), s(5, 965, 8, 0)],
        &[
            sf(0, 3507, 1, 5, true),
            s(2, 14, 7, 0),
            sf(11, 14, 9, 2, true),
            s(13, 14, 4, 0),
            s(12, 8, 2, 0),
        ],
        &[sf(0, 285, 1, 3, true), s(1, 90, 1, 0), s(2, 92, 1, 4)],
        &[sf(2, 1052, 1, 0, true)],
        tails,
    );
    env
}

// ---------------------------------------------------------------- S01–S14

/// S01 载入后无操作保存：除明确允许变化的字段外全部保持。
#[test]
fn s01_noop_save_preserves_original_objects() {
    let env = standard_case(true);
    let before_wld = env.dir.join("before.wld");
    let before_plr = env.dir.join("before.plr");
    std::fs::copy(&env.wld, &before_wld).unwrap();
    std::fs::copy(&env.plr, &before_plr).unwrap();
    let mut state = state_for(&env);
    state.save_play_to_disk().unwrap();

    let pd = run_oracle("plr-diff", &[&before_plr, &env.plr]);
    assert_eq!(pd, "summary: same", "S01 无操作保存改变了角色摘要/槽位:\n{pd}");
    let cd = run_oracle("chest-diff", &[&before_wld, &env.wld]);
    assert_eq!(cd, "chests a=2 b=2", "S01 无操作保存改变了箱子:\n{cd}");
    let td = run_oracle("tile-diff", &[&before_wld, &env.wld]);
    assert!(td.contains("changed=0"), "S01 无操作保存改变了世界格:\n{td}");
    let w0 = run_oracle("wld", &[&before_wld]);
    let w1 = run_oracle("wld", &[&env.wld]);
    assert_eq!(jnum(&w0, "time"), jnum(&w1, "time"), "S01 无操作保存改变了世界时间");
    assert_eq!(jbool(&w0, "day_time"), jbool(&w1, "day_time"));
    assert_eq!(jstr(&w0, "title"), jstr(&w1, "title"));
    assert_eq!(jnum(&w0, "spawn_x"), jnum(&w1, "spawn_x"));
    assert_eq!(jnum(&w0, "tiles_wide"), jnum(&w1, "tiles_wide"));
    assert_eq!(jnum(&w0, "tiles_high"), jnum(&w1, "tiles_high"));
}

/// S02 两个相同 ID 的不同物品堆：数量、位置、属性分别保持。
#[test]
fn s02_same_id_stacks_keep_identity() {
    let env = standard_case(false);
    let mut state = state_for(&env);
    state.save_play_to_disk().unwrap();
    let p = run_oracle("plr", &[&env.plr]);
    assert_eq!(inv_slot(&p, 11), (14, 9, 2, true), "槽 11");
    assert_eq!(inv_slot(&p, 13), (14, 4, 0, false), "槽 13");
    assert_eq!(inv_slot(&p, 12), (8, 2, 0, false), "槽 12");
    // 同 ID 两堆在箱子里也保留各自槽位与词缀
    let w = run_oracle("wld", &[&env.wld]);
    let (bx, by) = env.chest.get();
    assert_eq!(
        chest_slots(&w, bx, by),
        vec![(0, 23, 3, 0), (2, 23, 5, 2), (5, 965, 8, 0)],
        "S02 箱子槽序/词缀"
    );
}

/// S03 中间存在多个空槽：空槽位置不改变。
#[test]
fn s03_holes_stay_at_same_slots() {
    let env = standard_case(false);
    let mut state = state_for(&env);
    state.save_play_to_disk().unwrap();
    let p = run_oracle("plr", &[&env.plr]);
    for hole in [1, 3, 4, 5, 6, 7, 8, 9, 10, 14, 15] {
        assert_eq!(inv_slot(&p, hole).0, 0, "S03 空槽 {hole} 被写入内容");
    }
    assert_eq!(inv_slot(&p, 0).0, 3507);
    assert_eq!(inv_slot(&p, 12).0, 8);
    let w = run_oracle("wld", &[&env.wld]);
    let (bx, by) = env.chest.get();
    let cs = chest_slots(&w, bx, by);
    assert!(!cs.iter().any(|(slot, ..)| *slot == 1 || *slot == 4), "S03 箱内空槽被填: {cs:?}");
}

/// S04 交换两个带附加属性的对象：身份和属性一致迁移。
#[test]
fn s04_swapping_metadata_stacks_moves_identity() {
    let env = standard_case(false);
    let mut state = state_for(&env);
    {
        let p = state.play.player.as_mut().unwrap();
        p.inv.bag.swap(1, 3);
    }
    state.save_play_to_disk().unwrap();
    let p = run_oracle("plr", &[&env.plr]);
    assert_eq!(inv_slot(&p, 11), (14, 4, 0, false), "原槽 13 应连同属性移到 11");
    assert_eq!(inv_slot(&p, 13), (14, 9, 2, true), "原槽 11 应连同属性移到 13");
}

/// S05 光标持物时保存退出：不丢失、不重复。
#[test]
fn s05_cursor_stack_is_settled_without_loss_or_duplication() {
    let env = standard_case(false);
    let mut state = state_for(&env);
    state.play.cursor_stack = Some(ItemStack::with_metadata(ItemId(14), 3, 2, false));
    let before_total: u32 = {
        let p = state.play.player.as_ref().unwrap();
        let mut sum = 3;
        for i in 0..crate::player::TOTAL_INV_SLOTS {
            if let Some(st) = p.inv.slot_ref(i).and_then(|v| v.as_ref()) {
                if st.id == ItemId(14) {
                    sum += st.count;
                }
            }
        }
        sum
    };
    state.save_play_and_exit().unwrap();
    let p = run_oracle("plr", &[&env.plr]);
    let mut after_total = 0u32;
    for i in 0..58 {
        let (id, count, ..) = inv_slot(&p, i);
        if id == 14 {
            after_total += count as u32;
        }
    }
    assert_eq!(after_total, before_total, "S05 光标持物结算后总量不一致 s10={:?} s11={:?} s13={:?}", inv_slot(&p, 10), inv_slot(&p, 11), inv_slot(&p, 13));
    // 收藏标记不同（false vs true）属于不同物品身份，不得合并；光标物品落入首个空口袋槽 bag[0]。
    assert_eq!(inv_slot(&p, 10), (14, 3, 2, false), "光标物品应完整落入首个空槽");
    assert_eq!(inv_slot(&p, 11), (14, 9, 2, true), "收藏物品原堆不得被并堆");
    assert_eq!(inv_slot(&p, 13), (14, 4, 0, false), "不同词缀不得合并");
}

/// S06 装备状态改变后重开：读回结果与提交状态一致（文件由 oracle 判，重开由产品读）。
#[test]
fn s06_equipment_change_survives_reopen() {
    let env = standard_case(false);
    let mut state = state_for(&env);
    {
        let p = state.play.player.as_mut().unwrap();
        p.inv.armor[1] = Some(ItemStack::with_metadata(ItemId(90), 1, 7, true));
        p.inv.accessory = Some(ItemStack::with_metadata(ItemId(285), 1, 9, true));
    }
    state.save_play_and_exit().unwrap();
    let p = run_oracle("plr", &[&env.plr]);
    assert_eq!(equip_slot(&p, "armor", 1), (90, 7, true), "S06 护甲槽 1");
    assert_eq!(equip_slot(&p, "armor", 3), (285, 9, true), "S06 饰品槽 3");
    let reopened = state_for(&env);
    let pl = reopened.play.player.as_ref().unwrap();
    assert_eq!(pl.inv.armor[1].as_ref().map(|s| (s.id.0, s.prefix, s.favorite)), Some((90, 7, true)));
    assert_eq!(pl.inv.accessory.as_ref().map(|s| (s.id.0, s.prefix, s.favorite)), Some((285, 9, true)));
}

/// S07 仅修改一个世界单元：其他无关区域和对象保持。
#[test]
fn s07_single_cell_edit_only_changes_that_cell() {
    let env = standard_case(false);
    let before_wld = env.dir.join("before.wld");
    std::fs::copy(&env.wld, &before_wld).unwrap();
    let mut state = state_for(&env);
    let (tx, ty) = {
        let w = state.play.world.as_mut().unwrap();
        (w.spawn_tx + 5, w.spawn_ty + 2)
    };
    {
        let w = state.play.world.as_mut().unwrap();
        let prev = w.get(tx, ty);
        let next = if prev == BlockId::STONE { BlockId::DIRT } else { BlockId::STONE };
        w.set(tx, ty, next);
    }
    state.save_play_to_disk().unwrap();
    let td = run_oracle("tile-diff", &[&before_wld, &env.wld]);
    assert!(td.contains("changed=1"), "S07 只应改变一个格: {td}");
    assert!(td.contains(&format!("({tx},{ty})")), "S07 改变位置应为 ({tx},{ty}): {td}");
    let w0 = run_oracle("wld", &[&before_wld]);
    let w1 = run_oracle("wld", &[&env.wld]);
    let (bx, by) = env.chest.get();
    assert_eq!(chest_slots(&w0, bx, by), chest_slots(&w1, bx, by), "S07 改一格不应影响箱子");
    assert_eq!(run_oracle("chest-diff", &[&before_wld, &env.wld]), "chests a=2 b=2", "S07 改一格不应影响箱子/补给箱");
    assert_eq!(jnum(&w0, "time"), jnum(&w1, "time"), "S07 改一格不应改时间");
    let p0 = run_oracle("plr", &[&env.plr]);
    assert_eq!(inv_slot(&p0, 0), (3507, 1, 5, true));
}

/// S08 游玩一段时间后重进：时间与提交值一致。
#[test]
fn s08_world_time_persists() {
    let env = standard_case(false);
    let mut state = state_for(&env);
    state.play.day_t = 101.0;
    state.save_play_and_exit().unwrap();
    let w = run_oracle("wld", &[&env.wld]);
    let expected = (101.0 - 33.75) / 112.5 * 54000.0;
    assert!((jnum(&w, "time") - expected).abs() < 1e-3, "S08 time={} expected={expected}", jnum(&w, "time"));
    assert!(jbool(&w, "day_time"), "S08 101 应为白天");
    let reopened = state_for(&env);
    assert!((reopened.play.day_t - 101.0).abs() < 0.01, "S08 重进 day_t={}", reopened.play.day_t);

    // 夜间：150 → 夜间标记
    let mut state = state_for(&env);
    state.play.day_t = 150.0;
    state.save_play_to_disk().unwrap();
    let w = run_oracle("wld", &[&env.wld]);
    // 原版夜间 time 单独从 0 起算（0..32400），146.25..180 为 0..32400。
    let expected = (150.0 - 146.25) / 67.5 * 32400.0;
    assert!((jnum(&w, "time") - expected).abs() < 1e-3, "S08 夜间 time={} expected={expected}", jnum(&w, "time"));
    assert!(!jbool(&w, "day_time"), "S08 150 应为夜间");
    let reopened = state_for(&env);
    assert!((reopened.play.day_t - 150.0).abs() < 0.01, "S08 夜间重进 day_t={}", reopened.play.day_t);
}

/// S09 第二个文件写入失败：不产生不可恢复的混合代。
/// 复用已提交事务的失败注入：目标路径位于普通文件之下，预检/暂存阶段失败即中止。
#[test]
fn s09_second_file_failure_leaves_no_mixed_generation() {
    let dir = std::env::temp_dir().join(format!("tr-matrix-s09-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // 稳定用 oracle 检查第一文件仍为旧代：两文件都是普通文本，这里只比较字节。
    let world = dir.join("World.wld");
    let plr = dir.join("Hero.plr");
    std::fs::write(&world, b"old-world").unwrap();
    std::fs::write(&plr, b"old-player").unwrap();
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"x").unwrap();
    let bad_plr = blocker.join("Hero.plr");
    let err = commit_save_bundle(
        &world,
        &[(plr.clone(), b"new-player".to_vec()), (bad_plr, b"new-world-attempt".to_vec())],
    );
    assert!(err.is_err(), "S09 第二个文件不可写必须失败");
    assert_eq!(std::fs::read(&world).unwrap(), b"old-world", "S09 第一个文件不得进入新代");
    assert_eq!(std::fs::read(&plr).unwrap(), b"old-player", "S09 原角色文件保持不变");
    assert!(!journal_path(&world).exists(), "S09 失败后不得残留事务日志");
    let _ = std::fs::remove_dir_all(&dir);
}

/// S10 提交中途强制中断：重启能够恢复完整的一代。
#[test]
fn s10_interrupted_commit_recovers_previous_generation() {
    let dir = std::env::temp_dir().join(format!("tr-matrix-s10-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let world = dir.join("World.wld");
    let plr = dir.join("Hero.plr");
    std::fs::write(&world, b"gen1-world").unwrap();
    std::fs::write(&plr, b"gen1-player").unwrap();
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
        write_synced(&e.tmp, b"gen2").unwrap();
        std::fs::copy(&e.target, &e.backup).unwrap();
    }
    write_journal(&journal_path(&world), "prepared", &entries).unwrap();
    // 模拟：角色已换成 gen2，世界被移走（崩溃点落在两个 rename 之间）。
    std::fs::copy(&entries[0].tmp, &entries[0].target).unwrap();
    std::fs::rename(&entries[1].target, &entries[1].old).unwrap();
    restore_bundle_backups(&entries, &journal_path(&world)).unwrap();
    assert_eq!(std::fs::read(&world).unwrap(), b"gen1-world", "S10 世界应恢复到上一代");
    assert_eq!(std::fs::read(&plr).unwrap(), b"gen1-player", "S10 角色应恢复到上一代");
    let _ = std::fs::remove_dir_all(&dir);
}

/// S11 在另一世界加载开发快照：身份不匹配时拒绝或独立分支。
/// 由 `save.rs` 的 `bound_snapshot_rejects_copied_cross_world_file` 与
/// `snapshot_loads_into_non_default_world_preserving_dimensions` 覆盖，这里锁住其入口仍存在。
#[test]
fn s11_cross_world_snapshot_rejection_test_present() {
    let src = include_str!("../save.rs");
    assert!(src.contains("fn bound_snapshot_rejects_copied_cross_world_file()"), "S11 用例缺失");
    assert!(src.contains("fn snapshot_loads_into_non_default_world_preserving_dimensions()"), "S11 用例缺失");
}

/// S12 读取不支持的数据区段/未识别物品：保留原数据。
#[test]
fn s12_unknown_items_and_tail_bytes_survive() {
    let env = Env::new("s12");
    // 未登记 netID：玩家背包、护甲、箱子里各放一个；文件尾部有未知字节。
    write_base(
        &env,
        &[s(0, 60001, 2, 3), s(7, 23, 3, 0)],
        &[s(0, 3507, 1, 0), s(20, 60002, 5, 4), s(21, 14, 7, 0)],
        &[s(0, 60003, 1, 1)],
        &[],
        true,
    );
    let mut state = state_for(&env);
    state.save_play_to_disk().unwrap();
    let p = run_oracle("plr", &[&env.plr]);
    assert_eq!(inv_slot(&p, 20), (60002, 5, 4, false), "S12 未识别物品被改写: {:?}", inv_slot(&p, 20));
    assert_eq!(equip_slot(&p, "armor", 0), (60003, 1, false), "S12 未识别护甲被改写");
    let w = run_oracle("wld", &[&env.wld]);
    let (bx, by) = env.chest.get();
    assert_eq!(
        chest_slots(&w, bx, by),
        vec![(0, 60001, 2, 3), (7, 23, 3, 0)],
        "S12 箱内未识别物品/槽序被改写"
    );
    assert!(std::fs::read(&env.wld).unwrap().ends_with(b"UNKNOWN_WLD_TAIL"), "S12 世界尾部未知字节丢失");
    let plain = tr_world::decrypt_plr(&std::fs::read(&env.plr).unwrap()).unwrap();
    assert!(
        plain.windows(b"UNKNOWN_PLR_TAIL".len()).any(|x| x == b"UNKNOWN_PLR_TAIL"),
        "S12 角色尾部未知字节丢失"
    );
}

/// S13 自动保存和退出相邻发生：只能得到一致提交。
#[test]
fn s13_autosave_then_exit_commits_latest_state() {
    let env = standard_case(false);
    let mut state = state_for(&env);
    {
        let p = state.play.player.as_mut().unwrap();
        p.inv.hotbar[2] = Some(ItemStack::with_metadata(ItemId(14), 42, 0, false));
    }
    state.play.day_t = 100.0;
    state.save_play_to_disk().unwrap();
    let p = run_oracle("plr", &[&env.plr]);
    assert_eq!(inv_slot(&p, 2), (14, 42, 0, false), "S13 自动保存内容");

    {
        let p = state.play.player.as_mut().unwrap();
        p.inv.hotbar[2] = Some(ItemStack::with_metadata(ItemId(14), 43, 0, false));
    }
    state.play.day_t = 101.0;
    state.save_play_and_exit().unwrap();
    let p = run_oracle("plr", &[&env.plr]);
    assert_eq!(inv_slot(&p, 2), (14, 43, 0, false), "S13 退出保存必须写最新状态");
    let w = run_oracle("wld", &[&env.wld]);
    let expected = (101.0 - 33.75) / 112.5 * 54000.0;
    assert!((jnum(&w, "time") - expected).abs() < 1e-3, "S13 退出时间");
    assert_eq!(state.ui.screen, Screen::Title);
}

/// S14 提交后刷新列表失败：已提交数据稳定，界面状态合法。
#[test]
fn s14_refresh_failure_after_commit_keeps_committed_data() {
    let env = standard_case(false);
    let mut state = state_for(&env);
    state.play.day_t = 100.0;
    let outcome = state.save_play_and_exit_with(|_| Err("list disk unavailable".into())).unwrap();
    assert_eq!(outcome, SaveExitOutcome::SavedRefreshFailed("list disk unavailable".into()));
    assert_eq!(state.ui.screen, Screen::Title, "S14 提交成功后刷新失败仍应进入标题页");
    let w = run_oracle("wld", &[&env.wld]);
    let expected = (100.0 - 33.75) / 112.5 * 54000.0;
    assert!((jnum(&w, "time") - expected).abs() < 1e-3, "S14 已提交数据必须稳定");
}

// ---------------------------------------------------------------- P0-04 正常启动发现与恢复（S15–S21）

struct DiskBundle {
    root: PathBuf,
    players: PathBuf,
    worlds: PathBuf,
    plr: PathBuf,
    world: PathBuf,
    entries: Vec<BundleEntry>,
}

impl DiskBundle {
    fn new(tag: &str) -> Self {
        static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("tr-boot-{tag}-{}-{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let players = root.join("Players");
        let worlds = root.join("Worlds");
        std::fs::create_dir_all(&players).unwrap();
        std::fs::create_dir_all(&worlds).unwrap();
        let plr = players.join("Hero.plr");
        let world = worlds.join("World.wld");
        std::fs::write(&plr, b"gen1-player").unwrap();
        std::fs::write(&world, b"gen1-world").unwrap();
        std::fs::copy(&plr, backup_path(&plr)).unwrap();
        std::fs::copy(&world, backup_path(&world)).unwrap();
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
            let next = if e.target == plr { b"gen2-player".as_slice() } else { b"gen2-world".as_slice() };
            write_synced(&e.tmp, next).unwrap();
        }
        write_journal(&journal_path(&world), "prepared", &entries).unwrap();
        Self { root, players, worlds, plr, world, entries }
    }

    fn refresh(&self) -> GameSession {
        let mut session = GameSession::default();
        session.refresh_all_in(&self.players, &self.worlds).expect("正常启动列表刷新应恢复事务");
        session
    }
}

impl Drop for DiskBundle {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// S15：已写 prepared、未替换任何正式文件，正常列表刷新不改动旧代且清理日志。
#[test]
fn s15_prepared_before_replacement_keeps_old_generation_on_boot() {
    let b = DiskBundle::new("s15");
    let session = b.refresh();
    assert_eq!(std::fs::read(&b.plr).unwrap(), b"gen1-player");
    assert_eq!(std::fs::read(&b.world).unwrap(), b"gen1-world");
    assert!(!journal_path(&b.world).exists());
    assert_eq!(session.characters.len(), 1);
    assert_eq!(session.worlds.len(), 1);
}

/// S16：第一文件（角色）被移走，正常启动扫描世界侧日志并恢复，再出现在角色列表。
#[test]
fn s16_missing_character_is_discovered_and_restored_by_normal_boot() {
    let b = DiskBundle::new("s16");
    std::fs::rename(&b.entries[0].target, &b.entries[0].old).unwrap();
    assert!(!b.plr.exists(), "模拟中断点：正式角色路径不存在");
    let session = b.refresh();
    assert_eq!(std::fs::read(&b.plr).unwrap(), b"gen1-player");
    assert_eq!(std::fs::read(&b.world).unwrap(), b"gen1-world");
    assert!(!journal_path(&b.world).exists());
    assert_eq!(session.characters.len(), 1, "恢复后角色必须在正常列表中可见");
    assert_eq!(session.worlds.len(), 1);
}

/// S17：第一文件已提交新一代，第二文件仍为旧代，重启回滚到完整旧代，不暴露混合代。
#[test]
fn s17_half_committed_bundle_rolls_back_without_mixed_generation() {
    let b = DiskBundle::new("s17");
    std::fs::rename(&b.plr, &b.entries[0].old).unwrap();
    std::fs::rename(&b.entries[0].tmp, &b.plr).unwrap();
    assert_eq!(std::fs::read(&b.plr).unwrap(), b"gen2-player");
    b.refresh();
    assert_eq!(std::fs::read(&b.plr).unwrap(), b"gen1-player");
    assert_eq!(std::fs::read(&b.world).unwrap(), b"gen1-world");
}

/// S18：第二文件（世界）被移走，正常启动不依赖人工选中缺失文件即可发现并恢复。
#[test]
fn s18_missing_world_is_discovered_and_restored_by_normal_boot() {
    let b = DiskBundle::new("s18");
    std::fs::rename(&b.world, &b.entries[1].old).unwrap();
    assert!(!b.world.exists(), "模拟中断点：正式世界路径不存在");
    let session = b.refresh();
    assert_eq!(std::fs::read(&b.world).unwrap(), b"gen1-world");
    assert_eq!(std::fs::read(&b.plr).unwrap(), b"gen1-player");
    assert_eq!(session.worlds.len(), 1, "恢复后世界必须在正常列表中可见");
}

/// S19：两文件都已替换（提交点已过，但 committed 标记尚未写入且日志仍在），
/// 重启按真实提交点保留完整新代并补完清理，绝不把已提交的新代倒回旧代。
#[test]
fn s19_both_replaced_past_commit_point_keeps_new_generation() {
    let b = DiskBundle::new("s19");
    for e in &b.entries {
        std::fs::rename(&e.target, &e.old).unwrap();
        std::fs::rename(&e.tmp, &e.target).unwrap();
    }
    assert_eq!(std::fs::read(&b.plr).unwrap(), b"gen2-player");
    assert_eq!(std::fs::read(&b.world).unwrap(), b"gen2-world");
    b.refresh();
    assert_eq!(std::fs::read(&b.plr).unwrap(), b"gen2-player", "两文件已换入后提交点已过，应保留新代");
    assert_eq!(std::fs::read(&b.world).unwrap(), b"gen2-world");
    assert!(!journal_path(&b.world).exists());
    for e in &b.entries {
        assert!(!e.tmp.exists() && !e.old.exists(), "提交后清理应删除侧车");
    }
}

/// S21：恢复过程可重复进入，第二次正常刷新保持幂等。
#[test]
fn s21_recovery_is_idempotent_on_repeated_boot() {
    let b = DiskBundle::new("s21");
    std::fs::rename(&b.world, &b.entries[1].old).unwrap();
    // 第一次只恢复世界（只扫描世界目录，模拟恢复中断前已修复该文件）。
    crate::state::recover_pending_bundles_in(&b.worlds).unwrap();
    assert_eq!(std::fs::read(&b.world).unwrap(), b"gen1-world");
    // 再次走完整正常启动，不得损坏已恢复文件。
    b.refresh();
    assert_eq!(std::fs::read(&b.plr).unwrap(), b"gen1-player");
    assert_eq!(std::fs::read(&b.world).unwrap(), b"gen1-world");
}

/// S25/S26：降级读取后的自动保存、主动退出与 Drop 兜底共用同一写保护。
#[test]
fn s25_s26_degraded_world_blocks_all_save_entries_and_leaves_files_untouched() {
    let env = standard_case(false);
    let before_plr = std::fs::read(&env.plr).unwrap();
    let before_wld = std::fs::read(&env.wld).unwrap();
    let mut state = state_for(&env);
    state.play.world_write_protected = Some("chests".into());
    state.play.day_t = 111.0;
    let explicit = state.save_play_to_disk().expect_err("降级读取必须拒绝主动保存");
    assert!(explicit.contains("降级读取"), "{explicit}");
    let exit = state.save_play_and_exit().expect_err("降级读取必须拒绝退出保存");
    assert!(exit.contains("降级读取"), "{exit}");
    // Drop 兜底同样走 save_play_to_disk；直接释放后文件保持原样。
    drop(state);
    assert_eq!(std::fs::read(&env.plr).unwrap(), before_plr, "写保护下角色文件不得被改写");
    assert_eq!(std::fs::read(&env.wld).unwrap(), before_wld, "写保护下世界文件不得被改写");
}

/// S27：真实截断 `.wld` 的箱子段，正常启动必须记录降级段并自动进入写保护。
#[test]
fn s29_real_bundle_interrupted_before_journal_removal_recovers_old_generation_via_oracle() {
    let env = standard_case(false);
    let plr_before = std::fs::read(&env.plr).unwrap();
    let wld_before = std::fs::read(&env.wld).unwrap();
    let plr_json_before = run_oracle("plr", &[&env.plr]);
    let wld_json_before = run_oracle("wld", &[&env.wld]);
    let pid = std::process::id();
    let mut entries = Vec::new();
    for (target, replacement) in [(&env.plr, vec![0x31u8; 64]), (&env.wld, vec![0x32u8; 128])] {
        let tmp = sidecar(target, &format!("tr-save.tmp.{pid}"));
        let old = sidecar(target, &format!("tr-save.old.{pid}"));
        let backup = backup_path(target);
        std::fs::write(&tmp, &replacement).unwrap();
        std::fs::copy(target, &backup).unwrap();
        entries.push(BundleEntry { target: target.clone(), tmp, old, backup, existed: true });
    }
    // 模拟“两文件已替换为新代，但删除日志前中断”：正式路径已是坏新字节，旧代只在备份。
    for e in &entries {
        std::fs::rename(&e.target, &e.old).unwrap();
        std::fs::copy(&e.tmp, &e.target).unwrap();
    }
    write_journal(&journal_path(&env.wld), "prepared", &entries).unwrap();
    // 新进程/正常启动只走生产目录扫描恢复，不直接调用内部回滚函数。
    recover_pending_bundles_in(&env.dir).expect("真实存档包 prepared 恢复必须成功");
    assert_eq!(std::fs::read(&env.plr).unwrap(), plr_before, "角色文件必须恢复旧代原字节");
    assert_eq!(std::fs::read(&env.wld).unwrap(), wld_before, "世界文件必须恢复旧代原字节");
    assert_eq!(run_oracle("plr", &[&env.plr]), plr_json_before, "独立 oracle 必须读回同一角色旧代");
    assert_eq!(run_oracle("wld", &[&env.wld]), wld_json_before, "独立 oracle 必须读回同一世界旧代");
    assert!(!journal_path(&env.wld).exists(), "恢复完成后事务日志必须删除");
    for e in &entries {
        assert!(!e.tmp.exists() && !e.old.exists(), "恢复后不得遗留临时/旧文件: {}", e.tmp.display());
    }
}

/// S30：同一真实存档包在多个保存中断点下的交叉矩阵，全部由独立 oracle 校验旧代或已提交代语义。
#[test]
fn s30_real_bundle_crash_point_matrix_is_oracle_equivalent() {
    for mode in ["replaced_both", "between_old_rename_and_tmp_rename", "replaced_first_only", "legacy_committed_cleanup"] {
        let env = standard_case(false);
        let plr_before = std::fs::read(&env.plr).unwrap();
        let wld_before = std::fs::read(&env.wld).unwrap();
        let plr_json = run_oracle("plr", &[&env.plr]);
        let wld_json = run_oracle("wld", &[&env.wld]);
        let pid = std::process::id();
        let mut entries = Vec::new();
        for (target, replacement) in [(&env.plr, vec![0x41u8; 96]), (&env.wld, vec![0x42u8; 160])] {
            let tmp = sidecar(target, &format!("tr-save.tmp.{pid}"));
            let old = sidecar(target, &format!("tr-save.old.{pid}"));
            let backup = backup_path(target);
            std::fs::write(&tmp, &replacement).unwrap();
            std::fs::copy(target, &backup).unwrap();
            entries.push(BundleEntry { target: target.clone(), tmp, old, backup, existed: true });
        }
        match mode {
            "replaced_both" => {
                for e in &entries {
                    std::fs::rename(&e.target, &e.old).unwrap();
                    std::fs::rename(&e.tmp, &e.target).unwrap();
                }
            }
            "between_old_rename_and_tmp_rename" => {
                std::fs::rename(&entries[0].target, &entries[0].old).unwrap();
                std::fs::rename(&entries[1].target, &entries[1].old).unwrap();
            }
            "replaced_first_only" => {
                std::fs::rename(&entries[0].target, &entries[0].old).unwrap();
                std::fs::copy(&entries[0].tmp, &entries[0].target).unwrap();
            }
            "legacy_committed_cleanup" => {
                std::fs::copy(&entries[0].target, &entries[0].old).unwrap();
            }
            _ => unreachable!(),
        }
        let status = if mode == "legacy_committed_cleanup" { "committed" } else { "prepared" };
        write_journal(&journal_path(&env.wld), status, &entries).unwrap();
        recover_pending_bundles_in(&env.dir).unwrap_or_else(|e| panic!("{mode} 恢复失败: {e}"));
        if mode == "replaced_both" {
            // 两文件都已换入 = 提交点已过：保留完整新字节，只补清理，不回滚旧代。
            assert_eq!(std::fs::read(&env.plr).unwrap(), vec![0x41u8; 96], "{mode}: 角色应保持已换入新代");
            assert_eq!(std::fs::read(&env.wld).unwrap(), vec![0x42u8; 160], "{mode}: 世界应保持已换入新代");
        } else {
            assert_eq!(std::fs::read(&env.plr).unwrap(), plr_before, "{mode}: 角色文件必须保持旧代原字节");
            assert_eq!(std::fs::read(&env.wld).unwrap(), wld_before, "{mode}: 世界文件必须保持旧代原字节");
            assert_eq!(run_oracle("plr", &[&env.plr]), plr_json, "{mode}: oracle 角色旧代不一致");
            assert_eq!(run_oracle("wld", &[&env.wld]), wld_json, "{mode}: oracle 世界旧代不一致");
        }
        assert!(!journal_path(&env.wld).exists(), "{mode}: 恢复后日志必须删除");
        for e in &entries {
            assert!(!e.tmp.exists() && !e.old.exists(), "{mode}: 残留侧车 {}", e.tmp.display());
        }
    }
}

#[test]
fn s27_real_truncated_chest_section_sets_degraded_write_protection() {
    let env = standard_case(false);
    let mut bytes = std::fs::read(&env.wld).unwrap();
    let (header, _) = tr_world::read_file_header(&bytes).expect("读取 WLD 头");
    let chest_off = header.chest_section_offset().expect("WLD 头箱子段偏移");
    bytes.truncate(chest_off);
    std::fs::write(&env.wld, &bytes).unwrap();
    let before_plr = std::fs::read(&env.plr).unwrap();
    let before_wld = std::fs::read(&env.wld).unwrap();
    let mut state = state_for(&env);
    assert_eq!(state.ui.screen, Screen::Playing, "降级世界必须仍能进入游玩: toast={}", state.ui.toast);
    assert!(
        state.play.world_write_protected.as_deref().is_some_and(|s| s.contains("chests")),
        "截断箱子段必须记录降级保护: {:?}",
        state.play.world_write_protected
    );
    let err = state.save_play_to_disk().expect_err("真实降级读取必须拒绝保存");
    assert!(err.contains("降级读取"), "{err}");
    drop(state);
    assert_eq!(std::fs::read(&env.plr).unwrap(), before_plr, "降级后角色文件不得被改写");
    assert_eq!(std::fs::read(&env.wld).unwrap(), before_wld, "降级后世界文件不得被改写");
}

// ---------------------------------------------------------------- P0-03 留存样本时间复验

fn write_minimal_plr(path: &Path) {
    let loadout = PlrLoadout {
        summary: PlrSummary {
            name: "Hero".into(),
            difficulty: 1,
            playtime_ticks: 7,
            life: 100,
            max_life: 100,
            mana: 20,
            max_mana: 20,
            favorite: false,
        },
        inventory: vec![empty_cell(); 58],
        armor_slots: vec![empty_cell(); 20],
        dye_slots: vec![empty_cell(); 10],
        hair_style: 1,
        skin_variant: 0,
        colors: PlrColors::default(),
    };
    let plain = tr_world::new_plr_plain(&loadout, false).unwrap();
    std::fs::write(path, tr_world::encrypt_plr(&plain).unwrap()).unwrap();
}

/// 对一份 `.wld` 样本执行「载入 → 设置提交时间 → 产品保存 → 检查器读回 → 重开」。
fn assert_sample_time_roundtrip(env: &Env, label: &str, day_t: f32, night: f32) {
    let mut state = state_for(env);
    state.play.day_t = day_t;
    state.save_play_to_disk().unwrap_or_else(|e| panic!("{label} 白天保存失败: {e}"));
    let w = run_oracle("wld", &[&env.wld]);
    let expected = (((day_t - 33.75) / 112.5 * 54000.0) as f64);
    assert!((jnum(&w, "time") - expected).abs() < 1e-3, "{label} 白天读回 time={} expected={expected}", jnum(&w, "time"));
    assert!(jbool(&w, "day_time"), "{label} 白天标记错误");
    let reopened = state_for(env);
    assert!((reopened.play.day_t - day_t).abs() < 0.01, "{label} 白天重开 day_t={} expected={day_t}", reopened.play.day_t);

    let mut state = state_for(env);
    state.play.day_t = night;
    state.save_play_and_exit().unwrap_or_else(|e| panic!("{label} 夜间保存失败: {e}"));
    let w = run_oracle("wld", &[&env.wld]);
    let expected = (((night - 146.25) / 67.5 * 32400.0) as f64);
    assert!((jnum(&w, "time") - expected).abs() < 1e-3, "{label} 夜间读回 time={} expected={expected}", jnum(&w, "time"));
    assert!(!jbool(&w, "day_time"), "{label} 夜间标记错误");
    let reopened = state_for(env);
    assert!((reopened.play.day_t - night).abs() < 0.01, "{label} 夜间重开 day_t={} expected={night}", reopened.play.day_t);
    println!("RETAINED_OK {label} day={day_t} night={night}");
}

/// P0-03：Large/Fresh/Spring 留存样本与真实 1.4 世界文件，`sync_props_time` 的提交时间
/// 必须真正写入属性段（独立检查器读回 = 提交时间），重开后换算回同一 `day_t`。
// ---------------------------------------------------------------- TR-9D 真实中断事务

/// 子进程专用入口：对真实 A/B 两代文件执行生产 `commit_save_bundle`，由
/// `TR_SAVE_INTERRUPT_POINT` 在指定位置硬退出（仅测试编译包含注入点）。
#[test]
#[ignore = "internal: invoked only as TR-9D crash subprocess"]
fn save_interrupt_commit_helper() {
    let Ok(root) = std::env::var("TR_SAVE_CHILD_ROOT") else {
        return;
    };
    let root = PathBuf::from(root);
    let players = root.join("Players");
    let worlds = root.join("Worlds");
    let incoming = root.join("Incoming");
    let plr = players.join("Hero.plr");
    let world = worlds.join("World.wld");
    let b_plr = std::fs::read(incoming.join("B.plr")).unwrap();
    let b_wld = std::fs::read(incoming.join("B.wld")).unwrap();
    let result = commit_save_bundle(&world, &[(plr, b_plr), (world.clone(), b_wld)]);
    match result {
        Ok(()) => println!("CHILD_COMMIT_OK"),
        Err(err) => println!("CHILD_COMMIT_ERR {err}"),
    }
}

struct GenerationPair {
    a_plr: Vec<u8>,
    a_wld: Vec<u8>,
    b_plr: Vec<u8>,
    b_wld: Vec<u8>,
    a_plr_json: String,
    a_wld_json: String,
    b_plr_json: String,
    b_wld_json: String,
    a_slot11: (i32, i32, u8, bool),
    b_slot11: (i32, i32, u8, bool),
    a_time: f64,
    b_time: f64,
}

/// 生成可区分、带未知尾部的合法 A/B 两代（均由产品写入器写出，独立 oracle 先确认代别）。
fn make_generation_pair(tag: &str) -> GenerationPair {
    let env_a = standard_case(true);
    let a_plr = std::fs::read(&env_a.plr).unwrap();
    let a_wld = std::fs::read(&env_a.wld).unwrap();
    let a_plr_json = run_oracle("plr", &[&env_a.plr]);
    let a_wld_json = run_oracle("wld", &[&env_a.wld]);
    let a_slot11 = inv_slot(&a_plr_json, 11);
    let a_time = jnum(&a_wld_json, "time");

    let env_b = Env::new(&format!("tr9d-b-{tag}"));
    std::fs::write(&env_b.plr, &a_plr).unwrap();
    std::fs::write(&env_b.wld, &a_wld).unwrap();
    let mut state = state_for(&env_b);
    {
        let p = state.play.player.as_mut().unwrap();
        p.inv.bag[1] = Some(ItemStack::with_metadata(ItemId(14), 77, 2, true));
    }
    state.play.day_t = 101.0;
    state.save_play_to_disk().expect("生成 B 代产品保存成功");
    let b_plr = std::fs::read(&env_b.plr).unwrap();
    let b_wld = std::fs::read(&env_b.wld).unwrap();
    let b_plr_json = run_oracle("plr", &[&env_b.plr]);
    let b_wld_json = run_oracle("wld", &[&env_b.wld]);
    let b_slot11 = inv_slot(&b_plr_json, 11);
    let b_time = jnum(&b_wld_json, "time");
    assert_ne!(a_slot11, b_slot11, "A/B 角色槽位必须可区分");
    assert!((a_time - b_time).abs() > 100.0, "A/B 世界时间必须可区分: {a_time} vs {b_time}");
    assert!(a_wld.ends_with(b"UNKNOWN_WLD_TAIL"), "A 世界缺未知尾部");
    assert!(b_wld.ends_with(b"UNKNOWN_WLD_TAIL"), "B 世界保存后未知尾部丢失");
    let b_plain = tr_world::decrypt_plr(&b_plr).unwrap();
    assert!(b_plain.windows(b"UNKNOWN_PLR_TAIL".len()).any(|w| w == b"UNKNOWN_PLR_TAIL"), "B 角色保存后未知尾部丢失");
    GenerationPair {
        a_plr,
        a_wld,
        b_plr,
        b_wld,
        a_plr_json,
        a_wld_json,
        b_plr_json,
        b_wld_json,
        a_slot11,
        b_slot11,
        a_time,
        b_time,
    }
}

fn tr9d_sidecars_under(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n.starts_with('.') && (n.contains(".tr-save.tmp.") || n.contains(".tr-save.old.")) {
            out.push(n);
        }
    }
    out
}

fn tr9d_has_journal(dir: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return false;
    };
    rd.flatten().any(|e| {
        let n = e.file_name().to_string_lossy().to_string();
        n.starts_with('.') && n.ends_with(".tr-save-journal")
    })
}

/// TR-9D 核心矩阵：真实 `commit_save_bundle` 在 8 个中断点硬退出，两代均为合法可区分存档，
/// 分「已有文件」与「首次创建」两组。提交点 = 第二份正式文件替换完成；替换前恢复完整 A 代，
/// 替换后（包括 committed 标记前、删日志前后、清理中）保留完整 B 代并补完清理，二次刷新幂等。
#[test]
fn tr9d_real_interrupt_matrix_recovers_full_generation_with_oracle() {
    let points = [
        ("after_journal_written", false),
        ("after_old_move_0", false),
        ("after_old_move_1", false),
        ("after_new_install_0", false),
        ("after_new_install_1", true),
        ("after_commit_mark", true),
        ("during_cleanup", true),
        ("before_journal_delete", true),
        ("after_journal_delete", true),
    ];
    let exe = std::env::current_exe().expect("取得测试可执行文件路径");
    for group in ["existing", "first_create"] {
        for (point, committed) in points {
            // after_commit_mark 之前的点：after_old_move_* / after_new_install_* 仅在对应阶段存在；
            // 首次创建没有 old rename，after_old_move_* 仍会触发（循环对每项调用）。
            let pair = make_generation_pair(&format!("{group}-{point}"));
            let root = std::env::temp_dir().join(format!(
                "tr9d-crash-{group}-{point}-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&root);
            let players = root.join("Players");
            let worlds = root.join("Worlds");
            let incoming = root.join("Incoming");
            std::fs::create_dir_all(&players).unwrap();
            std::fs::create_dir_all(&worlds).unwrap();
            std::fs::create_dir_all(&incoming).unwrap();
            let plr = players.join("Hero.plr");
            let world = worlds.join("World.wld");
            if group == "existing" {
                std::fs::write(&plr, &pair.a_plr).unwrap();
                std::fs::write(&world, &pair.a_wld).unwrap();
            }
            std::fs::write(incoming.join("B.plr"), &pair.b_plr).unwrap();
            std::fs::write(incoming.join("B.wld"), &pair.b_wld).unwrap();

            let mut cmd = Command::new(&exe);
            cmd.arg("--exact")
                .arg("state::save_matrix::save_interrupt_commit_helper")
                .arg("--ignored")
                .arg("--nocapture")
                .env("TR_SAVE_CHILD_ROOT", &root)
                .env("TR_SAVE_INTERRUPT_POINT", point)
                .env("USERPROFILE", root.join("canary-home"));
            let out = cmd.output().expect("启动保存中断子进程");
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            let child_pid = text
                .split("TR_SAVE_INTERRUPT_TRIGGERED")
                .nth(1)
                .and_then(|s| s.split("pid=").nth(1))
                .and_then(|s| s.split_whitespace().next())
                .unwrap_or("?")
                .to_string();
            println!(
                "TR9D_TRIGGER group={group} point={point} parent_pid={} child_pid={child_pid} exit_reason=hard_exit_137 exit_code={:?}",
                std::process::id(),
                out.status.code()
            );
            assert_eq!(out.status.code(), Some(137), "{group}/{point}: 子进程必须在注入点硬退出，日志：\n{text}");
            assert!(
                text.contains(&format!("TR_SAVE_INTERRUPT_TRIGGERED point={point}")),
                "{group}/{point}: 触发位置缺失：\n{text}"
            );

            // 恢复前现场：提交点后日志必须存在（after_journal_delete 除外），不伪造日志。
            if committed && point != "after_journal_delete" {
                assert!(tr9d_has_journal(&worlds), "{group}/{point}: 提交点后日志应作为清理标记保留");
            }

            // 正常列表刷新恢复，并立即再刷新一次验幂等。
            let mut session = GameSession::default();
            session
                .refresh_all_in(&players, &worlds)
                .unwrap_or_else(|e| panic!("{group}/{point}: 正常刷新恢复失败：{e}"));
            let after_first: (Option<Vec<u8>>, Option<Vec<u8>>) =
                (std::fs::read(&plr).ok(), std::fs::read(&world).ok());
            let mut session2 = GameSession::default();
            session2
                .refresh_all_in(&players, &worlds)
                .unwrap_or_else(|e| panic!("{group}/{point}: 第二次刷新失败：{e}"));
            assert_eq!(
                (std::fs::read(&plr).ok(), std::fs::read(&world).ok()),
                after_first,
                "{group}/{point}: 第二次刷新改变了已恢复文件"
            );
            assert!(!tr9d_has_journal(&worlds), "{group}/{point}: 恢复后不得残留日志");
            assert!(tr9d_sidecars_under(&worlds).is_empty(), "{group}/{point}: 世界目录残留侧车 {:?}", tr9d_sidecars_under(&worlds));
            assert!(tr9d_sidecars_under(&players).is_empty(), "{group}/{point}: 角色目录残留侧车 {:?}", tr9d_sidecars_under(&players));

            let summary: String;
            if group == "existing" {
                assert_eq!(session.characters.len(), 1, "{group}/{point}: 恢复后角色列表");
                assert_eq!(session.worlds.len(), 1, "{group}/{point}: 恢复后世界列表");
                let expect = if committed { "B" } else { "A" };
                let want_plr = if committed { &pair.b_plr } else { &pair.a_plr };
                let want_wld = if committed { &pair.b_wld } else { &pair.a_wld };
                assert_eq!(std::fs::read(&plr).unwrap(), *want_plr, "{group}/{point}: 角色字节应为 {expect} 代");
                assert_eq!(std::fs::read(&world).unwrap(), *want_wld, "{group}/{point}: 世界字节应为 {expect} 代");
                let (want_plr_json, want_wld_json, want_slot, want_time) = if committed {
                    (&pair.b_plr_json, &pair.b_wld_json, pair.b_slot11, pair.b_time)
                } else {
                    (&pair.a_plr_json, &pair.a_wld_json, pair.a_slot11, pair.a_time)
                };
                let got_plr_json = run_oracle("plr", &[&plr]);
                let got_wld_json = run_oracle("wld", &[&world]);
                assert_eq!(&got_plr_json, want_plr_json, "{group}/{point}: oracle 角色应为 {expect} 代");
                assert_eq!(&got_wld_json, want_wld_json, "{group}/{point}: oracle 世界应为 {expect} 代");
                assert_eq!(inv_slot(&got_plr_json, 11), want_slot, "{group}/{point}: 槽位应为 {expect} 代");
                assert!((jnum(&got_wld_json, "time") - want_time).abs() < 1e-6, "{group}/{point}: 世界时间应为 {expect} 代");
                let want_tail = if committed { &pair.b_wld } else { &pair.a_wld };
                assert!(want_tail.ends_with(b"UNKNOWN_WLD_TAIL"));
                // 用产品重新打开（正常流程）确认可进游玩且读到对应代别的槽位与时间。
                let env_reopen = Env::new(&format!("tr9d-open-{group}-{point}"));
                std::fs::copy(&plr, &env_reopen.plr).unwrap();
                std::fs::copy(&world, &env_reopen.wld).unwrap();
                let reopened = state_for(&env_reopen);
                let p = reopened.play.player.as_ref().unwrap();
                let stack = p.inv.bag[1].as_ref().unwrap();
                assert_eq!((stack.id.0 as i32, stack.count as i32, stack.prefix, stack.favorite), want_slot, "{group}/{point}: 重开读到槽位应为 {expect}");
                if !committed {
                    assert!((reopened.play.day_t - 33.75).abs() < 0.1, "{group}/{point}: 重开 A 代应为清晨 day_t={}", reopened.play.day_t);
                } else {
                    assert!((reopened.play.day_t - 101.0).abs() < 0.05, "{group}/{point}: 重开 B 代 day_t={}", reopened.play.day_t);
                }
                summary = format!(
                    "generation={expect} slot11={:?} world_time={:.3} oracle_plr={} oracle_wld={}",
                    want_slot, jnum(&got_wld_json, "time"),
                    if &got_plr_json == want_plr_json { "match" } else { "MISMATCH" },
                    if &got_wld_json == want_wld_json { "match" } else { "MISMATCH" }
                );
            } else {
                let expect_present = committed;
                assert_eq!(plr.exists(), expect_present, "{group}/{point}: 首次创建恢复后角色存在性");
                assert_eq!(world.exists(), expect_present, "{group}/{point}: 首次创建恢复后世界存在性");
                assert_eq!(session.characters.len(), usize::from(expect_present), "{group}/{point}: 首次创建列表角色数");
                assert_eq!(session.worlds.len(), usize::from(expect_present), "{group}/{point}: 首次创建列表世界数");
                if expect_present {
                    assert_eq!(std::fs::read(&plr).unwrap(), pair.b_plr, "{group}/{point}: 首次创建保留 B 角色");
                    assert_eq!(std::fs::read(&world).unwrap(), pair.b_wld, "{group}/{point}: 首次创建保留 B 世界");
                    assert_eq!(run_oracle("plr", &[&plr]), pair.b_plr_json);
                    assert_eq!(run_oracle("wld", &[&world]), pair.b_wld_json);
                    summary = format!(
                        "generation=B-present slot11={:?} world_time={:.3} oracle_plr=match oracle_wld=match",
                        pair.b_slot11, pair.b_time
                    );
                } else {
                    summary = "generation=A-absent files=none oracle=absent".to_string();
                }
            }
            let reopen_mark = if group == "existing" { "ok" } else { "n/a-first-create" };
            println!(
                "TR9D_SUMMARY group={group} point={point} parent_pid={} child_pid={child_pid} exit_reason=hard_exit_137 trigger=test-compiled-injection {summary} journal=absent sidecars=absent second_refresh=idempotent reopen={reopen_mark}",
                std::process::id()
            );
            let _ = std::fs::remove_dir_all(&root);
        }
    }
}

fn tr9d_setup_prepared(tag: &str, pair: &GenerationPair) -> (PathBuf, PathBuf, Vec<BundleEntry>) {
    let dir = std::env::temp_dir().join(format!("tr9d-fault-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let plr = dir.join("Hero.plr");
    let world = dir.join("World.wld");
    std::fs::write(&plr, &pair.a_plr).unwrap();
    std::fs::write(&world, &pair.a_wld).unwrap();
    let pid = 4242;
    let entries: Vec<BundleEntry> = [(&plr, &pair.b_plr), (&world, &pair.b_wld)]
        .into_iter()
        .map(|(target, bytes)| {
            let tmp = sidecar(target, &format!("tr-save.tmp.{pid}"));
            let old = sidecar(target, &format!("tr-save.old.{pid}"));
            let backup = backup_path(target);
            write_synced(&tmp, bytes).unwrap();
            std::fs::copy(target, &backup).unwrap();
            BundleEntry { target: target.clone(), tmp, old, backup, existed: true }
        })
        .collect();
    write_journal(&journal_path(&world), "prepared", &entries).unwrap();
    (dir, world, entries)
}

/// TR-9D：缺备份在改动任何正式文件前被整组预检拦截，材料保留；补齐后重试成功且二次恢复不改代。
#[test]
fn tr9d_precheck_missing_backup_leaves_all_materials_and_retries_idempotent() {
    let pair = make_generation_pair("precheck");
    let (dir, world, entries) = tr9d_setup_prepared("precheck", &pair);
    // 模拟第一份已换入 B：预检必须阻止任何写入（B 角色保持原样不被局部触碰）。
    std::fs::copy(&entries[0].tmp, &entries[0].target).unwrap();
    std::fs::remove_file(&entries[1].backup).unwrap();
    let err = recover_pending_bundles_in_report(&dir).expect_err("缺世界备份必须拒绝恢复");
    assert!(err.contains("恢复预检失败") && err.contains("缺少备份"), "具体预检阶段缺失: {err}");
    assert!(err.contains("World.wld"), "应指出缺失备份路径: {err}");
    assert_eq!(std::fs::read(&entries[0].target).unwrap(), pair.b_plr, "预检失败不得先改动已替换的角色文件");
    assert_eq!(std::fs::read(&entries[1].target).unwrap(), pair.a_wld, "世界文件未被触碰");
    assert!(journal_path(&world).exists(), "预检失败必须保留日志");
    assert!(entries[0].backup.exists() && entries[1].tmp.exists(), "恢复材料不得先清");
    // 补齐备份后重试。
    std::fs::copy(&entries[1].target, &entries[1].backup).unwrap();
    let report = recover_pending_bundles_in_report(&dir).expect("补齐备份后重试成功");
    assert!(report.iter().all(|(_, o)| *o == RecoveryOutcome::Clean), "{report:?}");
    assert_eq!(std::fs::read(&entries[0].target).unwrap(), pair.a_plr);
    assert_eq!(std::fs::read(&entries[1].target).unwrap(), pair.a_wld);
    assert_eq!(run_oracle("plr", &[&entries[0].target]), pair.a_plr_json);
    assert_eq!(run_oracle("wld", &[&entries[1].target]), pair.a_wld_json);
    assert!(!journal_path(&world).exists());
    assert!(!entries[0].tmp.exists() && !entries[0].old.exists());
    // 第二次恢复不改代别、不再报错。
    let again = recover_pending_bundles_in_report(&dir).unwrap();
    assert!(again.is_empty(), "无事务时第二次恢复应为空: {again:?}");
    assert_eq!(std::fs::read(&entries[0].target).unwrap(), pair.a_plr);
    let _ = std::fs::remove_dir_all(&dir);
}

/// TR-9D：扫描目录不可读给具体阶段错误（不按空目录吞掉）；目录不存在才视为无事务。
#[test]
fn tr9d_unreadable_scan_directory_is_reported_not_swallowed() {
    let base = std::env::temp_dir().join(format!("tr9d-scan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let as_file = base.join("not-a-dir");
    std::fs::write(&as_file, b"x").unwrap();
    let err = recover_pending_bundles_in_report(&as_file).expect_err("扫描路径为普通文件必须报错");
    assert!(err.contains("恢复扫描阶段") && err.contains("目录不可读"), "阶段信息缺失: {err}");
    let missing = base.join("absent");
    assert!(recover_pending_bundles_in_report(&missing).expect("目录不存在视为无待恢复事务").is_empty());
    let _ = std::fs::remove_dir_all(&base);
}

/// TR-9D：替换正式文件失败报具体阶段，日志/备份/侧车全部保留，解除障碍后重试成功。
#[test]
fn tr9d_replace_failure_reports_stage_keeps_materials_and_retries() {
    let pair = make_generation_pair("replace");
    let (dir, world, entries) = tr9d_setup_prepared("replace", &pair);
    // 把角色正式路径换成非空目录，使备份回写失败；此时世界尚未被替换。先把角色目录障碍前
    // 保留旧文件到 old 模拟世界已被移走的状态（旧代材料仍在备份中）。
    std::fs::remove_file(&entries[0].target).unwrap();
    std::fs::create_dir_all(&entries[0].target).unwrap();
    std::fs::write(entries[0].target.join("child"), b"x").unwrap();
    let err = recover_pending_bundles_in_report(&dir).expect_err("替换目标不可写必须失败");
    assert!(err.contains("恢复阶段（替换正式文件）失败"), "具体阶段缺失: {err}");
    assert!(err.contains("Hero.plr"), "应指出目标路径: {err}");
    assert!(journal_path(&world).exists(), "恢复失败必须保留日志");
    assert!(entries[0].backup.exists() && entries[1].backup.exists(), "备份不得先清");
    assert!(entries[0].tmp.exists() && entries[1].tmp.exists(), "侧车不得先清");
    // 解除障碍后重试完整恢复 A 代；再来一次不改代别。
    std::fs::remove_dir_all(&entries[0].target).unwrap();
    let report = recover_pending_bundles_in_report(&dir).unwrap_or_else(|e| panic!("解除障碍后重试失败: {e}"));
    assert!(report.iter().all(|(_, o)| *o == RecoveryOutcome::Clean), "{report:?}");
    assert_eq!(std::fs::read(&entries[0].target).unwrap(), pair.a_plr);
    assert_eq!(std::fs::read(&entries[1].target).unwrap(), pair.a_wld);
    assert_eq!(run_oracle("plr", &[&entries[0].target]), pair.a_plr_json);
    assert_eq!(run_oracle("wld", &[&entries[1].target]), pair.a_wld_json);
    assert!(!journal_path(&world).exists());
    recover_pending_bundles_in_report(&dir).unwrap();
    assert_eq!(std::fs::read(&entries[0].target).unwrap(), pair.a_plr);
    let _ = std::fs::remove_dir_all(&dir);
}

/// TR-9D：回滚清理失败留日志（仍需恢复），不得宣称完成；解除障碍后重试干净。
#[test]
fn tr9d_rollback_cleanup_failure_reports_stage_and_keeps_journal() {
    let pair = make_generation_pair("cleanfail");
    let (dir, world, entries) = tr9d_setup_prepared("cleanfail", &pair);
    // 正式文件已是旧代（模拟回滚覆盖完成），但 old 侧车被目录占位使清理失败。
    std::fs::create_dir_all(&entries[0].old).unwrap();
    std::fs::write(entries[0].old.join("child"), b"x").unwrap();
    std::fs::remove_file(&entries[0].target).unwrap();
    std::fs::copy(&entries[0].backup, &entries[0].target).unwrap();
    let err = recover_pending_bundles_in_report(&dir).expect_err("侧车清理失败必须报仍需恢复");
    assert!(err.contains("恢复未完成") && err.contains("恢复清理阶段") && err.contains("侧车清理失败"), "阶段信息缺失: {err}");
    assert!(journal_path(&world).exists(), "清理失败必须保留日志以待重试");
    assert_eq!(std::fs::read(&entries[0].target).unwrap(), pair.a_plr);
    assert_eq!(std::fs::read(&entries[1].target).unwrap(), pair.a_wld);
    // 解除障碍后重试清理成功，正式文件保持 A 代。
    std::fs::remove_dir_all(&entries[0].old).unwrap();
    let report = recover_pending_bundles_in_report(&dir).unwrap_or_else(|e| panic!("清理障碍解除后重试失败: {e}"));
    assert!(report.iter().all(|(_, o)| *o == RecoveryOutcome::Clean), "{report:?}");
    assert!(!journal_path(&world).exists());
    assert_eq!(run_oracle("plr", &[&entries[0].target]), pair.a_plr_json);
    assert_eq!(run_oracle("wld", &[&entries[1].target]), pair.a_wld_json);
    let _ = std::fs::remove_dir_all(&dir);
}

/// TR-9D：已提交、清理未完单独成态（保留新代、可打开、下次刷新重试清理），与提交失败明确区分。
#[test]
fn tr9d_committed_cleanup_pending_is_distinct_from_commit_failure() {
    let pair = make_generation_pair("pending");
    let (dir, world, entries) = tr9d_setup_prepared("pending", &pair);
    // 模拟提交点后：两份正式文件均为 B，日志已写 committed，但 tmp 侧车清理失败（目录占位）。
    for e in &entries {
        std::fs::copy(&e.tmp, &e.target).unwrap();
    }
    std::fs::remove_file(&entries[0].tmp).unwrap();
    std::fs::create_dir_all(&entries[0].tmp).unwrap();
    std::fs::write(entries[0].tmp.join("child"), b"x").unwrap();
    write_journal(&journal_path(&world), "committed", &entries).unwrap();

    let report = recover_pending_bundles_in_report(&dir).expect("已提交清理未完不得判为提交失败");
    assert_eq!(report.len(), 1);
    match &report[0].1 {
        RecoveryOutcome::CommittedCleanupPending(msg) => {
            assert!(msg.contains("已提交，清理待重试") && msg.contains("提交后清理阶段"), "清理待重试详情缺失: {msg}");
        }
        other => panic!("应为 CommittedCleanupPending，实际 {other:?}"),
    }
    // 新代完整保留且正常刷新可打开；日志作为待清理标记仍在。
    assert_eq!(std::fs::read(&entries[0].target).unwrap(), pair.b_plr);
    assert_eq!(std::fs::read(&entries[1].target).unwrap(), pair.b_wld);
    assert!(journal_path(&world).exists(), "清理未完成应保留 committed 日志作为标记");
    let mut session = GameSession::default();
    session.refresh_all_in(&dir, &dir).unwrap_or_else(|e| panic!("已提交清理待重试应允许打开会话: {e}"));
    assert_eq!(run_oracle("plr", &[&entries[0].target]), pair.b_plr_json);
    assert_eq!(run_oracle("wld", &[&entries[1].target]), pair.b_wld_json);

    // 解除障碍后重试清理：转为 Clean，日志删除，B 代不变。
    std::fs::remove_dir_all(&entries[0].tmp).unwrap();
    let report = recover_pending_bundles_in_report(&dir).expect("解除障碍后清理成功");
    assert!(report.iter().all(|(_, o)| *o == RecoveryOutcome::Clean), "{report:?}");
    assert!(!journal_path(&world).exists());
    assert!(!entries[0].tmp.exists() && !entries[0].old.exists());
    assert_eq!(run_oracle("plr", &[&entries[0].target]), pair.b_plr_json);
    assert_eq!(run_oracle("wld", &[&entries[1].target]), pair.b_wld_json);

    // 对照：真实提交失败路径（第二个目标位于普通文件之下，暂存即失败）给独立错误结果，原文件不变。
    let dir_fail = std::env::temp_dir().join(format!("tr9d-commitfail-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir_fail);
    std::fs::create_dir_all(&dir_fail).unwrap();
    let w2 = dir_fail.join("World.wld");
    let p2 = dir_fail.join("Hero.plr");
    std::fs::write(&w2, &pair.a_wld).unwrap();
    std::fs::write(&p2, &pair.a_plr).unwrap();
    let blocker = dir_fail.join("blocker");
    std::fs::write(&blocker, b"x").unwrap();
    let err = commit_save_bundle(
        &w2,
        &[(p2.clone(), pair.b_plr.clone()), (blocker.join("Hero.plr"), pair.b_wld.clone())],
    )
    .expect_err("非法第二目标必须提交失败");
    assert!(err.contains("[commit-failed]") || !err.contains("[committed-cleanup-pending]"), "提交失败应与已提交清理待重试不同: {err}");
    assert_eq!(std::fs::read(&p2).unwrap(), pair.a_plr);
    assert_eq!(std::fs::read(&w2).unwrap(), pair.a_wld);
    let _ = std::fs::remove_dir_all(&dir_fail);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn retained_samples_time_readback_equals_commit() {
    // 1) 合成留存样本：spring / fresh / large（与历史探针同名同尺寸同种子）。
    for (name, seed, w, h) in [("spring", 21u64, 4200i32, 1200i32), ("fresh", 22, 4200, 1200), ("large", 1234, 8400, 2400)] {
        let env = Env::new(&format!("retain-{name}"));
        let world = World::generate_sized(seed, name, w, h);
        let mut props = base_props(&world);
        props.title = name.into();
        props.seed = seed.to_string();
        props.world_id = seed as i32;
        tr_world::create_world_file(&env.wld, &world, &props).unwrap();
        write_minimal_plr(&env.plr);
        assert_sample_time_roundtrip(&env, name, 101.25, 150.5);
    }
    // 2) 真实 Terraria 1.4 世界文件（私有留存样本只在本机专项显式提供时运行，普通 CI 不读取用户目录）。
    let Ok(dir) = std::env::var("TR_RETAINED_WORLD_DIR") else {
        eprintln!("SKIP retained real-world samples: TR_RETAINED_WORLD_DIR 未设置；仅运行合成留存样本");
        return;
    };
    let dir = PathBuf::from(dir);
    let mut reals: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("留存真实世界目录不可用 {}: {e}", dir.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map(|x| x.eq_ignore_ascii_case("wld")).unwrap_or(false))
        .collect();
    reals.sort();
    assert!(!reals.is_empty(), "留存真实世界目录 {} 中没有 .wld", dir.display());
    for src in reals {
        let label = src.file_stem().unwrap().to_string_lossy().to_string();
        let env = Env::new("retain-real");
        std::fs::copy(&src, &env.wld).unwrap();
        write_minimal_plr(&env.plr);
        assert_sample_time_roundtrip(&env, &format!("real:{label}"), 88.5, 172.75);
    }
}
