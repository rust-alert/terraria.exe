//! `.wld` 写回：按 TEdit `World.FileV2.cs` 公开的分区顺序重新编码已支持 section，
//! 其余 section 原字节保留。版本仅支持本仓库解析器已覆盖的 `326`。

use std::path::Path;

use tr_types::{LiquidKind, SlopeKind};

use crate::wld::{
    WORLD_VERSION_1_4_5_8, WldChest, WldChestItem, WldFileHeader, WldProperties, WldSign, WldTownNpc,
    read_chests, read_file_header, read_signs, read_tiles, read_world_properties,
    world_properties_time_offsets,
};
use crate::world::World;

fn u16b(b: &mut Vec<u8>, v: u16) { b.extend_from_slice(&v.to_le_bytes()); }
fn i16b(b: &mut Vec<u8>, v: i16) { b.extend_from_slice(&v.to_le_bytes()); }
fn i32b(b: &mut Vec<u8>, v: i32) { b.extend_from_slice(&v.to_le_bytes()); }
fn i64b(b: &mut Vec<u8>, v: i64) { b.extend_from_slice(&v.to_le_bytes()); }
fn u64b(b: &mut Vec<u8>, v: u64) { b.extend_from_slice(&v.to_le_bytes()); }
fn f32b(b: &mut Vec<u8>, v: f32) { b.extend_from_slice(&v.to_le_bytes()); }
fn f64b(b: &mut Vec<u8>, v: f64) { b.extend_from_slice(&v.to_le_bytes()); }
fn net_str(b: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let mut n = bytes.len();
    loop {
        let mut v = (n & 0x7f) as u8;
        n >>= 7;
        if n != 0 { v |= 0x80; }
        b.push(v);
        if n == 0 { break; }
    }
    b.extend_from_slice(bytes);
}

fn write_bits(b: &mut Vec<u8>, flags: &[bool]) {
    i16b(b, flags.len() as i16);
    let mut data = 0u8;
    let mut mask = 128u8;
    for &f in flags {
        if mask == 128 {
            data = 0;
            mask = 1;
        } else {
            mask <<= 1;
        }
        if f { data |= mask; }
        if mask == 128 {
            b.push(data);
        }
    }
    if mask != 128 {
        b.push(data);
    }
}

pub(crate) fn write_header(b: &mut Vec<u8>, header: &WldFileHeader, pointers: &[i32]) {
    i32b(b, header.version as i32);
    b.extend_from_slice(&header.magic);
    b.push(2);
    i32b(b, header.file_revision as i32);
    u64b(b, if header.favorite { 1 } else { 0 });
    i16b(b, pointers.len() as i16);
    for &p in pointers { i32b(b, p); }
    write_bits(b, &header.frame_important);
}

fn write_props(b: &mut Vec<u8>, p: &WldProperties, favorite: bool) {
    let _ = favorite;
    let now_ticks = {
        let unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as i128)
            .unwrap_or(0);
        (621_355_968_000_000_000i128 + unix / 100).min(i64::MAX as i128) as i64
    };
    net_str(b, &p.title);
    net_str(b, &p.seed);
    u64b(b, p.world_gen_version);
    // World GUID: 16 bytes deterministic from world id + creation ticks.
    let mut g = [0u8; 16];
    let mut s = (p.world_id as u64) ^ (p.creation_ticks as u64).rotate_left(17) ^ 0x9E37_79B9_7F4A_7C15;
    for chunk in g.chunks_mut(8) {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        chunk.copy_from_slice(&s.to_le_bytes());
    }
    b.extend_from_slice(&g);
    i32b(b, p.world_id);
    i32b(b, p.left_world);
    i32b(b, p.right_world);
    i32b(b, p.top_world);
    i32b(b, p.bottom_world);
    i32b(b, p.tiles_high);
    i32b(b, p.tiles_wide);
    i32b(b, p.game_mode);
    let sf = p.seeds;
    for v in [sf.drunk, sf.for_the_worthy, sf.tenth_anniversary, sf.dont_starve, sf.not_the_bees, sf.remix, sf.no_traps, sf.zenith, sf.skyblock] {
        b.push(u8::from(v));
    }
    i64b(b, if p.creation_ticks != 0 { p.creation_ticks } else { now_ticks });
    i64b(b, now_ticks);
    b.push(0); // moon type
    // tree x0..2 + styles, caveBack x0..2 + styles, ice/jungle/hell styles
    for _ in 0..7 { i32b(b, 0); }
    for _ in 0..7 { i32b(b, 0); }
    i32b(b, 0); i32b(b, 0); i32b(b, 0);
    i32b(b, p.spawn_x);
    i32b(b, p.spawn_y);
    f64b(b, p.ground_level);
    f64b(b, p.rock_level);
    f64b(b, p.time);
    b.push(u8::from(p.day_time));
    i32b(b, 0); // moon phase
    b.push(0); // blood moon
    b.push(0); // eclipse
    i32b(b, 0); i32b(b, 0); // dungeon
    b.push(u8::from(p.crimson));
    // bosses downed: 10 + slimeking + saved goblin/wizard/mech + goblins/clown/frost/pirates + orb + meteor
    for _ in 0..20 { b.push(0); }
    b.push(0); // shadow orb count
    i32b(b, 0); // altar count
    b.push(0); b.push(0); // hardmode / party of doom
    i32b(b, 0); i32b(b, 0); i32b(b, 0); // invasion delay/size/type
    f64b(b, 0.0); f64b(b, 0.0); // invasion x / slime rain
    b.push(0); // sundial cooldown
    b.push(0); // raining
    i32b(b, 0); // temp rain time
    f32b(b, 0.0); // temp max rain
    i32b(b, -1); i32b(b, -2); i32b(b, -3); // cobalt/mythril/adamantite
    // bg tree, corruption, jungle, snow, hallow, crimson, desert, ocean
    for _ in 0..8 { b.push(0); }
    b.push(0); // bg tree 2
    f32b(b, 0.0); // cloud bg active
    i16b(b, 0); // num clouds
    f32b(b, 0.0); // wind speed
    i32b(b, 0); // angler count
    b.push(0); // saved angler
    i32b(b, 0); // angler quest
    b.push(0); b.push(0); b.push(0); // stylist / tax / golfer
    i32b(b, 0); i32b(b, 0); // invasion size start / cultist delay
    i16b(b, 293);
    for _ in 0..293 { i32b(b, 0); }
    i16b(b, 293);
    for _ in 0..293 { u16b(b, 0); }
    b.push(0); // fast forward time
    for _ in 0..4 { b.push(0); } // fishron/martians/lunatic/moonlord
    for _ in 0..3 { b.push(0); } // halloween king/tree/christmas queen
    for _ in 0..2 { b.push(0); } // santa/christmas tree
    for _ in 0..4 { b.push(0); } // celestial downed
    for _ in 0..4 { b.push(0); } // celestial active
    b.push(0); // apocalypse
    b.push(0); b.push(0); // party manual / genuine
    i32b(b, 0); // party cooldown
    i32b(b, 0); // partying npcs
    b.push(0); // sandstorm happening
    i32b(b, 0); // sandstorm duration
    f32b(b, 0.0); f32b(b, 0.0); // sandstorm intended/severity
    b.push(0); // saved bartender
    b.push(0); b.push(0); b.push(0); // dd2 T1..3
    b.push(0); // combat book used
    i32b(b, 0); // lantern cooldown
    b.push(0); b.push(0); b.push(0); // lantern flags
    i32b(b, 13); // tree top variations count
    for _ in 0..13 { i32b(b, 0); }
    b.push(0); b.push(0); // force halloween / xmas today
    i32b(b, -1); i32b(b, -2); i32b(b, -3); i32b(b, -4); // copper/iron/silver/gold
    b.push(0); b.push(0); b.push(0); // bought cat/dog/bunny
    b.push(0); b.push(0); b.push(0); // empress / queen slime / deerclops
    b.push(0); // slime blue unlocked
    for _ in 0..8 { b.push(0); } // 8 NPC unlocks
    b.push(0); b.push(0); // combat book 2 / peddler satchel
    for _ in 0..7 { b.push(0); } // slime unlocks
    b.push(0); // fast forward dusk
    b.push(0); // moondial cooldown
    b.push(0); b.push(0); // force holidays forever
    b.push(0); b.push(0); // vampire / infected seed
    i32b(b, 0); i32b(b, 0); // temp meteor shower / coin rain
    b.push(0); // team based spawns seed
    b.push(0); // team spawns count
    b.push(0); b.push(0); b.push(0); // dual dungeons / more lightning / no lightning
    net_str(b, ""); // manifest
}

pub(crate) fn tile_important(world: &World, id: u32) -> bool {
    world.type_frame_important(tr_types::BlockId(id))
}

fn current_cell(world: &World, base: &[crate::wld::WldCell], x: i32, y: i32) -> crate::wld::WldCell {
    let h = world.height();
    let idx = (x * h + y) as usize;
    let orig = base.get(idx).copied().unwrap_or_default();
    let id = world.get(x, y);
    let wall_now = world.get_wall(x, y).0 as u16;
    let (slope, half) = world.shape(x, y);
    let lvl = world.fluid_level(x, y);
    let frame_now = world.frame(x, y);

    let mut c = orig;
    // 前景：保留原空气但处于 inactive 的方块；当前为空则移除。
    let cur_tile_type = if id.0 == tr_types::BlockId::AIR.0
        || id.0 == tr_types::BlockId::WATER.0
        || id.0 == tr_types::BlockId::LAVA.0
    {
        None
    } else {
        Some(id.0 as u16)
    };
    c.tile_type = match cur_tile_type {
        Some(t) => Some(t),
        None => {
            if orig.inactive && orig.tile_type.is_some() { orig.tile_type } else { None }
        }
    };
    if c.tile_type.is_some() && tile_important(world, id.0) {
        if let Some((fx, fy)) = frame_now {
            c.frame_x = fx;
            c.frame_y = fy;
        } else if c.tile_type != orig.tile_type {
            c.frame_x = 0;
            c.frame_y = 0;
        }
    } else if c.tile_type.is_some() && c.tile_type != orig.tile_type {
        c.frame_x = 0;
        c.frame_y = 0;
    }
    // 墙：保留高位（>255 的扩展墙），低位跟随当前墙面。
    if wall_now == 0 {
        c.wall = 0;
    } else {
        c.wall = (orig.wall & 0xff00) | wall_now;
    }
    if wall_now == 0 {
        c.wall_paint = 0;
    }
    // 形状
    c.slope = slope;
    c.half_block = half;
    // 液体：当前引擎只模拟水。原版带水/熔岩/微光，若当前仍为同种液体则沿用；
    // 当前无水则清除；当前为水则更新液量。
    if id.0 == tr_types::BlockId::WATER.0 {
        c.liquid_kind = LiquidKind::Water;
        c.liquid_amount = (((8 - lvl.clamp_valid().0.min(8)) as f32 / 8.0) * 255.0).round().clamp(1.0, 255.0) as u8;
    } else if id.0 == tr_types::BlockId::LAVA.0 {
        c.liquid_kind = LiquidKind::Lava;
        c.liquid_amount = 255;
    } else {
        c.liquid_amount = 0;
    }
    // 若该格原本有非水液体而当前没有对应玩法液块，保留原液体，避免静默丢失。
    if id.0 != tr_types::BlockId::WATER.0
        && id.0 != tr_types::BlockId::LAVA.0
        && orig.liquid_amount > 0
        && orig.liquid_kind != LiquidKind::Water
    {
        c.liquid_amount = orig.liquid_amount;
        c.liquid_kind = orig.liquid_kind;
    }
    if lvl.0 == 0 && id.0 == tr_types::BlockId::WATER.0 {
        c.liquid_amount = 255;
    }
    c
}

/// 按列写 tile：同一列中连续相同的 cell 写成一条 RLE（TEdit `World.FileV2.cs`
/// 的 0 / u8 / u16 重复计数语义），重复数达到 u16::MAX 后另起一条。
fn write_tiles(b: &mut Vec<u8>, world: &World, base: &[crate::wld::WldCell], header: &WldFileHeader) {
    let w = world.width();
    let h = world.height();
    for x in 0..w {
        let mut pending: Option<(crate::wld::WldCell, u16)> = None;
        for y in 0..h {
            let c = current_cell(world, base, x, y);
            match pending {
                Some((prev, extra)) if prev == c && extra < u16::MAX => {
                    pending = Some((prev, extra + 1));
                }
                Some((prev, extra)) => {
                    encode_cell(b, &prev, header, extra);
                    pending = Some((c, 0));
                }
                None => pending = Some((c, 0)),
            }
        }
        if let Some((prev, extra)) = pending {
            encode_cell(b, &prev, header, extra);
        }
    }
}

fn encode_cell(b: &mut Vec<u8>, c: &crate::wld::WldCell, header: &WldFileHeader, rle_extra: u16) {
    let mut h1 = 0u8;
    let mut h2 = 0u8;
    let mut h3 = 0u8;
    if rle_extra > 0 {
        if rle_extra <= u8::MAX as u16 {
            h1 |= 1 << 6;
        } else {
            h1 |= 3 << 6;
        }
    }
    let wall = c.wall;
    let tile = c.tile_type;
    if tile.is_some() { h1 |= 1 << 1; }
    if wall > 0 { h1 |= 1 << 2; }
    if c.liquid_amount > 0 {
        h1 |= match c.liquid_kind {
            LiquidKind::Lava => 2 << 3,
            LiquidKind::Honey => 3 << 3,
            LiquidKind::Water => 1 << 3,
            _ => 1 << 3,
        };
    }
    if let Some(t) = tile {
        if t > 255 { h1 |= 1 << 5; }
    }
    if wall > 255 { h3 |= 1 << 6; }
    if c.actuator { h3 |= 1 << 1; }
    if c.inactive { h3 |= 1 << 2; }
    if c.paint != 0 { h3 |= 1 << 3; }
    if c.wall_paint != 0 { h3 |= 1 << 4; }
    if c.wire_yellow { h3 |= 1 << 5; }
    if c.liquid_kind == LiquidKind::Shimmer && c.liquid_amount > 0 { h3 |= 1 << 7; }
    if c.wire_red { h2 |= 1 << 1; }
    if c.wire_blue { h2 |= 1 << 2; }
    if c.wire_green { h2 |= 1 << 3; }
    let brick = if c.half_block && c.slope == SlopeKind::None {
        1
    } else {
        match c.slope {
            SlopeKind::None => 0,
            SlopeKind::TopRight => 2,
            SlopeKind::TopLeft => 3,
            SlopeKind::BottomRight => 4,
            SlopeKind::BottomLeft => 5,
        }
    };
    h2 |= brick << 4;
    if h3 != 0 { h2 |= 1; }
    if h2 != 0 { h1 |= 1; }
    b.push(h1);
    if h1 & 1 != 0 {
        b.push(h2);
        if h2 & 1 != 0 {
            b.push(h3);
        }
    }
    if let Some(t) = tile {
        if t > 255 { u16b(b, t); } else { b.push(t as u8); }
        if header.frame_important.get(t as usize).copied().unwrap_or(true) {
            i16b(b, c.frame_x);
            i16b(b, c.frame_y);
        }
        if h3 & (1 << 3) != 0 { b.push(c.paint); }
    }
    if h1 & 0b0000_0100 != 0 {
        b.push((wall & 0xff) as u8);
        if h3 & (1 << 4) != 0 { b.push(c.wall_paint); }
    }
    if h1 & 0b0001_1000 != 0 { b.push(c.liquid_amount); }
    if h3 & (1 << 6) != 0 { b.push((wall >> 8) as u8); }
    match rle_extra {
        0 => {}
        1..=255 => b.push(rle_extra as u8),
        n => u16b(b, n),
    }
}

fn net_string_bytes(s: &str) -> Vec<u8> {
    let mut b = Vec::new();
    net_str(&mut b, s);
    b
}

fn write_chests(b: &mut Vec<u8>, world: &World) {
    let mut entries: Vec<_> = world.chests.iter().collect();
    entries.sort_by_key(|((x, y), _)| (*x, *y));
    let count = entries.len().min(i16::MAX as usize) as i16;
    i16b(b, count);
    for ((x, y), chest) in entries.into_iter().take(count as usize) {
        i32b(b, *x);
        i32b(b, *y);
        net_str(b, &chest.name);
        i32b(b, 40);
        for slot in 0..40 {
            match chest.slots.get(slot).and_then(|s| s.as_ref()) {
                Some(it) if it.count > 0 => {
                    i16b(b, it.count.min(i16::MAX as u32) as i16);
                    i32b(b, it.net_id);
                    b.push(it.prefix);
                }
                _ => i16b(b, 0),
            }
        }
    }
}

fn write_signs(b: &mut Vec<u8>, world: &World) {
    let count = world.signs.len().min(i16::MAX as usize) as i16;
    i16b(b, count);
    for (&(x, y), text) in world.signs.iter().take(count as usize) {
        b.extend_from_slice(&net_string_bytes(text));
        i32b(b, x);
        i32b(b, y);
    }
}

fn empty_npcs(b: &mut Vec<u8>) {
    i32b(b, 0);
    b.push(0);
    b.push(0);
}

/// 仅更新原文件 header 的收藏位并原子写回（偏移/各段字节不变）。
pub fn save_world_favorite(path: &Path, favorite: bool) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读取世界失败：{e}"))?;
    let (mut header, _) = read_file_header(&bytes).map_err(|e| e.to_string())?;
    header.favorite = favorite;
    let mut out = bytes.clone();
    let flags_off = 16; // version u32 + magic 7 + file type u8 + revision u32
    let mut flags = u64::from_le_bytes(out[flags_off..flags_off + 8].try_into().unwrap());
    if favorite { flags |= 1; } else { flags &= !1; }
    out[flags_off..flags_off + 8].copy_from_slice(&flags.to_le_bytes());
    atomic_write(path, &out).map_err(|e| e.to_string())
}

/// 在保留未知前缀/尾段的前提下重建属性段：只替换标题 net string。
fn patch_props_title(raw: &[u8], new_title: &str) -> Result<Vec<u8>, String> {
    if raw.is_empty() { return Err("属性段为空".into()); }
    let mut i = 0usize;
    let mut shift = 0u32;
    let mut n = 0usize;
    loop {
        let b = *raw.get(i).ok_or("属性段标题长度截断")?;
        i += 1;
        n |= ((b & 0x7f) as usize) << shift;
        if b & 0x80 == 0 { break; }
        shift += 7;
        if shift > 28 { return Err("属性段标题长度非法".into()); }
    }
    let end = i.checked_add(n).ok_or("属性段标题长度溢出")?;
    if end > raw.len() { return Err("属性段标题越界".into()); }
    let mut out = Vec::with_capacity(raw.len() + new_title.len());
    net_str(&mut out, new_title);
    out.extend_from_slice(&raw[end..]);
    Ok(out)
}

/// 写出世界文件。已有文件以它为基准保留未知 section/字段，仅重编码受支持部分。
fn patch_props_time(raw: &mut [u8], time: f64, day_time: bool) -> Result<(), String> {
    let (time_off, day_off) = world_properties_time_offsets(raw, WORLD_VERSION_1_4_5_8)
        .map_err(|e| format!("属性段定位时间失败：{e}"))?;
    let time_end = time_off.checked_add(8).ok_or("属性段时间偏移溢出")?;
    if time_end > raw.len() || day_off >= raw.len() {
        return Err("属性段时间字段越界".into());
    }
    raw[time_off..time_end].copy_from_slice(&time.to_le_bytes());
    raw[day_off] = u8::from(day_time);
    Ok(())
}

/// 生成完整待提交 `.wld` 字节但不落盘，供产品保存事务统一校验并提交。
pub fn encode_world_to_wld(
    path: &Path,
    world: &World,
    props: &WldProperties,
    override_title: Option<&str>,
) -> Result<Vec<u8>, String> {
    let existing = std::fs::read(path).ok();
    let mut header;
    let mut props_raw: Vec<u8> = Vec::new();
    let mut base_cells: Vec<crate::wld::WldCell> = Vec::new();
    let mut npc_section: Vec<u8> = Vec::new();
    let mut tile_entities: Vec<u8> = Vec::new();
    let mut extra_sections: Vec<Vec<u8>> = Vec::new();
    let mut final_props = props.clone();
    if let Some(title) = override_title { final_props.title = title.to_string(); }

    if let Some(bytes) = &existing {
        let (h, _hl) = read_file_header(bytes).map_err(|e| format!("解析世界文件头失败：{e}"))?;
        if h.version != WORLD_VERSION_1_4_5_8 {
            return Err(format!("仅支持写回版本 326，当前文件版本 {}", h.version));
        }
        header = h;
        let ptrs = &header.section_pointers;
        if ptrs.len() < 11 {
            return Err("世界分区表不足 11 项".into());
        }
        let ptr = |i: usize| ptrs[i].max(0) as usize;
        for i in 1..11 {
            if ptr(i) > bytes.len() || ptr(i) < ptr(i - 1) {
                return Err("世界分区表偏移非法".into());
            }
        }
        // 属性段 = header 结束 .. tile 开始。header 结束由解析器返回。
        let (_, hl) = read_file_header(bytes).map_err(|e| format!("解析世界文件头失败：{e}"))?;
        let (bp, _) = read_world_properties(&bytes[hl..], header.version)
            .map_err(|e| format!("解析世界属性失败：{e}"))?;
        if bp.tiles_wide != world.width() || bp.tiles_high != world.height() {
            return Err(format!(
                "世界尺寸变化（文件 {}×{}，内存 {}×{}）暂不支持写回",
                bp.tiles_wide, bp.tiles_high, world.width(), world.height()
            ));
        }
        base_cells = read_tiles(&bytes[ptr(1)..], header.version, bp.tiles_wide, bp.tiles_high, &header.frame_important)
            .map_err(|e| format!("解析 tile 段失败：{e}"))?;
        props_raw = bytes[hl..ptr(1)].to_vec();
        if override_title.is_some() && bp.title != final_props.title {
            props_raw = patch_props_title(&props_raw, &final_props.title)?;
        } else {
            final_props.title = bp.title;
        }
        // 旧文件属性段保留未知字段，但时间属于本轮权威状态，必须原地写回。
        patch_props_time(&mut props_raw, final_props.time, final_props.day_time)?;
        if ptr(5) >= ptr(4) { npc_section = bytes[ptr(4)..ptr(5)].to_vec(); }
        if ptr(6) >= ptr(5) { tile_entities = bytes[ptr(5)..ptr(6)].to_vec(); }
        for i in 6..11 {
            let a = ptr(i);
            let b = if i + 1 < 11 { ptr(i + 1) } else { bytes.len() };
            extra_sections.push(bytes[a..b.min(bytes.len())].to_vec());
        }
    } else {
        header = WldFileHeader {
            version: WORLD_VERSION_1_4_5_8,
            magic: *b"relogic",
            file_revision: 0,
            favorite: false,
            section_pointers: vec![0; 11],
            frame_important: (0..754).map(|id| world.type_frame_important(tr_types::BlockId(id))).collect(),
        };
        base_cells = vec![crate::wld::WldCell::default(); (world.width() * world.height()) as usize];
        write_props(&mut props_raw, &final_props, false);
        for _ in 0..5 { extra_sections.push(Vec::new()); }
    }
    if npc_section.is_empty() { empty_npcs(&mut npc_section); }

    let mut tiles = Vec::new();
    write_tiles(&mut tiles, world, &base_cells, &header);
    let mut chests = Vec::new();
    write_chests(&mut chests, world);
    let mut signs = Vec::new();
    write_signs(&mut signs, world);

    // 新 header 的字节长度只与位表长度有关；先用占位偏移序列化一次量长度。
    let mut probe = Vec::new();
    write_header(&mut probe, &header, &[0i32; 11]);
    let base_header_len = probe.len();

    let mut ptrs = vec![0i32; 11];
    let mut off = base_header_len;
    ptrs[0] = off as i32;
    off += props_raw.len();
    ptrs[1] = off as i32;
    off += tiles.len();
    ptrs[2] = off as i32;
    off += chests.len();
    ptrs[3] = off as i32;
    off += signs.len();
    ptrs[4] = off as i32;
    off += npc_section.len();
    ptrs[5] = off as i32;
    off += tile_entities.len();
    for i in 0..extra_sections.len() {
        ptrs[6 + i] = off as i32;
        off += extra_sections[i].len();
    }

    let mut out = Vec::with_capacity(off);
    write_header(&mut out, &header, &ptrs);
    out.extend_from_slice(&props_raw);
    out.extend_from_slice(&tiles);
    out.extend_from_slice(&chests);
    out.extend_from_slice(&signs);
    out.extend_from_slice(&npc_section);
    out.extend_from_slice(&tile_entities);
    for s in &extra_sections { out.extend_from_slice(s); }
    // 自校验：重新读 header、属性前缀与 tiles。
    let (chk, chk_len) = read_file_header(&out).map_err(|e| format!("写回自检失败：{e}"))?;
    let (cp, _) = read_world_properties(&out[chk_len..], chk.version)
        .map_err(|e| format!("写回属性自检失败：{e}"))?;
    if (cp.time - final_props.time).abs() > 1e-9 || cp.day_time != final_props.day_time {
        return Err(format!(
            "写回时间自检失败：期望 time={} day={}，读回 time={} day={}",
            final_props.time, final_props.day_time, cp.time, cp.day_time
        ));
    }
    read_tiles(&out[chk.tile_section_offset().map_err(|e| e.to_string())?..], chk.version, cp.tiles_wide, cp.tiles_high, &chk.frame_important)
        .map_err(|e| format!("写回 tile 自检失败：{e}"))?;
    Ok(out)
}

pub fn save_world_to_wld(
    path: &Path,
    world: &World,
    props: &WldProperties,
    override_title: Option<&str>,
) -> Result<(), String> {
    let out = encode_world_to_wld(path, world, props, override_title)?;
    atomic_write(path, &out).map_err(|e| e.to_string())
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), std::io::Error> {
    let parent = path.parent().ok_or_else(|| std::io::Error::other("世界路径缺少父目录"))?;
    std::fs::create_dir_all(parent)?;
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("world.wld");
    let tmp = parent.join(format!(".{name}.{}.tmp", std::process::id()));
    let old = parent.join(format!(".{name}.{}.old", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    if path.exists() {
        let bak = path.with_extension("wld.bak");
        std::fs::copy(path, &bak)?;
        std::fs::rename(path, &old)?;
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        if old.exists() {
            let _ = std::fs::rename(&old, path);
        }
        return Err(e);
    }
    let _ = std::fs::remove_file(&old);
    Ok(())
}

/// 新建世界文件：写出完整 v326 头、属性、tiles、空箱/牌/NPC 段。
pub fn create_world_file(path: &Path, world: &World, props: &WldProperties) -> Result<(), String> {
    if path.exists() {
        return Err("世界文件已存在".into());
    }
    save_world_to_wld(path, world, props, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use tr_content::queries::BlockQueries;
    use tr_types::{BlockId, ItemId};

    fn tmp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("tr-wld-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn new_world_roundtrip_and_resave() {
        let path = tmp("new.wld");
        let _ = std::fs::remove_file(&path);
        let mut world = World::blank_sized(42, "NewWorld", 64, 48);
        world.set_frame_important_table((0..754).map(|id| tr_content::queries::BlockQueries::frame_important(BlockId(id))).collect());
        world.set(10, 10, BlockId::DIRT);
        world.set(11, 10, BlockId::STONE);
        world.set_wall(10, 10, tr_types::WallId(1));
        let mut chest = crate::world::ChestContents::empty();
        chest.name = "Loot".into();
        chest.slots[7] = Some(crate::world::ChestItem::new(ItemId(14), 7, 3));
        world.chests.insert((12, 10), chest);
        world.signs.insert((13, 10), "hello".into());
        let props = WldProperties {
            title: "NewWorld".into(), seed: "42".into(), world_gen_version: 0,
            world_id: 1234, left_world: 0, right_world: 64 * 16, top_world: 0, bottom_world: 48 * 16,
            tiles_high: 48, tiles_wide: 64, game_mode: 0, seeds: Default::default(),
            creation_ticks: 0, spawn_x: 32, spawn_y: 20, ground_level: 18.0, rock_level: 30.0,
            time: 0.0, day_time: true, crimson: false,
        };
        create_world_file(&path, &world, &props).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let (h, hl) = read_file_header(&bytes).unwrap();
        assert_eq!(h.version, 326);
        let (p, _) = read_world_properties(&bytes[hl..], h.version).unwrap();
        assert_eq!(p.title, "NewWorld");
        assert_eq!(p.tiles_wide, 64);
        assert_eq!(p.tiles_high, 48);
        let cells = read_tiles(&bytes[h.tile_section_offset().unwrap()..], h.version, 64, 48, &h.frame_important).unwrap();
        assert_eq!(cells[10 * 48 + 10].tile_type, Some(BlockId::DIRT.0 as u16));
        assert_eq!(cells[11 * 48 + 10].tile_type, Some(BlockId::STONE.0 as u16));
        let chests = read_chests(&bytes[h.chest_section_offset().unwrap()..], h.version).unwrap();
        assert_eq!(chests.len(), 1);
        assert_eq!(chests[0].name, "Loot");
        assert_eq!(chests[0].items[0].slot, 7);
        assert_eq!(chests[0].items[0].net_id, 14);
        assert_eq!(chests[0].items[0].prefix, 3);
        let signs = read_signs(&bytes[h.sign_section_offset().unwrap()..], h.version).unwrap();
        assert_eq!(signs[0].text, "hello");

        // 加载后修改并再次保存，确认改动与未知尾段保留。
        let (_, hl2) = read_file_header(&bytes).unwrap();
        let mut tail_ptr = Vec::new();
        for i in 6..11 { tail_ptr.push(h.section_pointers[i]); }
        let tail_before = &bytes[h.section_pointers[6] as usize..];
        drop(hl2);
        let loaded = crate::wld_load::load_world_from_wld(&path).unwrap();
        let mut w2 = loaded.world;
        let mut p2 = loaded.props.clone();
        p2.time = 43_210.5;
        p2.day_time = false;
        w2.set(20, 20, BlockId::CHEST);
        save_world_to_wld(&path, &w2, &p2, None).unwrap();
        let bytes2 = std::fs::read(&path).unwrap();
        let (h2, hl2) = read_file_header(&bytes2).unwrap();
        let (p_after, _) = read_world_properties(&bytes2[hl2..], h2.version).unwrap();
        assert!((p_after.time - 43_210.5).abs() < 1e-9);
        assert!(!p_after.day_time);
        let chests2 = read_chests(&bytes2[h2.chest_section_offset().unwrap()..], h2.version).unwrap();
        assert_eq!(chests2[0].items[0].slot, 7);
        assert_eq!(chests2[0].items[0].prefix, 3);
        assert_eq!(chests2[0].name, "Loot");
        let cells2 = read_tiles(&bytes2[h2.tile_section_offset().unwrap()..], h2.version, 64, 48, &h2.frame_important).unwrap();
        assert_eq!(cells2[20 * 48 + 20].tile_type, Some(BlockId::CHEST.0 as u16));
        assert_eq!(&bytes2[h2.section_pointers[6] as usize..], tail_before);
        save_world_favorite(&path, true).unwrap();
        let (h3, _) = read_file_header(&std::fs::read(&path).unwrap()).unwrap();
        assert!(h3.favorite);
        let _ = tail_ptr;
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    #[ignore = "specialized:install-user-profile"]
    fn real_world_preserves_unknown_sections() {
        if std::env::var("TR_FORCE_MISSING_INSTALL_SAMPLE").as_deref() == Ok("1") {
            panic!("environment blocked: required user sample missing (forced by TR_FORCE_MISSING_INSTALL_SAMPLE)");
        }
        let Some(home) = std::env::var_os("USERPROFILE") else {
            panic!("environment blocked: specialized install-user-profile requires a user profile with Terraria saves");
        };
        let dir = std::path::PathBuf::from(home).join("Documents").join("My Games").join("Terraria").join("Worlds");
        let rd = std::fs::read_dir(&dir)
            .unwrap_or_else(|error| panic!("environment blocked: required user sample dir unreadable {} ({error})", dir.display()));
        let Some(src) = rd.filter_map(|e| e.ok()).map(|e| e.path()).find(|p| p.extension().and_then(|s| s.to_str()) == Some("wld")) else {
            panic!("environment blocked: required user .wld sample missing in {}", dir.display());
        };
        let path = tmp("real.wld");
        let _ = std::fs::remove_file(&path);
        std::fs::copy(&src, &path).unwrap();
        let before = std::fs::read(&path).unwrap();
        let (hb, _) = read_file_header(&before).unwrap();
        let (pb, _) = read_world_properties(&before[read_file_header(&before).unwrap().1..], hb.version).unwrap();
        let loaded = crate::wld_load::load_world_from_wld(&path).unwrap();
        let mut w = loaded.world;
        let sx = 40.max(0).min(w.width() - 1);
        let sy = 40.max(0).min(w.height() - 1);
        w.set(sx, sy, BlockId::DIRT);
        save_world_to_wld(&path, &w, &pb, None).unwrap();
        let after = std::fs::read(&path).unwrap();
        let (ha, _) = read_file_header(&after).unwrap();
        assert_eq!(ha.section_pointers.len(), 11);
        for i in 6..11 {
            let a0 = if i + 1 < 11 { hb.section_pointers[i + 1] as usize } else { before.len() };
            let b0 = if i + 1 < 11 { ha.section_pointers[i + 1] as usize } else { after.len() };
            assert_eq!(&before[hb.section_pointers[i] as usize..a0], &after[ha.section_pointers[i] as usize..b0], "section {i}");
        }
        let cells = read_tiles(&after[ha.tile_section_offset().unwrap()..], ha.version, pb.tiles_wide, pb.tiles_high, &ha.frame_important).unwrap();
        assert_eq!(cells[(sx * pb.tiles_high + sy) as usize].tile_type, Some(BlockId::DIRT.0 as u16));
        let _ = std::fs::remove_file(&path);
    }

    fn header_with_frame_important(v: bool) -> WldFileHeader {
        WldFileHeader {
            version: WORLD_VERSION_1_4_5_8,
            magic: *b"relogic",
            file_revision: 0,
            favorite: false,
            section_pointers: vec![0; 11],
            frame_important: vec![v; 754],
        }
    }

    #[test]
    fn rle_count_width_switches_at_255_and_256() {
        let header = header_with_frame_important(false);
        let one = crate::wld::WldCell::default();
        let mut b1 = Vec::new();
        encode_cell(&mut b1, &one, &header, 255);
        assert_eq!(b1[0] & 0b1100_0000, 0b0100_0000, "255 应使用 u8 计数");
        assert_eq!(*b1.last().unwrap(), 255);

        let mut b2 = Vec::new();
        encode_cell(&mut b2, &one, &header, 256);
        assert_eq!(b2[0] & 0b1100_0000, 0b1100_0000, "256 应使用 u16 计数");
        assert_eq!(&b2[b2.len() - 2..], &[0x00, 0x01]);

        let mut b0 = Vec::new();
        encode_cell(&mut b0, &one, &header, 0);
        assert_eq!(b0, vec![0u8], "单格无重复不写计数");
    }

    #[test]
    fn rle_roundtrip_handles_run_boundaries_and_breaks() {
        // 3 列 × 400 行：col0 256 空 + 144 土；col1 257 空 + 143 石；col2 逐格交替。
        let mut world = World::blank_sized(7, "RleWorld", 3, 400);
        for y in 256..400 {
            world.set(0, y, BlockId::DIRT);
        }
        for y in 257..400 {
            world.set(1, y, BlockId::STONE);
        }
        for y in 0..400 {
            world.set(2, y, if y % 2 == 0 { BlockId::DIRT } else { BlockId::STONE });
        }
        let base = vec![crate::wld::WldCell::default(); (3 * 400) as usize];
        let header = header_with_frame_important(false);
        let mut bytes = Vec::new();
        write_tiles(&mut bytes, &world, &base, &header);
        let cells = read_tiles(&bytes, header.version, 3, 400, &header.frame_important).unwrap();
        for y in 0..400 {
            let expect0 = if y >= 256 { Some(BlockId::DIRT.0 as u16) } else { None };
            let expect1 = if y >= 257 { Some(BlockId::STONE.0 as u16) } else { None };
            let expect2 = if y % 2 == 0 { Some(BlockId::DIRT.0 as u16) } else { Some(BlockId::STONE.0 as u16) };
            assert_eq!(cells[y].tile_type, expect0, "col0 y={y}");
            assert_eq!(cells[400 + y].tile_type, expect1, "col1 y={y}");
            assert_eq!(cells[800 + y].tile_type, expect2, "col2 y={y}");
        }
        // 前两列长 run 极度压缩；第三列逐格交替仍有 400 条 ~2 字节记录，总长必须远小于朴素逐格编码。
        assert!(bytes.len() < 900, "RLE 后体积异常: {}", bytes.len());
    }

    #[test]
    fn rle_does_not_cross_column_and_breaks_on_frame_change() {
        let mut world = World::blank_sized(9, "RleCol", 2, 3);
        for y in 0..3 {
            for x in 0..2 {
                world.set(x, y, BlockId::DIRT);
            }
        }
        let base = vec![crate::wld::WldCell::default(); 6];
        let header = header_with_frame_important(false);
        let mut bytes = Vec::new();
        write_tiles(&mut bytes, &world, &base, &header);
        let cells = read_tiles(&bytes, header.version, 2, 3, &header.frame_important).unwrap();
        assert!(cells.iter().all(|c| c.tile_type == Some(BlockId::DIRT.0 as u16)));
        assert!(bytes.len() < 20, "跨列不应合并成一条 run: {}", bytes.len());

        // 同 tile 仅 frame 不同也必须拆 run。
        let header = header_with_frame_important(true);
        let a = crate::wld::WldCell { tile_type: Some(BlockId::DIRT.0 as u16), frame_x: 0, frame_y: 0, ..Default::default() };
        let mut b_cell = a;
        b_cell.frame_x = 18;
        let mut raw = Vec::new();
        encode_cell(&mut raw, &a, &header, 0);
        encode_cell(&mut raw, &b_cell, &header, 0);
        let cells = read_tiles(&raw, header.version, 1, 2, &header.frame_important).unwrap();
        assert_eq!(cells[0].frame_x, 0);
        assert_eq!(cells[1].frame_x, 18);
    }

    #[test]
    fn rle_run_over_u16_max_splits_without_loss() {
        let rows = 70_000;
        let mut world = World::blank_sized(11, "RleLong", 1, rows);
        // blank 默认不是 DIRT；逐格设置以形成单一长 run。
        for y in 0..rows {
            world.set(0, y, BlockId::DIRT);
        }
        let base = vec![crate::wld::WldCell::default(); rows as usize];
        let header = header_with_frame_important(false);
        let mut bytes = Vec::new();
        write_tiles(&mut bytes, &world, &base, &header);
        let cells = read_tiles(&bytes, header.version, 1, rows, &header.frame_important).unwrap();
        assert!(cells.iter().all(|c| c.tile_type == Some(BlockId::DIRT.0 as u16)));
        assert!(bytes.len() < 32, "超长 run 应拆成两段: {}", bytes.len());
    }
}
