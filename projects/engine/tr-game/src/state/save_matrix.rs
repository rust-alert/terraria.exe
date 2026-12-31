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

/// S19：两文件都已替换但提交日志仍在（日志删除前中断），按声明语义回滚到完整旧代。
#[test]
fn s19_both_replaced_before_journal_removal_rolls_back_whole_generation() {
    let b = DiskBundle::new("s19");
    for e in &b.entries {
        std::fs::rename(&e.target, &e.old).unwrap();
        std::fs::rename(&e.tmp, &e.target).unwrap();
    }
    assert_eq!(std::fs::read(&b.plr).unwrap(), b"gen2-player");
    assert_eq!(std::fs::read(&b.world).unwrap(), b"gen2-world");
    b.refresh();
    assert_eq!(std::fs::read(&b.plr).unwrap(), b"gen1-player");
    assert_eq!(std::fs::read(&b.world).unwrap(), b"gen1-world");
    assert!(!journal_path(&b.world).exists());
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
                    std::fs::copy(&e.tmp, &e.target).unwrap();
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
        assert_eq!(std::fs::read(&env.plr).unwrap(), plr_before, "{mode}: 角色文件必须保持旧代原字节");
        assert_eq!(std::fs::read(&env.wld).unwrap(), wld_before, "{mode}: 世界文件必须保持旧代原字节");
        assert_eq!(run_oracle("plr", &[&env.plr]), plr_json, "{mode}: oracle 角色旧代不一致");
        assert_eq!(run_oracle("wld", &[&env.wld]), wld_json, "{mode}: oracle 世界旧代不一致");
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
