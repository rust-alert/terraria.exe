//! 地表生物群系。玩法侧优先按附近物块计票；种子分段只作空区兜底。

/// 地表 / 深层群系。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BiomeId {
    /// 温带草甸（出生点附近 / 稀疏草地）。
    Meadow,
    /// 森林。
    Forest,
    /// 沙漠。
    Desert,
    /// 雪原。
    Tundra,
    /// 丛林。
    Jungle,
    /// 地狱（世界底部带）。
    Underworld,
}

impl BiomeId {
    pub fn name(self) -> &'static str {
        match self {
            Self::Meadow => "森林",
            Self::Forest => "森林",
            Self::Desert => "沙漠",
            Self::Tundra => "雪原",
            Self::Jungle => "丛林",
            Self::Underworld => "地狱",
        }
    }

    /// 树生成权重（0..=100 近似概率）。
    pub fn tree_chance(self) -> u32 {
        match self {
            Self::Meadow => 28,
            Self::Forest => 55,
            Self::Desert => 4,
            Self::Tundra => 12,
            Self::Jungle => 48,
            Self::Underworld => 0,
        }
    }
}

/// 由种子、列 X 与世界宽度决定地表群系（有限边界分段；仅空区兜底）。
pub fn biome_at(seed: u64, x: i32, width: i32) -> BiomeId {
    let w = width.max(1);
    let spawn_x = w / 2;
    let tx = x.clamp(0, w - 1);
    // 出生点附近强制草甸，避免开局困在沙/雪
    if (tx - spawn_x).abs() < (w / 15).max(28).min(80) {
        return BiomeId::Meadow;
    }
    let band = (tx * 4) / w;
    let jitter = ((seed.wrapping_mul(0x9E37_79B9) ^ (tx as u64).wrapping_mul(17)) % 3) as i32;
    match (band + jitter).rem_euclid(4) {
        0 => BiomeId::Meadow,
        1 => BiomeId::Forest,
        2 => BiomeId::Desert,
        _ => BiomeId::Tundra,
    }
}

/// 叠加深度：靠近世界底部时强制地狱。
pub fn biome_at_depth(seed: u64, x: i32, y: i32, width: i32, height: i32, lava_line: i32) -> BiomeId {
    let h = height.max(1);
    let hell_cut = lava_line.max((h as f32 * 0.82) as i32).min(h - 1);
    if y >= hell_cut {
        return BiomeId::Underworld;
    }
    biome_at(seed, x, width)
}

/// 单格物块对群系计票的贡献（公开类型 id）。
#[inline]
pub fn biome_tile_vote(tile_type: u32) -> Option<BiomeId> {
    match tile_type {
        // 沙 / 黑檀沙 / 珍珠沙 / 硬化沙
        53 | 112 | 116 | 396 | 397 | 398 => Some(BiomeId::Desert),
        // 雪 / 冰 / 薄冰 / 雪砖
        147 | 161 | 162 | 148 => Some(BiomeId::Tundra),
        // 丛林草 / 泥 / 丛林藤蔓 / 丛林孢子
        60 | 59 | 61 | 62 => Some(BiomeId::Jungle),
        // 灰烬 / 地狱石 / 地狱石砖
        57 | 58 | 76 => Some(BiomeId::Underworld),
        // 草 / 腐化草 / 猩红草
        2 | 23 | 199 => Some(BiomeId::Forest),
        _ => None,
    }
}
