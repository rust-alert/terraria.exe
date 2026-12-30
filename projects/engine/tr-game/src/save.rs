//! 开发会话快照：方块全表 + 玩家 / 日时（无第三方序列化）。
//!
//! 这不是 `.wld` / `.plr` 兼容格式，仅供本机构建调试。
//! 快照放在独立用户目录（可用 `TR_DEV_SESSION_DIR` 覆盖），先写同目录临时文件
//! 再整体替换；读档时先完整解析到临时状态，全部验证通过后才一次性提交。

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use tr_types::{BlockId, ItemId};

use crate::enemy::Enemy;
use crate::player::Player;
use tr_world::World;

/// 开发会话快照魔数。禁止使用暗示存档兼容的名称。
const MAGIC_V4: &str = "TR_DEV_SESSION_V4";
/// 旧快照：物品槽只带 id/count，只读。
const MAGIC_V3: &str = "TR_DEV_SESSION_V3";
/// 方块已是公开编号，物品仍是夹具编号。只读。
const MAGIC_V2: &str = "TR_DEV_SESSION_V2";
/// 方块与物品都是夹具编号。只读。
const MAGIC_V1: &str = "TR_DEV_SESSION_V1";
/// 更旧魔数：仅读档兼容。
const MAGIC_LEGACY: &str = "TERRARIA_SAVE_V1";

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// 与方块/背包并列的会话元数据。
#[derive(Debug, Clone, Copy)]
pub struct SessionExtra {
    pub day_t: f32,
    pub survived_night: bool,
}

impl Default for SessionExtra {
    fn default() -> Self {
        Self {
            day_t: 40.0,
            survived_night: false,
        }
    }
}

/// 开发会话快照目录：优先 `TR_DEV_SESSION_DIR`，否则使用各平台用户状态目录。
pub fn dev_session_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("TR_DEV_SESSION_DIR") {
        let p = PathBuf::from(dir);
        if !p.as_os_str().is_empty() {
            return p;
        }
    }
    #[cfg(target_os = "windows")]
    {
        for key in ["LOCALAPPDATA", "APPDATA"] {
            if let Some(base) = std::env::var_os(key) {
                if !base.is_empty() {
                    return PathBuf::from(base)
                        .join("TerrariaRewrite")
                        .join("dev-session");
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            if !home.is_empty() {
                return PathBuf::from(home)
                    .join("Library")
                    .join("Application Support")
                    .join("TerrariaRewrite")
                    .join("dev-session");
            }
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(state) = std::env::var_os("XDG_STATE_HOME") {
            if !state.is_empty() {
                return PathBuf::from(state)
                    .join("TerrariaRewrite")
                    .join("dev-session");
            }
        }
        if let Some(home) = std::env::var_os("HOME") {
            if !home.is_empty() {
                return PathBuf::from(home)
                    .join(".local")
                    .join("state")
                    .join("TerrariaRewrite")
                    .join("dev-session");
            }
        }
    }
    std::env::temp_dir()
        .join("TerrariaRewrite")
        .join("dev-session")
}

pub fn quick_save_path() -> PathBuf {
    dev_session_dir().join("tr_dev_session.sav")
}

fn fnv1a64(parts: &[&[u8]]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for part in parts {
        for b in *part {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// 开发快照身份：正式角色路径 + 世界路径绑定同一命名空间；另一角色/世界不能静默恢复。
pub fn snapshot_scope(character_path: &Path, world_path: &Path) -> String {
    let mut c = character_path.to_string_lossy().replace('\\', "/").to_lowercase();
    let mut w = world_path.to_string_lossy().replace('\\', "/").to_lowercase();
    c = c.trim_end_matches('/').to_string();
    w = w.trim_end_matches('/').to_string();
    format!("{:016x}", fnv1a64(&[c.as_bytes(), w.as_bytes()]))
}

pub fn bound_snapshot_path(character_path: &Path, world_path: &Path) -> PathBuf {
    dev_session_dir().join(format!(
        "tr_dev_session_{}.sav",
        snapshot_scope(character_path, world_path)
    ))
}

fn encode_session(
    world: &World,
    player: &Player,
    enemies: &[Enemy],
    extra: SessionExtra,
) -> String {
    let mut out = String::new();
    out.push_str(MAGIC_V4);
    out.push('\n');
    out.push_str(&format!("seed={}\n", world.seed));
    out.push_str(&format!(
        "meta={:.3},{}\n",
        extra.day_t,
        u8::from(extra.survived_night),
    ));
    out.push_str(&format!(
        "player={:.3},{:.3},{:.1},{:.1},{},{:.1},{:.1},{:.1},{:.1}\n",
        player.x,
        player.y,
        player.hp,
        player.max_hp,
        player.inv.hotbar_sel,
        player.facing,
        player.vx,
        player.mp,
        player.max_mp
    ));
    if let Some((hx, hy)) = player.home_spawn {
        out.push_str(&format!("home={hx:.3},{hy:.3}\n"));
    } else {
        out.push_str("home=\n");
    }
    out.push_str("hotbar=");
    out.push_str(&player.inv.encode_hotbar());
    out.push('\n');
    out.push_str("bag=");
    out.push_str(&player.inv.encode_bag());
    out.push('\n');
    out.push_str("armor=");
    out.push_str(&player.inv.encode_armor());
    out.push('\n');
    out.push_str("accessory=");
    out.push_str(&player.inv.encode_accessory());
    out.push('\n');
    let inv = player
        .inv
        .entries()
        .into_iter()
        .map(|(id, n)| format!("{}:{}", id.0, n))
        .collect::<Vec<_>>()
        .join(",");
    out.push_str("inv=");
    out.push_str(&inv);
    out.push('\n');
    out.push_str("blocks=");
    out.push_str(&world.encode_blocks());
    out.push('\n');
    out.push_str("walls=");
    out.push_str(&world.encode_walls());
    out.push('\n');
    out.push_str("chests=");
    out.push_str(&world.encode_chests());
    out.push('\n');
    out.push_str("fluids=");
    out.push_str(&world.encode_fluids());
    out.push('\n');
    out.push_str("tdur=\n");
    out.push_str("enemies=");
    let eline = enemies
        .iter()
        .map(|e| {
            // 旧 4 字段前缀保持可读；追加 netID 与 60 Hz tick 状态。
            format!(
                "{:.2},{:.2},{:.1},{:.1},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.2}",
                e.x,
                e.y,
                e.hp,
                e.facing,
                e.net_id(),
                e.vx,
                e.vy,
                e.tick_acc,
                e.ai0,
                e.ai2,
                e.ai3,
                e.bob
            )
        })
        .collect::<Vec<_>>()
        .join(";");
    out.push_str(&eline);
    out.push('\n');
    out
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| "快照路径缺少父目录".to_string())?;
    fs::create_dir_all(parent).map_err(|e| format!("创建快照目录失败：{e}"))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "快照文件名无效".to_string())?;
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = parent.join(format!(".{name}.{}.{seq}.tmp", std::process::id()));

    let result = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)?;
        Ok(())
    })();

    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(format!("写入会话快照失败：{e}"));
    }
    Ok(())
}

fn save_session_to_scoped(
    path: &Path,
    scope: Option<&str>,
    world: &World,
    player: &Player,
    enemies: &[Enemy],
    extra: SessionExtra,
) -> Result<(), String> {
    let mut out = encode_session(world, player, enemies, extra);
    if let Some(scope) = scope {
        out.push_str("scope=");
        out.push_str(scope);
        out.push('\n');
    }
    write_atomic(path, out.as_bytes())
}

/// 写到指定快照路径（原子替换）。
pub(crate) fn save_session_to(
    path: &Path,
    world: &World,
    player: &Player,
    enemies: &[Enemy],
    extra: SessionExtra,
) -> Result<(), String> {
    save_session_to_scoped(path, None, world, player, enemies, extra)
}

pub fn save_session(
    world: &World,
    player: &Player,
    enemies: &[Enemy],
    extra: SessionExtra,
) -> Result<PathBuf, String> {
    let path = quick_save_path();
    save_session_to(&path, world, player, enemies, extra)?;
    Ok(path)
}

/// 绑定当前正式角色/世界的开发快照；不同角色或世界使用不同文件，副本也不能冒充。
pub fn save_session_bound(
    character_path: &Path,
    world_path: &Path,
    world: &World,
    player: &Player,
    enemies: &[Enemy],
    extra: SessionExtra,
) -> Result<PathBuf, String> {
    let scope = snapshot_scope(character_path, world_path);
    let path = bound_snapshot_path(character_path, world_path);
    save_session_to_scoped(&path, Some(&scope), world, player, enemies, extra)?;
    Ok(path)
}

fn parse_finite_f32(raw: &str, field: &str) -> Result<f32, String> {
    let v: f32 = raw
        .parse()
        .map_err(|_| format!("{field} 不是有效数字"))?;
    if !v.is_finite() {
        return Err(format!("{field} 不是有限数"));
    }
    Ok(v)
}

fn validate_stacks(raw: &str, field: &str) -> Result<(), String> {
    for part in raw.split(',').filter(|s| !s.is_empty()) {
        if part == "-" {
            continue;
        }
        let mut it = part.split(':');
        let id = it.next().unwrap_or("");
        let count = it.next().ok_or_else(|| format!("{field} 项缺少数量"))?;
        id.parse::<u32>()
            .map_err(|_| format!("{field} 物品编号无效"))?;
        count
            .parse::<u32>()
            .map_err(|_| format!("{field} 物品数量无效"))?;
        for extra in it {
            extra
                .parse::<u32>()
                .map_err(|_| format!("{field} 附加字段无效"))?;
        }
    }
    Ok(())
}

fn validate_walls(raw: &str) -> Result<(), String> {
    for part in raw.split(',').filter(|s| !s.is_empty()) {
        part.parse::<u8>()
            .map_err(|_| "walls 含无效编号".to_string())?;
    }
    Ok(())
}

fn validate_chests(raw: &str) -> Result<(), String> {
    for part in raw.split(';').filter(|s| !s.is_empty()) {
        let mut it = part.splitn(3, ',');
        let x = it.next().ok_or("chests 缺 x")?;
        let y = it.next().ok_or("chests 缺 y")?;
        let body = it.next().ok_or("chests 缺物品段")?;
        x.parse::<i32>().map_err(|_| "chests x 无效")?;
        y.parse::<i32>().map_err(|_| "chests y 无效")?;
        for entry in body.split('|').filter(|s| !s.is_empty()) {
            let fields: Vec<&str> = entry.split(':').collect();
            if fields.len() >= 4 {
                let slot = fields[0]
                    .parse::<usize>()
                    .map_err(|_| "chests 槽位无效")?;
                if slot >= tr_world::CHEST_SLOTS {
                    return Err("chests 槽位越界".into());
                }
                fields[1]
                    .parse::<i32>()
                    .map_err(|_| "chests 物品编号无效")?;
                fields[2]
                    .parse::<u32>()
                    .map_err(|_| "chests 物品数量无效")?;
                fields[3]
                    .parse::<u8>()
                    .map_err(|_| "chests 物品词缀无效")?;
            } else if fields.len() >= 2 {
                fields[0]
                    .parse::<u32>()
                    .map_err(|_| "chests 物品编号无效")?;
                fields[1]
                    .parse::<u32>()
                    .map_err(|_| "chests 物品数量无效")?;
                if let Some(prefix) = fields.get(2) {
                    prefix
                        .parse::<u8>()
                        .map_err(|_| "chests 物品词缀无效")?;
                }
            } else {
                return Err("chests 物品段格式错误".into());
            }
        }
    }
    Ok(())
}

fn validate_fluids(raw: &str) -> Result<(), String> {
    for part in raw.split(';').filter(|s| !s.is_empty()) {
        let f: Vec<&str> = part.split(',').collect();
        if f.len() != 3 {
            return Err("fluids 字段不完整".into());
        }
        f[0].parse::<i32>().map_err(|_| "fluids x 无效")?;
        f[1].parse::<i32>().map_err(|_| "fluids y 无效")?;
        f[2].parse::<u8>().map_err(|_| "fluids 水位无效")?;
    }
    Ok(())
}

/// 从指定路径读取快照：全部字段解析、世界解码成功后才替换调用方状态。
pub(crate) fn load_session_from(
    path: &Path,
    world: &mut World,
    player: &mut Player,
    enemies: &mut Vec<Enemy>,
    extra: &mut SessionExtra,
) -> Result<(), String> {
    load_session_from_scoped(path, None, world, player, enemies, extra)
}

fn load_session_from_scoped(
    path: &Path,
    expected_scope: Option<&str>,
    world: &mut World,
    player: &mut Player,
    enemies: &mut Vec<Enemy>,
    extra: &mut SessionExtra,
) -> Result<(), String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut lines = text.lines();
    let magic = lines.next().ok_or("空会话快照")?;
    let fixture_tiles = magic == MAGIC_V1 || magic == MAGIC_LEGACY;
    let fixture_items = magic != MAGIC_V4 && magic != MAGIC_V3;
    if magic != MAGIC_V4 && magic != MAGIC_V3 && magic != MAGIC_V2 && !fixture_tiles {
        return Err("会话快照版本不匹配（需要 TR_DEV_SESSION_V4）".into());
    }

    let mut seed = world.seed;
    let mut scope_raw = None;
    let mut blocks_raw = None;
    let mut walls_raw = None;
    let mut inv_raw = None;
    let mut hotbar_raw = None;
    let mut bag_raw = None;
    let mut armor_raw = None;
    let mut accessory_raw = None;
    let mut player_raw = None;
    let mut enemies_raw = None;
    let mut meta_raw = None;
    let mut chests_raw = None;
    let mut fluids_raw = None;
    let mut home_raw = None;
    for line in lines {
        if let Some(rest) = line.strip_prefix("seed=") {
            seed = rest.parse().map_err(|_| "seed 无效")?;
        } else if let Some(rest) = line.strip_prefix("scope=") {
            scope_raw = Some(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("meta=") {
            meta_raw = Some(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("player=") {
            player_raw = Some(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("home=") {
            home_raw = Some(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("inv=") {
            inv_raw = Some(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("hotbar=") {
            hotbar_raw = Some(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("bag=") {
            bag_raw = Some(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("armor=") {
            armor_raw = Some(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("accessory=") {
            accessory_raw = Some(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("blocks=") {
            blocks_raw = Some(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("walls=") {
            walls_raw = Some(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("chests=") {
            chests_raw = Some(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("fluids=") {
            fluids_raw = Some(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("enemies=") {
            enemies_raw = Some(rest.to_string());
        }
    }

    if let Some(expected) = expected_scope {
        if scope_raw.as_deref() != Some(expected) {
            return Err("开发快照身份不匹配：快照属于另一角色或世界".into());
        }
    }

    // 1. 解析并校验玩家与背包到临时对象。
    let mut scratch_player = Player::new(0.0, 0.0);
    let prow = player_raw.ok_or("缺 player")?;
    let p: Vec<&str> = prow.split(',').collect();
    if p.len() < 5 {
        return Err("player 字段不足".into());
    }
    let px = parse_finite_f32(p[0], "player.x")?;
    let py = parse_finite_f32(p[1], "player.y")?;
    let php = parse_finite_f32(p[2], "player.hp")?;
    let pmax_hp = parse_finite_f32(p[3], "player.max_hp")?;
    if pmax_hp <= 0.0 {
        return Err("player.max_hp 必须为正数".into());
    }
    let hotbar_sel: usize = p[4].parse().map_err(|_| "player.hotbar_sel 无效")?;
    let facing = match p.get(5) {
        Some(v) => parse_finite_f32(v, "player.facing")?,
        None => 1.0,
    };
    if let Some(v) = p.get(6) {
        let _ = parse_finite_f32(v, "player.vx")?;
    }
    let mp = match p.get(7) {
        Some(v) => parse_finite_f32(v, "player.mp")?,
        None => scratch_player.mp,
    };
    let max_mp = match p.get(8) {
        Some(v) => parse_finite_f32(v, "player.max_mp")?,
        None => scratch_player.max_mp,
    };
    if max_mp < 0.0 {
        return Err("player.max_mp 不能为负".into());
    }
    scratch_player.x = px;
    scratch_player.y = py;
    scratch_player.hp = php;
    scratch_player.max_hp = pmax_hp;
    scratch_player.facing = facing;
    scratch_player.mp = mp;
    scratch_player.max_mp = max_mp;
    scratch_player.vx = 0.0;
    scratch_player.vy = 0.0;
    scratch_player.pending_respawn = false;
    scratch_player.inv.select_hotbar(hotbar_sel);
    scratch_player.home_spawn = None;
    if let Some(h) = home_raw {
        if !h.is_empty() {
            let parts: Vec<&str> = h.split(',').collect();
            if parts.len() != 2 {
                return Err("home 字段格式错误".into());
            }
            let hx = parse_finite_f32(parts[0], "home.x")?;
            let hy = parse_finite_f32(parts[1], "home.y")?;
            scratch_player.home_spawn = Some((hx, hy));
        }
    }

    if hotbar_raw.is_some() != bag_raw.is_some() {
        return Err("hotbar 与 bag 必须同时存在".into());
    }
    match (hotbar_raw.as_ref(), bag_raw.as_ref(), inv_raw.as_ref()) {
        (Some(hb), Some(bg), _) => {
            validate_stacks(hb, "hotbar")?;
            validate_stacks(bg, "bag")?;
            if let Some(ar) = armor_raw.as_ref() {
                validate_stacks(ar, "armor")?;
            }
            if let Some(ac) = accessory_raw.as_ref() {
                validate_stacks(ac, "accessory")?;
            }
            scratch_player.inv.clear();
            scratch_player.inv.load_hotbar(hb);
            scratch_player.inv.load_bag(bg);
            if let Some(ar) = armor_raw.as_ref() {
                scratch_player.inv.load_armor(ar);
            }
            if let Some(ac) = accessory_raw.as_ref() {
                scratch_player.inv.load_accessory(ac);
            }
            if fixture_items {
                scratch_player.inv.migrate_fixture_items();
            }
        }
        (None, None, Some(inv)) => {
            scratch_player.inv.clear();
            for part in inv.split(',').filter(|s| !s.is_empty()) {
                let (a, b) = part.split_once(':').ok_or("inv 项格式错误")?;
                let raw_id: u32 = a.parse().map_err(|_| "inv item id 无效")?;
                let id = if fixture_items {
                    ItemId::from_fixture_id(raw_id)
                } else {
                    ItemId(raw_id)
                };
                let n: u32 = b.parse().map_err(|_| "inv item n 无效")?;
                if n > 0 {
                    let _ = scratch_player.inv.add(id, n);
                }
            }
        }
        (None, None, None) => return Err("缺 hotbar/bag/inv".into()),
        _ => return Err("hotbar 与 bag 必须同时存在".into()),
    }

    // 2. 解析并校验敌人、元数据、世界辅助段。
    let mut parsed_enemies = Vec::new();
    if let Some(eline) = enemies_raw {
        for part in eline.split(';').filter(|s| !s.is_empty()) {
            let f: Vec<&str> = part.split(',').collect();
            if f.len() != 4 && f.len() != 12 {
                return Err("enemies 字段不完整".into());
            }
            let x = parse_finite_f32(f[0], "enemy.x")?;
            let y = parse_finite_f32(f[1], "enemy.y")?;
            let hp = parse_finite_f32(f[2], "enemy.hp")?;
            let facing = parse_finite_f32(f[3], "enemy.facing")?;
            if hp > 0.0 {
                // 旧存档无 netID 时按蓝史莱姆读回。
                let net_id = if f.len() == 12 {
                    f[4].parse::<i32>().map_err(|_| "enemy.net_id 非整数".to_string())?
                } else {
                    1
                };
                let mut e = Enemy::from_net_id(net_id, x, y)
                    .ok_or_else(|| format!("未知 enemy.net_id {net_id}"))?;
                e.hp = hp;
                e.facing = facing;
                if f.len() == 12 {
                    e.vx = parse_finite_f32(f[5], "enemy.vx")?;
                    e.vy = parse_finite_f32(f[6], "enemy.vy")?;
                    e.tick_acc = parse_finite_f32(f[7], "enemy.tick_acc")?;
                    e.ai0 = parse_finite_f32(f[8], "enemy.ai0")?;
                    e.ai2 = parse_finite_f32(f[9], "enemy.ai2")?;
                    e.ai3 = parse_finite_f32(f[10], "enemy.ai3")?;
                    e.bob = parse_finite_f32(f[11], "enemy.bob")?;
                }
                parsed_enemies.push(e);
            }
        }
    }
    let mut parsed_extra = SessionExtra::default();
    if let Some(m) = meta_raw {
        let parts: Vec<&str> = m.split(',').collect();
        if parts.is_empty() || parts.len() > 2 {
            return Err("meta 字段格式错误".into());
        }
        parsed_extra.day_t = parse_finite_f32(parts[0], "meta.day_t")?;
        if let Some(flag) = parts.get(1) {
            parsed_extra.survived_night = match *flag {
                "0" => false,
                "1" => true,
                _ => return Err("meta.survived_night 必须为 0 或 1".into()),
            };
        }
    }
    if let Some(w) = walls_raw.as_ref() {
        validate_walls(w)?;
    }
    if let Some(c) = chests_raw.as_ref() {
        validate_chests(c)?;
    }
    if let Some(f) = fluids_raw.as_ref() {
        validate_fluids(f)?;
    }
    let blocks = blocks_raw.ok_or("缺 blocks")?;

    // 3. 在当前世界尺寸的临时副本中完整解码，失败不会触碰当前世界。
    //    不能固定用 `World::generate(seed)`：它只有 420×180，加载 `.wld` 全图（如 4200×1200）的
    //    开发快照时会因方块表长度不匹配而整份拒绝。克隆当前世界可保留其尺寸与地表/出生点元数据，
    //    快照中的方块、墙、宝箱和流体仍全部覆盖加载。
    let mut scratch_world = world.clone();
    scratch_world.seed = seed;
    if !scratch_world.decode_blocks(&blocks, fixture_tiles) {
        return Err("方块表长度不匹配".into());
    }
    if let Some(walls) = walls_raw {
        if !scratch_world.decode_walls(&walls, fixture_tiles) {
            return Err("背景墙表长度不匹配".into());
        }
    }
    if let Some(chests) = chests_raw {
        if !scratch_world.decode_chests(&chests, fixture_items) {
            return Err("宝箱段无效".into());
        }
    }
    let fluids = fluids_raw.unwrap_or_default();
    if !scratch_world.decode_fluids(&fluids) {
        return Err("流体段无效".into());
    }

    // 4. 全部成功：一次性提交。
    *world = scratch_world;
    player.x = scratch_player.x;
    player.y = scratch_player.y;
    player.hp = scratch_player.hp;
    player.max_hp = scratch_player.max_hp;
    player.mp = scratch_player.mp;
    player.max_mp = scratch_player.max_mp;
    player.facing = scratch_player.facing;
    player.vx = 0.0;
    player.vy = 0.0;
    player.pending_respawn = false;
    player.home_spawn = scratch_player.home_spawn;
    player.inv = scratch_player.inv;
    *enemies = parsed_enemies;
    *extra = parsed_extra;
    Ok(())
}

pub fn load_session(
    world: &mut World,
    player: &mut Player,
    enemies: &mut Vec<Enemy>,
    extra: &mut SessionExtra,
) -> Result<(), String> {
    let path = quick_save_path();
    load_session_from(&path, world, player, enemies, extra)
}

/// 只恢复当前角色/世界绑定的开发快照；身份不匹配或旧无 scope 快照一律拒绝。
pub fn load_session_bound(
    character_path: &Path,
    world_path: &Path,
    world: &mut World,
    player: &mut Player,
    enemies: &mut Vec<Enemy>,
    extra: &mut SessionExtra,
) -> Result<(), String> {
    let scope = snapshot_scope(character_path, world_path);
    let path = bound_snapshot_path(character_path, world_path);
    load_session_from_scoped(&path, Some(&scope), world, player, enemies, extra)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    static TEST_SEQ: AtomicU32 = AtomicU32::new(0);

    fn test_dir(tag: &str) -> PathBuf {
        let n = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "tr-save-{tag}-{}-{n}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cleanup_dir(dir: &Path) {
        if let Ok(entries) = fs::read_dir(dir) {
            for e in entries.flatten() {
                let _ = fs::remove_file(e.path());
            }
        }
        let _ = fs::remove_dir(dir);
    }

    #[test]
    fn snapshot_roundtrip_is_atomic_and_complete() {
        tr_content::register_play_content();
        let dir = test_dir("roundtrip");
        let path = dir.join("session.sav");

        let mut world = World::generate(7);
        world.set(5, 5, BlockId::STONE);
        let mut player = Player::new(10.0, 20.0);
        player.hp = 77.0;
        player.max_hp = 100.0;
        let _ = player.inv.add(ItemId::WOOD, 5);
        player.inv.select_hotbar(3);
        player.home_spawn = Some((123.5, 456.25));
        let mut green = Enemy::green_slime(50.0, 60.0);
        green.hp = 9.5;
        green.facing = -1.0;
        green.vx = 2.25;
        green.vy = -5.5;
        green.tick_acc = 0.4;
        green.ai0 = -37.0;
        green.ai2 = 12.0;
        green.ai3 = 3.0;
        green.bob = 1.75;
        let purple = Enemy::purple_slime(70.0, 80.0);
        let enemies = vec![Enemy::slime(30.0, 40.0), green, purple];
        let extra = SessionExtra {
            day_t: 55.5,
            survived_night: true,
        };

        save_session_to(&path, &world, &player, &enemies, extra).unwrap();
        // 覆盖既有文件也必须原子成功，且目录不残留临时文件。
        player.hp = 88.0;
        let updated_extra = SessionExtra {
            day_t: 66.0,
            survived_night: false,
        };
        save_session_to(&path, &world, &player, &enemies, updated_extra).unwrap();
        let names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["session.sav".to_string()]);

        let mut target_world = World::generate(7);
        let mut target_player = Player::new(0.0, 0.0);
        let mut target_enemies = Vec::new();
        let mut target_extra = SessionExtra::default();
        load_session_from(
            &path,
            &mut target_world,
            &mut target_player,
            &mut target_enemies,
            &mut target_extra,
        )
        .unwrap();
        assert_eq!(target_world.get(5, 5), BlockId::STONE);
        assert_eq!(target_world.encode_blocks(), world.encode_blocks());
        assert_eq!(target_player.hp, 88.0);
        assert_eq!(target_player.max_hp, 100.0);
        assert_eq!(target_player.inv.hotbar_sel, 3);
        assert_eq!(target_player.home_spawn, Some((123.5, 456.25)));
        assert!(target_player.inv.entries().iter().any(|(id, n)| *id == ItemId::WOOD && *n >= 5));
        assert_eq!(target_enemies.len(), 3);
        let ids: Vec<i32> = target_enemies.iter().map(|e| e.net_id()).collect();
        assert_eq!(ids, vec![1, -3, -7]);
        let g = &target_enemies[1];
        assert_eq!(g.hp, 9.5);
        assert_eq!(g.facing, -1.0);
        assert_eq!(g.vx, 2.25);
        assert_eq!(g.vy, -5.5);
        assert_eq!(g.tick_acc, 0.4);
        assert_eq!(g.ai0, -37.0);
        assert_eq!(g.ai2, 12.0);
        assert_eq!(g.ai3, 3.0);
        assert_eq!(g.bob, 1.75);
        assert_eq!(target_enemies[2].max_hp, 40.0);
        assert_eq!(target_enemies[2].hp, 40.0);
        assert_eq!(target_extra.day_t, 66.0);
        assert!(!target_extra.survived_night);
        cleanup_dir(&dir);
    }

    #[test]
    fn failed_load_leaves_current_state_untouched() {
        tr_content::register_play_content();
        let dir = test_dir("reject");
        let path = dir.join("session.sav");

        let mut source_world = World::generate(7);
        source_world.set(6, 6, BlockId::STONE);
        let source_player = Player::new(99.0, 88.0);
        save_session_to(
            &path,
            &source_world,
            &source_player,
            &[],
            SessionExtra::default(),
        )
        .unwrap();
        let text = fs::read_to_string(&path).unwrap();
        let bad = text
            .split('\n')
            .map(|line| {
                if line.starts_with("player=") {
                    let rest = line.strip_prefix("player=").unwrap();
                    let mut fields: Vec<&str> = rest.split(',').collect();
                    fields[0] = "not-a-number";
                    format!("player={}", fields.join(","))
                } else {
                    line.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(&path, bad).unwrap();

        let mut world = World::generate(7);
        let before_blocks = world.encode_blocks();
        let mut player = Player::new(1.0, 2.0);
        player.hp = 42.0;
        let mut enemies = vec![Enemy::slime(3.0, 4.0)];
        enemies[0].hp = 9.0;
        let mut extra = SessionExtra {
            day_t: 12.5,
            survived_night: true,
        };

        let err = load_session_from(&path, &mut world, &mut player, &mut enemies, &mut extra)
            .expect_err("损坏 player.x 必须拒绝加载");
        assert!(err.contains("player.x"));
        assert_eq!(world.encode_blocks(), before_blocks);
        assert_eq!(world.get(6, 6), World::generate(7).get(6, 6));
        assert_eq!(player.x, 1.0);
        assert_eq!(player.hp, 42.0);
        assert_eq!(enemies.len(), 1);
        assert_eq!(enemies[0].hp, 9.0);
        assert_eq!(extra.day_t, 12.5);
        assert!(extra.survived_night);
        cleanup_dir(&dir);
    }

    #[test]
    fn legacy_four_field_enemy_lines_load_as_blue_slimes() {
        tr_content::register_play_content();
        let dir = test_dir("legacy_enemy");
        let path = dir.join("session.sav");
        let world = World::generate(7);
        let player = Player::new(1.0, 2.0);
        save_session_to(&path, &world, &player, &[], SessionExtra::default()).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        let legacy = text
            .split('\n')
            .map(|line| {
                if line.starts_with("enemies=") {
                    "enemies=3.00,4.00,7.0,-1.0".to_string()
                } else {
                    line.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(&path, legacy).unwrap();
        let mut w = World::generate(7);
        let mut p = Player::new(0.0, 0.0);
        let mut enemies = Vec::new();
        let mut extra = SessionExtra::default();
        load_session_from(&path, &mut w, &mut p, &mut enemies, &mut extra).unwrap();
        assert_eq!(enemies.len(), 1);
        assert_eq!(enemies[0].net_id(), 1);
        assert_eq!(enemies[0].hp, 7.0);
        assert_eq!(enemies[0].facing, -1.0);
        assert_eq!(enemies[0].max_hp, 25.0);

        // 未知 netID 必须拒绝而不是回退成蓝史莱姆。
        let bad = fs::read_to_string(&path)
            .unwrap()
            .split('\n')
            .map(|line| {
                if line.starts_with("enemies=") {
                    "enemies=3.00,4.00,7.0,-1.0,99,0,0,0,0,0,0,0".to_string()
                } else {
                    line.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(&path, bad).unwrap();
        let mut keep = vec![Enemy::purple_slime(9.0, 9.0)];
        let err = load_session_from(&path, &mut w, &mut p, &mut keep, &mut extra)
            .expect_err("未知 netID 应拒绝");
        assert!(err.contains("net_id"), "{err}");
        assert_eq!(keep.len(), 1);
        assert_eq!(keep[0].net_id(), -7);
        cleanup_dir(&dir);
    }

    #[test]
    fn snapshot_loads_into_non_default_world_preserving_dimensions() {
        tr_content::register_play_content();
        let dir = test_dir("non_default_dims");
        let path = dir.join("session.sav");
        let mut source = World::blank_sized(42, "large", 96, 48);
        source.set(7, 9, BlockId::STONE);
        let player = Player::new(10.0, 20.0);
        save_session_to(&path, &source, &player, &[], SessionExtra::default()).unwrap();

        // 旧实现固定用 420×180 的 World::generate 解码，96×48 快照会因方块表长度不匹配被拒。
        let mut target = World::blank_sized(1, "target", 96, 48);
        let mut target_player = Player::new(0.0, 0.0);
        let mut enemies = Vec::new();
        let mut extra = SessionExtra::default();
        load_session_from(&path, &mut target, &mut target_player, &mut enemies, &mut extra).unwrap();
        assert_eq!((target.width(), target.height()), (96, 48));
        assert_eq!(target.get(7, 9), BlockId::STONE);
        assert_eq!((target_player.x, target_player.y), (10.0, 20.0));
        cleanup_dir(&dir);
    }

    #[test]
    fn quick_save_path_is_outside_working_directory() {
        let path = quick_save_path();
        assert_eq!(path.file_name().and_then(|n| n.to_str()), Some("tr_dev_session.sav"));
        let cwd = std::env::current_dir().unwrap();
        assert_ne!(path.parent(), Some(cwd.as_path()));
    }

    #[test]
    fn bound_snapshot_rejects_copied_cross_world_file() {
        tr_content::register_play_content();
        let dir = test_dir("scope");
        let world = World::generate(7);
        let player = Player::new(3.0, 4.0);
        let c1 = PathBuf::from("Players/Alice.plr");
        let w1 = PathBuf::from("Worlds/Alpha.wld");
        let c2 = PathBuf::from("Players/Bob.plr");
        let w2 = PathBuf::from("Worlds/Beta.wld");
        assert_ne!(bound_snapshot_path(&c1, &w1), bound_snapshot_path(&c2, &w2));
        let scope1 = snapshot_scope(&c1, &w1);
        let scope2 = snapshot_scope(&c2, &w2);
        assert_ne!(scope1, scope2);
        let path1 = dir.join("one.sav");
        let path2 = dir.join("two.sav");
        save_session_to_scoped(&path1, Some(&scope1), &world, &player, &[], SessionExtra::default()).unwrap();
        fs::copy(&path1, &path2).unwrap();
        let mut target_world = World::generate(7);
        let mut target_player = Player::new(0.0, 0.0);
        let mut enemies = Vec::new();
        let mut extra = SessionExtra::default();
        let err = load_session_from_scoped(
            &path2,
            Some(&scope2),
            &mut target_world,
            &mut target_player,
            &mut enemies,
            &mut extra,
        )
        .expect_err("不同角色/世界的快照必须拒绝");
        assert!(err.contains("身份不匹配"), "{err}");
        assert_eq!(target_player.x, 0.0);
        cleanup_dir(&dir);
    }
    #[test]
    fn v4_snapshot_preserves_slot_order_duplicates_holes_and_item_metadata() {
        let dir = test_dir("v4-slots");
        let path = dir.join("slot.sav");
        let world = World::generate(7);
        let mut player = Player::new(123.5, 456.25);
        let mut inv = crate::player::Inventory::default();
        inv.hotbar[0] = Some(crate::player::ItemStack::with_metadata(ItemId(12), 7, 3, true));
        inv.hotbar[5] = Some(crate::player::ItemStack::with_metadata(ItemId(12), 9, 0, false));
        inv.bag[2] = Some(crate::player::ItemStack::with_metadata(ItemId(14), 31, 2, true));
        inv.bag[3] = None;
        inv.bag[4] = Some(crate::player::ItemStack::with_metadata(ItemId(14), 5, 0, false));
        inv.coins[0] = Some(crate::player::ItemStack::with_metadata(ItemId(71), 77, 0, true));
        inv.ammo[3] = Some(crate::player::ItemStack::with_metadata(ItemId(97), 42, 1, false));
        inv.armor[0] = Some(crate::player::ItemStack::with_metadata(ItemId(90), 1, 4, true));
        inv.armor[1] = None;
        inv.armor[2] = Some(crate::player::ItemStack::with_metadata(ItemId(92), 1, 0, false));
        inv.accessory = Some(crate::player::ItemStack::with_metadata(ItemId(285), 1, 5, true));
        player.inv = inv;
        let extra = SessionExtra { day_t: 123.75, survived_night: true };
        save_session_to_scoped(&path, Some("scope-a"), &world, &player, &[], extra).unwrap();
        let mut tw = World::generate(7);
        let mut tp = Player::new(0.0, 0.0);
        let mut enemies = Vec::new();
        let mut loaded = SessionExtra::default();
        load_session_from_scoped(&path, Some("scope-a"), &mut tw, &mut tp, &mut enemies, &mut loaded).unwrap();
        assert_eq!(tp.inv.hotbar, player.inv.hotbar);
        assert_eq!(tp.inv.bag, player.inv.bag);
        assert_eq!(tp.inv.coins, player.inv.coins);
        assert_eq!(tp.inv.ammo, player.inv.ammo);
        assert_eq!(tp.inv.armor, player.inv.armor);
        assert_eq!(tp.inv.accessory, player.inv.accessory);
        assert!((loaded.day_t - 123.75).abs() < 1e-4);
        assert!(loaded.survived_night);

        // 单格修改后重开：只改目标槽，其余槽位与元数据保持不变。
        tp.inv.bag[4].as_mut().unwrap().count = 6;
        tp.inv.bag[4].as_mut().unwrap().favorite = true;
        save_session_to_scoped(&path, Some("scope-a"), &tw, &tp, &[], loaded).unwrap();
        let mut tw2 = World::generate(7);
        let mut tp2 = Player::new(0.0, 0.0);
        let mut loaded2 = SessionExtra::default();
        load_session_from_scoped(&path, Some("scope-a"), &mut tw2, &mut tp2, &mut enemies, &mut loaded2).unwrap();
        assert_eq!(tp2.inv.bag[4], tp.inv.bag[4]);
        assert_eq!(tp2.inv.hotbar, player.inv.hotbar);
        assert_eq!(tp2.inv.bag[2], player.inv.bag[2]);
        assert_eq!(tp2.inv.accessory, player.inv.accessory);
        assert_eq!(tp2.inv.armor, player.inv.armor);
        cleanup_dir(&dir);
    }
}