//! 内容注册表。
//!
//! - 运行时数值 ID 仍存世界格里（省空间、存档稳）。
//! - 字符串 `key`（如 `terraria:dirt`）是 mod 稳定标识。
//! - 玩法行由 [`crate::ContentModule`] 在启动时登记，不从仓库内表文件灌入。

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, OnceLock};

use spark_types::{ErrorArg, ErrorArgs};

use tr_types::{ArmorSlot, BlockId, ItemId, NpcId, WallId, WeaponStats};

static CONTENT: OnceLock<ContentRegistry> = OnceLock::new();

/// 内容注册表结构化错误。`Display` 只输出稳定码。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentError {
    Sealed,
    DuplicateBlockKey { key: String },
    BlockIdTaken { id: u32 },
    UnknownBlockKey { key: String },
    BlockIdMissing { id: u32 },
    DuplicateItemKey { key: String },
    ItemIdTaken { id: u32 },
    UnknownItemKey { key: String },
    ItemIdMissing { id: u32 },
}

impl ContentError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Sealed => "tr.content.sealed",
            Self::DuplicateBlockKey { .. } => "tr.content.duplicate_block_key",
            Self::BlockIdTaken { .. } => "tr.content.block_id_taken",
            Self::UnknownBlockKey { .. } => "tr.content.unknown_block_key",
            Self::BlockIdMissing { .. } => "tr.content.block_id_missing",
            Self::DuplicateItemKey { .. } => "tr.content.duplicate_item_key",
            Self::ItemIdTaken { .. } => "tr.content.item_id_taken",
            Self::UnknownItemKey { .. } => "tr.content.unknown_item_key",
            Self::ItemIdMissing { .. } => "tr.content.item_id_missing",
        }
    }

    /// 供 VM native 映射的短令牌（非用户句子）。
    pub fn reason(&self) -> &'static str {
        match self {
            Self::Sealed => "sealed",
            Self::DuplicateBlockKey { .. } => "duplicate_block_key",
            Self::BlockIdTaken { .. } => "block_id_taken",
            Self::UnknownBlockKey { .. } => "unknown_block_key",
            Self::BlockIdMissing { .. } => "block_id_missing",
            Self::DuplicateItemKey { .. } => "duplicate_item_key",
            Self::ItemIdTaken { .. } => "item_id_taken",
            Self::UnknownItemKey { .. } => "unknown_item_key",
            Self::ItemIdMissing { .. } => "item_id_missing",
        }
    }

    pub fn args(&self) -> ErrorArgs {
        match self {
            Self::Sealed => ErrorArgs::new(),
            Self::DuplicateBlockKey { key } | Self::UnknownBlockKey { key } => {
                ErrorArgs::new().with("key", ErrorArg::String(Arc::from(key.as_str())))
            }
            Self::DuplicateItemKey { key } | Self::UnknownItemKey { key } => {
                ErrorArgs::new().with("key", ErrorArg::String(Arc::from(key.as_str())))
            }
            Self::BlockIdTaken { id }
            | Self::BlockIdMissing { id }
            | Self::ItemIdTaken { id }
            | Self::ItemIdMissing { id } => {
                ErrorArgs::new().with("id", ErrorArg::Unsigned(u64::from(*id)))
            }
        }
    }
}

impl fmt::Display for ContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for ContentError {}

/// 取得已安装的全局内容表。须先 [`install`]。
pub fn content() -> &'static ContentRegistry {
    CONTENT
        .get()
        .expect("内容表未安装：启动时调用 boot_content / install()")
}

pub fn try_content() -> Option<&'static ContentRegistry> {
    CONTENT.get()
}

/// 安装内容表（进程内一次）。
pub fn install(registry: ContentRegistry) {
    let _ = CONTENT.set(registry);
}

pub fn is_installed() -> bool {
    CONTENT.get().is_some()
}

/// 网格取贴图时的面类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockFaceKind {
    Top,
    Bottom,
    Side,
}

/// 方块定义。
#[derive(Debug, Clone)]
pub struct BlockDef {
    pub key: String,
    pub name: String,
    pub solid: bool,
    pub blocks_motion: bool,
    pub ladder: bool,
    pub replaceable: bool,
    pub max_hp: u16,
    pub light_radius: i32,
    pub mine_power_need: Option<u16>,
    pub drop: Option<ItemId>,
    pub color: [f32; 4],
    /// 默认贴图（相对 mod 根，如 `textures/dirt.png`）。
    pub texture: String,
    pub texture_top: String,
    pub texture_side: String,
    pub texture_bottom: String,
    /// 是否自然树干（Trees 一类；树冠走特殊绘制）。
    pub is_tree: bool,
    /// 是否 frame-important（放置时带 `frameX` / `frameY`）。
    pub frame_important: bool,
    /// `Tiles_N` 文件编号。`None` 表示没有这张图。
    pub texture_file: Option<u32>,
    /// 只挡自上而下的脚。
    pub is_platform: bool,
    /// 液体占位（水等）。
    pub is_fluid: bool,
    /// 是否按邻格规则切地形图集（泥土、石头一类）。
    pub framed_terrain: bool,
    /// 是否计入房屋室内可通行面积。
    pub house_space: bool,
    /// 是否满足房屋家具要求。
    pub house_furniture: bool,
    /// 玩家交互种类。
    pub interact: Option<InteractKind>,
    /// 门开关角色（含配对目标）。
    pub door_role: Option<DoorRole>,
}

/// 物块交互语义（玩法只认此枚举，不认具体 `BlockId`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractKind {
    /// 容器。
    Chest,
    /// 告示牌。
    Sign,
    /// 门。
    Door,
    /// 床（休息 / 重生点）。
    Bed,
    /// 制作站。
    CraftStation(crate::recipes::RecipeStation),
}

/// 门的开合角色与配对目标。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorRole {
    /// 关着的门；`opens_to` 为打开后的类型。
    Closed {
        /// 打开后变成的物块。
        opens_to: BlockId,
    },
    /// 开着的门；`closes_to` 为关上后的类型。
    Open {
        /// 关上后变成的物块。
        closes_to: BlockId,
    },
}

impl BlockDef {
    pub fn emits_light(&self) -> bool {
        self.light_radius > 0
    }

    pub fn mineable(&self) -> bool {
        self.max_hp > 0 && self.max_hp < u16::MAX
    }

    pub fn texture_for(&self, face: BlockFaceKind) -> &str {
        let specific = match face {
            BlockFaceKind::Top => &self.texture_top,
            BlockFaceKind::Side => &self.texture_side,
            BlockFaceKind::Bottom => &self.texture_bottom,
        };
        if specific.is_empty() {
            &self.texture
        } else {
            specific
        }
    }
}

/// 物品定义。
#[derive(Debug, Clone)]
pub struct ItemDef {
    pub key: String,
    pub name: String,
    pub places: Option<BlockId>,
    pub wall: Option<WallId>,
    pub heal: Option<f32>,
    /// 原版 `Item.healMana`：饮用后回复的魔力。
    pub mana: Option<f32>,
    pub mine_power: Option<u16>,
    /// 护甲部位；仅护甲件有值。
    pub armor_slot: Option<ArmorSlot>,
    /// 原版 `Item.defense`。
    pub defense: u16,
    pub weapon: Option<WeaponStats>,
    pub color: [f32; 3],
    pub in_palette: bool,
    /// 图标贴图路径。
    pub texture: String,
    /// `Item_N` 文件编号。`None` 表示没有这张图。
    pub texture_file: Option<u32>,
    /// 持有时额外背包格（布袋等）。
    pub bag_bonus_slots: u32,
    /// 钩爪。
    pub is_grapple: bool,
    /// 锤：优先处理背景墙。
    pub is_hammer: bool,
    /// 原版 `Item.hammer` 锤力（0 表示不可锤）。
    pub hammer_power: u16,
    /// 原版 `Item.axe` 斧力（0 表示不可砍树）。
    pub axe_power: u16,
    /// 可装备到饰品槽。
    pub is_accessory: bool,
}

/// 背景墙定义。
#[derive(Debug, Clone)]
pub struct WallDef {
    pub key: String,
    pub name: String,
    pub max_hp: u16,
    pub drop: Option<ItemId>,
    /// `Wall_N` 文件编号。
    pub texture_file: Option<u32>,
}

/// NPC 定义。
#[derive(Debug, Clone)]
pub struct NpcDef {
    pub key: String,
    pub name: String,
    /// `NPC_N` 文件编号。
    pub texture_file: Option<u32>,
}

/// 内容注册表。
#[derive(Debug, Clone, Default)]
pub struct ContentRegistry {
    blocks: Vec<Option<BlockDef>>,
    items: Vec<Option<ItemDef>>,
    walls: Vec<Option<WallDef>>,
    npcs: Vec<Option<NpcDef>>,
    pub(crate) recipes: Vec<crate::RecipeDef>,
    block_keys: HashMap<String, BlockId>,
    item_keys: HashMap<String, ItemId>,
    wall_keys: HashMap<String, WallId>,
    npc_keys: HashMap<String, NpcId>,
    palette: Vec<ItemId>,
    next_block: u32,
    next_item: u32,
    sealed: bool,
    /// 模块登记顺序（仅诊断与内容图指纹）。
    modules: Vec<String>,
    /// 冻结时算出的内容图指纹。未冻结为 0。
    content_hash: u64,
    /// 已占用的覆盖字段。键为 `种类\0key\0字段`。
    overlay_claims: HashSet<String>,
}

impl ContentRegistry {
    pub fn new() -> Self {
        let mut me = Self::default();
        me.blocks.push(None);
        me.next_block = 1;
        me.next_item = 1;
        me
    }

    pub fn sealed(&self) -> bool {
        self.sealed
    }

    /// 记录参与启动的模块名。须在 `seal` 前调用。
    pub fn note_module(&mut self, name: impl Into<String>) {
        if !self.sealed {
            self.modules.push(name.into());
        }
    }

    /// 已记录的模块名。
    pub fn modules(&self) -> &[String] {
        &self.modules
    }

    /// 内容图指纹。未冻结为 0。
    pub fn content_hash(&self) -> u64 {
        self.content_hash
    }

    pub fn seal(&mut self) {
        self.palette = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| {
                let def = slot.as_ref()?;
                def.in_palette.then_some(ItemId(i as u32))
            })
            .collect();
        self.content_hash = compute_content_hash(self);
        self.sealed = true;
    }

    pub fn palette(&self) -> &[ItemId] {
        &self.palette
    }

    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    pub fn block_id(&self, key: &str) -> Option<BlockId> {
        self.block_keys.get(key).copied()
    }

    pub fn item_id(&self, key: &str) -> Option<ItemId> {
        self.item_keys.get(key).copied()
    }

    pub fn block(&self, id: BlockId) -> Option<&BlockDef> {
        self.blocks.get(id.0 as usize).and_then(|s| s.as_ref())
    }

    /// 已登记的方块。顺序按类型 id。
    pub fn iter_blocks(&self) -> impl Iterator<Item = (BlockId, &BlockDef)> {
        self.blocks.iter().enumerate().filter_map(|(i, slot)| {
            slot.as_ref().map(|def| (BlockId(i as u32), def))
        })
    }

    pub fn item(&self, id: ItemId) -> Option<&ItemDef> {
        self.items.get(id.0 as usize).and_then(|s| s.as_ref())
    }

    pub fn block_or_unknown(&self, id: BlockId) -> BlockDef {
        self.block(id).cloned().unwrap_or_else(|| BlockDef {
            key: format!("unknown:{}", id.0),
            name: "未登记".into(),
            // 物理安全默认实心；不可挖、无贴图推断（品红诊断色）。
            solid: true,
            blocks_motion: true,
            ladder: false,
            replaceable: false,
            max_hp: 0,
            light_radius: 0,
            mine_power_need: None,
            drop: None,
            color: [1.0, 0.0, 1.0, 1.0],
            texture: String::new(),
            texture_top: String::new(),
            texture_side: String::new(),
            texture_bottom: String::new(),
            is_tree: false,
            frame_important: false,
            texture_file: None,
            is_platform: false,
            is_fluid: false,
            framed_terrain: false,
            house_space: false,
            house_furniture: false,
            interact: None,
            door_role: None,
        })
    }

    pub fn item_or_unknown(&self, id: ItemId) -> ItemDef {
        self.item(id).cloned().unwrap_or_else(|| ItemDef {
            key: format!("unknown:{}", id.0),
            name: "未知".into(),
            places: None,
            wall: None,
            heal: None,
            mana: None,
            mine_power: None,
            armor_slot: None,
            defense: 0,
            weapon: None,
            color: [0.5, 0.5, 0.5],
            in_palette: false,
            texture: String::new(),
            texture_file: None,
            bag_bonus_slots: 0,
            is_grapple: false,
            is_hammer: false,
            hammer_power: 0,
            axe_power: 0,
            is_accessory: false,
        })
    }

    pub fn wall(&self, id: WallId) -> Option<&WallDef> {
        self.walls.get(id.0 as usize).and_then(|s| s.as_ref())
    }

    pub fn npc(&self, id: NpcId) -> Option<&NpcDef> {
        self.npcs.get(id.0 as usize).and_then(|s| s.as_ref())
    }

    pub fn register_npc_at(&mut self, id: NpcId, def: NpcDef) -> Result<(), String> {
        self.ensure_writable()?;
        if self.npc_keys.contains_key(&def.key) {
            return Err(format!("NPC key 重复：{}", def.key));
        }
        let idx = id.0 as usize;
        while self.npcs.len() <= idx {
            self.npcs.push(None);
        }
        if self.npcs[idx].is_some() {
            return Err(format!("NPC ID {} 已被占用", id.0));
        }
        self.npc_keys.insert(def.key.clone(), id);
        self.npcs[idx] = Some(def);
        Ok(())
    }

    pub fn register_wall_at(&mut self, id: WallId, def: WallDef) -> Result<(), String> {
        self.ensure_writable()?;
        if self.wall_keys.contains_key(&def.key) {
            return Err(format!("墙 key 重复：{}", def.key));
        }
        let idx = id.0 as usize;
        while self.walls.len() <= idx {
            self.walls.push(None);
        }
        if self.walls[idx].is_some() {
            return Err(format!("墙 ID {} 已被占用", id.0));
        }
        self.wall_keys.insert(def.key.clone(), id);
        self.walls[idx] = Some(def);
        Ok(())
    }

    pub fn register_block_at(&mut self, id: BlockId, def: BlockDef) -> Result<(), String> {
        self.ensure_writable()?;
        if self.block_keys.contains_key(&def.key) {
            return Err(format!("方块 key 重复：{}", def.key));
        }
        let idx = id.0 as usize;
        while self.blocks.len() <= idx {
            self.blocks.push(None);
        }
        if self.blocks[idx].is_some() {
            return Err(format!("方块 ID {} 已被占用", id.0));
        }
        self.block_keys.insert(def.key.clone(), id);
        self.blocks[idx] = Some(def);
        self.next_block = self.next_block.max(id.0 + 1);
        Ok(())
    }

    pub fn register_block(&mut self, def: BlockDef) -> Result<BlockId, String> {
        self.ensure_writable()?;
        if self.block_keys.contains_key(&def.key) {
            return Err(format!("方块 key 重复：{}", def.key));
        }
        let id = BlockId(self.next_block);
        self.next_block += 1;
        self.register_block_at(id, def)?;
        Ok(id)
    }

    pub fn set_block_faces(
        &mut self,
        key: &str,
        top: String,
        side: String,
        bottom: String,
    ) -> Result<(), String> {
        self.ensure_writable()?;
        let id = self
            .block_keys
            .get(key)
            .copied()
            .ok_or_else(|| format!("未知方块 key：{key}"))?;
        let slot = self
            .blocks
            .get_mut(id.0 as usize)
            .and_then(|s| s.as_mut())
            .ok_or_else(|| format!("方块 ID {} 未注册", id.0))?;
        slot.texture_top = top;
        slot.texture_side = side;
        slot.texture_bottom = bottom;
        Ok(())
    }

    pub fn register_item_at(&mut self, id: ItemId, def: ItemDef) -> Result<(), String> {
        self.ensure_writable()?;
        if self.item_keys.contains_key(&def.key) {
            return Err(format!("物品 key 重复：{}", def.key));
        }
        let idx = id.0 as usize;
        while self.items.len() <= idx {
            self.items.push(None);
        }
        if self.items[idx].is_some() {
            return Err(format!("物品 ID {} 已被占用", id.0));
        }
        self.item_keys.insert(def.key.clone(), id);
        self.items[idx] = Some(def);
        self.next_item = self.next_item.max(id.0 + 1);
        Ok(())
    }

    pub fn register_item(&mut self, def: ItemDef) -> Result<ItemId, String> {
        self.ensure_writable()?;
        if self.item_keys.contains_key(&def.key) {
            return Err(format!("物品 key 重复：{}", def.key));
        }
        let id = ItemId(self.next_item);
        self.next_item += 1;
        self.register_item_at(id, def)?;
        Ok(id)
    }

    /// 为已注册物品写入武器参数。
    pub fn set_item_weapon(&mut self, key: &str, weapon: WeaponStats) -> Result<(), String> {
        self.ensure_writable()?;
        let id = self
            .item_keys
            .get(key)
            .copied()
            .ok_or_else(|| format!("未知物品 key：{key}"))?;
        let slot = self
            .items
            .get_mut(id.0 as usize)
            .and_then(|s| s.as_mut())
            .ok_or_else(|| format!("物品 ID {} 未注册", id.0))?;
        slot.weapon = Some(weapon);
        Ok(())
    }

    pub(crate) fn ensure_writable(&self) -> Result<(), String> {
        if self.sealed {
            Err("内容表已冻结，无法再注册".into())
        } else {
            Ok(())
        }
    }

    /// 覆盖已登记物块的部分字段。目标 key 必须已经存在。
    pub fn overlay_tile(&mut self, key: impl Into<String>) -> TileOverlay<'_> {
        TileOverlay {
            registry: self,
            key: key.into(),
            name: None,
            solid: None,
            max_hp: None,
            light_radius: None,
            house_space: None,
            house_furniture: None,
        }
    }

    /// 覆盖已登记物品的部分字段。目标 key 必须已经存在。
    pub fn overlay_item(&mut self, key: impl Into<String>) -> ItemOverlay<'_> {
        ItemOverlay {
            registry: self,
            key: key.into(),
            name: None,
            heal: None,
            mine_power: None,
        }
    }

    fn claim_overlay(&mut self, kind: &str, key: &str, field: &str) -> Result<(), String> {
        let token = format!("{kind}\0{key}\0{field}");
        if !self.overlay_claims.insert(token) {
            return Err(format!("覆盖冲突：{kind} {key} 的 {field} 已被写入"));
        }
        Ok(())
    }
}

/// 对已登记物块的字段覆盖。未写出的字段保持原值。
pub struct TileOverlay<'a> {
    registry: &'a mut ContentRegistry,
    key: String,
    name: Option<String>,
    solid: Option<bool>,
    max_hp: Option<u16>,
    light_radius: Option<i32>,
    house_space: Option<bool>,
    house_furniture: Option<bool>,
}

impl TileOverlay<'_> {
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn solid(mut self, value: bool) -> Self {
        self.solid = Some(value);
        self
    }

    pub fn max_hp(mut self, value: u16) -> Self {
        self.max_hp = Some(value);
        self
    }

    pub fn light_radius(mut self, value: i32) -> Self {
        self.light_radius = Some(value);
        self
    }

    pub fn house_space(mut self, value: bool) -> Self {
        self.house_space = Some(value);
        self
    }

    pub fn house_furniture(mut self, value: bool) -> Self {
        self.house_furniture = Some(value);
        self
    }

    pub fn apply(self) -> Result<(), String> {
        self.registry.ensure_writable()?;
        let id = self
            .registry
            .block_keys
            .get(&self.key)
            .copied()
            .ok_or_else(|| format!("覆盖目标不存在：{}", self.key))?;
        if let Some(name) = self.name.clone() {
            self.registry.claim_overlay("tile", &self.key, "name")?;
            self.registry.blocks[id.0 as usize].as_mut().unwrap().name = name;
        }
        if let Some(solid) = self.solid {
            self.registry.claim_overlay("tile", &self.key, "solid")?;
            let slot = self.registry.blocks[id.0 as usize].as_mut().unwrap();
            slot.solid = solid;
            slot.blocks_motion = solid;
        }
        if let Some(max_hp) = self.max_hp {
            self.registry.claim_overlay("tile", &self.key, "max_hp")?;
            self.registry.blocks[id.0 as usize].as_mut().unwrap().max_hp = max_hp;
        }
        if let Some(light) = self.light_radius {
            self.registry.claim_overlay("tile", &self.key, "light_radius")?;
            self.registry.blocks[id.0 as usize].as_mut().unwrap().light_radius = light;
        }
        if let Some(space) = self.house_space {
            self.registry.claim_overlay("tile", &self.key, "house_space")?;
            self.registry.blocks[id.0 as usize].as_mut().unwrap().house_space = space;
        }
        if let Some(furn) = self.house_furniture {
            self.registry
                .claim_overlay("tile", &self.key, "house_furniture")?;
            self.registry.blocks[id.0 as usize].as_mut().unwrap().house_furniture = furn;
        }
        Ok(())
    }
}

/// 对已登记物品的字段覆盖。未写出的字段保持原值。
pub struct ItemOverlay<'a> {
    registry: &'a mut ContentRegistry,
    key: String,
    name: Option<String>,
    heal: Option<f32>,
    mine_power: Option<u16>,
}

impl ItemOverlay<'_> {
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn heal(mut self, amount: f32) -> Self {
        self.heal = Some(amount);
        self
    }

    pub fn mine_power(mut self, power: u16) -> Self {
        self.mine_power = Some(power);
        self
    }

    pub fn apply(self) -> Result<(), String> {
        self.registry.ensure_writable()?;
        let id = self
            .registry
            .item_keys
            .get(&self.key)
            .copied()
            .ok_or_else(|| format!("覆盖目标不存在：{}", self.key))?;
        if let Some(name) = self.name.clone() {
            self.registry.claim_overlay("item", &self.key, "name")?;
            self.registry.items[id.0 as usize].as_mut().unwrap().name = name;
        }
        if let Some(heal) = self.heal {
            self.registry.claim_overlay("item", &self.key, "heal")?;
            self.registry.items[id.0 as usize].as_mut().unwrap().heal = Some(heal);
        }
        if let Some(power) = self.mine_power {
            self.registry.claim_overlay("item", &self.key, "mine_power")?;
            self.registry.items[id.0 as usize].as_mut().unwrap().mine_power = Some(power);
        }
        Ok(())
    }
}

/// 内容图指纹。只混入身份字段（模块名、类型 id、稳定键、配方产物），不含显示名。
fn compute_content_hash(reg: &ContentRegistry) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    let mix = |h: &mut u64, byte: u8| {
 *h ^= u64::from(byte);
 *h = h.wrapping_mul(0x100000001b3);
    };
    let mix_u64 = |h: &mut u64, v: u64| {
        for b in v.to_le_bytes() {
            mix(h, b);
        }
    };
    let mix_str = |h: &mut u64, s: &str| {
        mix_u64(h, s.len() as u64);
        for b in s.as_bytes() {
            mix(h, *b);
        }
    };

    mix_str(&mut h, "modules");
    for name in &reg.modules {
        mix_str(&mut h, name);
    }

    mix_str(&mut h, "tiles");
    for (id, def) in reg.iter_blocks() {
        mix_u64(&mut h, u64::from(id.0));
        mix_str(&mut h, &def.key);
        mix_u64(&mut h, u64::from(u8::from(def.solid)));
        mix_u64(&mut h, u64::from(u8::from(def.frame_important)));
        mix_u64(&mut h, u64::from(u8::from(def.house_space)));
        mix_u64(&mut h, u64::from(u8::from(def.house_furniture)));
    }

    mix_str(&mut h, "items");
    for (i, slot) in reg.items.iter().enumerate() {
        let Some(def) = slot else {
            continue;
        };
        mix_u64(&mut h, i as u64);
        mix_str(&mut h, &def.key);
        if let Some(b) = def.places {
            mix_u64(&mut h, u64::from(b.0));
        }
        if let Some(w) = def.wall {
            mix_u64(&mut h, u64::from(w.0));
        }
    }

    mix_str(&mut h, "walls");
    for (i, slot) in reg.walls.iter().enumerate() {
        let Some(def) = slot else {
            continue;
        };
        mix_u64(&mut h, i as u64);
        mix_str(&mut h, &def.key);
    }

    mix_str(&mut h, "npcs");
    for (i, slot) in reg.npcs.iter().enumerate() {
        let Some(def) = slot else {
            continue;
        };
        mix_u64(&mut h, i as u64);
        mix_str(&mut h, &def.key);
    }

    mix_str(&mut h, "recipes");
    let mut recipes: Vec<&crate::RecipeDef> = reg.recipes.iter().collect();
    recipes.sort_by(|a, b| a.key.cmp(&b.key));
    for r in recipes {
        mix_str(&mut h, &r.key);
        mix_u64(&mut h, u64::from(r.output.0));
        mix_u64(&mut h, u64::from(r.output_count));
        mix_u64(&mut h, r.inputs.len() as u64);
        for (id, n) in &r.inputs {
            mix_u64(&mut h, u64::from(id.0));
            mix_u64(&mut h, u64::from(*n));
        }
    }
    h
}

pub fn block_def(id: BlockId) -> BlockDef {
    content().block_or_unknown(id)
}

pub fn item_def(id: ItemId) -> ItemDef {
    content().item_or_unknown(id)
}

/// 启动时安装空内容图。玩法行须由 [`crate::boot_content_modules`] 注入。
///
/// 保留此函数是为了旧调用点过渡。新代码请直接 `boot_content_modules`。
pub fn install_builtin_fixture() {
    let _ = crate::boot_content_modules(&[]);
}
