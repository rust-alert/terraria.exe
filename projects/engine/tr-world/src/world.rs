//! 侧视地表世界：确定性高度 + 方块表 + 地面掉落物。
//!
//! 坐标：`y = 0` 为世界顶（天空），`y` 增大向地心。
//! 有限边界（不回环）。逻辑格固定 16 像素。屏幕 2× 只走 [`DISPLAY_SCALE`]，不写进 `TILE`。


use tr_content::queries::{BlockQueries, ItemQueries, WallQueries};

use std::collections::{BTreeSet, HashMap};
use tr_types::{BlockId, ItemId, WallId};
use crate::biome::{BiomeId, biome_at};
use crate::fluid::FluidLevel;

/// 约小世界规模宽度的 1/10，兼顾可玩宽度与生成耗时。
pub const WORLD_W: i32 = 420;
pub const WORLD_H: i32 = 180;
/// 出生列（世界中段）。
pub const SPAWN_TX: i32 = WORLD_W / 2;
/// 逻辑格边长（像素）。碰撞、速度和存档坐标都用这个值，不要改成屏幕放大后的尺寸。
pub const TILE: f32 = 16.0;
/// 整数显示倍率。相机把逻辑像素乘这个数得到屏幕像素。
pub const DISPLAY_SCALE: i32 = 2;

/// TR-9E：产品快照按 32×32 格统计已变更世界区块（区块坐标 + 内容哈希）。
pub const SNAPSHOT_CHUNK_TILES: i32 = 32;

/// 逻辑坐标到屏幕像素：`(world - cam) * DISPLAY_SCALE`。
pub fn screen_of(world: f32, cam: f32) -> f32 {
    (world - cam) * DISPLAY_SCALE as f32
}

/// 逻辑长度到屏幕像素。
pub fn screen_len(logical: f32) -> f32 {
    logical * DISPLAY_SCALE as f32
}

/// 屏幕像素到逻辑坐标。
pub fn world_of_screen(screen: f32, cam: f32) -> f32 {
    cam + screen / DISPLAY_SCALE as f32
}

/// 屏幕宽度对应的逻辑视口宽度。
pub fn view_extent(screen_px: f32) -> f32 {
    screen_px / DISPLAY_SCALE as f32
}

/// 水平有符号距离（有限边界，不再跨缝取最短）。
pub fn wrap_delta_x(from: f32, to: f32) -> f32 {
    to - from
}

/// 与 `player::HIT_H` 同式，避免循环依赖。
const PLAYER_HIT_H: f32 = TILE * (42.0 / 16.0);
const PLAYER_HIT_W: f32 = TILE * (20.0 / 16.0);

/// 地面掉落物（打碎后落地，走近才进背包）。
#[derive(Debug, Clone)]
pub struct GroundDrop {
    pub x: f32,
    pub y: f32,
    pub item: ItemId,
    pub count: u32,
}

/// 原版木箱固定 40 槽；空槽位置也是存档状态。
pub const CHEST_SLOTS: usize = 40;
/// 木箱中的一格物品。`id=None` 表示当前内容表未登记该 netID，但原始记录仍保留。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChestItem {
    pub net_id: i32,
    pub id: Option<ItemId>,
    pub count: u32,
    pub prefix: u8,
}

impl ChestItem {
    pub fn new(id: ItemId, count: u32, prefix: u8) -> Self {
        Self {
            net_id: id.0 as i32,
            id: Some(id),
            count,
            prefix,
        }
    }
}

/// 木箱权威内容：有序槽位、空槽、独立堆、名称和词缀；按 ID 汇总只能另行派生。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChestContents {
    pub name: String,
    pub slots: Vec<Option<ChestItem>>,
}

impl Default for ChestContents {
    fn default() -> Self {
        Self::empty()
    }
}

impl ChestContents {
    pub fn empty() -> Self {
        Self {
            name: String::new(),
            slots: vec![None; CHEST_SLOTS],
        }
    }

    pub fn ensure_slots(&mut self) {
        if self.slots.len() < CHEST_SLOTS {
            self.slots.resize_with(CHEST_SLOTS, || None);
        } else if self.slots.len() > CHEST_SLOTS {
            self.slots.truncate(CHEST_SLOTS);
        }
    }

    pub fn totals(&self) -> HashMap<ItemId, u32> {
        let mut out = HashMap::new();
        for item in self.slots.iter().flatten() {
            if let Some(id) = item.id {
                if item.count > 0 {
                    *out.entry(id).or_insert(0) += item.count;
                }
            }
        }
        out
    }

    pub fn non_empty(&self) -> usize {
        self.slots
            .iter()
            .flatten()
            .filter(|it| it.count > 0 && it.id.is_some())
            .count()
    }
}

#[derive(Debug, Clone)]
pub struct World {
    pub seed: u64,
    pub(crate) width: i32,
    pub(crate) height: i32,
    blocks: Vec<BlockId>,
    walls: Vec<WallId>,
    /// 与方块表同尺寸；仅 `WATER` 格有效，其它忽略。
    fluid: Vec<FluidLevel>,
    /// 稀疏：仅记录**受伤未碎**格的剩余 HP。满血或不存在 = 未受伤。
    damage_hp: HashMap<(i32, i32), u16>,
    /// 背景墙受伤剩余 HP。
    wall_hp: HashMap<(i32, i32), u16>,
    /// 树苗生长倒计时（秒）；键为格坐标。
    grow_t: HashMap<(i32, i32), f32>,
    /// 木箱内容（稀疏）。每个箱子以 40 个有序槽位为权威。
    pub chests: HashMap<(i32, i32), ChestContents>,
    /// 告示牌文字（稀疏，键为牌格）。
    pub signs: HashMap<(i32, i32), String>,
    pub drops: Vec<GroundDrop>,
    /// 稀疏帧。自然树和地形在生成 / 读档 / 编辑时写入，绘制只读。
    frames: HashMap<(i32, i32), (i16, i16)>,
    /// 背景墙帧。与前景帧分开，同一格可以同时有墙和方块。
    wall_frames: HashMap<(i32, i32), (i16, i16)>,
    /// 斜坡 / 半砖（仅非默认时写入）。
    shapes: HashMap<(i32, i32), (tr_types::SlopeKind, bool)>,
    /// TR-9E：已接触过的区块内容哈希与基线哈希；内容回到基线后不再报变更。
    chunk_hashes: HashMap<(i32, i32), u64>,
    baseline_chunk_hashes: HashMap<(i32, i32), u64>,
    touched_chunks: BTreeSet<(i32, i32)>,
    /// 世界属性级地表基准。
    pub surface_level: i32,
    /// 世界属性级岩石层基准。
    pub rock_level: i32,
    /// 熔岩线（深层液体分界）。
    pub lava_line: i32,
    /// 每列地表 Y（生成剖面；读档后可按列扫描回填）。
    surface_y: Vec<i32>,
    /// 每列岩石层 Y。
    pub(crate) rock_y: Vec<i32>,
    /// 本地出生列（生成世界为中段；`.wld` 裁切后为文件出生点映射）。
    pub spawn_tx: i32,
    /// 本地出生行（脚底所在格偏上；绘制用 [`Self::spawn_pos`]）。
    pub spawn_ty: i32,
    /// 世界显示名（来自 `.wld` 标题或会话名）。
    pub title: String,
    /// `.wld` 文件头里的 frameImportant 位表（按类型 id）。空 = 仅信内容表。
    frame_important_by_type: Vec<bool>,
}

impl World {
    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn pixel_w(&self) -> f32 {
        self.width as f32 * TILE
    }

    pub fn pixel_h(&self) -> f32 {
        self.height as f32 * TILE
    }

    pub fn x_in_bounds(&self, x: i32) -> bool {
        x >= 0 && x < self.width
    }

    pub fn wrap_tx(&self, x: i32) -> i32 {
        x.clamp(0, self.width - 1)
    }

    pub fn wrap_xf(&self, x: f32) -> f32 {
        x.clamp(0.0, (self.width as f32 * TILE - 1.0).max(0.0))
    }

    fn cell_idx(&self, x: i32, y: i32) -> usize {
        (y * self.width + x) as usize
    }

    /// 指定尺寸的空白玩法网格（`.wld` 全图载入、快照加载等）。
    pub fn blank_sized(
        seed: u64,
        title: impl Into<String>,
        width: i32,
        height: i32,
    ) -> Self {
        tr_content::register_play_content();
        let n = (width * height) as usize;
        Self {
            seed,
            width,
            height,
            blocks: vec![BlockId::AIR; n],
            walls: vec![WallId::NONE; n],
            fluid: vec![FluidLevel::SOURCE; n],
            damage_hp: HashMap::new(),
            wall_hp: HashMap::new(),
            grow_t: HashMap::new(),
            chests: HashMap::new(),
            signs: HashMap::new(),
            drops: Vec::new(),
            frames: HashMap::new(),
            wall_frames: HashMap::new(),
            shapes: HashMap::new(),
            chunk_hashes: HashMap::new(),
            baseline_chunk_hashes: HashMap::new(),
            touched_chunks: BTreeSet::new(),
            surface_level: height / 4,
            rock_level: height / 2,
            lava_line: (height as f32 * 0.8) as i32,
            surface_y: vec![height / 4; width as usize],
            rock_y: vec![height / 2; width as usize],
            spawn_tx: width / 2,
            spawn_ty: height / 4,
            title: title.into(),
            frame_important_by_type: Vec::new(),
        }
    }

    /// 默认 420×180 空网格（程序化生成 / 测试）。
    pub(crate) fn blank_play_grid(seed: u64, title: impl Into<String>) -> Self {
        Self::blank_sized(seed, title, WORLD_W, WORLD_H)
    }

    pub fn generate(seed: u64) -> Self {
        Self::generate_sized(seed, format!("World-{seed:08x}"), WORLD_W, WORLD_H)
    }

    /// 按原版尺寸生成世界：小 4200×1200 / 中 6400×1800 / 大 8400×2400。
    pub fn generate_sized(seed: u64, title: impl Into<String>, width: i32, height: i32) -> Self {
        tr_content::register_play_content();
        let width = width.max(64);
        let height = height.max(64);
        let n = (width * height) as usize;
        let mut w = Self {
            seed,
            width,
            height,
            blocks: vec![BlockId::AIR; n],
            walls: vec![WallId::NONE; n],
            fluid: vec![FluidLevel::SOURCE; n],
            damage_hp: HashMap::new(),
            wall_hp: HashMap::new(),
            grow_t: HashMap::new(),
            chests: HashMap::new(),
            signs: HashMap::new(),
            drops: Vec::new(),
            frames: HashMap::new(),
            wall_frames: HashMap::new(),
            shapes: HashMap::new(),
            chunk_hashes: HashMap::new(),
            baseline_chunk_hashes: HashMap::new(),
            touched_chunks: BTreeSet::new(),
            surface_level: height / 4,
            rock_level: height / 2,
            lava_line: (height as f32 * 0.8) as i32,
            surface_y: vec![height / 4; width as usize],
            rock_y: vec![height / 2; width as usize],
            spawn_tx: width / 2,
            spawn_ty: height / 4,
            title: title.into(),
            frame_important_by_type: Vec::new(),
        };

        let profile = crate::worldgen::generate_into(&mut w, seed);
        w.surface_level = profile.surface_level;
        w.rock_level = profile.rock_level;
        w.lava_line = profile.lava_line;
        w.surface_y = profile.surface_y;
        w.rock_y = profile.rock_y;
        w.spawn_ty = w.surface_at(w.spawn_tx);

        // 出生点旁火把与补给箱
        let stx = w.wrap_tx(w.spawn_tx + 2);
        let sty = w.surface_at(stx) - 2;
        if w.get(stx, sty) == BlockId::AIR {
            w.set(stx, sty, BlockId::TORCH);
        }
        let ctx = w.wrap_tx(stx + 2);
        let cty = w.surface_at(ctx) - 1;
        if w.get(ctx, cty) == BlockId::AIR {
            w.set(ctx, cty, BlockId::CHEST);
            if let Some(chest) = w.chest_at(ctx, cty) {
                let items = [
                    (ItemId::GEL, 3),
                    (ItemId::WOOD, 6),
                    (ItemId::TORCH, 2),
                    (ItemId::ROPE, 8),
                ];
                for (slot, (id, count)) in chest.slots.iter_mut().zip(items) {
                    *slot = Some(ChestItem::new(id, count, 0));
                }
            }
        }

        crate::tile_frame::stamp_terrain_all(&mut w);
        crate::tile_frame::stamp_walls_all(&mut w);
        crate::tree_frame::stamp_frames(&mut w);
        // 生成完成即基线：初始火把/补给箱等生成期写入不算运行时区块变更。
        w.chunk_hashes.clear();
        w.baseline_chunk_hashes.clear();
        w.touched_chunks.clear();
        w
    }

    /// 生成期写格：不触发邻接 framing（整图结束后统一盖章）。
    pub(crate) fn set_raw(&mut self, x: i32, y: i32, id: BlockId) {
        if !self.in_bounds(x, y) {
            return;
        }
        let idx = (y * self.width + x) as usize;
        self.blocks[idx] = id;
        self.damage_hp.remove(&(x, y));
        self.frames.remove(&(x, y));
        self.shapes.remove(&(x, y));
        if id != BlockId::WATER {
        // 非水格清掉液量占位。
        }
        if id == BlockId::AIR {
            self.fluid[idx] = FluidLevel::SOURCE;
        }
    }

    /// 生成期写墙：不触发墙 framing。
    pub(crate) fn set_wall_raw(&mut self, x: i32, y: i32, id: WallId) {
        if !self.in_bounds(x, y) {
            return;
        }
        self.walls[(y * self.width + x) as usize] = id;
        self.wall_hp.remove(&(x, y));
        self.wall_frames.remove(&(x, y));
    }

    /// 生成期写液量。
    pub(crate) fn set_fluid(&mut self, x: i32, y: i32, level: FluidLevel) {
        if !self.in_bounds(x, y) {
            return;
        }
        self.fluid[(y * self.width + x) as usize] = level.clamp_valid();
    }

    /// 生成期清液量。
    pub(crate) fn clear_fluid(&mut self, x: i32, y: i32) {
        if !self.in_bounds(x, y) {
            return;
        }
        self.fluid[(y * self.width + x) as usize] = FluidLevel::SOURCE;
    }

    /// 一次性按过渡期水位规则烘焙流动/下落。
    ///
    /// **已隔离**：生成管线不再调用。保留实现仅供对照/删除前引用。
    #[allow(dead_code)]
    fn bake_fluid_flow(&mut self) {
        for _ in 0..48 {
            if !self.tick_fluids_once() {
                break;
            }
        }
    }

    /// 推进过渡期流体扩散 / 退水。
    ///
    /// **已隔离**：玩法循环不再调用。权威 `0..=255` 液量落地前勿重新挂回。
    #[allow(dead_code)]
    pub fn tick_fluids(&mut self, rounds: u32) {
        for _ in 0..rounds.max(1) {
            if !self.tick_fluids_once() {
                break;
            }
        }
    }

    /// 单轮流体步进（过渡期）。有变化返回 `true`。
    #[allow(dead_code)]
    fn tick_fluids_once(&mut self) -> bool {
        let mut sources = Vec::new();
        for y in 0..self.height {
            for x in 0..self.width {
                if self.get(x, y) == BlockId::WATER {
                    sources.push((x, y, self.fluid_level(x, y)));
                }
            }
        }
        let mut changed = false;

        // 扩散：下落优先，再水平。
        for (x, y, lv) in &sources {
            let x = *x;
            let y = *y;
            let lv = *lv;
            let below = y + 1;
            if self.y_in_bounds(below) && self.get(x, below) == BlockId::AIR {
                self.set_water(x, below, FluidLevel::FALLING);
                changed = true;
                continue;
            }
            let spread_from = if lv.is_falling() { FluidLevel(1) } else { lv };
            let Some(next) = spread_from.spread_next() else {
                continue;
            };
            for dx in [-1i32, 1] {
                let nx = self.wrap_tx(x + dx);
                let cur = self.get(nx, y);
                if cur == BlockId::AIR {
                    self.set_water(nx, y, next);
                    changed = true;
                } else if cur == BlockId::WATER {
                    let old = self.fluid_level(nx, y);
                    if !old.is_source() && !old.is_falling() && next.0 < old.0 {
                        self.set_water(nx, y, next);
                        changed = true;
                    }
                }
            }
        }

        // 退水：非源格若失去支撑则变浅或消失。
        let mut shrink = Vec::new();
        for y in 0..self.height {
            for x in 0..self.width {
                if self.get(x, y) != BlockId::WATER {
                    continue;
                }
                let lv = self.fluid_level(x, y);
                if lv.is_source() {
                    continue;
                }
                if !self.fluid_supported(x, y, lv) {
                    shrink.push((x, y, lv));
                }
            }
        }
        for (x, y, lv) in shrink {
            match lv.recede() {
                Some(n) => {
                    self.set_water(x, y, n);
                    changed = true;
                }
                None => {
                    self.clear_water(x, y);
                    changed = true;
                }
            }
        }
        changed
    }

    fn fluid_supported(&self, x: i32, y: i32, lv: FluidLevel) -> bool {
        if lv.is_falling() {
            let above = y - 1;
            return self.y_in_bounds(above) && self.get(x, above) == BlockId::WATER;
        }
        // 水平流：需要邻格提供更「满」的水，或上方下落/源。
        let above = y - 1;
        if self.y_in_bounds(above) && self.get(x, above) == BlockId::WATER {
            let al = self.fluid_level(x, above);
            if al.is_source() || al.is_falling() || al.0 < lv.0 {
                return true;
            }
        }
        for dx in [-1i32, 1] {
            let nx = self.wrap_tx(x + dx);
            if self.get(nx, y) != BlockId::WATER {
                continue;
            }
            let nl = self.fluid_level(nx, y);
            if nl.is_source() || nl.is_falling() {
                return true;
            }
            if !nl.is_falling() && nl.0 < lv.0 {
                return true;
            }
        }
        false
    }

    pub fn clear_water(&mut self, x: i32, y: i32) {
        if !self.in_bounds(x, y) {
            return;
        }
        let idx = (y * self.width + x) as usize;
        if self.blocks[idx] == BlockId::WATER {
            let old_visual = self.cell_visual_hash(x, y);
            self.blocks[idx] = BlockId::AIR;
            self.fluid[idx] = FluidLevel::SOURCE;
            self.frames.remove(&(x, y));
            crate::tile_frame::stamp_terrain_around(self, x, y);
            let new_visual = self.cell_visual_hash(x, y);
            self.note_cell_visual_change(x, y, old_visual, new_visual);
        }
    }

    /// 矩形与水体重叠比例（0..=1），按水位高度估算。
    pub fn water_overlap_ratio(&self, px: f32, py: f32, pw: f32, ph: f32) -> f32 {
        let min_tx = (px / TILE).floor() as i32;
        let max_tx = ((px + pw) / TILE).floor() as i32;
        let min_ty = (py / TILE).floor() as i32;
        let max_ty = ((py + ph) / TILE).floor() as i32;
        let body = (pw * ph).max(1.0);
        let mut water_area = 0.0f32;
        for ty in min_ty..=max_ty {
            if !self.y_in_bounds(ty) {
                continue;
            }
            for tx in min_tx..=max_tx {
                if self.get(tx, ty) != BlockId::WATER {
                    continue;
                }
                let fill = self.fluid_level(tx, ty).fill_ratio();
                let bx = self.wrap_tx(tx) as f32 * TILE;
                let by = ty as f32 * TILE;
                let water_top = by + TILE * (1.0 - fill);
                let ix0 = px.max(bx);
                let iy0 = py.max(water_top);
                let ix1 = (px + pw).min(bx + TILE);
                let iy1 = (py + ph).min(by + TILE);
                if ix1 > ix0 && iy1 > iy0 {
                    water_area += (ix1 - ix0) * (iy1 - iy0);
                }
            }
        }
        (water_area / body).clamp(0.0, 1.0)
    }

    pub fn fluid_level(&self, x: i32, y: i32) -> FluidLevel {
        if !self.y_in_bounds(y) || self.get(x, y) != BlockId::WATER {
            return FluidLevel::SOURCE;
        }
        self.fluid[self.cell_idx(x, y)].clamp_valid()
    }

    /// 水/岩浆统一读取液位（原版 `tile.liquid` 原始液量模型近似）。
    pub fn liquid_level(&self, x: i32, y: i32) -> FluidLevel {
        if !self.in_bounds(x, y) {
            return FluidLevel::SOURCE;
        }
        let id = self.get(x, y);
        if id != BlockId::WATER && id != BlockId::LAVA {
            return FluidLevel::SOURCE;
        }
        self.fluid[self.cell_idx(x, y)].clamp_valid()
    }

    pub fn set_water(&mut self, x: i32, y: i32, level: FluidLevel) {
        if !self.in_bounds(x, y) {
            return;
        }
        let idx = (y * self.width + x) as usize;
        let old_visual = self.cell_visual_hash(x, y);
        self.blocks[idx] = BlockId::WATER;
        self.fluid[idx] = level.clamp_valid();
        self.damage_hp.remove(&(x, y));
        self.grow_t.remove(&(x, y));
        self.frames.remove(&(x, y));
        crate::tile_frame::stamp_terrain_around(self, x, y);
        let new_visual = self.cell_visual_hash(x, y);
        self.note_cell_visual_change(x, y, old_visual, new_visual);
    }

    /// 在地表草皮上长出一棵树（`surface_y` 为草皮格 Y）。
    pub fn grow_tree_at(&mut self, tx: i32, surface_y: i32, trunk: i32) {
        if !self.x_in_bounds(tx) {
            return;
        }
        let trunk = trunk.clamp(5, 17);
        // 清掉树苗
        self.grow_t.remove(&(tx, surface_y - 1));
        let mut top = None;
        for i in 1..=trunk {
            let y = surface_y - i;
            if !self.y_in_bounds(y) {
                break;
            }
            let cur = self.get(tx, y);
            // 遇到实心格就停。不能跳过雪层再往上种，否则会在洞穴里留下没有土壤的树干。
            if !matches!(
                cur,
                BlockId::AIR | BlockId::LEAF | BlockId::SAPLING | BlockId::TREE
            ) {
                break;
            }
            self.set(tx, y, BlockId::TREE);
            top = Some(y);
        }
        if let Some(top) = top {
            let bottom = surface_y - 1;
            if bottom - top + 1 >= 2 {
                for (bx, by) in crate::tree_frame::branch_cells(self.seed, tx, top, bottom) {
                    if self.x_in_bounds(bx)
                        && self.y_in_bounds(by)
                        && matches!(
                            self.get(bx, by),
                            BlockId::AIR | BlockId::LEAF | BlockId::SAPLING
                        )
                    {
                        self.set(bx, by, BlockId::TREE);
                    }
                }
            }
        }
        crate::tree_frame::stamp_column(self, tx);
    }

    /// 树苗是否可种在 `(tx,ty)`：格为空/可覆盖，下方为草皮，上方净空。
    pub fn can_plant_sapling(&self, tx: i32, ty: i32) -> bool {
        if !self.y_in_bounds(ty) {
            return false;
        }
        let cur = self.get(tx, ty);
        if !matches!(cur, BlockId::AIR | BlockId::LEAF | BlockId::SAPLING) {
            return false;
        }
        let soil = self.get(tx, ty + 1);
        if !matches!(
            soil,
            BlockId::GRASS | BlockId::DIRT | BlockId::SNOW | BlockId::SAND
        ) {
            return false;
        }
        // 上方至少 4 格可长
        for i in 1..=4 {
            let above = self.get(tx, ty - i);
            if above.blocks_motion() {
                return false;
            }
        }
        true
    }

    /// 放置树苗并启动生长计时。
    pub fn plant_sapling(&mut self, tx: i32, ty: i32) -> bool {
        if !self.can_plant_sapling(tx, ty) {
            return false;
        }
        let tx = self.wrap_tx(tx);
        self.set(tx, ty, BlockId::SAPLING);
        true
    }

    /// 推进树苗生长与草皮蔓延。
    pub fn tick_growth(&mut self, dt: f32) {
        // 树苗
        let keys: Vec<(i32, i32)> = self.grow_t.keys().copied().collect();
        let mut matured = Vec::new();
        for key in keys {
            let Some(left) = self.grow_t.get_mut(&key) else {
                continue;
            };
 *left -= dt;
            if *left <= 0.0 {
                matured.push(key);
            }
        }
        for (tx, ty) in matured {
            self.grow_t.remove(&(tx, ty));
            if self.get(tx, ty) != BlockId::SAPLING {
                continue;
            }
            // 土壤在树苗下方
            let soil_y = ty + 1;
            let soil = self.get(tx, soil_y);
            if soil != BlockId::GRASS && soil != BlockId::DIRT {
                // 失去土壤 → 枯萎成空气
                self.set(tx, ty, BlockId::AIR);
                continue;
            }
            if soil == BlockId::DIRT {
                self.set(tx, soil_y, BlockId::GRASS);
            }
            let trunk = 5 + (hash2(self.seed, self.width, tx, ty.wrapping_add(3)) % 13) as i32;
            self.grow_tree_at(tx, soil_y, trunk);
        }

        // 草皮缓慢蔓延到邻接泥土（每帧抽样，避免全图扫描）
        let sample = ((self.seed ^ (dt.to_bits() as u64)) % self.width as u64) as i32;
        for k in 0..6 {
            let x = self.wrap_tx(sample + k * 17);
            let h = self.surface_at(x);
            if self.get(x, h) != BlockId::DIRT {
                continue;
            }
            let neighbor_grass = [-1i32, 1]
                .iter()
                .any(|dx| self.get(x + dx, h) == BlockId::GRASS)
                || self.get(x, h - 1) == BlockId::GRASS;
            if neighbor_grass && hash2(self.seed, self.width, x, h.wrapping_add(41)) % 40 == 0 {
                // 上方须为空气才铺草
                if self.get(x, h - 1) == BlockId::AIR || !self.get(x, h - 1).blocks_motion() {
                    self.set(x, h, BlockId::GRASS);
                }
            }
        }
    }

    /// 写入斜坡 / 半砖。默认实心不占表。
    pub fn set_shape(&mut self, x: i32, y: i32, slope: tr_types::SlopeKind, half: bool) {
        if !self.in_bounds(x, y) {
            return;
        }
        if slope == tr_types::SlopeKind::None && !half {
            self.shapes.remove(&(x, y));
        } else {
            self.shapes.insert((x, y), (slope, half));
        }
    }

    pub fn shape(&self, x: i32, y: i32) -> (tr_types::SlopeKind, bool) {
        self.shapes
            .get(&(x, y))
            .copied()
            .unwrap_or((tr_types::SlopeKind::None, false))
    }

    /// 世界坐标点是否落在该格固体部分（含斜坡 / 半砖）。
    pub fn tile_solid_at(&self, tx: i32, ty: i32, wx: f32, wy: f32) -> bool {
        let id = self.get(tx, ty);
        if !id.blocks_motion() {
            return false;
        }
        if id.is_platform() {
            return false;
        }
        let bx = self.wrap_tx(tx) as f32 * TILE;
        let by = ty as f32 * TILE;
        let lx = wx - bx;
        let ly = wy - by;
        if lx < 0.0 || lx >= TILE || ly < 0.0 || ly >= TILE {
            return false;
        }
        let (slope, half) = self.shape(tx, ty);
        if half {
            return ly >= TILE * 0.5;
        }
        match slope {
            tr_types::SlopeKind::None => true,
            // 切掉左上：对角线下方为实心。
            tr_types::SlopeKind::TopLeft => ly >= TILE - lx,
            tr_types::SlopeKind::TopRight => ly >= lx,
            tr_types::SlopeKind::BottomLeft => ly <= lx,
            tr_types::SlopeKind::BottomRight => ly <= TILE - lx,
        }
    }

    /// 脚底落点对应的格顶面世界 Y（斜坡 / 半砖）。无可行顶面则 `None`。
    pub fn tile_floor_y(&self, tx: i32, ty: i32, foot_x: f32) -> Option<f32> {
        let id = self.get(tx, ty);
        if !id.blocks_motion() {
            return None;
        }
        let bx = self.wrap_tx(tx) as f32 * TILE;
        let by = ty as f32 * TILE;
        let lx = (foot_x - bx).clamp(0.0, TILE - 0.001);
        let (slope, half) = self.shape(tx, ty);
        if id.is_platform() {
            return Some(by);
        }
        if half {
            return Some(by + TILE * 0.5);
        }
        let offset = match slope {
            tr_types::SlopeKind::None => 0.0,
            tr_types::SlopeKind::TopLeft => TILE - lx,
            tr_types::SlopeKind::TopRight => lx,
            // 下斜主要挡头，顶面仍按满格。
            tr_types::SlopeKind::BottomLeft | tr_types::SlopeKind::BottomRight => 0.0,
        };
        Some(by + offset)
    }

    /// 已写入的图集帧。没有记录表示绘制不得临场猜测。
    pub fn frame(&self, x: i32, y: i32) -> Option<(i16, i16)> {
        if !self.in_bounds(x, y) {
            return None;
        }
        self.frames.get(&(x, y)).copied()
    }

    /// 写入一格的图集帧。`set` 会清掉旧帧。
    pub fn set_frame(&mut self, x: i32, y: i32, frame_x: i16, frame_y: i16) {
        if !self.in_bounds(x, y) {
            return;
        }
        self.frames.insert((x, y), (frame_x, frame_y));
    }

    /// 清除一格地形帧。
    pub fn clear_frame(&mut self, x: i32, y: i32) {
        if self.in_bounds(x, y) {
            self.frames.remove(&(x, y));
        }
    }

    /// 已写入的背景墙帧。
    pub fn wall_frame(&self, x: i32, y: i32) -> Option<(i16, i16)> {
        if !self.in_bounds(x, y) {
            return None;
        }
        self.wall_frames.get(&(x, y)).copied()
    }

    /// 写入背景墙帧。
    pub fn set_wall_frame(&mut self, x: i32, y: i32, frame_x: i16, frame_y: i16) {
        if !self.in_bounds(x, y) {
            return;
        }
        self.wall_frames.insert((x, y), (frame_x, frame_y));
    }

    /// 清除一格墙帧。
    pub fn clear_wall_frame(&mut self, x: i32, y: i32) {
        if self.in_bounds(x, y) {
            self.wall_frames.remove(&(x, y));
        }
    }

    pub fn y_in_bounds(&self, y: i32) -> bool {
        y >= 0 && y < self.height
    }

    /// 格是否在有限世界内。
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        self.x_in_bounds(x) && self.y_in_bounds(y)
    }

    fn cell_visual_hash(&self, x: i32, y: i32) -> u64 {
        if !self.in_bounds(x, y) {
            return 0;
        }
        let idx = (y * self.width + x) as usize;
        let block = u64::from(self.blocks[idx].0);
        let wall = u64::from(self.walls[idx].0);
        let fluid = u64::from(self.fluid[idx].0);
        let shape = self.shapes.get(&(x, y)).map_or(0u64, |(kind, half)| {
            (u64::from(*kind as u8) << 1) | u64::from(*half)
        });
        let packed = block | (wall << 32) | (fluid << 40) | (shape << 48);
        // splitmix64：把一格内容稳定混入区块异或哈希，同内容必然同值。
        let mut z = packed.wrapping_add(0x9e3779b97f4a7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }

    fn chunk_bounds(&self, cx: i32, cy: i32) -> (i32, i32, i32, i32) {
        let c = SNAPSHOT_CHUNK_TILES;
        let x0 = cx * c;
        let y0 = cy * c;
        (x0, y0, (x0 + c - 1).min(self.width - 1), (y0 + c - 1).min(self.height - 1))
    }

    fn hash_chunk_content(&self, cx: i32, cy: i32) -> u64 {
        let (x0, y0, x1, y1) = self.chunk_bounds(cx, cy);
        let mut hash = 0x243f6a8885a308d3u64 ^ (cx as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ ((cy as u64) << 32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                hash = hash.rotate_left(5) ^ self.cell_visual_hash(x, y);
            }
        }
        hash
    }

    /// 记录一格在正式更新相位发生的可见内容变化（旧值→新值），供 TR-9E 快照定位区块。
    fn note_cell_visual_change(&mut self, x: i32, y: i32, old_hash: u64, new_hash: u64) {
        if !self.in_bounds(x, y) || old_hash == new_hash {
            return;
        }
        let c = SNAPSHOT_CHUNK_TILES;
        let key = (x.div_euclid(c), y.div_euclid(c));
        if !self.chunk_hashes.contains_key(&key) {
            // 调用发生在写入之后：当前区块异或哈希含 new_hash；换回 old_hash 即为改动前基线。
            let post = self.hash_chunk_content(key.0, key.1);
            let pre = post ^ old_hash ^ new_hash;
            self.baseline_chunk_hashes.insert(key, pre);
            self.chunk_hashes.insert(key, post);
        } else {
            let next = *self.chunk_hashes.get(&key).unwrap_or(&0) ^ old_hash ^ new_hash;
            self.chunk_hashes.insert(key, next);
        }
        self.touched_chunks.insert(key);
    }

    /// 相对载入基线仍发生内容变化的区块坐标与哈希（按坐标排序）。
    pub fn changed_chunk_digests(&self) -> Vec<((i32, i32), u64)> {
        self.touched_chunks
            .iter()
            .filter_map(|key| {
                let hash = *self.chunk_hashes.get(key)?;
                let baseline = self.baseline_chunk_hashes.get(key).copied().unwrap_or(hash);
                (hash != baseline).then_some((*key, hash))
            })
            .collect()
    }

    /// 该类型在 `.wld` / 内容表中是否为 frameImportant（家具等，勿被地形 stamp 覆盖）。
    pub fn type_frame_important(&self, id: BlockId) -> bool {
        if id.frame_important() {
            return true;
        }
        self.frame_important_by_type
            .get(id.0 as usize)
            .copied()
            .unwrap_or(false)
    }

    pub fn set_frame_important_table(&mut self, flags: Vec<bool>) {
        self.frame_important_by_type = flags;
    }

    pub fn get(&self, x: i32, y: i32) -> BlockId {
        if !self.y_in_bounds(y) {
            return BlockId::STONE;
        }
        // 水平出界视为基岩墙，阻挡玩家离开地图。
        if !self.x_in_bounds(x) {
            return BlockId::STONE;
        }
        self.blocks[(y * self.width + x) as usize]
    }

    pub fn get_wall(&self, x: i32, y: i32) -> WallId {
        if !self.in_bounds(x, y) {
            return WallId::NONE;
        }
        self.walls[(y * self.width + x) as usize]
    }

    pub fn set_wall(&mut self, x: i32, y: i32, id: WallId) {
        if !self.in_bounds(x, y) {
            return;
        }
        let old_visual = self.cell_visual_hash(x, y);
        self.walls[(y * self.width + x) as usize] = id;
        self.wall_hp.remove(&(x, y));
        self.wall_frames.remove(&(x, y));
        crate::tile_frame::stamp_walls_around(self, x, y);
        let new_visual = self.cell_visual_hash(x, y);
        self.note_cell_visual_change(x, y, old_visual, new_visual);
    }

    /// 墙剩余 HP。
    pub fn wall_hp_left(&self, x: i32, y: i32) -> u16 {
        let id = self.get_wall(x, y);
        let max = id.max_hp();
        if max == 0 || !self.in_bounds(x, y) {
            return 0;
        }
        self.wall_hp.get(&(x, y)).copied().unwrap_or(max)
    }

    pub fn wall_damage_ratio(&self, x: i32, y: i32) -> f32 {
        let id = self.get_wall(x, y);
        let max = id.max_hp();
        if max == 0 {
            return 0.0;
        }
        let left = self.wall_hp_left(x, y);
        1.0 - (left as f32 / max as f32)
    }

    /// 对背景墙造成伤害；打碎则清空并返回原墙。
    pub fn apply_wall_damage(&mut self, x: i32, y: i32, dmg: u16) -> Option<WallId> {
        if !self.in_bounds(x, y) || dmg == 0 {
            return None;
        }
        let id = self.get_wall(x, y);
        if !id.mineable() {
            return None;
        }
        let max = id.max_hp();
        let key = (x, y);
        let left = self.wall_hp.get(&key).copied().unwrap_or(max);
        let next = left.saturating_sub(dmg);
        if next == 0 {
            let old_visual = self.cell_visual_hash(x, y);
            self.wall_hp.remove(&key);
            self.walls[(y * self.width + x) as usize] = WallId::NONE;
            self.wall_frames.remove(&key);
            crate::tile_frame::stamp_walls_around(self, x, y);
            let new_visual = self.cell_visual_hash(x, y);
            self.note_cell_visual_change(x, y, old_visual, new_visual);
            Some(id)
        } else {
            self.wall_hp.insert(key, next);
            None
        }
    }

    pub fn set(&mut self, x: i32, y: i32, id: BlockId) {
        if !self.in_bounds(x, y) {
            return;
        }
        let old_visual = self.cell_visual_hash(x, y);
        let prev = self.blocks[(y * self.width + x) as usize];
        self.blocks[(y * self.width + x) as usize] = id;
        self.damage_hp.remove(&(x, y));
        self.frames.remove(&(x, y));
        if id == BlockId::WATER {
            // 外部裸 set 默认为源；精细水位走 set_water
            if prev != BlockId::WATER {
                self.fluid[(y * self.width + x) as usize] = FluidLevel::SOURCE;
            }
        } else {
            self.fluid[(y * self.width + x) as usize] = FluidLevel::SOURCE;
        }
        if prev == BlockId::SAPLING && id != BlockId::SAPLING {
            self.grow_t.remove(&(x, y));
        }
        if prev == BlockId::CHEST && id != BlockId::CHEST {
            if let Some(contents) = self.chests.remove(&(x, y)) {
                for item in contents.slots.into_iter().flatten() {
                    if let Some(id) = item.id {
                        if item.count > 0 {
                            self.spawn_drop_at_tile(x, y, id, item.count);
                        }
                    }
                }
            }
        }
        if prev == BlockId::SIGN && id != BlockId::SIGN {
            self.signs.remove(&(x, y));
        }
        if id == BlockId::SAPLING && prev != BlockId::SAPLING {
            let secs = 10.0 + (hash2(self.seed, self.width, x, y) % 90) as f32 * 0.1;
            self.grow_t.insert((x, y), secs);
        }
        if id == BlockId::CHEST && prev != BlockId::CHEST {
            self.chests.entry((x, y)).or_insert_with(ChestContents::empty);
        }
        crate::tile_frame::stamp_terrain_around(self, x, y);
        let new_visual = self.cell_visual_hash(x, y);
        self.note_cell_visual_change(x, y, old_visual, new_visual);
    }

    pub fn chest_at(&mut self, x: i32, y: i32) -> Option<&mut ChestContents> {
        if !self.in_bounds(x, y) || self.get(x, y) != BlockId::CHEST {
            return None;
        }
        Some(self.chests.entry((x, y)).or_insert_with(ChestContents::empty))
    }

    pub fn near_chest(&self, px: f32, py: f32, pw: f32, ph: f32) -> Option<(i32, i32)> {
        self.near_interact(px, py, pw, ph, tr_content::InteractKind::Chest)
    }

    /// 附近告示牌：优先带文字的牌格，否则任意 `InteractKind::Sign`。
    pub fn near_sign(&self, px: f32, py: f32, pw: f32, ph: f32) -> Option<(i32, i32)> {
        let cx = px + pw * 0.5;
        let cy = py + ph * 0.5;
        let tx = (cx / TILE).floor() as i32;
        let ty = (cy / TILE).floor() as i32;
        let mut fallback = None;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let x = tx + dx;
                let y = ty + dy;
                if !self.in_bounds(x, y) {
                    continue;
                }
                if self.signs.contains_key(&(x, y)) {
                    return Some((x, y));
                }
                if self.get(x, y).interact() == Some(tr_content::InteractKind::Sign)
                    && fallback.is_none()
                {
                    fallback = Some((x, y));
                }
            }
        }
        fallback
    }

    pub fn sign_text(&self, x: i32, y: i32) -> Option<&str> {
        self.signs.get(&(x, y)).map(|s| s.as_str())
    }

    fn is_door_tile(id: BlockId) -> bool {
        id.door_role().is_some()
    }

    /// 附近的门（关或开）。
    pub fn near_door(&self, px: f32, py: f32, pw: f32, ph: f32) -> Option<(i32, i32)> {
        let cx = px + pw * 0.5;
        let cy = py + ph * 0.5;
        let tx = (cx / TILE).floor() as i32;
        let ty = (cy / TILE).floor() as i32;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let x = tx + dx;
                let y = ty + dy;
                if self.in_bounds(x, y) && Self::is_door_tile(self.get(x, y)) {
                    return Some((x, y));
                }
            }
        }
        None
    }

    /// 改类型但保留帧（门开关用）。
    pub fn set_id_keep_frame(&mut self, x: i32, y: i32, id: BlockId) {
        if !self.in_bounds(x, y) {
            return;
        }
        let fr = self.frame(x, y);
        let old_visual = self.cell_visual_hash(x, y);
        let idx = (y * self.width + x) as usize;
        self.blocks[idx] = id;
        self.damage_hp.remove(&(x, y));
        if let Some((fx, fy)) = fr {
            self.frames.insert((x, y), (fx, fy));
        }
        let new_visual = self.cell_visual_hash(x, y);
        self.note_cell_visual_change(x, y, old_visual, new_visual);
    }

    /// 切换一扇门（同列相连的门格一起开/关）。返回是否改为打开。
    pub fn toggle_door_at(&mut self, x: i32, y: i32) -> Option<bool> {
        if !self.in_bounds(x, y) {
            return None;
        }
        let role = self.get(x, y).door_role()?;
        let opening = matches!(role, tr_content::DoorRole::Closed { .. });
        // 向上找到门顶。
        let mut y0 = y;
        while y0 > 0 && Self::is_door_tile(self.get(x, y0 - 1)) {
            y0 -= 1;
        }
        let mut y1 = y;
        while y1 + 1 < self.height() && Self::is_door_tile(self.get(x, y1 + 1)) {
            y1 += 1;
        }
        for ty in y0..=y1 {
            let Some(r) = self.get(x, ty).door_role() else {
                continue;
            };
            let target = match r {
                tr_content::DoorRole::Closed { opens_to } => opens_to,
                tr_content::DoorRole::Open { closes_to } => closes_to,
            };
            self.set_id_keep_frame(x, ty, target);
        }
        Some(opening)
    }

    /// 导出木箱（开发会话快照，不是 `.wld` 格式）。保留槽序号、netID、数量与词缀。
    pub fn encode_chests(&self) -> String {
        let mut entries: Vec<_> = self.chests.iter().collect();
        entries.sort_by_key(|((x, y), _)| (*x, *y));
        entries
            .into_iter()
            .map(|((x, y), chest)| {
                let body = chest
                    .slots
                    .iter()
                    .enumerate()
                    .filter_map(|(slot, item)| {
                        let it = item.as_ref()?;
                        (it.count > 0)
                            .then(|| format!("{slot}:{}:{}:{}", it.net_id, it.count, it.prefix))
                    })
                    .collect::<Vec<_>>()
                    .join("|");
                format!("{x},{y},{body}")
            })
            .collect::<Vec<_>>()
            .join(";")
    }

    pub fn decode_chests(&mut self, raw: &str, fixture_ids: bool) -> bool {
        self.chests.clear();
        if raw.is_empty() {
            return true;
        }
        for part in raw.split(';').filter(|s| !s.is_empty()) {
            let mut it = part.splitn(3, ',');
            let (Some(xs), Some(ys), Some(body)) = (it.next(), it.next(), it.next()) else {
                continue;
            };
            let Ok(x) = xs.parse::<i32>() else {
                continue;
            };
            let Ok(y) = ys.parse::<i32>() else {
                continue;
            };
            let mut chest = ChestContents::empty();
            let mut legacy_next = 0usize;
            for e in body.split('|').filter(|s| !s.is_empty()) {
                let fields: Vec<&str> = e.split(':').collect();
                let (slot, raw_id, count, prefix) = if fields.len() >= 4 {
                    let Ok(slot) = fields[0].parse::<usize>() else {
                        continue;
                    };
                    let Ok(net_id) = fields[1].parse::<i32>() else {
                        continue;
                    };
                    let Ok(n) = fields[2].parse::<u32>() else {
                        continue;
                    };
                    let Ok(prefix) = fields[3].parse::<u8>() else {
                        continue;
                    };
                    (slot, net_id, n, prefix)
                } else if fields.len() >= 2 {
                    let Ok(raw_id) = fields[0].parse::<i32>() else {
                        continue;
                    };
                    let Ok(n) = fields[1].parse::<u32>() else {
                        continue;
                    };
                    let prefix = fields
                        .get(2)
                        .and_then(|s| s.parse::<u8>().ok())
                        .unwrap_or(0);
                    let slot = legacy_next;
                    legacy_next += 1;
                    (slot, raw_id, n, prefix)
                } else {
                    continue;
                };
                if slot >= CHEST_SLOTS || count == 0 {
                    continue;
                }
                let id = if fixture_ids {
                    Some(ItemId::from_fixture_id(raw_id as u32))
                } else {
                    ItemId::from_net_id(raw_id)
                };
                chest.slots[slot] = Some(ChestItem {
                    net_id: raw_id,
                    id,
                    count,
                    prefix,
                });
            }
            self.chests.insert((self.wrap_tx(x), y), chest);
        }
        true
    }

    /// 树苗剩余生长秒数（调试 / HUD）。
    pub fn sapling_left(&self, x: i32, y: i32) -> Option<f32> {
        self.grow_t.get(&(self.wrap_tx(x), y)).copied()
    }

    /// 剩余 HP；满血时返回 `max_hp`。
    pub fn hp_left(&self, x: i32, y: i32) -> u16 {
        let id = self.get(x, y);
        let max = id.max_hp();
        if max == 0 || max == u16::MAX {
            return max;
        }
        let x = self.wrap_tx(x);
        self.damage_hp.get(&(x, y)).copied().unwrap_or(max)
    }

    /// 损坏比例 0..=1（0 完好，1 将碎）。
    pub fn damage_ratio(&self, x: i32, y: i32) -> f32 {
        let id = self.get(x, y);
        let max = id.max_hp();
        if max == 0 || max == u16::MAX {
            return 0.0;
        }
        let left = self.hp_left(x, y);
        1.0 - (left as f32 / max as f32)
    }

    /// 对格造成伤害。打碎则置空气并返回原方块；否则 `None`。
    pub fn apply_damage(&mut self, x: i32, y: i32, dmg: u16) -> Option<BlockId> {
        if !self.y_in_bounds(y) || dmg == 0 {
            return None;
        }
        let id = self.get(x, y);
        if !id.mineable() {
            return None;
        }
        let max = id.max_hp();
        let x = self.wrap_tx(x);
        let key = (x, y);
        let left = self.damage_hp.get(&key).copied().unwrap_or(max);
        let next = left.saturating_sub(dmg);
        if next == 0 {
            self.damage_hp.remove(&key);
            // 走 set 以触发木箱掉落物与树苗清理
            self.set(x, y, BlockId::AIR);
            Some(id)
        } else {
            self.damage_hp.insert(key, next);
            None
        }
    }

    /// 在格中心生成地面掉落。
    pub fn spawn_drop_at_tile(&mut self, tx: i32, ty: i32, item: ItemId, count: u32) {
        if count == 0 {
            return;
        }
        let tx = self.wrap_tx(tx);
        let x = tx as f32 * TILE + TILE * 0.5 - 4.0;
        let y = ty as f32 * TILE + TILE * 0.35;
        self.drops.push(GroundDrop { x, y, item, count });
    }

    /// 掉落物轻浮与落地（贴最近实心顶）。
    pub fn tick_drops(&mut self, dt: f32) {
        // 先收集落地判定，避免边借 blocks 边改 drops
        let mut grounded_y: Vec<(usize, Option<f32>)> = Vec::with_capacity(self.drops.len());
        for (i, d) in self.drops.iter().enumerate() {
            let foot = d.y + 10.0;
            let tx = self.wrap_tx((d.x / TILE).floor() as i32);
            let ty = (foot / TILE).floor() as i32;
            let snap = if self.y_in_bounds(ty) && self.get(tx, ty).blocks_motion() {
                Some(ty as f32 * TILE - 10.0)
            } else {
                None
            };
            grounded_y.push((i, snap));
        }
        let max_y = self.height as f32 * TILE - 12.0;
        for (i, snap) in grounded_y {
            let d = &mut self.drops[i];
            if let Some(y) = snap {
                d.y = y;
            } else {
                d.y += TILE * 6.0 * dt;
                if d.y > max_y {
                    d.y = max_y;
                }
            }
        }
    }

    /// 玩家碰撞盒附近拾取；返回拾取描述。
    pub fn try_pickup(&mut self, px: f32, py: f32, pw: f32, ph: f32) -> Vec<(ItemId, u32)> {
        let cx = px + pw * 0.5;
        let cy = py + ph * 0.5;
        let mut got = Vec::new();
        let mut i = 0;
        while i < self.drops.len() {
            let d = &self.drops[i];
            let dx = wrap_delta_x(cx, d.x + 4.0);
            let dy = (d.y + 5.0) - cy;
            let reach = TILE * 1.35;
            if dx.hypot(dy) <= reach {
                got.push((d.item, d.count));
                self.drops.swap_remove(i);
            } else {
                i += 1;
            }
        }
        got
    }

    pub fn has_block(&self, id: BlockId) -> bool {
        self.blocks.iter().any(|b| *b == id)
    }

    /// 玩家附近是否有工作台（制作站）。
    pub fn near_workbench(&self, px: f32, py: f32, pw: f32, ph: f32) -> bool {
        self.near_craft_station(px, py, pw, ph, tr_content::RecipeStation::Workbench)
    }

    pub fn near_furnace(&self, px: f32, py: f32, pw: f32, ph: f32) -> bool {
        self.near_craft_station(px, py, pw, ph, tr_content::RecipeStation::Furnace)
    }

    pub fn near_anvil(&self, px: f32, py: f32, pw: f32, ph: f32) -> bool {
        self.near_craft_station(px, py, pw, ph, tr_content::RecipeStation::Anvil)
    }

    pub fn near_bed(&self, px: f32, py: f32, pw: f32, ph: f32) -> Option<(i32, i32)> {
        self.near_interact(px, py, pw, ph, tr_content::InteractKind::Bed)
    }

    fn near_craft_station(
        &self,
        px: f32,
        py: f32,
        pw: f32,
        ph: f32,
        station: tr_content::RecipeStation,
    ) -> bool {
        self.near_interact(
            px,
            py,
            pw,
            ph,
            tr_content::InteractKind::CraftStation(station),
        )
        .is_some()
    }

    fn near_interact(
        &self,
        px: f32,
        py: f32,
        pw: f32,
        ph: f32,
        kind: tr_content::InteractKind,
    ) -> Option<(i32, i32)> {
        let cx = px + pw * 0.5;
        let cy = py + ph * 0.5;
        let tx = self.wrap_tx((cx / TILE).floor() as i32);
        let ty = (cy / TILE).floor() as i32;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let x = self.wrap_tx(tx + dx);
                let y = ty + dy;
                if self.get(x, y).interact() == Some(kind) {
                    return Some((x, y));
                }
            }
        }
        None
    }

    pub fn biome_at_x(&self, x: i32) -> BiomeId {
        let x = self.wrap_tx(x);
        let y = self.surface_at(x).saturating_sub(1).max(0);
        self.biome_from_tiles(x, y)
    }

    /// 含深度：靠近熔岩线 / 底部或灰烬带时为地狱。
    pub fn biome_at_xy(&self, x: i32, y: i32) -> BiomeId {
        let x = self.wrap_tx(x);
        let y = y.clamp(0, self.height.max(1) - 1);
        if y >= self.lava_line {
            return BiomeId::Underworld;
        }
        self.biome_from_tiles(x, y)
    }

    /// 按玩家附近物块计票定群系；票不够时回落种子分段（程序化世界空区）。
    fn biome_from_tiles(&self, x: i32, y: i32) -> BiomeId {
        let mut desert = 0u32;
        let mut tundra = 0u32;
        let mut jungle = 0u32;
        let mut underworld = 0u32;
        let mut forest = 0u32;
        let rx = 24;
        let ry = 12;
        for dy in -ry..=ry {
            for dx in -rx..=rx {
                let id = self.get(x + dx, y + dy);
                if id == BlockId::AIR || id.is_fluid() {
                    continue;
                }
                match crate::biome::biome_tile_vote(id.0) {
                    Some(BiomeId::Desert) => desert += 1,
                    Some(BiomeId::Tundra) => tundra += 1,
                    Some(BiomeId::Jungle) => jungle += 1,
                    Some(BiomeId::Underworld) => underworld += 1,
                    Some(BiomeId::Forest) | Some(BiomeId::Meadow) => forest += 1,
                    None => {}
                }
            }
        }
        let thresh = 18u32;
        if underworld >= thresh {
            return BiomeId::Underworld;
        }
        let best = [
            (jungle, BiomeId::Jungle),
            (desert, BiomeId::Desert),
            (tundra, BiomeId::Tundra),
            (forest, BiomeId::Forest),
        ];
        let mut top = (0u32, BiomeId::Meadow);
        for (n, id) in best {
            if n > top.0 {
                top = (n, id);
            }
        }
        if top.0 >= thresh {
            return top.1;
        }
        if forest >= 8 {
            return BiomeId::Meadow;
        }
        biome_at(self.seed, x, self.width)
    }

    pub fn surface_at(&self, x: i32) -> i32 {
        let x = self.wrap_tx(x);
        if let Some(&y) = self.surface_y.get(x as usize) {
            return y;
        }
        // 旧存档无剖面时按列扫描首块实心。
        for y in 0..self.height {
            if self.get(x, y).solid() {
                return y;
            }
        }
        self.surface_level
    }

    /// 按当前方块表重建每列地表剖面（小世界 / 测试）。
    pub fn rebuild_surface_profile(&mut self) {
        self.rebuild_surface_columns(0, self.width - 1);
        let mut sum_s = 0i64;
        let mut sum_r = 0i64;
        for x in 0..self.width {
            sum_s += self.surface_y[x as usize] as i64;
            sum_r += self.rock_y[x as usize] as i64;
        }
        if self.width > 0 {
            self.surface_level = (sum_s / self.width as i64) as i32;
            self.rock_level = (sum_r / self.width as i64) as i32;
        }
        self.lava_line = ((self.height as f32 * 0.8) as i32).min(self.height - 8);
    }

    /// 用已有 `surface_level` / `rock_level` 填平剖面（大世界进档用，O(宽)）。
    pub fn fill_surface_profile_from_levels(&mut self) {
        let w = self.width.max(0) as usize;
        self.surface_y = vec![self.surface_level; w];
        self.rock_y = vec![self.rock_level; w];
    }

    /// 只重扫 `[x0, x1]` 列的地表 / 岩石剖面。
    pub fn rebuild_surface_columns(&mut self, x0: i32, x1: i32) {
        if self.surface_y.len() != self.width as usize {
            self.surface_y = vec![self.surface_level; self.width.max(0) as usize];
        }
        if self.rock_y.len() != self.width as usize {
            self.rock_y = vec![self.rock_level; self.width.max(0) as usize];
        }
        let x0 = x0.max(0);
        let x1 = x1.min(self.width - 1);
        for x in x0..=x1 {
            let mut sy = self.surface_level;
            for y in 0..self.height {
                if self.get(x, y).solid() {
                    sy = y;
                    break;
                }
            }
            self.surface_y[x as usize] = sy;
            let mut ry = (sy + ((self.height - sy) * 2) / 5).min(self.height - 1);
            for y in sy..self.height {
                if self.get(x, y) == BlockId::STONE {
                    ry = y;
                    break;
                }
            }
            self.rock_y[x as usize] = ry.max(sy + 2);
        }
    }

    pub fn spawn_pos(&self) -> (f32, f32) {
        let tx = self.wrap_tx(self.spawn_tx);
        let sh = if self.in_bounds(tx, self.spawn_ty) && self.spawn_ty > 0 {
            self.spawn_ty
        } else {
            self.surface_at(tx)
        };
        let feet_y = sh as f32 * TILE;
        let x = tx as f32 * TILE + (TILE - PLAYER_HIT_W) * 0.5;
        (x, feet_y - PLAYER_HIT_H)
    }

    /// 导出方块表（存档）。
    pub fn encode_blocks(&self) -> String {
        self.blocks
            .iter()
            .map(|b| b.0.to_string())
            .collect::<Vec<_>>()
            .join(",")
    }

    pub fn encode_walls(&self) -> String {
        self.walls
            .iter()
            .map(|w| w.0.to_string())
            .collect::<Vec<_>>()
            .join(",")
    }

    /// 稀疏导出水位（仅水格）。
    pub fn encode_fluids(&self) -> String {
        let mut parts = Vec::new();
        for y in 0..self.height {
            for x in 0..self.width {
                if self.get(x, y) != BlockId::WATER {
                    continue;
                }
                let lv = self.fluid_level(x, y).0;
                parts.push(format!("{x},{y},{lv}"));
            }
        }
        parts.join(";")
    }

    pub fn decode_fluids(&mut self, raw: &str) -> bool {
        // 缺省：所有水格视为源
        for y in 0..self.height {
            for x in 0..self.width {
                let idx = (y * self.width + x) as usize;
                if self.blocks[idx] == BlockId::WATER {
                    self.fluid[idx] = FluidLevel::SOURCE;
                }
            }
        }
        if raw.is_empty() {
            return true;
        }
        for part in raw.split(';').filter(|s| !s.is_empty()) {
            let mut it = part.splitn(3, ',');
            let (Some(xs), Some(ys), Some(ls)) = (it.next(), it.next(), it.next()) else {
                continue;
            };
            let Ok(x) = xs.parse::<i32>() else {
                continue;
            };
            let Ok(y) = ys.parse::<i32>() else {
                continue;
            };
            let Ok(lv) = ls.parse::<u8>() else {
                continue;
            };
            if !self.y_in_bounds(y) {
                continue;
            }
            let x = self.wrap_tx(x);
            if self.get(x, y) == BlockId::WATER {
                let idx = self.cell_idx(x, y);
                self.fluid[idx] = FluidLevel(lv).clamp_valid();
            }
        }
        true
    }

    /// 从存档恢复方块表。
    ///
    /// `fixture_ids` 为真时按旧夹具编号迁移；否则数值已是当前身份。
    pub fn decode_blocks(&mut self, raw: &str, fixture_ids: bool) -> bool {
        let expect = (self.width * self.height) as usize;
        let vals: Vec<u32> = raw
            .split(',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        if vals.len() != expect {
            return false;
        }
        if self.fluid.len() != expect {
            self.fluid = vec![FluidLevel::SOURCE; expect];
        }
        for (i, v) in vals.into_iter().enumerate() {
            self.blocks[i] = if fixture_ids {
                BlockId::from_fixture_id(v)
            } else {
                BlockId(v)
            };
            if self.blocks[i] != BlockId::WATER {
                self.fluid[i] = FluidLevel::SOURCE;
            }
        }
        self.damage_hp.clear();
        self.grow_t.clear();
        self.drops.clear();
        self.rebuild_surface_profile();
        self.promote_living_trees();
        self.frames.clear();
        crate::tile_frame::stamp_terrain_all(self);
        crate::tree_frame::stamp_frames(self);
        for y in 0..self.height {
            for x in 0..self.width {
                if self.get(x, y) == BlockId::SAPLING {
                    let secs = 10.0 + (hash2(self.seed, self.width, x, y) % 90) as f32 * 0.1;
                    self.grow_t.insert((x, y), secs);
                }
            }
        }
        true
    }

    /// 旧存档：地表上的实心 `WOOD` 树干升为可穿越 `TREE`，并清掉假 `LEAF` 树冠格。
    fn promote_living_trees(&mut self) {
        for x in 0..self.width {
            let mut y = 1;
            while y < self.height - 1 {
                if self.get(x, y) != BlockId::WOOD {
                    y += 1;
                    continue;
                }
                let top = y;
                while y < self.height && self.get(x, y) == BlockId::WOOD {
                    y += 1;
                }
                let height = y - top;
                if height < 3 {
                    continue;
                }
                let soil = self.get(x, y);
                if !matches!(
                    soil,
                    BlockId::GRASS | BlockId::DIRT | BlockId::SNOW | BlockId::SAND
                ) {
                    continue;
                }
                for ty in top..y {
                    self.set(x, ty, BlockId::TREE);
                }
                // 清掉旧假叶冠占位。
                for dy in -3i32..=2 {
                    for dx in -3i32..=3 {
                        let lx = self.wrap_tx(x + dx);
                        let ly = top + dy;
                        if self.y_in_bounds(ly) && self.get(lx, ly) == BlockId::LEAF {
                            self.set(lx, ly, BlockId::AIR);
                        }
                    }
                }
            }
        }
        // 已是 TREE 的柱旁残留假叶也清掉。
        for x in 0..self.width {
            for y in 0..self.height {
                if self.get(x, y) != BlockId::LEAF {
                    continue;
                }
                let mut near_tree = false;
                for dx in -2..=2 {
                    for dy in -2..=2 {
                        if self.get(self.wrap_tx(x + dx), y + dy) == BlockId::TREE {
                            near_tree = true;
                        }
                    }
                }
                if near_tree {
                    self.set(x, y, BlockId::AIR);
                }
            }
        }
    }

    pub fn decode_walls(&mut self, raw: &str, fixture_ids: bool) -> bool {
        let expect = (self.width * self.height) as usize;
        let vals: Vec<u8> = raw
            .split(',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        if vals.len() != expect {
            return false;
        }
        for (i, v) in vals.into_iter().enumerate() {
            self.walls[i] = if fixture_ids {
                WallId::from_fixture_id(v)
            } else {
                WallId(v)
            };
        }
        self.wall_frames.clear();
        crate::tile_frame::stamp_walls_all(self);
        true
    }
}

/// 有限边界哈希（生长 / 草皮抽样用）。
fn hash2(seed: u64, width: i32, x: i32, y: i32) -> u64 {
    let x = x.clamp(0, width) as u64;
    let mut v =
        seed ^ x.wrapping_mul(0x9E3779B97F4A7C15) ^ (y as u64).wrapping_mul(0xBF58476D1CE4E5B9);
    v = (v ^ (v >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    v ^ (v >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_content::queries::NpcQueries;

    #[test]
    fn logical_tile_is_16_and_display_is_integer_2x() {
        assert_eq!(TILE, 16.0);
        assert_eq!(DISPLAY_SCALE, 2);
        assert_eq!(screen_len(TILE), 32.0);
        assert_eq!(screen_of(TILE, 0.0), 32.0);
        assert_eq!(world_of_screen(32.0, 0.0), TILE);
        assert_eq!(view_extent(1280.0), 640.0);
        let back = world_of_screen(screen_of(48.0, 10.0), 10.0);
        assert!((back - 48.0).abs() < 1e-4);
    }

    #[test]
    fn living_tree_has_no_fake_leaf_crown() {
        let world = World::generate(7);
        let mut trees = 0;
        let mut leaves = 0;
        for x in 0..WORLD_W {
            for y in 0..WORLD_H {
                match world.get(x, y) {
                    BlockId::TREE => trees += 1,
                    BlockId::LEAF => leaves += 1,
                    _ => {}
                }
            }
        }
        assert!(trees > 0, "生成世界应有树干");
        assert_eq!(leaves, 0, "树冠不得占用假 LEAF 格");
        assert!(!BlockId::TREE.blocks_motion());
        assert!(!BlockId::TREE.solid());
        assert_eq!(BlockId::TREE.drop_item(), Some(ItemId::WOOD));
        assert!(BlockId::WOOD.blocks_motion());
        assert_eq!(BlockId::TREES.0, 5, "须与 TileID.Trees");
        assert_eq!(BlockId::DIRT.0, 0, "须与 TileID.Dirt");
        assert_eq!(BlockId::WOOD.0, 30, "须与 TileID.WoodBlock");
        assert_eq!(BlockId::AIR.0, u32::MAX, "空气不是类型 0");
        assert!(BlockId::TREES.is_tree());
        assert_eq!(BlockId::from_fixture_id(1), BlockId::DIRT);
        assert_eq!(BlockId::from_fixture_id(0), BlockId::AIR);
        assert_eq!(BlockId::from_fixture_id(6), BlockId::WOOD);
        assert_eq!(ItemId::DIRT.0, 2, "须与 ItemID.DirtBlock");
        assert_eq!(ItemId::WOOD.0, 9, "须与 ItemID.Wood");
        assert_eq!(ItemId::from_fixture_id(1), ItemId::DIRT);
        assert_eq!(ItemId::from_fixture_id(6), ItemId::WOOD);
        assert_eq!(ItemId::from_fixture_id(9), ItemId::SAPLING);
        assert_eq!(ItemId::COPPER_ORE.as_block(), Some(BlockId::COPPER_ORE));
        assert_eq!(ItemId::ROPE.as_block(), Some(BlockId::ROPE));
        assert_eq!(ItemId::STONE_WALL.as_wall(), Some(WallId::STONE));
        assert!(ItemId::DIRT.as_wall().is_none());
        assert_eq!(ItemId::COPPER_PICK.mine_power(), Some(35));
        assert_eq!(ItemId::IRON_PICK.mine_power(), Some(40));
        assert_eq!(ItemId::IRON_HAMMER.hammer_power(), Some(40));
        assert_eq!(ItemId::COPPER_AXE.axe_power(), Some(7));
        assert_eq!(ItemId::GEL.heal_amount(), None);
        assert_eq!(ItemId::LESSER_HEALING_POTION.heal_amount(), Some(50.0));
        assert_eq!(ItemId::LESSER_MANA_POTION.mana_amount(), Some(50.0));
        assert_eq!(ItemId::LESSER_MANA_POTION.heal_amount(), None);
        assert_eq!(ItemId::COPPER_COIN.bag_bonus_slots(), 0);
        assert!(ItemId::GRAPPLE.is_grapple());
        assert!(ItemId::WOOD_HAMMER.is_hammer());
        assert!(ItemId::CLOUD_BOTTLE.is_accessory());
        assert!(!ItemId::WOOD.is_accessory());
        assert_eq!(
            tr_types::NpcId::BLUE_SLIME.texture_file(),
            Some(1),
            "须与 NPCID.BlueSlime 贴图号"
        );
        assert_eq!(tr_types::NpcId::GUIDE.texture_file(), Some(22));
        assert_eq!(tr_types::NpcId::GUIDE.label(), "向导");
        let wood_sword = ItemId::WOOD_SWORD.weapon().unwrap();
        assert_eq!(wood_sword.damage, 7.0);
        assert_eq!(wood_sword.interval, 20.0 / 60.0);
        assert_eq!(wood_sword.knockback, 5.0);
        let copper_pick = ItemId::COPPER_PICK.weapon().unwrap();
        assert_eq!(copper_pick.damage, 4.0);
        assert_eq!(copper_pick.interval, 15.0 / 60.0);
        assert_eq!(copper_pick.knockback, 2.0);
        let copper_sword = ItemId::COPPER_SWORD.weapon().unwrap();
        assert_eq!(copper_sword.damage, 5.0);
        assert_eq!(copper_sword.interval, 13.0 / 60.0);
        assert_eq!(copper_sword.reach_or_speed, 2.1);
        assert_eq!(copper_sword.projectile, Some(938));
        let iron_sword = ItemId::IRON_SWORD.weapon().unwrap();
        assert_eq!(iron_sword.damage, 8.0);
        assert_eq!(iron_sword.projectile, Some(940));
        let wood_bow = ItemId::WOOD_BOW.weapon().unwrap();
        assert_eq!(wood_bow.damage, 4.0);
        assert_eq!(wood_bow.interval, 30.0 / 60.0);
        assert_eq!(wood_bow.knockback, 2.0);
        assert_eq!(wood_bow.reach_or_speed, 6.1);
        assert_eq!(wood_bow.projectile, Some(1));
        assert_eq!(wood_bow.ammo, Some(ItemId::WOOD_ARROW));
        assert_eq!(ItemId::CLOUD_BOTTLE.label(), "云朵瓶");
        assert_eq!(
            ItemId::COPPER_HELMET.armor_slot(),
            Some(tr_types::ArmorSlot::Head)
        );
        assert_eq!(
            ItemId::COPPER_CHAINMAIL.armor_slot(),
            Some(tr_types::ArmorSlot::Body)
        );
        assert_eq!(
            ItemId::COPPER_GREAVES.armor_slot(),
            Some(tr_types::ArmorSlot::Legs)
        );
        assert_eq!(ItemId::COPPER_HELMET.defense_value(), 1);
        assert_eq!(ItemId::COPPER_CHAINMAIL.defense_value(), 2);
        assert_eq!(ItemId::COPPER_GREAVES.defense_value(), 1);
        assert_eq!(ItemId::COPPER_CHAINMAIL.label(), "铜链甲");
        let reg = tr_content::try_content().expect("内容注册表已安装");
        let recipe = |key: &str| {
            reg.recipes()
                .iter()
                .find(|r| r.key == key)
                .unwrap_or_else(|| panic!("缺少原版配方 {key}"))
        };
        let arrow = recipe("terraria:wood_arrow");
        assert_eq!(arrow.output_count, 25);
        assert_eq!(arrow.station, tr_content::RecipeStation::Workbench);
        assert_eq!(
            arrow.inputs,
            vec![(ItemId::WOOD, 1), (ItemId::STONE, 1)]
        );
        let bow = recipe("terraria:wood_bow");
        assert_eq!(bow.inputs, vec![(ItemId::WOOD, 10)]);
        let pick = recipe("terraria:copper_pickaxe");
        assert_eq!(
            pick.inputs,
            vec![(ItemId::COPPER_BAR, 8), (ItemId::WOOD, 4)]
        );
        let helmet = recipe("terraria:copper_helmet");
        assert_eq!(helmet.output, ItemId::COPPER_HELMET);
        assert_eq!(helmet.inputs, vec![(ItemId::COPPER_BAR, 12)]);
        assert_eq!(helmet.station, tr_content::RecipeStation::Anvil);
        let chainmail = recipe("terraria:copper_chainmail");
        assert_eq!(chainmail.output, ItemId::COPPER_CHAINMAIL);
        assert_eq!(chainmail.inputs, vec![(ItemId::COPPER_BAR, 20)]);
        assert_eq!(chainmail.station, tr_content::RecipeStation::Anvil);
        let greaves = recipe("terraria:copper_greaves");
        assert_eq!(greaves.output, ItemId::COPPER_GREAVES);
        assert_eq!(greaves.inputs, vec![(ItemId::COPPER_BAR, 16)]);
        assert_eq!(greaves.station, tr_content::RecipeStation::Anvil);
        assert!(reg.recipes().iter().all(|r| r.key != "terraria:cloud_bottle"
            && r.key != "terraria:grapple"
            && r.key != "terraria:bed"
            && r.key != "terraria:rope"
            && r.key != "terraria:copper_pick"));
        assert_eq!(ItemId::WOOD.label(), "木材");
        assert_eq!(ItemId::IRON_ANVIL.label(), "铁砧");
    }

    #[test]
    fn old_wood_trunk_promotes_to_passable_tree() {
        let mut world = World::generate(11);
        let mut sample = None;
        'scan: for x in 0..WORLD_W {
            for y in 2..WORLD_H - 2 {
                // 只取样真正的树干段，跳过单格侧枝。
                if world.get(x, y - 1) != BlockId::TREE
                    && world.get(x, y) == BlockId::TREE
                    && world.get(x, y + 1) == BlockId::TREE
                    && world.get(x, y + 2) == BlockId::TREE
                {
                    sample = Some((x, y));
                    break 'scan;
                }
            }
        }
        let (x, y) = sample.expect("应有树");
        let mut top = y;
        while top > 1 && world.get(x, top - 1) == BlockId::TREE {
            top -= 1;
        }
        let mut bot = y;
        while bot + 1 < WORLD_H && world.get(x, bot + 1) == BlockId::TREE {
            bot += 1;
        }
        for ty in top..=bot {
            world.set(x, ty, BlockId::WOOD);
        }
        world.promote_living_trees();
        assert_eq!(world.get(x, y), BlockId::TREE);
        assert!(!world.get(x, y).blocks_motion());

        world.set(4, WORLD_H - 3, BlockId::WOOD);
        world.promote_living_trees();
        assert_eq!(world.get(4, WORLD_H - 3), BlockId::WOOD);
    }

    #[test]
    fn layered_terrain_has_dirt_over_stone_and_caves() {
        let world = World::generate(42);
        assert!(world.surface_level > 8);
        assert!(world.rock_level > world.surface_level + 4);
        assert!(world.lava_line > world.rock_level);

        let mut dirt = 0u32;
        let mut stone = 0u32;
        let mut air_below = 0u32;
        let mut copper = 0u32;
        let mut iron = 0u32;
        let mut sand = 0u32;
        for x in 0..WORLD_W {
            let sy = world.surface_at(x);
            let ry = world.rock_y[x as usize];
            assert!(ry > sy, "列 {x}: rock {ry} 应低于 surface {sy}");
            for y in sy..ry.min(sy + 8) {
                let id = world.get(x, y);
                if id == BlockId::DIRT || id == BlockId::GRASS {
                    dirt += 1;
                }
            }
            for y in ry..world.lava_line.min(ry + 20) {
                match world.get(x, y) {
                    BlockId::STONE => stone += 1,
                    BlockId::AIR | BlockId::WATER => air_below += 1,
                    BlockId::COPPER_ORE => copper += 1,
                    BlockId::IRON_ORE => iron += 1,
                    BlockId::SAND => sand += 1,
                    _ => {}
                }
            }
        }
        assert!(dirt > 100, "表层应有泥土/草: {dirt}");
        assert!(stone > 200, "岩石层应有石头: {stone}");
        assert!(air_below > 20, "地下应有洞穴空气: {air_below}");
        assert!(copper + iron > 5, "应有铜/铁矿脉: cu={copper} fe={iron}");
        assert!(sand > 0, "沙漠或海底应有沙: {sand}");
        let mut ocean = 0u32;
        let shore = (WORLD_W as f64 * 0.12) as i32;
        for x in 1..shore {
            for y in 0..WORLD_H {
                if world.get(x, y) == BlockId::WATER {
                    ocean += 1;
                }
            }
        }
        assert!(ocean > 10, "左侧海洋应有水: {ocean}");
        let mut wide = 0u32;
        for x in 1..WORLD_W - 1 {
            for y in world.rock_level..world.lava_line {
                if world.get(x, y) == BlockId::AIR
                    && (world.get(x - 1, y) == BlockId::AIR || world.get(x + 1, y) == BlockId::AIR)
                {
                    wide += 1;
                }
            }
        }
        assert!(wide > 5, "洞穴应横向展开: {wide}");
    }

    #[test]
    fn tree_frames_are_stored_with_the_trunk() {
        let mut world = World::generate(7);
        let mut sample = None;
        for x in 0..WORLD_W {
            for y in 0..WORLD_H {
                if world.get(x, y) != BlockId::TREE {
                    continue;
                }
                let (fx, fy) = world.frame(x, y).expect("树干必须带已写入的帧");
                assert!(
                    matches!(fx, 0 | 22 | 44 | 66 | 88 | 110),
                    "frameX 应为原版 22px 步长帧号，得到 {fx}"
                );
                assert!(
                    matches!(fy, 0 | 22 | 44 | 66 | 88 | 110 | 132 | 154 | 176 | 198 | 220 | 242),
                    "frameY 应为原版树干/枝/冠帧号，得到 {fy}"
                );
                sample = Some((x, y));
            }
        }
        let (x, y) = sample.expect("应有树");
        world.set(x, y, BlockId::AIR);
        assert!(world.frame(x, y).is_none());
    }

    #[test]
    fn terrain_stamps_neighbor_frames() {
        tr_content::register_play_content();
        let world = World::generate(4);
        let mut dirt = 0;
        let mut framed = 0;
        for y in 0..world.height() {
            for x in 0..world.width() {
                let id = world.get(x, y);
                if !matches!(
                    id,
                    BlockId::DIRT
                        | BlockId::GRASS
                        | BlockId::STONE
                        | BlockId::SAND
                        | BlockId::SNOW
                        | BlockId::COPPER_ORE
                        | BlockId::IRON_ORE
                ) {
                    continue;
                }
                dirt += 1;
                if world.frame(x, y).is_some() {
                    framed += 1;
                }
            }
        }
        assert!(dirt > 0, "应有泥土类地形");
        assert_eq!(framed, dirt, "地形格都必须写入邻接帧");
    }

    #[test]
    fn walls_stamp_neighbor_frames() {
        tr_content::register_play_content();
        let world = World::generate(5);
        let mut walls = 0;
        let mut framed = 0;
        for y in 0..world.height() {
            for x in 0..world.width() {
                if world.get_wall(x, y) == tr_types::WallId::NONE {
                    continue;
                }
                walls += 1;
                if world.wall_frame(x, y).is_some() {
                    framed += 1;
                }
            }
        }
        assert!(walls > 0, "应有背景墙");
        assert_eq!(framed, walls, "墙格都必须写入邻接帧");
    }
}
