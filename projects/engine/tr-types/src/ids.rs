//! Terraria 领域身份：方块 / 墙 / NPC / 物品编号。
//!
//! 这里只有身份与常量。属性查询在 `tr-content`。

/// 方块标识。数值是类型 id。
///
/// 空气在公开资料里是格子未激活，不是类型 0。类型 0 是泥土。
/// 下面的常量只覆盖当前玩法还在按名字引用的类型。属性由 `tr-content` 查询。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockId(pub u32);

impl BlockId {
    /// 格子未激活。不是物块类型。公开类型 0 是泥土。
    pub const AIR: Self = Self(u32::MAX);
    /// 泥土。`TileID.Dirt` = 0。
    pub const DIRT: Self = Self(0);
    /// 石头。`TileID.Stone` = 1。
    pub const STONE: Self = Self(1);
    /// 草。`TileID.Grass` = 2。
    pub const GRASS: Self = Self(2);
    /// 火把。`TileID.Torches` = 4。
    pub const TORCH: Self = Self(4);
    /// 自然树。`TileID.Trees` = 5。
    pub const TREES: Self = Self(5);
    /// [`Self::TREES`] 的别名。
    pub const TREE: Self = Self::TREES;
    /// 铁矿。`TileID.Iron` = 6。
    pub const IRON_ORE: Self = Self(6);
    /// 铜矿。`TileID.Copper` = 7。
    pub const COPPER_ORE: Self = Self(7);
    /// 熔炉。`TileID.Furnaces` = 17。
    pub const FURNACE: Self = Self(17);
    /// 粘土。`TileID.ClayBlock` = 40（9 是 `TileID.Silver`）。
    pub const CLAY: Self = Self(40);
    /// 关着的门。`TileID.ClosedDoor` = 10。
    pub const CLOSED_DOOR: Self = Self(10);
    /// 开着的门。`TileID.OpenDoor` = 11。
    pub const OPEN_DOOR: Self = Self(11);
    /// 生命水晶矿。`TileID.Heart` = 12。
    pub const LIFE_CRYSTAL: Self = Self(12);
    /// 桌子。`TileID.Tables` = 14。
    pub const TABLE: Self = Self(14);
    /// 椅子。`TileID.Chairs` = 15。
    pub const CHAIR: Self = Self(15);
    /// 铁砧。`TileID.Anvils` = 16。
    pub const ANVIL: Self = Self(16);
    /// 工作台。`TileID.WorkBenches` = 18。
    pub const WORKBENCH: Self = Self(18);
    /// 平台。`TileID.Platforms` = 19。
    pub const PLATFORM: Self = Self(19);
    /// 树苗。`TileID.Saplings` = 20。
    pub const SAPLING: Self = Self(20);
    /// 箱子。`TileID.Containers` = 21。
    pub const CHEST: Self = Self(21);
    /// 木块。`TileID.WoodBlock` = 30。
    pub const WOOD: Self = Self(30);
    /// 告示牌。`TileID.Signs` = 55。
    pub const SIGN: Self = Self(55);
    /// 沙。`TileID.Sand` = 53。
    pub const SAND: Self = Self(53);
    /// 床。`TileID.Beds` = 79。
    pub const BED: Self = Self(79);
    /// 雪块。`TileID.SnowBlock` = 147。
    pub const SNOW: Self = Self(147);
    /// 叶块。`TileID.LeafBlock` = 192。当前生成不再铺假树冠。
    pub const LEAF: Self = Self(192);
    /// 绳索。`TileID.Rope` = 213。
    pub const ROPE: Self = Self(213);
    /// 液体占格。不是物块类型。液量以后写在 `TileCell` 上。
    pub const WATER: Self = Self(u32::MAX - 1);
    /// 熔岩占格。不是物块类型。
    pub const LAVA: Self = Self(u32::MAX - 2);

    /// 旧开发快照里的夹具编号迁到当前身份。新世界不要再写这些旧号。
    pub fn from_fixture_id(v: u32) -> Self {
        match v {
            0 => Self::AIR,
            1 => Self::DIRT,
            2 => Self::GRASS,
            3 => Self::STONE,
            5 | 23 => Self::TREES,
            6 => Self::WOOD,
            7 => Self::LEAF,
            8 => Self::WORKBENCH,
            9 => Self::SAPLING,
            11 => Self::TORCH,
            12 => Self::PLATFORM,
            13 => Self::CHEST,
            14 => Self::ROPE,
            15 => Self::SAND,
            16 => Self::SNOW,
            17 => Self::COPPER_ORE,
            18 => Self::IRON_ORE,
            19 => Self::FURNACE,
            20 => Self::BED,
            21 => Self::WATER,
            22 => Self::ROPE,
            other => Self(other),
        }
    }
}


/// 背景墙标识（不挡碰撞，挖穿前景后仍可见）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WallId(pub u8);

impl WallId {
    pub const NONE: Self = Self(0);
    /// 石墙。`WallID.Stone` = 1。
    pub const STONE: Self = Self(1);
    /// 泥土墙。`WallID.Dirt` = 2。
    pub const DIRT: Self = Self(2);
    /// 木墙。`WallID.Wood` = 4。
    pub const WOOD: Self = Self(4);

    /// 旧开发快照夹具墙编号迁移。
    pub fn from_fixture_id(v: u8) -> Self {
        match v {
            0 => Self::NONE,
            1 => Self::DIRT,
            2 => Self::STONE,
            3 => Self::WOOD,
            other => Self(other),
        }
    }
}

/// NPC 类型身份。数值对齐 `NPCID`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NpcId(pub u32);

impl NpcId {
    /// 蓝史莱姆。`NPCID.BlueSlime` = 1。
    pub const BLUE_SLIME: Self = Self(1);
    /// 恶魔眼。`NPCID.DemonEye` = 2。
    pub const DEMON_EYE: Self = Self(2);
    /// 僵尸。`NPCID.Zombie` = 3。
    pub const ZOMBIE: Self = Self(3);
    /// 商人。`NPCID.Merchant` = 17。
    pub const MERCHANT: Self = Self(17);
    /// 护士。`NPCID.Nurse` = 18。
    pub const NURSE: Self = Self(18);
    /// 向导。`NPCID.Guide` = 22。
    pub const GUIDE: Self = Self(22);
}

/// 物品标识。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ItemId(pub u32);

impl ItemId {
    /// 泥土。`ItemID.DirtBlock` = 2。
    pub const DIRT: Self = Self(2);
    /// 石头。`ItemID.StoneBlock` = 3。
    pub const STONE: Self = Self(3);
    /// 木材。`ItemID.Wood` = 9。
    pub const WOOD: Self = Self(9);
    /// 工作台。`ItemID.WorkBench` = 36。
    pub const WORKBENCH: Self = Self(36);
    /// 铁砧。`ItemID.IronAnvil` = 35。
    pub const IRON_ANVIL: Self = Self(35);
    /// 橡实。`ItemID.Acorn` = 27。
    pub const SAPLING: Self = Self(27);
    /// 木剑。`ItemID.WoodenSword` = 24。
    pub const WOOD_SWORD: Self = Self(24);
    /// 铜短剑。`ItemID.CopperShortsword` = 3507（原版新角色初始武器）。
    pub const COPPER_SWORD: Self = Self(3507);
    /// 铁镐。`ItemID.IronPickaxe` = 1。
    pub const IRON_PICK: Self = Self(1);
    /// 铁短剑。`ItemID.IronShortsword` = 6。
    pub const IRON_SWORD: Self = Self(6);
    /// 铁锤。`ItemID.IronHammer` = 7。
    pub const IRON_HAMMER: Self = Self(7);
    /// 铜锤。`ItemID.CopperHammer` = 3505。
    pub const COPPER_HAMMER: Self = Self(3505);
    /// 铜斧。`ItemID.CopperAxe` = 3506。
    pub const COPPER_AXE: Self = Self(3506);
    /// 铁斧。`ItemID.IronAxe` = 10。
    pub const IRON_AXE: Self = Self(10);
    /// 火把。`ItemID.Torch` = 8。
    pub const TORCH: Self = Self(8);
    /// 凝胶。`ItemID.Gel` = 23。
    pub const GEL: Self = Self(23);
    /// 弱效治疗药水。`ItemID.LesserHealingPotion` = 28，`healLife = 50`。
    pub const LESSER_HEALING_POTION: Self = Self(28);
    /// 弱效魔力药水。`ItemID.LesserManaPotion` = 110，`healMana = 50`。
    pub const LESSER_MANA_POTION: Self = Self(110);
    /// 木平台。`ItemID.WoodPlatform` = 94。
    pub const PLATFORM: Self = Self(94);
    /// 木箱。`ItemID.Chest` = 48。
    pub const CHEST: Self = Self(48);
            /// 木弓。`ItemID.WoodenBow` = 39。
    pub const WOOD_BOW: Self = Self(39);
    /// 木箭。`ItemID.WoodenArrow` = 40。
    pub const WOOD_ARROW: Self = Self(40);
        /// 沙。`ItemID.SandBlock` = 169。
    pub const SAND: Self = Self(169);
    /// 雪块。`ItemID.SnowBlock` = 593。
    pub const SNOW: Self = Self(593);
    /// 铜矿。`ItemID.CopperOre` = 12。
    pub const COPPER_ORE: Self = Self(12);
    /// 铁矿。`ItemID.IronOre` = 11。
    pub const IRON_ORE: Self = Self(11);
    /// 铜锭。`ItemID.CopperBar` = 20。
    pub const COPPER_BAR: Self = Self(20);
    /// 铁锭。`ItemID.IronBar` = 22。
    pub const IRON_BAR: Self = Self(22);
    /// 熔炉。`ItemID.Furnace` = 33。
    pub const FURNACE: Self = Self(33);
    /// 桌子。`ItemID.Table` = 32。
    pub const TABLE: Self = Self(32);
    /// 椅子。`ItemID.Chair` = 34。
    pub const CHAIR: Self = Self(34);
    /// 床。`ItemID.Bed` = 224。
    pub const BED: Self = Self(224);
    /// 生命水晶。`ItemID.LifeCrystal` = 29。
    pub const LIFE_CRYSTAL: Self = Self(29);
    /// 魔力水晶。`ItemID.ManaCrystal` = 109。
    pub const MANA_CRYSTAL: Self = Self(109);
    /// 铜镐。`ItemID.CopperPickaxe` = 3509。
    pub const COPPER_PICK: Self = Self(3509);
        /// 钩爪。`ItemID.GrapplingHook` = 84。
    pub const GRAPPLE: Self = Self(84);
    /// 云瓶。`ItemID.CloudinaBottle` = 53。
    pub const CLOUD_BOTTLE: Self = Self(53);
    /// 绳索。`ItemID.Rope` = 965。
    pub const ROPE: Self = Self(965);
    /// 木锤。`ItemID.WoodenHammer` = 196。
    pub const WOOD_HAMMER: Self = Self(196);
    /// 木墙。`ItemID.WoodWall` = 93。
    pub const WOOD_WALL: Self = Self(93);
    /// 石墙。`ItemID.StoneWall` = 26。
    pub const STONE_WALL: Self = Self(26);
    /// 铜币。`ItemID.CopperCoin` = 71。
    pub const COPPER_COIN: Self = Self(71);
    /// 银币。`ItemID.SilverCoin` = 72。
    pub const SILVER_COIN: Self = Self(72);
    /// 金币。`ItemID.GoldCoin` = 73。
    pub const GOLD_COIN: Self = Self(73);
    /// 铂金币。`ItemID.PlatinumCoin` = 74。
    pub const PLATINUM_COIN: Self = Self(74);
    /// 晶状体。`ItemID.Lens` = 38。
    pub const LENS: Self = Self(38);
    /// 黑晶状体。`ItemID.BlackLens` = 236。
    pub const BLACK_LENS: Self = Self(236);
    /// 可疑眼球。`ItemID.SuspiciousLookingEye` = 43。
    pub const SUSPICIOUS_LOOKING_EYE: Self = Self(43);
    /// 心。`ItemID.Heart` = 58。
    pub const HEART: Self = Self(58);
    /// 星星。`ItemID.Star` = 184。
    pub const STAR: Self = Self(184);
    /// 镣铐。`ItemID.Shackle` = 216。
    pub const SHACKLE: Self = Self(216);
    /// 僵尸臂。`ItemID.ZombieArm` = 1304。
    pub const ZOMBIE_ARM: Self = Self(1304);
    /// 史莱姆法杖。`ItemID.SlimeStaff` = 1309。
    pub const SLIME_STAFF: Self = Self(1309);
    /// 毛绒 Spiffo。`ItemID.SpiffoPlush` = 5332。
    pub const SPIFFO_PLUSH: Self = Self(5332);
    /// 猪猪存钱罐。`ItemID.PiggyBank` = 87。
    pub const PIGGY_BANK: Self = Self(87);
    /// 挖矿头盔。`ItemID.MiningHelmet` = 88，防御 2。
    pub const MINING_HELMET: Self = Self(88);
    /// 虫网。`ItemID.BugNet` = 1991。
    pub const BUG_NET: Self = Self(1991);
    /// 手里剑。`ItemID.Shuriken` = 42。
    pub const SHURIKEN: Self = Self(42);
    /// 镰刀。`ItemID.Sickle` = 1786。
    pub const SICKLE: Self = Self(1786);
    /// 魔镜。`ItemID.MagicMirror` = 50。
    pub const MAGIC_MIRROR: Self = Self(50);
    /// 铜头盔。`ItemID.CopperHelmet` = 89，防御 1。
    pub const COPPER_HELMET: Self = Self(89);
    /// 铜链甲。`ItemID.CopperChainmail` = 80，防御 2。
    pub const COPPER_CHAINMAIL: Self = Self(80);
    /// 铜护胫。`ItemID.CopperGreaves` = 76，防御 1。
    pub const COPPER_GREAVES: Self = Self(76);

    pub const ALL: [Self; 59] = [
        Self::DIRT,
        Self::STONE,
        Self::WOOD,
        Self::WORKBENCH,
        Self::SAPLING,
        Self::WOOD_SWORD,
        Self::TORCH,
        Self::GEL,
        Self::LESSER_HEALING_POTION,
        Self::LESSER_MANA_POTION,
        Self::PLATFORM,
        Self::CHEST,
        Self::WOOD_BOW,
        Self::WOOD_ARROW,
        Self::SAND,
        Self::SNOW,
        Self::COPPER_ORE,
        Self::IRON_ORE,
        Self::COPPER_BAR,
        Self::IRON_BAR,
        Self::FURNACE,
        Self::BED,
        Self::COPPER_PICK,
        Self::GRAPPLE,
        Self::CLOUD_BOTTLE,
        Self::ROPE,
        Self::WOOD_HAMMER,
        Self::WOOD_WALL,
        Self::STONE_WALL,
        Self::COPPER_COIN,
        Self::SILVER_COIN,
        Self::GOLD_COIN,
        Self::PLATINUM_COIN,
        Self::LENS,
        Self::BLACK_LENS,
        Self::SUSPICIOUS_LOOKING_EYE,
        Self::HEART,
        Self::STAR,
        Self::SHACKLE,
        Self::ZOMBIE_ARM,
        Self::SLIME_STAFF,
        Self::SPIFFO_PLUSH,
        Self::MAGIC_MIRROR,
        Self::COPPER_SWORD,
        Self::IRON_PICK,
        Self::IRON_SWORD,
        Self::IRON_HAMMER,
        Self::COPPER_HAMMER,
        Self::COPPER_AXE,
        Self::IRON_AXE,
        Self::IRON_ANVIL,
        Self::COPPER_HELMET,
        Self::COPPER_CHAINMAIL,
        Self::COPPER_GREAVES,
        Self::PIGGY_BANK,
        Self::MINING_HELMET,
        Self::BUG_NET,
        Self::SHURIKEN,
        Self::SICKLE,
    ];

    /// `Item.netID` → 本重写已认识的物品。
    pub fn from_net_id(net_id: i32) -> Option<Self> {
        // `Item_*.xnb` 与存档 `netID` 同号；内容目录未登记的物品仍保留原编号。
        (1..10_000).contains(&net_id).then(|| Self(net_id as u32))
    }

    /// 旧会话夹具物品号。`TR_DEV_SESSION_V3` 起存的是公开编号，不再走这里。
    pub fn from_fixture_id(id: u32) -> Self {
        match id {
            1 => Self::DIRT,
            3 => Self::STONE,
            6 => Self::WOOD,
            8 => Self::WORKBENCH,
            9 => Self::SAPLING,
            10 => Self::COPPER_PICK,
            11 => Self::IRON_PICK,
            12 => Self::WOOD_SWORD,
            14 => Self::TORCH,
            15 => Self::GEL,
            16 => Self::PLATFORM,
            17 => Self::CHEST,
            18 => Self::ROPE,
            19 => Self::COPPER_HAMMER,
            20 => Self::WOOD_BOW,
            21 => Self::WOOD_ARROW,
            22 => Self::COPPER_SWORD,
            23 => Self::SAND,
            24 => Self::SNOW,
            25 => Self::COPPER_ORE,
            26 => Self::IRON_ORE,
            27 => Self::COPPER_BAR,
            28 => Self::IRON_BAR,
            29 => Self::FURNACE,
            30 => Self::BED,
            31 => Self::COPPER_PICK,
            32 => Self::IRON_PICK,
            33 => Self::COPPER_AXE,
            34 => Self::GRAPPLE,
            35 => Self::CLOUD_BOTTLE,
            36 => Self::ROPE,
            37 => Self::WOOD_HAMMER,
            38 => Self::WOOD_WALL,
            39 => Self::STONE_WALL,
            40 => Self::COPPER_COIN,
            other => Self(other),
        }
    }
}

#[derive(Debug)]
pub enum TerrariaError {
    NotImplemented { feature: &'static str },
}

impl TerrariaError {
    pub fn not_implemented(feature: &'static str) -> Self {
        Self::NotImplemented { feature }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::NotImplemented { .. } => "tr.types.not_implemented",
        }
    }
}

impl std::fmt::Display for TerrariaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for TerrariaError {}
