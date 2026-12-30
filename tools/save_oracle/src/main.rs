//! 独立 Terraria 存档检查器。
//!
//! 刻意不依赖仓库内任何 crate：自己解析 `.plr` 密文/明文与 `.wld` 分区、属性、箱子、告示牌、tile 单元，
//! 用于产品写入器之外的第三方判定。命令：
//!
//!   save_oracle plr <file>
//!   save_oracle wld <file>
//!   save_oracle tile-diff <a.wld> <b.wld>
//!   save_oracle chest-diff <a.wld> <b.wld>
//!   save_oracle plr-diff <a.plr> <b.plr>

use aes::cipher::{block_padding::NoPadding, BlockDecryptMut, KeyIvInit};
use std::fs;
use std::process::ExitCode;

type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;

fn fnv64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

struct Rd<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Rd<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self { b, i: 0 }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.i.checked_add(n).ok_or("truncated")?;
        if end > self.b.len() {
            return Err(format!("truncated at {} (need {n}, len {})", self.i, self.b.len()));
        }
        let s = &self.b[self.i..end];
        self.i = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn i16(&mut self) -> Result<i16, String> {
        let b = self.take(2)?;
        Ok(i16::from_le_bytes([b[0], b[1]]))
    }
    fn i32(&mut self) -> Result<i32, String> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn i64(&mut self) -> Result<i64, String> {
        let b = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(i64::from_le_bytes(a))
    }
    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_bits(self.i64()? as u64))
    }
    fn flag(&mut self) -> Result<bool, String> {
        Ok(self.u8()? != 0)
    }
    fn net_string(&mut self) -> Result<String, String> {
        let mut len = 0usize;
        let mut shift = 0;
        loop {
            let b = self.u8()?;
            len |= ((b & 0x7f) as usize) << shift;
            if b & 0x80 == 0 {
                break;
            }
            shift += 7;
            if shift > 28 {
                return Err("bad 7bit string".into());
            }
        }
        let bytes = self.take(len)?;
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// ---------------------------------------------------------------- .plr

fn plr_key_iv() -> [u8; 16] {
    let mut out = [0u8; 16];
    for (i, c) in "h3y_gUyZ".chars().enumerate() {
        let code = c as u16;
        out[i * 2] = (code & 0xff) as u8;
        out[i * 2 + 1] = (code >> 8) as u8;
    }
    out
}

fn decrypt_plr(cipher: &[u8]) -> Result<Vec<u8>, String> {
    if cipher.is_empty() || cipher.len() % 16 != 0 {
        return Err("cipher length not multiple of 16".into());
    }
    let key = plr_key_iv();
    let mut buf = cipher.to_vec();
    let dec = Aes128CbcDec::new_from_slices(&key, &key).map_err(|e| e.to_string())?;
    let plain = dec
        .decrypt_padded_mut::<NoPadding>(&mut buf)
        .map_err(|e| e.to_string())?;
    Ok(plain.to_vec())
}

struct PlrData {
    version: i32,
    favorite: bool,
    name: String,
    difficulty: u8,
    playtime: i64,
    life: i32,
    max_life: i32,
    mana: i32,
    max_mana: i32,
    hair_style: i32,
    armor: Vec<(i32, u8, bool)>,
    dye: Vec<(i32, u8, bool)>,
    inventory: Vec<(i32, i32, u8, bool)>,
    tail_len: usize,
    tail_digest: u64,
}

fn parse_plr(path: &str) -> Result<PlrData, String> {
    let cipher = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let plain = decrypt_plr(&cipher)?;
    let mut r = Rd::new(&plain);
    let version = r.i32()?;
    if version < 230 {
        return Err(format!("unsupported plr version {version}"));
    }
    let _magic = r.take(7)?;
    let _file_type = r.u8()?;
    let _revision = r.i32()?;
    let favorite = r.i64()? & 1 != 0;
    let name = r.net_string()?;
    let difficulty = r.u8()?;
    let playtime = r.i64()?;
    let hair_style = r.i32()?;
    let _hair_dye = r.u8()?;
    if version >= 283 {
        r.u8()?; // team
    }
    if version >= 124 {
        r.u8()?; // hideVisibleAccessory lo
        r.u8()?; // hideVisibleAccessory hi
    }
    if version >= 119 {
        r.u8()?; // hideMisc
    }
    if version >= 107 {
        r.u8()?; // skinVariant
    } else {
        r.u8()?;
    }
    let life = r.i32()?;
    let max_life = r.i32()?;
    let mana = r.i32()?;
    let max_mana = r.i32()?;
    if version >= 125 {
        r.u8()?;
    }
    if version >= 229 {
        r.u8()?;
        r.u8()?;
    }
    if version >= 256 {
        r.u8()?;
    }
    if version >= 324 {
        r.u8()?;
    }
    if version >= 260 {
        r.take(6)?;
    }
    if version >= 182 {
        r.u8()?;
    }
    if version >= 128 {
        r.i32()?;
    }
    if version >= 254 {
        r.i32()?;
        r.i32()?;
    }
    r.take(21)?; // 7 colors
    let mut armor = Vec::with_capacity(20);
    for _ in 0..20 {
        let id = r.i32()?;
        let prefix = r.u8()?;
        let fav = if version >= 322 { r.flag()? } else { false };
        armor.push((id, prefix, fav));
    }
    let mut dye = Vec::with_capacity(10);
    for _ in 0..10 {
        let id = r.i32()?;
        let prefix = r.u8()?;
        let fav = if version >= 124 { r.flag()? } else { false };
        dye.push((id, prefix, fav));
    }
    let mut inventory = Vec::with_capacity(58);
    for _ in 0..58 {
        let id = r.i32()?;
        let stack = r.i32()?;
        let prefix = r.u8()?;
        let fav = if version >= 322 { r.flag()? } else { false };
        inventory.push((id, stack, prefix, fav));
    }
    let tail = &plain[r.i..];
    Ok(PlrData {
        version,
        favorite,
        name,
        difficulty,
        playtime,
        life,
        max_life,
        mana,
        max_mana,
        hair_style,
        armor,
        dye,
        inventory,
        tail_len: tail.len(),
        tail_digest: fnv64(tail),
    })
}

fn slot_json(slots: &[(i32, i32, u8, bool)]) -> String {
    let body: Vec<String> = slots
        .iter()
        .enumerate()
        .filter(|(_, s)| s.0 != 0)
        .map(|(i, s)| format!("{{\"slot\":{i},\"id\":{},\"count\":{},\"prefix\":{},\"fav\":{}}}", s.0, s.1, s.2, s.3))
        .collect();
    format!("[{}]", body.join(","))
}

fn plr_json(d: &PlrData) -> String {
    let armor_nonzero: Vec<(i32, i32, u8, bool)> = d.armor.iter().enumerate().map(|(i, s)| (s.0, if s.0 > 0 { 1 } else { 0 }, s.1, s.2)).map(|x| x).collect();
    let _ = armor_nonzero;
    let inv: Vec<String> = d
        .inventory
        .iter()
        .enumerate()
        .map(|(i, s)| format!("{{\"slot\":{i},\"id\":{},\"count\":{},\"prefix\":{},\"fav\":{}}}", s.0, s.1, s.2, s.3))
        .collect();
    let armor: Vec<String> = d
        .armor
        .iter()
        .enumerate()
        .map(|(i, s)| format!("{{\"slot\":{i},\"id\":{},\"prefix\":{},\"fav\":{}}}", s.0, s.1, s.2))
        .collect();
    let dye: Vec<String> = d
        .dye
        .iter()
        .enumerate()
        .map(|(i, s)| format!("{{\"slot\":{i},\"id\":{},\"prefix\":{},\"fav\":{}}}", s.0, s.1, s.2))
        .collect();
    format!(
        "{{\"version\":{},\"favorite\":{},\"name\":{},\"difficulty\":{},\"playtime\":{},\"life\":{},\"max_life\":{},\"mana\":{},\"max_mana\":{},\"hair_style\":{},\"tail_len\":{},\"tail_digest\":\"{:016x}\",\"inventory\":[{}],\"armor\":[{}],\"dye\":[{}]}}",
        d.version, d.favorite, esc(&d.name), d.difficulty, d.playtime, d.life, d.max_life, d.mana, d.max_mana, d.hair_style, d.tail_len, d.tail_digest,
        inv.join(","), armor.join(","), dye.join(",")
    )
}

// ---------------------------------------------------------------- .wld

struct Header {
    version: u32,
    revision: u32,
    favorite: bool,
    pointers: Vec<i32>,
    frame_important: Vec<bool>,
    len: usize,
}

fn parse_header(bytes: &[u8]) -> Result<Header, String> {
    let mut r = Rd::new(bytes);
    let version = r.i32()? as u32;
    let magic = r.take(7)?;
    if magic != b"relogic" && magic != b"xindong" {
        return Err("bad magic".into());
    }
    let file_type = r.u8()?;
    if file_type != 2 {
        return Err(format!("bad file type {file_type}"));
    }
    let revision = r.i32()? as u32;
    let flags = r.i64()? as u64;
    let n = r.i16()?;
    if n < 2 {
        return Err("bad section count".into());
    }
    let mut pointers = Vec::with_capacity(n as usize);
    for _ in 0..n {
        pointers.push(r.i32()?);
    }
    let nbits = r.i16()?;
    let mut frame_important = vec![false; nbits.max(0) as usize];
    let mut data = 0u8;
    let mut mask = 128u8;
    for f in frame_important.iter_mut() {
        if mask == 128 {
            data = r.u8()?;
            mask = 1;
        } else {
            mask <<= 1;
        }
        *f = data & mask == mask;
    }
    Ok(Header {
        version,
        revision,
        favorite: flags & 1 == 1,
        pointers,
        frame_important,
        len: r.i,
    })
}

struct WldProps {
    title: String,
    seed: String,
    world_id: i32,
    tiles_wide: i32,
    tiles_high: i32,
    game_mode: i32,
    spawn_x: i32,
    spawn_y: i32,
    time: f64,
    day_time: bool,
    crimson: bool,
}

fn parse_props(bytes: &[u8]) -> Result<WldProps, String> {
    let mut r = Rd::new(bytes);
    let title = r.net_string()?;
    let seed = r.net_string()?;
    let _v = r.i64()?;
    r.take(16)?;
    let world_id = r.i32()?;
    let _left = r.i32()?;
    let _right = r.i32()?;
    let _top = r.i32()?;
    let _bottom = r.i32()?;
    let tiles_high = r.i32()?;
    let tiles_wide = r.i32()?;
    let game_mode = r.i32()?;
    for _ in 0..9 {
        r.u8()?;
    }
    let _creation = r.i64()?;
    let _last = r.i64()?;
    r.u8()?;
    for n in [3usize, 4, 3, 4, 3] {
        for _ in 0..n {
            r.i32()?;
        }
    }
    let spawn_x = r.i32()?;
    let spawn_y = r.i32()?;
    let _ground = r.f64()?;
    let _rock = r.f64()?;
    let time = r.f64()?;
    let day_time = r.flag()?;
    r.i32()?;
    r.u8()?;
    r.u8()?;
    r.i32()?;
    r.i32()?;
    let crimson = r.flag()?;
    Ok(WldProps { title, seed, world_id, tiles_wide, tiles_high, game_mode, spawn_x, spawn_y, time, day_time, crimson })
}

#[derive(Clone, PartialEq, Eq)]
struct Chest {
    x: i32,
    y: i32,
    name: String,
    slots: Vec<(usize, i32, i16, u8)>,
}

fn parse_chests(bytes: &[u8], version: u32) -> Result<Vec<Chest>, String> {
    let mut r = Rd::new(bytes);
    let count = r.i16()?;
    if count < 0 {
        return Err("bad chest count".into());
    }
    let legacy_slots = if version < 294 {
        r.i16()? as usize
    } else {
        40
    };
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let x = r.i32()?;
        let y = r.i32()?;
        let name = r.net_string()?;
        let slots = if version >= 294 { r.i32()? } else { legacy_slots as i32 };
        if slots < 0 || slots > 100_000 {
            return Err("bad chest slot count".into());
        }
        let mut items = Vec::new();
        for s in 0..slots as usize {
            let stack = r.i16()?;
            if stack != 0 {
                let id = r.i32()?;
                let prefix = r.u8()?;
                items.push((s, id, stack, prefix));
            }
        }
        out.push(Chest { x, y, name, slots: items });
    }
    Ok(out)
}

#[derive(Clone, PartialEq)]
struct Cell {
    tile: Option<u16>,
    fx: i16,
    fy: i16,
    wall: u16,
    paint: u8,
    wall_paint: u8,
    liquid: u8,
    liquid_kind: u8,
    slope: u8,
    half: bool,
    actuator: bool,
    inactive: bool,
    wire_r: bool,
    wire_b: bool,
    wire_g: bool,
    wire_y: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            tile: None,
            fx: 0,
            fy: 0,
            wall: 0,
            paint: 0,
            wall_paint: 0,
            liquid: 0,
            liquid_kind: 0,
            slope: 0,
            half: false,
            actuator: false,
            inactive: false,
            wire_r: false,
            wire_b: false,
            wire_g: false,
            wire_y: false,
        }
    }
}

fn slope_from_brick(b: u8) -> Result<(u8, bool), String> {
    match b {
        0 => Ok((0, false)),
        1 => Ok((0, true)),
        2 => Ok((1, false)),
        3 => Ok((1, true)),
        4 => Ok((2, false)),
        5 => Ok((3, false)),
        _ => Ok((0, false)),
    }
}

fn read_cell(r: &mut Rd<'_>, version: u32, frame_important: &[bool]) -> Result<(Cell, u16), String> {
    let h1 = r.u8()?;
    let h2 = if h1 & 1 != 0 { r.u8()? } else { 0 };
    let h3 = if h2 & 1 != 0 { r.u8()? } else { 0 };
    let _h4 = if version >= 269 && h3 & 1 != 0 { r.u8()? } else { 0 };
    let mut c = Cell::default();
    if h1 & 2 != 0 {
        let ty = if h1 & 0x20 == 0 { u16::from(r.u8()?) } else { r.i16()? as u16 };
        c.tile = Some(ty);
        let framed = frame_important.get(ty as usize).copied().unwrap_or(true);
        if framed {
            c.fx = r.i16()?;
            c.fy = r.i16()?;
        }
        if h3 & 0x08 != 0 {
            c.paint = r.u8()?;
        }
    }
    if h1 & 4 != 0 {
        c.wall = u16::from(r.u8()?);
        if h3 & 0x10 != 0 {
            c.wall_paint = r.u8()?;
        }
    }
    let lb = (h1 & 0x18) >> 3;
    if lb != 0 {
        c.liquid = r.u8()?;
        c.liquid_kind = lb;
        if version >= 269 && h3 & 0x80 != 0 {
            c.liquid_kind = 4;
        }
    }
    if h2 > 1 {
        c.wire_r = h2 & 2 != 0;
        c.wire_b = h2 & 4 != 0;
        c.wire_g = h2 & 8 != 0;
        let (s, h) = slope_from_brick((h2 & 0x70) >> 4)?;
        c.slope = s;
        c.half = h;
    }
    if h3 > 1 {
        c.actuator = h3 & 2 != 0;
        c.inactive = h3 & 4 != 0;
        c.wire_y = h3 & 0x20 != 0;
        if version >= 222 && h3 & 0x40 != 0 {
            let hi = u16::from(r.u8()?);
            c.wall |= hi << 8;
        }
    }
    let rk = (h1 & 0xc0) >> 6;
    let rle = match rk {
        0 => 0u16,
        1 => u16::from(r.u8()?),
        _ => r.i16()? as u16,
    };
    Ok((c, rle))
}

fn decode_tiles(section: &[u8], version: u32, w: usize, h: usize, frame_important: &[bool]) -> Result<Vec<Cell>, String> {
    let mut out = vec![Cell::default(); w * h];
    let mut r = Rd::new(section);
    for x in 0..w {
        let mut y = 0usize;
        while y < h {
            let (c, rle) = read_cell(&mut r, version, frame_important)?;
            out[x * h + y] = c.clone();
            let mut extra = rle;
            while extra > 0 {
                y += 1;
                if y >= h {
                    return Err("rle overflow".into());
                }
                out[x * h + y] = c.clone();
                extra -= 1;
            }
            y += 1;
        }
    }
    Ok(out)
}

fn cell_bytes(c: &Cell) -> [u8; 24] {
    let mut b = [0u8; 24];
    match c.tile {
        Some(t) => {
            b[0] = 1;
            b[1..3].copy_from_slice(&t.to_le_bytes());
        }
        None => {}
    }
    b[3..5].copy_from_slice(&c.fx.to_le_bytes());
    b[5..7].copy_from_slice(&c.fy.to_le_bytes());
    b[7..9].copy_from_slice(&c.wall.to_le_bytes());
    b[9] = c.paint;
    b[10] = c.wall_paint;
    b[11] = c.liquid;
    b[12] = c.liquid_kind;
    b[13] = c.slope;
    b[14] = u8::from(c.half);
    b[15] = u8::from(c.actuator) | (u8::from(c.inactive) << 1) | (u8::from(c.wire_r) << 2) | (u8::from(c.wire_b) << 3) | (u8::from(c.wire_g) << 4) | (u8::from(c.wire_y) << 5);
    b
}

struct Wld {
    header_len: usize,
    version: u32,
    revision: u32,
    favorite: bool,
    pointers: Vec<i32>,
    props: WldProps,
    props_digest: u64,
    chests: Vec<Chest>,
    chests_digest: u64,
    signs_count: usize,
    signs_digest: u64,
    tiles_digest: u64,
    file_len: usize,
    section_digests: Vec<(String, usize, u64)>,
}

fn parse_wld(path: &str, want_tiles: bool) -> Result<Wld, String> {
    let bytes = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let header = parse_header(&bytes)?;
    if header.pointers.len() < 11 {
        return Err("section table shorter than 11".into());
    }
    let ptr: Vec<usize> = header.pointers.iter().map(|&p| p.max(0) as usize).collect();
    for i in 1..ptr.len() {
        if ptr[i] > bytes.len() || ptr[i] < ptr[i - 1] {
            return Err(format!("illegal pointer {} at index {i}", ptr[i]));
        }
    }
    let names = ["props", "tiles", "chests", "signs", "npcs", "tile_entities", "extra6", "extra7", "extra8", "extra9", "extra10"];
    let mut section_digests = Vec::new();
    for i in 0..ptr.len().min(names.len()) {
        let end = if i + 1 < ptr.len() { ptr[i + 1] } else { bytes.len() };
        let s = &bytes[ptr[i]..end.min(bytes.len())];
        section_digests.push((names[i].to_string(), s.len(), fnv64(s)));
    }
    let props = parse_props(&bytes[ptr[0]..ptr[1]])?;
    let props_digest = fnv64(&bytes[ptr[0]..ptr[1]]);
    let chests_sec = &bytes[ptr[2]..ptr[3]];
    let chests = parse_chests(chests_sec, header.version)?;
    let chests_digest = fnv64(chests_sec);
    let signs_sec = &bytes[ptr[3]..ptr[4]];
    let signs_count = Rd::new(signs_sec).i16().unwrap_or(0) as usize;
    let signs_digest = fnv64(signs_sec);
    let tiles_digest = if want_tiles {
        let cells = decode_tiles(&bytes[ptr[1]..ptr[2]], header.version, props.tiles_wide.max(0) as usize, props.tiles_high.max(0) as usize, &header.frame_important)?;
        let mut all = Vec::with_capacity(cells.len() * 24);
        for c in &cells {
            all.extend_from_slice(&cell_bytes(c));
        }
        fnv64(&all)
    } else {
        0
    };
    Ok(Wld {
        header_len: header.len,
        version: header.version,
        revision: header.revision,
        favorite: header.favorite,
        pointers: header.pointers,
        props,
        props_digest,
        chests,
        chests_digest,
        signs_count,
        signs_digest,
        tiles_digest,
        file_len: bytes.len(),
        section_digests,
    })
}

fn wld_json(w: &Wld, tiles: bool) -> String {
    let parts: Vec<String> = w
        .section_digests
        .iter()
        .map(|(n, l, d)| format!("{{\"name\":{},\"len\":{},\"digest\":\"{:016x}\"}}", esc(n), l, d))
        .collect();
    let chests: Vec<String> = w
        .chests
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let slots: Vec<String> = c
                .slots
                .iter()
                .map(|(s, id, stack, prefix)| format!("{{\"slot\":{s},\"id\":{id},\"stack\":{stack},\"prefix\":{prefix}}}"))
                .collect();
            format!("{{\"index\":{i},\"x\":{},\"y\":{},\"name\":{},\"slots\":[{}]}}", c.x, c.y, esc(&c.name), slots.join(","))
        })
        .collect();
    format!(
        "{{\"version\":{},\"revision\":{},\"favorite\":{},\"header_len\":{},\"file_len\":{},\"tiles_digest\":\"{:016x}\",\"props\":{{\"title\":{},\"seed\":{},\"world_id\":{},\"tiles_wide\":{},\"tiles_high\":{},\"game_mode\":{},\"spawn_x\":{},\"spawn_y\":{},\"time\":{:.9},\"day_time\":{},\"crimson\":{},\"byte_digest\":\"{:016x}\"}},\"sections\":[{}],\"chests\":[{}],\"signs_count\":{},\"signs_digest\":\"{:016x}\"}}",
        w.version, w.revision, w.favorite, w.header_len, w.file_len, w.tiles_digest,
        esc(&w.props.title), esc(&w.props.seed), w.props.world_id, w.props.tiles_wide, w.props.tiles_high, w.props.game_mode, w.props.spawn_x, w.props.spawn_y, w.props.time, w.props.day_time, w.props.crimson, w.props_digest,
        parts.join(","), chests.join(","), w.signs_count, w.signs_digest
    ) + if tiles { "" } else { "" }
}

fn cmd_tile_diff(a: &str, b: &str) -> Result<String, String> {
    let wa = parse_wld(a, true)?;
    let wb = parse_wld(b, true)?;
    let ba = fs::read(a).map_err(|e| e.to_string())?;
    let bb = fs::read(b).map_err(|e| e.to_string())?;
    let ha = parse_header(&ba)?;
    let hb = parse_header(&bb)?;
    if wa.props.tiles_wide != wb.props.tiles_wide || wa.props.tiles_high != wb.props.tiles_high {
        return Err("world dimensions differ".into());
    }
    let w = wa.props.tiles_wide as usize;
    let h = wa.props.tiles_high as usize;
    let ca = decode_tiles(&ba[ha.pointers[1] as usize..ha.pointers[2] as usize], ha.version, w, h, &ha.frame_important)?;
    let cb = decode_tiles(&bb[hb.pointers[1] as usize..hb.pointers[2] as usize], hb.version, w, h, &hb.frame_important)?;
    let mut changed = 0usize;
    let mut first = Vec::new();
    for idx in 0..ca.len() {
        if ca[idx] != cb[idx] {
            changed += 1;
            if first.len() < 8 {
                let x = idx / h;
                let y = idx % h;
                first.push(format!("  ({x},{y}) a.tile={:?} b.tile={:?} a.wall={} b.wall={} a.fx={} b.fx={}", ca[idx].tile, cb[idx].tile, ca[idx].wall, cb[idx].wall, ca[idx].fx, cb[idx].fx));
            }
        }
    }
    Ok(format!("cells={} changed={}\n{}", ca.len(), changed, first.join("\n")))
}

fn cmd_chest_diff(a: &str, b: &str) -> Result<String, String> {
    let wa = parse_wld(a, false)?;
    let wb = parse_wld(b, false)?;
    let mut lines = Vec::new();
    lines.push(format!("chests a={} b={}", wa.chests.len(), wb.chests.len()));
    if wa.chests.len() != wb.chests.len() {
        return Ok(lines.join("\n") + "\nCHESTS_COUNT_DIFF");
    }
    for (i, (ca, cb)) in wa.chests.iter().zip(wb.chests.iter()).enumerate() {
        if ca != cb {
            lines.push(format!("chest[{i}] a=({},{}) name={:?} slots={:?}", ca.x, ca.y, ca.name, ca.slots));
            lines.push(format!("chest[{i}] b=({},{}) name={:?} slots={:?}", cb.x, cb.y, cb.name, cb.slots));
        }
    }
    Ok(lines.join("\n"))
}

fn cmd_plr_diff(a: &str, b: &str) -> Result<String, String> {
    let pa = parse_plr(a)?;
    let pb = parse_plr(b)?;
    let mut lines = Vec::new();
    if pa.summary_diff(&pb).is_empty() {
        lines.push("summary: same".to_string());
    } else {
        lines.push(format!("summary: {}", pa.summary_diff(&pb).join("; ")));
    }
    for (i, (x, y)) in pa.inventory.iter().zip(pb.inventory.iter()).enumerate() {
        if x != y {
            lines.push(format!("inv[{i}]: a={x:?} b={y:?}"));
        }
    }
    for (i, (x, y)) in pa.armor.iter().zip(pb.armor.iter()).enumerate() {
        if x != y {
            lines.push(format!("armor[{i}]: a={x:?} b={y:?}"));
        }
    }
    for (i, (x, y)) in pa.dye.iter().zip(pb.dye.iter()).enumerate() {
        if x != y {
            lines.push(format!("dye[{i}]: a={x:?} b={y:?}"));
        }
    }
    if pa.tail_len != pb.tail_len || pa.tail_digest != pb.tail_digest {
        lines.push(format!("tail: a=(len {}, {:016x}) b=(len {}, {:016x})", pa.tail_len, pa.tail_digest, pb.tail_len, pb.tail_digest));
    }
    Ok(lines.join("\n"))
}

impl PlrData {
    fn summary_diff(&self, o: &PlrData) -> Vec<String> {
        let mut v = Vec::new();
        macro_rules! chk {
            ($f:ident) => {
                if self.$f != o.$f {
                    v.push(format!("{}: {:?} -> {:?}", stringify!($f), self.$f, o.$f));
                }
            };
        }
        chk!(version);
        chk!(favorite);
        chk!(name);
        chk!(difficulty);
        chk!(playtime);
        chk!(life);
        chk!(max_life);
        chk!(mana);
        chk!(max_mana);
        chk!(hair_style);
        v
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: save_oracle <plr|wld|tile-diff|chest-diff|plr-diff> <path> [path2]");
        return ExitCode::from(2);
    }
    let out = match args[1].as_str() {
        "plr" => parse_plr(&args[2]).map(|d| plr_json(&d)),
        "wld" => parse_wld(&args[2], true).map(|w| wld_json(&w, true)),
        "tile-diff" => {
            if args.len() < 4 {
                Err("need two paths".into())
            } else {
                cmd_tile_diff(&args[2], &args[3])
            }
        }
        "chest-diff" => {
            if args.len() < 4 {
                Err("need two paths".into())
            } else {
                cmd_chest_diff(&args[2], &args[3])
            }
        }
        "plr-diff" => {
            if args.len() < 4 {
                Err("need two paths".into())
            } else {
                cmd_plr_diff(&args[2], &args[3])
            }
        }
        other => Err(format!("unknown command {other}")),
    };
    match out {
        Ok(s) => {
            println!("{s}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("oracle error: {e}");
            ExitCode::from(1)
        }
    }
}
