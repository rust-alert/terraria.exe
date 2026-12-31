//! `.plr` 只读：解密后取选角摘要与主背包。
//!
//! 加密：AES-128-CBC，密钥与 IV 均为 UTF-16LE `"h3y_gUyZ"`（公开事实）。
//! 物品槽布局（1.4+）：`netID(i32) + stack(i32) + prefix(u8) + favorited(u8)` = 10 字节。

use aes::Aes128;
use crate::wld::WORLD_VERSION_1_4_5_8;

use cbc::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit, block_padding::NoPadding};

type Aes128CbcDec = cbc::Decryptor<Aes128>;
type Aes128CbcEnc = cbc::Encryptor<Aes128>;

/// `.plr` 读取失败。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlrError {
    /// 文件太短或不是合法密文。
    Truncated,
    /// 解密失败。
    Decrypt,
    /// 明文版本过旧。
    UnsupportedVersion(i32),
    /// 字符串非法。
    BadString,
    /// 磁盘读写失败。
    Io(String),
}

impl std::fmt::Display for PlrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Truncated => write!(f, "角色存档过短"),
            Self::Decrypt => write!(f, "角色存档解密失败"),
            Self::UnsupportedVersion(v) => write!(f, "不支持的角色存档版本 {v}"),
            Self::BadString => write!(f, "角色名不是合法字符串"),
            Self::Io(e) => write!(f, "角色存档读写失败：{e}"),
        }
    }
}

impl std::error::Error for PlrError {}

/// 选角列表用的玩家摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlrSummary {
    /// 存档内名字。
    pub name: String,
    /// 难度：0 经典，1 中核，2 硬核，3 旅行。
    pub difficulty: u8,
    /// 游玩时长（.NET TimeSpan ticks，100ns）。
    pub playtime_ticks: i64,
    /// 当前生命。
    pub life: i32,
    /// 生命上限。
    pub max_life: i32,
    /// 当前魔力。
    pub mana: i32,
    /// 魔力上限。
    pub max_mana: i32,
    /// 是否收藏（明文偏移 16 的 u64 bit0）。
    pub favorite: bool,
}

impl PlrSummary {
    /// 难度对应的安装本地化键（`UI.Softcore` 等）；未知时 `None`。
    pub fn difficulty_locale_key(&self) -> Option<&'static str> {
        match self.difficulty {
            0 => Some("UI.Softcore"),
            1 => Some("UI.Mediumcore"),
            2 => Some("UI.Hardcore"),
            3 => Some("UI.Creative"),
            _ => None,
        }
    }

    /// 英文回退显示名（无本地化表时用）。
    pub fn difficulty_fallback(&self) -> &'static str {
        match self.difficulty {
            0 => "Classic",
            1 => "Mediumcore",
            2 => "Hardcore",
            3 => "Journey",
            _ => "Unknown",
        }
    }

    /// `HH:MM:SS` 游玩时长。
    pub fn playtime_hms(&self) -> String {
        let total_secs = (self.playtime_ticks.max(0) / 10_000_000) as u64;
        let h = total_secs / 3600;
        let m = (total_secs % 3600) / 60;
        let s = total_secs % 60;
        format!("{h:02}:{m:02}:{s:02}")
    }
}

/// 主背包一格（含空槽）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlrItemSlot {
    /// `Item.netID`；0 表示空。
    pub net_id: i32,
    /// 堆叠数。
    pub stack: i32,
    /// 词缀编号（本阶段只保留，玩法可不消费）。
    pub prefix: u8,
    /// 原版 1.4.4+ 收藏标记；必须随物品槽往返保存。
    pub favorite: bool,
}

/// 选角进游戏用的负载：摘要 + 主背包 58 槽 + 装备 20 槽 + 染料 10 槽。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlrLoadout {
    pub summary: PlrSummary,
    pub inventory: Vec<PlrItemSlot>,
    /// `Player.armor[0..20]`：0..2 头胸腿，3..8 配饰，10..12 时装盔甲，13..18 社交配饰。
    pub armor_slots: Vec<PlrItemSlot>,
    /// `Player.dye[0..10]`，保留原记录与槽位。
    pub dye_slots: Vec<PlrItemSlot>,
    pub hair_style: i32,
    pub skin_variant: u8,
    pub colors: PlrColors,
}

/// 角色文件内 7 组 `RGB`（各 3 字节）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlrColors {
    pub hair: [u8; 3],
    pub skin: [u8; 3],
    pub eye: [u8; 3],
    pub shirt: [u8; 3],
    pub undershirt: [u8; 3],
    pub pants: [u8; 3],
    pub shoe: [u8; 3],
}

impl Default for PlrColors {
    fn default() -> Self {
        Self {
            hair: [151, 100, 69],
            skin: [255, 125, 90],
            eye: [105, 90, 75],
            shirt: [175, 165, 140],
            undershirt: [160, 180, 215],
            pants: [255, 230, 175],
            shoe: [160, 105, 60],
        }
    }
}

/// AES 密钥 / IV：`h3y_gUyZ` 的 UTF-16LE（16 字节）。
fn plr_key_iv() -> [u8; 16] {
    let mut out = [0u8; 16];
    for (i, c) in "h3y_gUyZ".chars().enumerate() {
        let code = c as u16;
        out[i * 2] = (code & 0xff) as u8;
        out[i * 2 + 1] = (code >> 8) as u8;
    }
    out
}

/// 解密 `.plr` 密文。长度须为 16 的倍数。
pub fn decrypt_plr(cipher: &[u8]) -> Result<Vec<u8>, PlrError> {
    if cipher.is_empty() || cipher.len() % 16 != 0 {
        return Err(PlrError::Truncated);
    }
    let key = plr_key_iv();
    let mut buf = cipher.to_vec();
    let dec = Aes128CbcDec::new_from_slices(&key, &key).map_err(|_| PlrError::Decrypt)?;
    let plain = dec
        .decrypt_padded_mut::<NoPadding>(&mut buf)
        .map_err(|_| PlrError::Decrypt)?;
    Ok(plain.to_vec())
}

struct Rd<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Rd<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self { b, i: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], PlrError> {
        let end = self.i.checked_add(n).ok_or(PlrError::Truncated)?;
        if end > self.b.len() {
            return Err(PlrError::Truncated);
        }
        let s = &self.b[self.i..end];
        self.i = end;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8, PlrError> {
        Ok(self.take(1)?[0])
    }

    fn i32(&mut self) -> Result<i32, PlrError> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u32(&mut self) -> Result<u32, PlrError> {
        Ok(self.i32()? as u32)
    }

    fn i64(&mut self) -> Result<i64, PlrError> {
        let b = self.take(8)?;
        Ok(i64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn u64(&mut self) -> Result<u64, PlrError> {
        Ok(self.i64()? as u64)
    }

    /// .NET / Terraria 7-bit 长度前缀字符串。
    fn net_string(&mut self) -> Result<String, PlrError> {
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
                return Err(PlrError::BadString);
            }
        }
        let bytes = self.take(len)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| PlrError::BadString)
    }
}

fn read_rgb(r: &mut Rd<'_>) -> Result<[u8; 3], PlrError> {
    Ok([r.u8()?, r.u8()?, r.u8()?])
}

/// 从已解密明文解析选角摘要。
pub fn read_plr_summary(plain: &[u8]) -> Result<PlrSummary, PlrError> {
    Ok(read_plr_loadout(plain)?.summary)
}

/// 按原版 `Player.Deserialize` 的精确字段序列解析（不再靠数值启发式猜游标）。
pub fn read_plr_loadout(plain: &[u8]) -> Result<PlrLoadout, PlrError> {
    let mut r = Rd::new(plain);
    let version = r.i32()?;
    if version < 230 {
        return Err(PlrError::UnsupportedVersion(version));
    }
    let _magic = r.take(7)?;
    let _file_type = r.u8()?;
    let _revision = r.u32()?;
    let favorite = r.u64()? & 1 != 0;
    let name = r.net_string()?;
    let difficulty = r.u8()?;
    let playtime_ticks = r.i64()?;
    let hair_style = r.i32()?;
    let hair_dye = r.u8()?;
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
    let skin_variant = if version >= 107 {
        r.u8()?
    } else if r.u8()? != 0 {
        0
    } else {
        1
    };
    let life = r.i32()?;
    let max_life = r.i32()?;
    let mana = r.i32()?;
    let max_mana = r.i32()?;
    if version >= 125 {
        r.u8()?; // extraAccessory
    }
    if version >= 229 {
        r.u8()?; // unlockedBiomeTorches
        r.u8()?; // usingBiomeTorches
    }
    if version >= 256 {
        r.u8()?; // ateArtisanBread
    }
    if version >= 324 {
        r.u8()?;
    }
    if version >= 260 {
        for _ in 0..6 {
            r.u8()?;
        }
    }
    if version >= 182 {
        r.u8()?; // downedDD2
    }
    if version >= 128 {
        r.i32()?; // taxMoney
    }
    if version >= 254 {
        r.i32()?; // deaths PVE
        r.i32()?; // deaths PVP
    }
    let colors = PlrColors {
        hair: read_rgb(&mut r)?,
        skin: read_rgb(&mut r)?,
        eye: read_rgb(&mut r)?,
        shirt: read_rgb(&mut r)?,
        undershirt: read_rgb(&mut r)?,
        pants: read_rgb(&mut r)?,
        shoe: read_rgb(&mut r)?,
    };
    let mut armor_slots = Vec::with_capacity(20);
    for _ in 0..20 {
        let net_id = r.i32()?;
        let prefix = r.u8()?;
        let favorite = if version >= 322 { r.u8()? != 0 } else { false };
        armor_slots.push(PlrItemSlot {
            net_id,
            stack: i32::from(net_id > 0),
            prefix,
            favorite,
        });
    }
    let mut dye_slots = Vec::with_capacity(10);
    for _ in 0..10 {
        let net_id = r.i32()?;
        let prefix = r.u8()?;
        let favorite = if version >= 124 { r.u8()? != 0 } else { false };
        dye_slots.push(PlrItemSlot {
            net_id,
            stack: i32::from(net_id > 0),
            prefix,
            favorite,
        });
    }
    // 主背包固定 58 格，保留槽序（含空格）。
    let mut inventory = Vec::with_capacity(58);
    for _ in 0..58 {
        let net_id = r.i32()?;
        let stack = r.i32()?;
        let prefix = r.u8()?;
        let favorite = if version >= 322 {
            r.u8()? != 0
        } else {
            false
        };
        inventory.push(PlrItemSlot {
            net_id,
            stack: if net_id > 0 { stack.max(1) } else { 0 },
            prefix,
            favorite,
        });
    }
    let summary = PlrSummary {
        name,
        difficulty,
        playtime_ticks,
        life: life.max(0),
        max_life: max_life.max(1),
        mana: mana.max(0),
        max_mana: max_mana.max(0),
        favorite,
    };
    Ok(PlrLoadout {
        summary,
        inventory,
        armor_slots,
        dye_slots,
        hair_style,
        skin_variant,
        colors,
    })
}

/// 读磁盘 `.plr` 并解析摘要。
pub fn load_plr_summary(path: &std::path::Path) -> Result<PlrSummary, PlrError> {
    Ok(load_plr_loadout(path)?.summary)
}

/// 读磁盘 `.plr` 并解析摘要 + 主背包。
pub fn load_plr_loadout(path: &std::path::Path) -> Result<PlrLoadout, PlrError> {
    let cipher = std::fs::read(path).map_err(|_| PlrError::Truncated)?;
    let plain = decrypt_plr(&cipher)?;
    read_plr_loadout(&plain)
}

struct PlrOffsets {
    favorite: Option<(usize, usize)>,
    name: (usize, usize),
    playtime: (usize, usize),
    stats: (usize, usize),
    colors: (usize, usize),
    armor_start: usize,
    dye_start: usize,
    inventory_start: usize,
    tail: usize,
}

fn scan_plr_offsets(plain: &[u8]) -> Result<PlrOffsets, PlrError> {
    let mut r = Rd::new(plain);
    let version = r.i32()?;
    if version < 230 {
        return Err(PlrError::UnsupportedVersion(version));
    }
    let favorite = if version >= 135 {
        let start = r.i;
        r.take(7)?;
        r.u8()?;
        r.u32()?;
        let fstart = r.i;
        r.u64()?;
        fstart == r.i.saturating_sub(8) && fstart == 16;
        Some((16usize, 24usize))
    } else {
        None
    };
    let _ = favorite;
    let name_start = r.i;
    r.net_string()?;
    let name = (name_start, r.i);
    r.u8()?;
    let play_start = r.i;
    r.i64()?;
    let playtime = (play_start, r.i);
    r.i32()?;
    r.u8()?;
    if version >= 283 {
        r.u8()?;
    }
    if version >= 124 {
        r.u8()?;
        r.u8()?;
    }
    if version >= 119 {
        r.u8()?;
    }
    if version >= 107 {
        r.u8()?;
    } else {
        r.u8()?;
    }
    let stats_start = r.i;
    r.i32()?;
    r.i32()?;
    r.i32()?;
    r.i32()?;
    let stats = (stats_start, r.i);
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
        for _ in 0..6 {
            r.u8()?;
        }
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
    let colors_start = r.i;
    r.take(21)?;
    let colors = (colors_start, r.i);
    let armor_start = r.i;
    for _ in 0..20 {
        r.i32()?;
        r.u8()?;
        if version >= 322 {
            r.u8()?;
        }
    }
    let dye_start = r.i;
    for _ in 0..10 {
        r.i32()?;
        r.u8()?;
        if version >= 124 {
            r.u8()?;
        }
    }
    let inventory_start = r.i;
    for _ in 0..58 {
        r.i32()?;
        r.i32()?;
        r.u8()?;
        if version >= 322 {
            r.u8()?;
        }
    }
    Ok(PlrOffsets {
        favorite: if version >= 135 { Some((16, 24)) } else { None },
        name,
        playtime,
        stats,
        colors,
        armor_start,
        dye_start,
        inventory_start,
        tail: r.i,
    })
}

fn net_string_bytes(s: &str, out: &mut Vec<u8>) {
    let bytes = s.as_bytes();
    let mut n = bytes.len();
    loop {
        let mut b = (n & 0x7f) as u8;
        n >>= 7;
        if n != 0 {
            b |= 0x80;
        }
        out.push(b);
        if n == 0 {
            break;
        }
    }
    out.extend_from_slice(bytes);
}

fn apply_range(out: &mut Vec<u8>, start: usize, end: usize, bytes: &[u8]) -> Result<(), PlrError> {
    if end > out.len() || start > end {
        return Err(PlrError::Truncated);
    }
    out.splice(start..end, bytes.iter().copied());
    Ok(())
}

/// 在保留未知前缀/尾段的前提下，按已解析字段重编码 `.plr` 明文。
pub fn write_plr_loadout_plain(
    plain: &[u8],
    loadout: &PlrLoadout,
    favorite: OptionalFavorite,
) -> Result<Vec<u8>, PlrError> {
    let ver = i32::from_le_bytes(
        plain
            .get(0..4)
            .ok_or(PlrError::Truncated)?
            .try_into()
            .unwrap(),
    );
    let off = scan_plr_offsets(plain)?;
    let mut out = plain.to_vec();
    let mut edits: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    if let (Some((s, e)), OptionalFavorite::Set(fav)) = (off.favorite, favorite) {
        edits.push((s, e, (u64::from(fav)).to_le_bytes().to_vec()));
    }
    let mut nb = Vec::new();
    net_string_bytes(&loadout.summary.name, &mut nb);
    edits.push((off.name.0, off.name.1, nb));
    edits.push((
        off.playtime.0,
        off.playtime.1,
        loadout.summary.playtime_ticks.to_le_bytes().to_vec(),
    ));
    let mut stats = Vec::with_capacity(16);
    stats.extend_from_slice(&loadout.summary.life.max(0).to_le_bytes());
    stats.extend_from_slice(&loadout.summary.max_life.max(1).to_le_bytes());
    stats.extend_from_slice(&loadout.summary.mana.max(0).to_le_bytes());
    stats.extend_from_slice(&loadout.summary.max_mana.max(0).to_le_bytes());
    edits.push((off.stats.0, off.stats.1, stats));
    let mut colors = Vec::with_capacity(21);
    for c in [
        loadout.colors.hair,
        loadout.colors.skin,
        loadout.colors.eye,
        loadout.colors.shirt,
        loadout.colors.undershirt,
        loadout.colors.pants,
        loadout.colors.shoe,
    ] {
        colors.extend_from_slice(&c);
    }
    edits.push((off.colors.0, off.colors.1, colors));
    if !loadout.armor_slots.is_empty() {
        let mut armor = Vec::with_capacity(20 * 6);
        for i in 0..20 {
            let slot = loadout.armor_slots.get(i).copied().unwrap_or(PlrItemSlot {
                net_id: 0,
                stack: 0,
                prefix: 0,
                favorite: false,
            });
            armor.extend_from_slice(&slot.net_id.to_le_bytes());
            armor.push(slot.prefix);
            if ver >= 322 {
                armor.push(u8::from(slot.favorite));
            }
        }
        let len = if ver >= 322 { 20 * 6 } else { 20 * 5 };
        edits.push((off.armor_start, off.armor_start + len, armor));
    }
    if !loadout.dye_slots.is_empty() {
        let mut dye = Vec::with_capacity(10 * 6);
        for i in 0..10 {
            let slot = loadout.dye_slots.get(i).copied().unwrap_or(PlrItemSlot {
                net_id: 0,
                stack: 0,
                prefix: 0,
                favorite: false,
            });
            dye.extend_from_slice(&slot.net_id.to_le_bytes());
            dye.push(slot.prefix);
            if ver >= 124 {
                dye.push(u8::from(slot.favorite));
            }
        }
        let len = if ver >= 124 { 10 * 6 } else { 10 * 5 };
        edits.push((off.dye_start, off.dye_start + len, dye));
    }
    let stride = if ver >= 322 { 10 } else { 9 };
    let mut inv = Vec::with_capacity(58 * stride);
    for i in 0..58 {
        let slot = loadout.inventory.get(i).copied().unwrap_or(PlrItemSlot {
            net_id: 0,
            stack: 0,
            prefix: 0,
            favorite: false,
        });
        let fav = if ver >= 322 {
            u8::from(slot.favorite)
        } else {
            0
        };
        inv.extend_from_slice(&slot.net_id.to_le_bytes());
        let stack = if slot.net_id > 0 { slot.stack.max(1) } else { 0 };
        inv.extend_from_slice(&stack.to_le_bytes());
        inv.push(slot.prefix);
        if ver >= 322 {
            inv.push(fav);
        }
    }
    edits.push((
        off.inventory_start,
        off.inventory_start + 58 * stride,
        inv,
    ));
    edits.sort_by(|a, b| b.0.cmp(&a.0));
    for (start, end, bytes) in edits {
        let _ = apply_range(&mut out, start, end, &bytes)?;
    }
    Ok(out)
}

/// 收藏位修改策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionalFavorite {
    /// 保留原值。
    Keep,
    /// 写入指定值。
    Set(bool),
}

impl From<Option<bool>> for OptionalFavorite {
    fn from(v: Option<bool>) -> Self {
        match v {
            Some(b) => Self::Set(b),
            None => Self::Keep,
        }
    }
}

/// 用同密钥/IV 重新加密 `.plr` 明文（CBC + 零填充到 16 字节块）。
pub fn encrypt_plr(plain: &[u8]) -> Result<Vec<u8>, PlrError> {
    if plain.is_empty() {
        return Err(PlrError::Truncated);
    }
    let key = plr_key_iv();
    let mut buf = plain.to_vec();
    let rem = buf.len() % 16;
    if rem != 0 {
        buf.resize(buf.len() + (16 - rem), 0);
    }
    let len = buf.len();
    let enc = Aes128CbcEnc::new_from_slices(&key, &key).map_err(|_| PlrError::Decrypt)?;
    let out = enc
        .encrypt_padded_mut::<NoPadding>(&mut buf, len)
        .map_err(|_| PlrError::Decrypt)?;
    Ok(out.to_vec())
}

fn atomic_write(path: &std::path::Path, bytes: &[u8]) -> Result<(), PlrError> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| PlrError::Io("存档路径缺少父目录".into()))?;
    std::fs::create_dir_all(parent).map_err(|e| PlrError::Io(e.to_string()))?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("player.plr");
    let tmp = parent.join(format!(".{name}.{}.tmp", std::process::id()));
    let old = parent.join(format!(".{name}.{}.old", std::process::id()));
    std::fs::write(&tmp, bytes).map_err(|e| PlrError::Io(e.to_string()))?;
    if path.exists() {
        let bak = path.with_extension("plr.bak");
        std::fs::copy(path, &bak).map_err(|e| PlrError::Io(e.to_string()))?;
        std::fs::rename(path, &old).map_err(|e| PlrError::Io(e.to_string()))?;
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        if old.exists() {
            let _ = std::fs::rename(&old, path);
        }
        return Err(PlrError::Io(e.to_string()));
    }
    let _ = std::fs::remove_file(&old);
    Ok(())
}

/// 生成待提交 `.plr` 字节但不落盘，供多文件保存事务统一暂存与提交。
pub fn encode_plr_loadout(
    path: &std::path::Path,
    loadout: &PlrLoadout,
    favorite: OptionalFavorite,
) -> Result<Vec<u8>, PlrError> {
    let cipher = std::fs::read(path).map_err(|e| PlrError::Io(e.to_string()))?;
    let plain = decrypt_plr(&cipher)?;
    let updated = write_plr_loadout_plain(&plain, loadout, favorite)?;
    encrypt_plr(&updated)
}

/// 读磁盘 `.plr`，改已支持字段后原子写回；未知尾段原样保留。
pub fn save_plr_loadout(
    path: &std::path::Path,
    loadout: &PlrLoadout,
    favorite: OptionalFavorite,
) -> Result<(), PlrError> {
    let enc = encode_plr_loadout(path, loadout, favorite)?;
    atomic_write(path, &enc)
}

/// 只改收藏位，保留其他字段。
pub fn save_plr_favorite(path: &std::path::Path, favorite: bool) -> Result<(), PlrError> {
    let loadout = load_plr_loadout(path)?;
    save_plr_loadout(path, &loadout, OptionalFavorite::Set(favorite))
}

/// 新建角色的完整 v326 明文（全部字段使用原版创建的默认值，未知项写零）。
pub fn new_plr_plain(loadout: &PlrLoadout, favorite: bool) -> Result<Vec<u8>, PlrError> {
    const VERSION: i32 = WORLD_VERSION_1_4_5_8 as i32;
    let mut b = Vec::with_capacity(4096);
    let mut w_i32 = |v: i32, b: &mut Vec<u8>| b.extend_from_slice(&v.to_le_bytes());
    let mut w_i16 = |v: i16, b: &mut Vec<u8>| b.extend_from_slice(&v.to_le_bytes());
    let mut w_i64 = |v: i64, b: &mut Vec<u8>| b.extend_from_slice(&v.to_le_bytes());
    let mut w_u8 = |v: u8, b: &mut Vec<u8>| b.push(v);
    let mut w_f32 = |v: f32, b: &mut Vec<u8>| b.extend_from_slice(&v.to_le_bytes());
    let mut w_bool = |v: bool, b: &mut Vec<u8>| b.push(u8::from(v));
    let w_item_slot = |b: &mut Vec<u8>| {
        w_i32(0, b);
        w_u8(0, b);
    };
    let w_inv_slot = |net_id: i32, stack: i32, prefix: u8, fav: bool, b: &mut Vec<u8>| {
        w_i32(net_id, b);
        w_i32(stack, b);
        w_u8(prefix, b);
        w_bool(fav, b);
    };

    w_i32(VERSION, &mut b);
    b.extend_from_slice(b"relogic");
    w_u8(3, &mut b); // Player
    w_i32(0, &mut b);
    w_i64(i64::from(favorite), &mut b);
    net_string_bytes(&loadout.summary.name, &mut b);
    w_u8(loadout.summary.difficulty.min(3), &mut b);
    w_i64(loadout.summary.playtime_ticks.max(0), &mut b);
    w_i32(loadout.hair_style.max(0).min(228), &mut b);
    w_u8(0, &mut b); // hair dye
    w_u8(0, &mut b); // team
    w_i16(0, &mut b); // hide visible accessory
    w_u8(0, &mut b); // hide misc
    w_u8(loadout.skin_variant.min(11), &mut b);
    w_i32(loadout.summary.life.max(0), &mut b);
    w_i32(loadout.summary.max_life.max(1), &mut b);
    w_i32(loadout.summary.mana.max(0), &mut b);
    w_i32(loadout.summary.max_mana.max(0), &mut b);
    w_bool(false, &mut b); // extra accessory
    w_bool(false, &mut b); // unlocked biome torches
    w_bool(false, &mut b); // using biome torches
    w_bool(false, &mut b); // artisan bread
    w_u8(0, &mut b); // v324
    for _ in 0..6 {
        w_bool(false, &mut b);
    }
    w_bool(false, &mut b); // downed DD2
    w_i32(0, &mut b); // tax
    w_i32(0, &mut b);
    w_i32(0, &mut b);
    for c in [
        loadout.colors.hair,
        loadout.colors.skin,
        loadout.colors.eye,
        loadout.colors.shirt,
        loadout.colors.undershirt,
        loadout.colors.pants,
        loadout.colors.shoe,
    ] {
        b.extend_from_slice(&c);
    }
    let empty_slot = PlrItemSlot { net_id: 0, stack: 0, prefix: 0, favorite: false };
    for i in 0..20 {
        let s = loadout.armor_slots.get(i).copied().unwrap_or(empty_slot);
        let net = if s.net_id > 0 { s.net_id } else { 0 };
        w_i32(net, &mut b);
        w_u8(if net > 0 { s.prefix } else { 0 }, &mut b);
        w_bool(net > 0 && s.favorite, &mut b);
    }
    for i in 0..10 {
        let s = loadout.dye_slots.get(i).copied().unwrap_or(empty_slot);
        let net = if s.net_id > 0 { s.net_id } else { 0 };
        w_i32(net, &mut b);
        w_u8(if net > 0 { s.prefix } else { 0 }, &mut b);
        w_bool(net > 0 && s.favorite, &mut b);
    }
    for i in 0..58 {
        let s = loadout.inventory.get(i).copied();
        match s {
            Some(s) if s.net_id > 0 => {
                w_inv_slot(s.net_id, s.stack.max(1), s.prefix, s.favorite, &mut b)
            }
            _ => w_inv_slot(0, 0, 0, false, &mut b),
        }
    }
    // 10 misc equipment slots (pet/light pet/minecart/mount/hook × item + dye)
    for _ in 0..10 {
        w_item_slot(&mut b);
    }
    // piggy bank / safe / defenders forge: 40 item slots each
    for _ in 0..120 {
        w_i32(0, &mut b);
        w_i32(0, &mut b);
        w_u8(0, &mut b);
    }
    // void vault: 40 inventory slots + has vault flag
    for _ in 0..40 {
        w_inv_slot(0, 0, 0, false, &mut b);
    }
    w_bool(false, &mut b);
    // 44 buffs
    for _ in 0..44 {
        w_i32(0, &mut b);
        w_i32(0, &mut b);
    }
    w_i32(-1, &mut b); // no spawn points
    w_bool(false, &mut b); // hotbar locked
    for _ in 0..13 {
        w_bool(false, &mut b);
    }
    w_i32(0, &mut b); // angler quests
    for v in [-1, -1, -1, -1, 1, 1, 1, 1, 0, 0, 0, 0] {
        w_i32(v, &mut b);
    }
    w_i32(1, &mut b); // always show wires
    w_i32(0, &mut b); // actuators visibility
    w_i32(1, &mut b); // tile replacement
    w_i32(1, &mut b); // biome torches
    w_i32(0, &mut b); // bartender
    w_bool(false, &mut b); // time to respawn
    let unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as i128)
        .unwrap_or(0);
    let ticks = 621_355_968_000_000_000i128 + unix / 100;
    w_i64(ticks.min(i64::MAX as i128) as i64, &mut b);
    w_i32(0, &mut b); // golfer score
    w_bool(false, &mut b); // v282
    w_i32(0, &mut b); // researched count
    w_u8(0, &mut b); // temp items
    // v220 builder/journey settings
    w_bool(true, &mut b);
    w_i16(5, &mut b);
    w_bool(false, &mut b);
    w_bool(true, &mut b);
    w_i16(11, &mut b);
    w_bool(true, &mut b);
    w_bool(true, &mut b);
    w_i16(14, &mut b);
    w_f32(0.5, &mut b);
    w_bool(false, &mut b);
    w_u8(0, &mut b); // super cart
    w_i32(0, &mut b); // selected loadout
    for _ in 0..3 {
        for _ in 0..30 {
            w_item_slot(&mut b);
        }
        for _ in 0..10 {
            w_bool(false, &mut b);
        }
    }
    w_u8(0, &mut b); // voice
    w_f32(0.0, &mut b);
    w_i32(0, &mut b); // refunds
    w_i32(0, &mut b); // one time dialogues
    Ok(b)
}

/// 新建角色并写入 `.plr`（加密 + 原子替换）；目标已存在时拒绝覆盖。
pub fn create_plr_file(
    path: &std::path::Path,
    loadout: &PlrLoadout,
    favorite: bool,
) -> Result<(), PlrError> {
    if path.exists() {
        return Err(PlrError::Io("角色文件已存在".into()));
    }
    let plain = new_plr_plain(loadout, favorite)?;
    // 自校验：新文件必须能被同一个解析器读回。
    let parsed = read_plr_loadout(&plain)?;
    if parsed.summary.name != loadout.summary.name {
        return Err(PlrError::BadString);
    }
    let enc = encrypt_plr(&plain)?;
    atomic_write(path, &enc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "specialized:install-user-profile"]
    fn decrypts_user_plr_when_present() {
        if std::env::var("TR_FORCE_MISSING_INSTALL_SAMPLE").as_deref() == Ok("1") {
            panic!("environment blocked: required user sample missing (forced by TR_FORCE_MISSING_INSTALL_SAMPLE)");
        }
        let Ok(home) = std::env::var("USERPROFILE") else {
            panic!("environment blocked: specialized install-user-profile requires a user profile with Terraria saves");
        };
        let dir = std::path::PathBuf::from(home)
            .join("Documents")
            .join("My Games")
            .join("Terraria")
            .join("Players");
        let rd = std::fs::read_dir(&dir)
            .unwrap_or_else(|error| panic!("environment blocked: required user sample dir unreadable {} ({error})", dir.display()));
        let Some(path) = rd
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().and_then(|s| s.to_str()) == Some("plr"))
        else {
            panic!("environment blocked: required user .plr sample missing in {}", dir.display());
        };
        let load = load_plr_loadout(&path).expect("应能解析本机 .plr");
        assert!(!load.summary.name.is_empty());
        assert!(load.summary.max_life >= 100);
        assert!(
            load.inventory.len() >= 40,
            "主背包槽过少：{}",
            load.inventory.len()
        );
        let filled = load
            .inventory
            .iter()
            .filter(|s| s.net_id != 0)
            .collect::<Vec<_>>();
        assert!(!filled.is_empty(), "主背包应有物品");
        eprintln!(
            "{} {}生命 背包{}格 非空{} {}",
            load.summary.name,
            load.summary.max_life,
            load.inventory.len(),
            filled.len(),
            load.summary.playtime_hms()
        );
        for (i, s) in filled.iter().take(8).enumerate() {
            eprintln!("  [{i}] id={} x{}", s.net_id, s.stack);
        }
    }
}

#[cfg(test)]
mod write_tests {
    use super::*;

    fn sample() -> PlrLoadout {
        let mut inv = vec![PlrItemSlot { net_id: 0, stack: 0, prefix: 0, favorite: false }; 58];
        inv[0] = PlrItemSlot { net_id: 12, stack: 1, prefix: 0, favorite: false };
        inv[1] = PlrItemSlot { net_id: 14, stack: 25, prefix: 0, favorite: false };
        PlrLoadout {
            summary: PlrSummary {
                name: "Tester".into(), difficulty: 1, playtime_ticks: 123456789,
                life: 120, max_life: 200, mana: 40, max_mana: 60, favorite: false,
            },
            inventory: inv,
            armor_slots: vec![PlrItemSlot { net_id: 0, stack: 0, prefix: 0, favorite: false }; 20],
            dye_slots: vec![PlrItemSlot { net_id: 0, stack: 0, prefix: 0, favorite: false }; 10],
            hair_style: 7,
            skin_variant: 2,
            colors: PlrColors::default(),
        }
    }

    #[test]
    fn create_encrypt_save_reload_and_preserve_tail() {
        let plain = new_plr_plain(&sample(), true).unwrap();
        assert_eq!(&plain[4..11], b"relogic");
        let parsed = read_plr_loadout(&plain).unwrap();
        assert_eq!(parsed.summary.name, "Tester");
        assert_eq!(parsed.inventory[1].net_id, 14);
        assert_eq!(parsed.summary.max_life, 200);

        // 修改已支持字段并写回，未知尾部逐字节保留。
        let mut tail_probe = plain.clone();
        tail_probe.extend_from_slice(b"UNKNOWN_TAIL_BYTES");
        let mut modl = sample();
        modl.summary.name = "Renamed".into();
        modl.summary.life = 150;
        modl.inventory[0] = PlrItemSlot { net_id: 22, stack: 1, prefix: 3, favorite: true };
        modl.armor_slots[0] = PlrItemSlot { net_id: 90, stack: 1, prefix: 2, favorite: true };
        modl.armor_slots[3] = PlrItemSlot { net_id: 285, stack: 1, prefix: 4, favorite: false };
        modl.dye_slots[2] = PlrItemSlot { net_id: 1052, stack: 1, prefix: 0, favorite: true };
        let out = write_plr_loadout_plain(&tail_probe, &modl, OptionalFavorite::Set(false)).unwrap();
        let p2 = read_plr_loadout(&out).unwrap();
        assert_eq!(p2.summary.name, "Renamed");
        assert_eq!(p2.summary.life, 150);
        assert_eq!(p2.inventory[0], modl.inventory[0]);
        assert_eq!(p2.armor_slots[0], modl.armor_slots[0]);
        assert_eq!(p2.armor_slots[3], modl.armor_slots[3]);
        assert_eq!(p2.dye_slots[2], modl.dye_slots[2]);
        assert_eq!(&out[out.len() - 18..], b"UNKNOWN_TAIL_BYTES");

        let dir = std::env::temp_dir().join(format!("tr-plr-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Tester.plr");
        let _ = std::fs::remove_file(&path);
        create_plr_file(&path, &sample(), false).unwrap();
        let cipher = std::fs::read(&path).unwrap();
        assert_ne!(&cipher[..4], b"\x1a\0\0\0");
        let loaded = load_plr_loadout(&path).unwrap();
        assert_eq!(loaded.summary.name, "Tester");
        save_plr_favorite(&path, true).unwrap();
        let c2 = std::fs::read(&path).unwrap();
        let plain2 = decrypt_plr(&c2).unwrap();
        assert_eq!(u64::from_le_bytes(plain2[16..24].try_into().unwrap()), 1);
        assert_eq!(load_plr_loadout(&path).unwrap().summary.name, "Tester");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    #[ignore = "specialized:install-user-profile"]
    fn real_plr_roundtrip_when_present() {
        if std::env::var("TR_FORCE_MISSING_INSTALL_SAMPLE").as_deref() == Ok("1") {
            panic!("environment blocked: required user sample missing (forced by TR_FORCE_MISSING_INSTALL_SAMPLE)");
        }
        let Some(home) = std::env::var_os("USERPROFILE") else {
            panic!("environment blocked: specialized install-user-profile requires a user profile with Terraria saves");
        };
        let dir = std::path::PathBuf::from(home).join("Documents").join("My Games").join("Terraria").join("Players");
        let rd = std::fs::read_dir(&dir)
            .unwrap_or_else(|error| panic!("environment blocked: required user sample dir unreadable {} ({error})", dir.display()));
        let Some(src) = rd.filter_map(|e| e.ok()).map(|e| e.path()).find(|p| p.extension().and_then(|s| s.to_str()) == Some("plr")) else {
            panic!("environment blocked: required user .plr sample missing in {}", dir.display());
        };
        let tmpdir = std::env::temp_dir().join(format!("tr-plr-test-real-{}", std::process::id()));
        std::fs::create_dir_all(&tmpdir).unwrap();
        let path = tmpdir.join("real.plr");
        let _ = std::fs::remove_file(&path);
        std::fs::copy(&src, &path).unwrap();
        let before_cipher = std::fs::read(&path).unwrap();
        let before_plain = decrypt_plr(&before_cipher).unwrap();
        let mut loaded = load_plr_loadout(&path).unwrap();
        let orig_name = loaded.summary.name.clone();
        save_plr_loadout(&path, &loaded, OptionalFavorite::Set(true)).unwrap();
        let c1 = std::fs::read(&path).unwrap();
        let p1 = decrypt_plr(&c1).unwrap();
        let r1 = read_plr_loadout(&p1).unwrap();
        assert_eq!(r1.summary.name, orig_name);
        assert_eq!(r1.summary.max_life, loaded.summary.max_life);
        assert_eq!(u64::from_le_bytes(p1[16..24].try_into().unwrap()), 1);
        loaded.summary.playtime_ticks += 1;
        save_plr_loadout(&path, &loaded, OptionalFavorite::Keep).unwrap();
        let p2 = decrypt_plr(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(read_plr_loadout(&p2).unwrap().summary.playtime_ticks, loaded.summary.playtime_ticks);
        assert_eq!(u64::from_le_bytes(p2[16..24].try_into().unwrap()), 1);
        assert_eq!(p2.len(), before_plain.len());
        let _ = std::fs::remove_file(&path);
    }
}
