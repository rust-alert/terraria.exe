//! `.plr` 只读：解密后取选角摘要与主背包。
//!
//! 加密：AES-128-CBC，密钥与 IV 均为 UTF-16LE `"h3y_gUyZ"`（公开事实）。
//! 物品槽布局（1.4+）：`netID(i32) + stack(i32) + prefix(u8) + favorited(u8)` = 10 字节。

use aes::Aes128;
use cbc::cipher::{BlockDecryptMut, KeyIvInit, block_padding::NoPadding};

type Aes128CbcDec = cbc::Decryptor<Aes128>;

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
}

impl std::fmt::Display for PlrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Truncated => write!(f, "角色存档过短"),
            Self::Decrypt => write!(f, "角色存档解密失败"),
            Self::UnsupportedVersion(v) => write!(f, "不支持的角色存档版本 {v}"),
            Self::BadString => write!(f, "角色名不是合法字符串"),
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
}

/// 选角进游戏用的负载：摘要 + 主背包（通常 50~60 槽）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlrLoadout {
    pub summary: PlrSummary,
    pub inventory: Vec<PlrItemSlot>,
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

const ITEM_STRIDE: usize = 10;

fn slot_ok(nid: i32, stack: i32, pref: u8, fav: u8) -> bool {
    if nid == 0 && stack == 0 {
        return fav <= 1;
    }
    nid > 0 && nid < 5500 && stack > 0 && stack <= 9999 && pref < 85 && fav <= 1
}

fn read_slot(plain: &[u8], at: usize) -> Option<PlrItemSlot> {
    if at + ITEM_STRIDE > plain.len() {
        return None;
    }
    let nid = i32::from_le_bytes(plain[at..at + 4].try_into().ok()?);
    let stack = i32::from_le_bytes(plain[at + 4..at + 8].try_into().ok()?);
    let pref = plain[at + 8];
    let fav = plain[at + 9];
    if !slot_ok(nid, stack, pref, fav) {
        return None;
    }
    Some(PlrItemSlot {
        net_id: nid,
        stack,
        prefix: pref,
    })
}

/// 在生命四元组之后扫描最长合法物品槽串（主背包）。
fn find_inventory(plain: &[u8], after_vitals: usize) -> Vec<PlrItemSlot> {
    let mut best_off = after_vitals;
    let mut best_n = 0usize;
    let end = plain.len().saturating_sub(ITEM_STRIDE * 20);
    for off in after_vitals..=end {
        let mut n = 0usize;
        let mut i = off;
        while let Some(_) = read_slot(plain, i) {
            n += 1;
            i += ITEM_STRIDE;
            if n >= 60 {
                break;
            }
        }
        if n > best_n {
            best_n = n;
            best_off = off;
        }
    }
    let mut out = Vec::with_capacity(best_n);
    let mut i = best_off;
    for _ in 0..best_n {
        if let Some(slot) = read_slot(plain, i) {
            out.push(slot);
        }
        i += ITEM_STRIDE;
    }
    out
}

fn find_vitals(bytes: &[u8]) -> Option<(usize, i32, i32, i32, i32)> {
    if bytes.len() < 16 {
        return None;
    }
    let limit = bytes.len().min(64);
    for off in 0..=limit.saturating_sub(16) {
        let life = i32::from_le_bytes(bytes[off..off + 4].try_into().ok()?);
        let max_life = i32::from_le_bytes(bytes[off + 4..off + 8].try_into().ok()?);
        let mana = i32::from_le_bytes(bytes[off + 8..off + 12].try_into().ok()?);
        let max_mana = i32::from_le_bytes(bytes[off + 12..off + 16].try_into().ok()?);
        if (100..=600).contains(&max_life)
            && (20..=400).contains(&max_mana)
            && (1..=max_life).contains(&life)
            && (0..=max_mana).contains(&mana)
        {
            return Some((off, life, max_life, mana, max_mana));
        }
    }
    None
}

/// 从已解密明文解析选角摘要。
pub fn read_plr_summary(plain: &[u8]) -> Result<PlrSummary, PlrError> {
    Ok(read_plr_loadout(plain)?.summary)
}

/// 从已解密明文解析摘要 + 主背包。
pub fn read_plr_loadout(plain: &[u8]) -> Result<PlrLoadout, PlrError> {
    let mut r = Rd::new(plain);
    let version = r.i32()?;
    if version < 230 {
        return Err(PlrError::UnsupportedVersion(version));
    }
    let _magic = r.take(7)?;
    let _file_type = r.u8()?;
    let _revision = r.u32()?;
    let _favorite = r.u64()?;
    let name = r.net_string()?;
    let difficulty = r.u8()?;
    let playtime_ticks = r.i64()?;
    let _hair = r.i32()?;
    let _hair_dye = r.u8()?;
    let rest = &r.b[r.i..];
    let (vitals_rel, life, max_life, mana, max_mana) =
        find_vitals(rest).ok_or(PlrError::BadString)?;
    let vitals_abs = r.i + vitals_rel;
    let inventory = find_inventory(plain, vitals_abs + 16);
    Ok(PlrLoadout {
        summary: PlrSummary {
            name,
            difficulty,
            playtime_ticks,
            life,
            max_life,
            mana,
            max_mana,
        },
        inventory,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decrypts_user_plr_when_present() {
        let Ok(home) = std::env::var("USERPROFILE") else {
            return;
        };
        let dir = std::path::PathBuf::from(home)
            .join("Documents")
            .join("My Games")
            .join("Terraria")
            .join("Players");
        let Ok(rd) = std::fs::read_dir(&dir) else {
            return;
        };
        let Some(path) = rd
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().and_then(|s| s.to_str()) == Some("plr"))
        else {
            return;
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
