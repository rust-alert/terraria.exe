//! `.wld` 只读解析：文件头、世界属性前缀、tile 段。
//!
//! 支持桌面世界文件版本 `140` 起的文件头。世界属性前缀要求 `315`（1.4.5.0）及以上。
//! tile 段要求 `269`（1.4.4）及以上。属性段在猩红标记之后的击杀计数与清单尚未读取，
//! tile 段通过文件头里的分区偏移定位，不依赖把属性段读完。

use std::fmt;

use tr_types::{LiquidKind, SlopeKind};

/// 1.4.5.0 起的世界文件版本。
pub const WORLD_VERSION_1_4_5: u32 = 315;
/// 1.4.5.8 的世界文件版本。
pub const WORLD_VERSION_1_4_5_8: u32 = 326;

const MAGIC_DESKTOP: &[u8; 7] = b"relogic";
const MAGIC_ALT: &[u8; 7] = b"xindong";
const FILE_TYPE_WORLD: u8 = 2;

/// `.wld` 读取失败。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WldError {
    /// 字节不足。
    Truncated,
    /// 魔数不是已知世界容器。
    BadMagic,
    /// 文件类型不是世界。
    BadFileType(u8),
    /// 版本低于本解析器支持范围。
    UnsupportedVersion(u32),
    /// 字符串不是 UTF-8。
    BadString,
    /// 分区表缺失或偏移非法。
    BadSection,
    /// RLE 超出当前列。
    RleOverflow,
    /// 斜坡字节不在已知范围。
    BadSlope(u8),
}

impl fmt::Display for WldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "世界文件被截断"),
            Self::BadMagic => write!(f, "世界文件魔数无效"),
            Self::BadFileType(t) => write!(f, "不是世界文件（类型 {t}）"),
            Self::UnsupportedVersion(v) => write!(f, "不支持的世界版本 {v}"),
            Self::BadString => write!(f, "世界字符串不是 UTF-8"),
            Self::BadSection => write!(f, "世界分区表无效"),
            Self::RleOverflow => write!(f, "物块游程超出列高"),
            Self::BadSlope(v) => write!(f, "未知斜坡字节 {v}"),
        }
    }
}

impl std::error::Error for WldError {}

/// 文件头：版本、分区偏移、frame-important 位图。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WldFileHeader {
    /// 世界文件版本。
    pub version: u32,
    /// 7 字节容器魔数。
    pub magic: [u8; 7],
    /// 文件修订号。
    pub file_revision: u32,
    /// 收藏标记。
    pub favorite: bool,
    /// 各分区在文件中的字节偏移。
    pub section_pointers: Vec<i32>,
    /// 下标为物块类型，真表示该类型带 `frameX` / `frameY`。
    pub frame_important: Vec<bool>,
}

impl WldFileHeader {
    /// tile 段起始偏移。分区表第 2 项（下标 1）。
    pub fn tile_section_offset(&self) -> Result<usize, WldError> {
        let off = self
            .section_pointers
            .get(1)
            .copied()
            .ok_or(WldError::BadSection)?;
        if off < 0 {
            return Err(WldError::BadSection);
        }
        Ok(off as usize)
    }

    /// 箱子段起始偏移。分区表第 3 项（下标 2）。
    pub fn chest_section_offset(&self) -> Result<usize, WldError> {
        let off = self
            .section_pointers
            .get(2)
            .copied()
            .ok_or(WldError::BadSection)?;
        if off < 0 {
            return Err(WldError::BadSection);
        }
        Ok(off as usize)
    }

    /// NPC 段起始偏移。分区表第 5 项（下标 4）。
    pub fn npc_section_offset(&self) -> Result<usize, WldError> {
        let off = self
            .section_pointers
            .get(4)
            .copied()
            .ok_or(WldError::BadSection)?;
        if off < 0 {
            return Err(WldError::BadSection);
        }
        Ok(off as usize)
    }

    /// 告示牌段起始偏移。分区表第 4 项（下标 3）。
    pub fn sign_section_offset(&self) -> Result<usize, WldError> {
        let off = self
            .section_pointers
            .get(3)
            .copied()
            .ok_or(WldError::BadSection)?;
        if off < 0 {
            return Err(WldError::BadSection);
        }
        Ok(off as usize)
    }
}

/// 1.4.5 种子开关（属性前缀内）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WldSeedFlags {
    /// 醉酒世界。
    pub drunk: bool,
    /// For the Worthy。
    pub for_the_worthy: bool,
    /// 十周年。
    pub tenth_anniversary: bool,
    /// Don't Starve。
    pub dont_starve: bool,
    /// Not the Bees。
    pub not_the_bees: bool,
    /// Remix。
    pub remix: bool,
    /// 无陷阱。
    pub no_traps: bool,
    /// Zenith。
    pub zenith: bool,
    /// 空岛。
    pub skyblock: bool,
}

/// 世界属性前缀。猩红标记之后的字段本轮不读。
#[derive(Debug, Clone, PartialEq)]
pub struct WldProperties {
    /// 世界名。
    pub title: String,
    /// 种子文本。
    pub seed: String,
    /// 生成器版本号。
    pub world_gen_version: u64,
    /// 世界整数编号。
    pub world_id: i32,
    /// 左边界（像素）。
    pub left_world: i32,
    /// 右边界（像素）。
    pub right_world: i32,
    /// 上边界（像素）。
    pub top_world: i32,
    /// 下边界（像素）。
    pub bottom_world: i32,
    /// 格高（先写入的那个尺寸）。
    pub tiles_high: i32,
    /// 格宽。tile 段按宽为列、高为行展开。
    pub tiles_wide: i32,
    /// 游戏模式。
    pub game_mode: i32,
    /// 种子开关。
    pub seeds: WldSeedFlags,
    /// 创建时间（.NET `DateTime` ticks）。
    pub creation_ticks: i64,
    /// 出生列。
    pub spawn_x: i32,
    /// 出生行。
    pub spawn_y: i32,
    /// 地表层高。
    pub ground_level: f64,
    /// 岩石层高。
    pub rock_level: f64,
    /// 当前时刻（`Main.time`，约 `0..=54000`）。
    pub time: f64,
    /// 是否白天（`Main.dayTime`）。
    pub day_time: bool,
    /// 是否猩红（否则为腐化侧）。
    pub crimson: bool,
}

/// 从 `.wld` tile 段解出的一格。类型号是文件内编号，尚未映射到玩法 `BlockId`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WldCell {
    /// 前景类型。`None` 表示该格未激活。
    pub tile_type: Option<u16>,
    /// 帧 X。
    pub frame_x: i16,
    /// 帧 Y。
    pub frame_y: i16,
    /// 墙类型。`0` 表示无墙。
    pub wall: u16,
    /// 液量 `0..=255`。
    pub liquid_amount: u8,
    /// 液体种类。
    pub liquid_kind: LiquidKind,
    /// 斜坡。
    pub slope: SlopeKind,
    /// 半砖。
    pub half_block: bool,
    /// 红电线。
    pub wire_red: bool,
    /// 蓝电线。
    pub wire_blue: bool,
    /// 绿电线。
    pub wire_green: bool,
    /// 黄电线。
    pub wire_yellow: bool,
    /// 执行器。
    pub actuator: bool,
    /// 被执行器关闭。
    pub inactive: bool,
    /// 物块涂料。
    pub paint: u8,
    /// 墙涂料。
    pub wall_paint: u8,
}

impl Default for WldCell {
    fn default() -> Self {
        Self {
            tile_type: None,
            frame_x: 0,
            frame_y: 0,
            wall: 0,
            liquid_amount: 0,
            liquid_kind: LiquidKind::None,
            slope: SlopeKind::None,
            half_block: false,
            wire_red: false,
            wire_blue: false,
            wire_green: false,
            wire_yellow: false,
            actuator: false,
            inactive: false,
            paint: 0,
            wall_paint: 0,
        }
    }
}

struct Rd<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Rd<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self { b, i: 0 }
    }

    fn rest(&self) -> usize {
        self.b.len().saturating_sub(self.i)
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], WldError> {
        let end = self.i.checked_add(n).ok_or(WldError::Truncated)?;
        if end > self.b.len() {
            return Err(WldError::Truncated);
        }
        let s = &self.b[self.i..end];
        self.i = end;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8, WldError> {
        Ok(self.take(1)?[0])
    }

    fn bool(&mut self) -> Result<bool, WldError> {
        Ok(self.u8()? != 0)
    }

    fn u16(&mut self) -> Result<u16, WldError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn i16(&mut self) -> Result<i16, WldError> {
        Ok(self.u16()? as i16)
    }

    fn u32(&mut self) -> Result<u32, WldError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn i32(&mut self) -> Result<i32, WldError> {
        Ok(self.u32()? as i32)
    }

    fn u64(&mut self) -> Result<u64, WldError> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes(b.try_into().unwrap()))
    }

    fn i64(&mut self) -> Result<i64, WldError> {
        Ok(self.u64()? as i64)
    }

    fn f64(&mut self) -> Result<f64, WldError> {
        Ok(f64::from_le_bytes(self.u64()?.to_le_bytes()))
    }

    fn f32(&mut self) -> Result<f32, WldError> {
        Ok(f32::from_bits(self.u32()?))
    }

    fn net_i32(&mut self) -> Result<i32, WldError> {
        let mut value = 0i32;
        let mut shift = 0;
        loop {
            if shift > 28 {
                return Err(WldError::BadString);
            }
            let b = self.u8()?;
            value |= i32::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                return Ok(value);
            }
            shift += 7;
        }
    }

    fn net_string(&mut self) -> Result<String, WldError> {
        let n = self.net_i32()?;
        if n < 0 {
            return Err(WldError::BadString);
        }
        let bytes = self.take(n as usize)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| WldError::BadString)
    }
}

fn read_bit_flags(r: &mut Rd<'_>) -> Result<Vec<bool>, WldError> {
    let len = r.i16()?;
    if len < 0 {
        return Err(WldError::BadSection);
    }
    let mut out = vec![false; len as usize];
    let mut data = 0u8;
    let mut mask = 128u8;
    for flag in &mut out {
        if mask == 128 {
            data = r.u8()?;
            mask = 1;
        } else {
            mask <<= 1;
        }
 *flag = data & mask == mask;
    }
    Ok(out)
}

/// 读取文件头。返回头和已消费字节数。版本低于 `140` 拒绝。
pub fn read_file_header(bytes: &[u8]) -> Result<(WldFileHeader, usize), WldError> {
    let mut r = Rd::new(bytes);
    let version = r.u32()?;
    if version < 140 {
        return Err(WldError::UnsupportedVersion(version));
    }
    let magic_b = r.take(7)?;
    let mut magic = [0u8; 7];
    magic.copy_from_slice(magic_b);
    if &magic != MAGIC_DESKTOP && &magic != MAGIC_ALT {
        return Err(WldError::BadMagic);
    }
    let file_type = r.u8()?;
    if file_type != FILE_TYPE_WORLD {
        return Err(WldError::BadFileType(file_type));
    }
    let file_revision = r.u32()?;
    let flags = r.u64()?;
    let section_count = r.i16()?;
    if section_count < 2 {
        return Err(WldError::BadSection);
    }
    let mut section_pointers = Vec::with_capacity(section_count as usize);
    for _ in 0..section_count {
        section_pointers.push(r.i32()?);
    }
    let frame_important = read_bit_flags(&mut r)?;
    Ok((
        WldFileHeader {
            version,
            magic,
            file_revision,
            favorite: flags & 1 == 1,
            section_pointers,
            frame_important,
        },
        r.i,
    ))
}

/// 读取 1.4.5 世界属性前缀（到猩红标记为止）。
pub fn read_world_properties(
    bytes: &[u8],
    version: u32,
) -> Result<(WldProperties, usize), WldError> {
    if version < WORLD_VERSION_1_4_5 {
        return Err(WldError::UnsupportedVersion(version));
    }
    let mut r = Rd::new(bytes);
    let title = r.net_string()?;
    let seed = r.net_string()?;
    let world_gen_version = r.u64()?;
    let _guid = r.take(16)?;
    let world_id = r.i32()?;
    let left_world = r.i32()?;
    let right_world = r.i32()?;
    let top_world = r.i32()?;
    let bottom_world = r.i32()?;
    let tiles_high = r.i32()?;
    let tiles_wide = r.i32()?;
    let game_mode = r.i32()?;
    let seeds = WldSeedFlags {
        drunk: r.bool()?,
        for_the_worthy: r.bool()?,
        tenth_anniversary: r.bool()?,
        dont_starve: r.bool()?,
        not_the_bees: r.bool()?,
        remix: r.bool()?,
        no_traps: r.bool()?,
        zenith: r.bool()?,
        skyblock: r.bool()?,
    };
    let creation_ticks = r.i64()? & 0x3FFF_FFFF_FFFF_FFFF;
    let _last_played = r.i64()?;
    let _moon = r.u8()?;
    let mut skip_i32 = |n: usize, r: &mut Rd<'_>| -> Result<(), WldError> {
        for _ in 0..n {
            r.i32()?;
        }
        Ok(())
    };
    skip_i32(3, &mut r)?;
    skip_i32(4, &mut r)?;
    skip_i32(3, &mut r)?;
    skip_i32(4, &mut r)?;
    skip_i32(3, &mut r)?;
    let spawn_x = r.i32()?;
    let spawn_y = r.i32()?;
    let ground_level = r.f64()?;
    let rock_level = r.f64()?;
    let time = r.f64()?;
    let day_time = r.bool()?;
    let _moon_phase = r.i32()?;
    let _blood = r.bool()?;
    let _eclipse = r.bool()?;
    let _dungeon_x = r.i32()?;
    let _dungeon_y = r.i32()?;
    let crimson = r.bool()?;
    Ok((
        WldProperties {
            title,
            seed,
            world_gen_version,
            world_id,
            left_world,
            right_world,
            top_world,
            bottom_world,
            tiles_high,
            tiles_wide,
            game_mode,
            seeds,
            creation_ticks,
            spawn_x,
            spawn_y,
            ground_level,
            rock_level,
            time,
            day_time,
            crimson,
        },
        r.i,
    ))
}

/// 在已有属性段中定位 `time` 与 `day_time` 的字节偏移，供原地增补而不重写未知字段。
pub fn world_properties_time_offsets(bytes: &[u8], version: u32) -> Result<(usize, usize), WldError> {
    if version < WORLD_VERSION_1_4_5 {
        return Err(WldError::UnsupportedVersion(version));
    }
    let mut r = Rd::new(bytes);
    let _title = r.net_string()?;
    let _seed = r.net_string()?;
    let _world_gen_version = r.u64()?;
    let _guid = r.take(16)?;
    for _ in 0..8 {
        r.i32()?;
    }
    for _ in 0..9 {
        r.bool()?;
    }
    let _creation = r.i64()?;
    let _last_played = r.i64()?;
    let _moon = r.u8()?;
    for n in [3usize, 4, 3, 4, 3] {
        for _ in 0..n {
            r.i32()?;
        }
    }
    let _spawn_x = r.i32()?;
    let _spawn_y = r.i32()?;
    let _ground = r.f64()?;
    let _rock = r.f64()?;
    let time_off = r.i;
    let _time = r.f64()?;
    let day_off = r.i;
    let _day = r.bool()?;
    Ok((time_off, day_off))
}

/// 选世界列表用的轻量摘要（不读 tile 段）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WldSummary {
    /// 世界名。
    pub title: String,
    /// 游戏模式：0 经典，1 专家，2 大师，3 旅行。
    pub game_mode: i32,
    /// 格宽。
    pub tiles_wide: i32,
    /// 格高。
    pub tiles_high: i32,
    /// 创建时间（.NET `DateTime` ticks）。
    pub creation_ticks: i64,
    /// 是否猩红（否则腐化）。
    pub crimson: bool,
    /// 收藏标记。
    pub favorite: bool,
}

impl WldSummary {
    /// 游戏模式本地化键（`UI.Normal` / `Expert` / `Master` / `Creative`）。
    pub fn game_mode_locale_key(&self) -> Option<&'static str> {
        match self.game_mode {
            0 => Some("UI.Normal"),
            1 => Some("UI.Expert"),
            2 => Some("UI.Master"),
            3 => Some("UI.Creative"),
            _ => None,
        }
    }

    /// 英文回退模式名。
    pub fn game_mode_fallback(&self) -> &'static str {
        match self.game_mode {
            0 => "Classic",
            1 => "Expert",
            2 => "Master",
            3 => "Journey",
            _ => "Unknown",
        }
    }

    /// 世界尺寸档位键（`UI.WorldSizeSmall` 等）。
    pub fn size_locale_key(&self) -> &'static str {
        match self.tiles_wide {
            0..=5000 => "UI.WorldSizeSmall",
            5001..=7200 => "UI.WorldSizeMedium",
            _ => "UI.WorldSizeLarge",
        }
    }

    /// 尺寸英文回退（`Small` / `Medium` / `Large`）。
    pub fn size_fallback(&self) -> &'static str {
        match self.tiles_wide {
            0..=5000 => "Small",
            5001..=7200 => "Medium",
            _ => "Large",
        }
    }

    /// 创建日 `Y/M/D`（月日不补零）；失败时 `None`。
    pub fn created_ymd(&self) -> Option<(i32, u32, u32)> {
        ymd_from_dotnet_ticks(self.creation_ticks)
    }
}

/// 只读文件头 + 属性前缀，供选世界卡片使用。
pub fn load_wld_summary(path: &std::path::Path) -> Result<WldSummary, WldError> {
    let bytes = std::fs::read(path).map_err(|_| WldError::Truncated)?;
    let (header, header_len) = read_file_header(&bytes)?;
    let (props, _) = read_world_properties(&bytes[header_len..], header.version)?;
    Ok(WldSummary {
        title: props.title,
        game_mode: props.game_mode,
        tiles_wide: props.tiles_wide,
        tiles_high: props.tiles_high,
        creation_ticks: props.creation_ticks,
        crimson: props.crimson,
        favorite: header.favorite,
    })
}

/// `.NET DateTime` ticks → 公历年月日（UTC）。
fn ymd_from_dotnet_ticks(ticks: i64) -> Option<(i32, u32, u32)> {
    const EPOCH_TICKS: i64 = 621_355_968_000_000_000;
    if ticks < EPOCH_TICKS {
        return None;
    }
    let unix_days = (ticks - EPOCH_TICKS).div_euclid(864_000_000_000);
    // Howard Hinnant civil_from_days（Unix 纪元日偏移）
    let z = unix_days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    Some((y as i32, m, d))
}

fn slope_from_brick(style: u8) -> Result<(SlopeKind, bool), WldError> {
    match style {
        0 => Ok((SlopeKind::None, false)),
        1 => Ok((SlopeKind::None, true)),
        2 => Ok((SlopeKind::TopRight, false)),
        3 => Ok((SlopeKind::TopLeft, false)),
        4 => Ok((SlopeKind::BottomRight, false)),
        5 => Ok((SlopeKind::BottomLeft, false)),
        other => Err(WldError::BadSlope(other)),
    }
}

fn read_one_cell(
    r: &mut Rd<'_>,
    version: u32,
    frame_important: &[bool],
) -> Result<(WldCell, u16), WldError> {
    let header1 = r.u8()?;
    let header2 = if header1 & 0b0000_0001 != 0 {
        r.u8()?
    } else {
        0
    };
    let header3 = if header2 & 0b0000_0001 != 0 {
        r.u8()?
    } else {
        0
    };
    let header4 = if version >= 269 && header3 & 0b0000_0001 != 0 {
        r.u8()?
    } else {
        0
    };

    let mut cell = WldCell::default();
    if header1 & 0b0000_0010 != 0 {
        let tile_type = if header1 & 0b0010_0000 == 0 {
            u16::from(r.u8()?)
        } else {
            r.u16()?
        };
        cell.tile_type = Some(tile_type);
        let framed = frame_important
            .get(tile_type as usize)
            .copied()
            .unwrap_or(true);
        if framed {
            cell.frame_x = r.i16()?;
            cell.frame_y = r.i16()?;
        }
        if header3 & 0b0000_1000 != 0 {
            cell.paint = r.u8()?;
        }
    }

    if header1 & 0b0000_0100 != 0 {
        cell.wall = u16::from(r.u8()?);
        if header3 & 0b0001_0000 != 0 {
            cell.wall_paint = r.u8()?;
        }
    }

    let liquid_bits = (header1 & 0b0001_1000) >> 3;
    if liquid_bits != 0 {
        cell.liquid_amount = r.u8()?;
        cell.liquid_kind = match liquid_bits {
            1 => LiquidKind::Water,
            2 => LiquidKind::Lava,
            3 => LiquidKind::Honey,
            _ => LiquidKind::None,
        };
        if version >= 269 && header3 & 0b1000_0000 != 0 {
            cell.liquid_kind = LiquidKind::Shimmer;
        }
    }

    if header2 > 1 {
        cell.wire_red = header2 & 0b0000_0010 != 0;
        cell.wire_blue = header2 & 0b0000_0100 != 0;
        cell.wire_green = header2 & 0b0000_1000 != 0;
        let brick = (header2 & 0b0111_0000) >> 4;
        let (slope, half) = slope_from_brick(brick)?;
        cell.slope = slope;
        cell.half_block = half;
    }

    if header3 > 1 {
        cell.actuator = header3 & 0b0000_0010 != 0;
        cell.inactive = header3 & 0b0000_0100 != 0;
        cell.wire_yellow = header3 & 0b0010_0000 != 0;
        if version >= 222 && header3 & 0b0100_0000 != 0 {
            let hi = u16::from(r.u8()?);
            cell.wall |= hi << 8;
        }
    }

    let rle_kind = (header1 & 0b1100_0000) >> 6;
    let rle = match rle_kind {
        0 => 0u16,
        1 => u16::from(r.u8()?),
        _ => r.u16()?,
    };
    let _ = header4;
    Ok((cell, rle))
}

/// 按列优先读取 tile 段。`width` 为列数（`tiles_wide`），`height` 为行数（`tiles_high`）。
///
/// 返回长度 `width * height`，下标 `x * height + y`。
pub fn read_tiles(
    bytes: &[u8],
    version: u32,
    width: i32,
    height: i32,
    frame_important: &[bool],
) -> Result<Vec<WldCell>, WldError> {
    if version < 269 {
        return Err(WldError::UnsupportedVersion(version));
    }
    if width < 0 || height < 0 {
        return Err(WldError::BadSection);
    }
    let width = width as usize;
    let height = height as usize;
    let mut out = vec![WldCell::default(); width.saturating_mul(height)];
    let mut r = Rd::new(bytes);
    for x in 0..width {
        let mut y = 0usize;
        while y < height {
            let (cell, rle) = read_one_cell(&mut r, version, frame_important)?;
            out[x * height + y] = cell;
            let mut extra = rle;
            while extra > 0 {
                y += 1;
                if y >= height {
                    return Err(WldError::RleOverflow);
                }
                out[x * height + y] = cell;
                extra -= 1;
            }
            y += 1;
        }
    }
    let _ = r.rest();
    Ok(out)
}

/// 箱子段一格物品。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WldChestItem {
    /// 原始槽序号（40 槽内）。
    pub slot: usize,
    /// `Item.netID`。
    pub net_id: i32,
    /// 堆叠。
    pub stack: i16,
    /// 词缀。
    pub prefix: u8,
}

/// `.wld` 箱子。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WldChest {
    /// 格坐标 X（通常为箱子左上）。
    pub x: i32,
    /// 格坐标 Y。
    pub y: i32,
    /// 箱子名（可空）。
    pub name: String,
    /// 非空槽。
    pub items: Vec<WldChestItem>,
}

/// `.wld` 告示牌。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WldSign {
    /// 告示牌文字。
    pub text: String,
    /// 格坐标 X。
    pub x: i32,
    /// 格坐标 Y。
    pub y: i32,
}

/// 按原版 `LoadChests` 读取箱子段（`x/y: i32`、每箱 `slots: i32`、负 stack 置 1）。
pub fn read_chests(bytes: &[u8], version: u32) -> Result<Vec<WldChest>, WldError> {
    if version < 269 {
        return Err(WldError::UnsupportedVersion(version));
    }
    let mut r = Rd::new(bytes);
    let count = r.i16()?;
    if count < 0 || count > 8000 {
        return Err(WldError::BadSection);
    }
    let legacy_slots: usize = if version < 294 {
        let max_items = r.i16()?;
        if max_items <= 0 || max_items > 40 {
            return Err(WldError::BadSection);
        }
        max_items as usize
    } else {
        40
    };
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let x = r.i32()?;
        let y = r.i32()?;
        let name = r.net_string()?;
        let slots: usize = if version >= 294 {
            let s = r.i32()?;
            if s < 0 || s > 100_000 {
                return Err(WldError::BadSection);
            }
            s as usize
        } else {
            legacy_slots
        };
        let keep = slots.min(40);
        let mut items = Vec::with_capacity(keep);
        for slot_idx in 0..slots {
            let stack = r.i16()?;
            if stack != 0 {
                let net_id = r.i32()?;
                let prefix = r.u8()?;
                if slot_idx < keep {
                    items.push(WldChestItem {
                        slot: slot_idx,
                        net_id,
                        stack: if stack > 0 { stack } else { 1 },
                        prefix,
                    });
                }
            }
        }
        out.push(WldChest { x, y, name, items });
    }
    Ok(out)
}

/// 读取告示牌段。
pub fn read_signs(bytes: &[u8], version: u32) -> Result<Vec<WldSign>, WldError> {
    if version < 269 {
        return Err(WldError::UnsupportedVersion(version));
    }
    let mut r = Rd::new(bytes);
    let count = r.i16()?;
    if count < 0 || count > 10_000 {
        return Err(WldError::BadSection);
    }
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let text = r.net_string().unwrap_or_default();
        let x = r.i32()?;
        let y = r.i32()?;
        out.push(WldSign { text, x, y });
    }
    Ok(out)
}

/// `.wld` 城镇 NPC（NPC 段）。
#[derive(Debug, Clone, PartialEq)]
pub struct WldTownNpc {
    /// `NPCID` / `netID`。
    pub net_id: i32,
    /// 显示名。
    pub name: String,
    /// 世界像素坐标（命中盒左上，与一致）。
    pub x: f32,
    /// 世界像素 Y。
    pub y: f32,
    /// 无家可归。
    pub homeless: bool,
    /// 住房格 X（无家可归时仍写入文件）。
    pub home_x: i32,
    /// 住房格 Y。
    pub home_y: i32,
    /// 是否闪烁形态。
    pub shimmered: bool,
}

/// 读取 NPC 段中的城镇 NPC。柱状敌怪记录会被跳过。
pub fn read_town_npcs(bytes: &[u8], version: u32) -> Result<Vec<WldTownNpc>, WldError> {
    if version < 269 {
        return Err(WldError::UnsupportedVersion(version));
    }
    let mut r = Rd::new(bytes);
    let mut shimmered = Vec::new();
    if version >= 268 {
        let n = r.i32()?;
        if n < 0 || n > 10_000 {
            return Err(WldError::BadSection);
        }
        shimmered.reserve(n as usize);
        for _ in 0..n {
            shimmered.push(r.i32()?);
        }
    }
    let mut out = Vec::new();
    loop {
        if !r.bool()? {
            break;
        }
        let net_id = r.i32()?;
        let name = r.net_string().unwrap_or_default();
        let x = r.f32()?;
        let y = r.f32()?;
        let homeless = r.bool()?;
        let home_x = r.i32()?;
        let home_y = r.i32()?;
        if version >= 213 && (r.u8()? & 1) != 0 {
            let _variation = r.i32()?;
        }
        if version >= 315 {
            let _homeless_despawn = r.bool()?;
        }
        let is_shimmered = shimmered.iter().any(|&id| id == net_id);
        out.push(WldTownNpc {
            net_id,
            name,
            x,
            y,
            homeless,
            home_x,
            home_y,
            shimmered: is_shimmered,
        });
    }
    // 天界柱等：bool + id + x + y，读完即丢。
    while r.bool()? {
        let _id = r.i32()?;
        let _x = r.f32()?;
        let _y = r.f32()?;
    }
    Ok(out)
}

/// 把安装 `time` / `dayTime` 映到玩法 `day_t`（`0..180` 循环）。
/// `.wld` 的 `time` 映射到内部 `hours * 7.5` 相位：
/// 白天 `time` 为 0..54000 对应 04:30..19:30，夜晚 0..32400 对应 19:30..04:30。
pub fn day_t_from_wld(time: f64, day_time: bool) -> f32 {
    let t = time.max(0.0);
    if day_time {
        (33.75 + (t / 54000.0).clamp(0.0, 1.0) * 112.5) as f32
    } else {
        ((146.25 + (t / 32400.0).clamp(0.0, 1.0) * 67.5) % 180.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_u16(buf: &mut Vec<u8>, v: u16) {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    fn push_i16(buf: &mut Vec<u8>, v: i16) {
        push_u16(buf, v as u16);
    }
    fn push_u32(buf: &mut Vec<u8>, v: u32) {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    fn push_i32(buf: &mut Vec<u8>, v: i32) {
        push_u32(buf, v as u32);
    }
    fn push_u64(buf: &mut Vec<u8>, v: u64) {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    fn push_i64(buf: &mut Vec<u8>, v: i64) {
        push_u64(buf, v as u64);
    }
    fn push_f64(buf: &mut Vec<u8>, v: f64) {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    fn push_f32(buf: &mut Vec<u8>, v: f32) {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    fn push_str(buf: &mut Vec<u8>, s: &str) {
        assert!(s.len() < 128);
        buf.push(s.len() as u8);
        buf.extend_from_slice(s.as_bytes());
    }

    #[test]
    fn brick_slope_styles_match_vanilla_slope_order() {
        // 原版 WorldFile 读档：blockType 2..5 → Tile.slope() 1..4。
        let cases = [
            (2u8, SlopeKind::TopRight, 1u8),
            (3, SlopeKind::TopLeft, 2),
            (4, SlopeKind::BottomRight, 3),
            (5, SlopeKind::BottomLeft, 4),
        ];
        for (style, kind, vanilla) in cases {
            assert_eq!(slope_from_brick(style).unwrap(), (kind, false));
            assert_eq!(kind.vanilla_slope(), vanilla);
        }
        assert_eq!(slope_from_brick(0).unwrap(), (SlopeKind::None, false));
        assert_eq!(slope_from_brick(1).unwrap(), (SlopeKind::None, true));
    }

    #[test]
    fn reads_desktop_file_header() {
        let mut buf = Vec::new();
        push_u32(&mut buf, WORLD_VERSION_1_4_5_8);
        buf.extend_from_slice(b"relogic");
        buf.push(FILE_TYPE_WORLD);
        push_u32(&mut buf, 4);
        push_u64(&mut buf, 1);
        push_i16(&mut buf, 2);
        push_i32(&mut buf, 0);
        push_i32(&mut buf, 99);
        push_i16(&mut buf, 2);
        buf.push(0b0000_0010);
        let (header, n) = read_file_header(&buf).unwrap();
        assert_eq!(n, buf.len());
        assert_eq!(header.version, WORLD_VERSION_1_4_5_8);
        assert_eq!(&header.magic, b"relogic");
        assert!(header.favorite);
        assert_eq!(header.file_revision, 4);
        assert_eq!(header.tile_section_offset().unwrap(), 99);
        assert_eq!(header.frame_important, vec![false, true]);
    }

    #[test]
    fn rejects_bad_magic() {
        let mut buf = Vec::new();
        push_u32(&mut buf, 326);
        buf.extend_from_slice(b"notawld");
        buf.push(2);
        assert_eq!(read_file_header(&buf).unwrap_err(), WldError::BadMagic);
    }

    #[test]
    fn reads_world_property_prefix() {
        let mut buf = Vec::new();
        push_str(&mut buf, "Small");
        push_str(&mut buf, "seed");
        push_u64(&mut buf, 9);
        buf.extend_from_slice(&[0u8; 16]);
        push_i32(&mut buf, 42);
        push_i32(&mut buf, 0);
        push_i32(&mut buf, 67200);
        push_i32(&mut buf, 0);
        push_i32(&mut buf, 19200);
        push_i32(&mut buf, 1200);
        push_i32(&mut buf, 4200);
        push_i32(&mut buf, 0);
        buf.extend_from_slice(&[0u8; 9]);
        push_i64(&mut buf, 1);
        push_i64(&mut buf, 2);
        buf.push(1);
        for _ in 0..(3 + 4 + 3 + 4 + 3) {
            push_i32(&mut buf, 0);
        }
        push_i32(&mut buf, 2100);
        push_i32(&mut buf, 320);
        push_f64(&mut buf, 380.5);
        push_f64(&mut buf, 900.0);
        push_f64(&mut buf, 0.0);
        buf.push(1);
        push_i32(&mut buf, 0);
        buf.push(0);
        buf.push(0);
        push_i32(&mut buf, 1);
        push_i32(&mut buf, 2);
        buf.push(1);
        let (props, n) = read_world_properties(&buf, WORLD_VERSION_1_4_5_8).unwrap();
        assert_eq!(n, buf.len());
        assert_eq!(props.title, "Small");
        assert_eq!(props.seed, "seed");
        assert_eq!(props.world_id, 42);
        assert_eq!(props.tiles_high, 1200);
        assert_eq!(props.tiles_wide, 4200);
        assert_eq!(props.creation_ticks, 1);
        assert_eq!(props.spawn_x, 2100);
        assert_eq!(props.spawn_y, 320);
        assert!((props.ground_level - 380.5).abs() < 1e-9);
        assert!((props.rock_level - 900.0).abs() < 1e-9);
        assert!((props.time - 0.0).abs() < 1e-9);
        assert!(props.day_time);
        assert!(props.crimson);
        assert!(!props.seeds.drunk);
    }

    #[test]
    fn reads_rle_column_and_framed_tile() {
        let mut plain = Vec::new();
        plain.push(0b0100_0010);
        plain.push(0);
        plain.push(1);
        let cells = read_tiles(&plain, 326, 1, 2, &[false]).unwrap();
        assert_eq!(cells.len(), 2);
        assert_eq!(cells[0].tile_type, Some(0));
        assert_eq!(cells[1].tile_type, Some(0));
        assert_eq!(cells[0].frame_x, 0);

        let mut framed = Vec::new();
        framed.push(0b0000_0010);
        framed.push(5);
        push_i16(&mut framed, 18);
        push_i16(&mut framed, 36);
        let mut flags = vec![false; 6];
        flags[5] = true;
        let cells = read_tiles(&framed, 326, 1, 1, &flags).unwrap();
        assert_eq!(cells[0].tile_type, Some(5));
        assert_eq!((cells[0].frame_x, cells[0].frame_y), (18, 36));
    }

    #[test]
    fn reads_water_amount() {
        let mut buf = Vec::new();
        buf.push(0b0000_1010);
        buf.push(0);
        buf.push(200);
        let cells = read_tiles(&buf, 326, 1, 1, &[false]).unwrap();
        assert_eq!(cells[0].liquid_kind, LiquidKind::Water);
        assert_eq!(cells[0].liquid_amount, 200);
    }

    #[test]
    fn reads_town_npc_section() {
        let mut buf = Vec::new();
        // shimmered ids: [22]
        push_i32(&mut buf, 1);
        push_i32(&mut buf, 22);
        // one town NPC
        buf.push(1);
        push_i32(&mut buf, 22);
        push_str(&mut buf, "Andrew");
        push_f32(&mut buf, 1600.0);
        push_f32(&mut buf, 320.0);
        buf.push(0); // not homeless
        push_i32(&mut buf, 100);
        push_i32(&mut buf, 20);
        buf.push(1); // has variation
        push_i32(&mut buf, 0);
        buf.push(0); // homelessDespawn
        buf.push(0); // end town NPCs
        buf.push(0); // end pillars
        let npcs = read_town_npcs(&buf, WORLD_VERSION_1_4_5_8).unwrap();
        assert_eq!(npcs.len(), 1);
        assert_eq!(npcs[0].net_id, 22);
        assert_eq!(npcs[0].name, "Andrew");
        assert!((npcs[0].x - 1600.0).abs() < 0.01);
        assert!(!npcs[0].homeless);
        assert!(npcs[0].shimmered);
    }

    #[test]
    fn reads_sign_section() {
        let mut buf = Vec::new();
        push_i16(&mut buf, 1);
        push_str(&mut buf, "Hello");
        push_i32(&mut buf, 42);
        push_i32(&mut buf, 7);
        let signs = read_signs(&buf, WORLD_VERSION_1_4_5_8).unwrap();
        assert_eq!(signs.len(), 1);
        assert_eq!(signs[0].text, "Hello");
        assert_eq!((signs[0].x, signs[0].y), (42, 7));
    }
}
