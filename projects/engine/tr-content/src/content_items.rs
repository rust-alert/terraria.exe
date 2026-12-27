//! 当前会用物品的登记。数值身份与ItemID 对齐，贴图文件号即该编号。

use tr_types::{ArmorSlot, BlockId, DamageType, ItemId, WallId, WeaponKind, WeaponStats};

use crate::module::ContentModule;
use crate::registry::ContentRegistry;

pub struct BootstrapItems;

impl ContentModule for BootstrapItems {
    fn name(&self) -> &str {
        "bootstrap_items"
    }

    fn depends_on(&self) -> &[&str] {
        &["vanilla_tiles", "vanilla_walls"]
    }

    fn register(&self, registry: &mut ContentRegistry) -> Result<(), String> {
        let pick_weapon = WeaponStats {
            kind: WeaponKind::Melee,
            damage: 4.0,
            dtype: DamageType::Kinetic,
            interval: 15.0 / 60.0,
            reach_or_speed: 2.0,
            knockback: 2.0,
            mana_cost: 0.0,
            ammo: None,
            projectile: None,
        };

        registry
            .item_entry(ItemId::DIRT.0)
            .key("terraria:dirt")
            .name("泥土")
            .item_file(2)
            .places(BlockId::DIRT)
            .color([0.55, 0.38, 0.22])
            .register()?;
        registry
            .item_entry(ItemId::STONE.0)
            .key("terraria:stone")
            .name("石头")
            .item_file(3)
            .places(BlockId::STONE)
            .color([0.55, 0.58, 0.62])
            .register()?;
        registry
            .item_entry(ItemId::TORCH.0)
            .key("terraria:torch")
            .name("火把")
            .item_file(8)
            .places(BlockId::TORCH)
            .color([1.0, 0.7, 0.25])
            .register()?;
        registry
            .item_entry(ItemId::WOOD.0)
            .key("terraria:wood")
            .name("木材")
            .item_file(9)
            .places(BlockId::WOOD)
            .color([0.7, 0.48, 0.25])
            .register()?;
        registry
            .item_entry(ItemId::IRON_ORE.0)
            .key("terraria:iron_ore")
            .name("铁矿")
            .item_file(11)
            .places(BlockId::IRON_ORE)
            .color([0.55, 0.58, 0.62])
            .register()?;
        registry
            .item_entry(ItemId::COPPER_ORE.0)
            .key("terraria:copper_ore")
            .name("铜矿")
            .item_file(12)
            .places(BlockId::COPPER_ORE)
            .color([0.72, 0.48, 0.28])
            .register()?;
        registry
            .item_entry(ItemId::COPPER_BAR.0)
            .key("terraria:copper_bar")
            .name("铜锭")
            .item_file(20)
            .color([0.85, 0.55, 0.28])
            .register()?;
        registry
            .item_entry(ItemId::IRON_BAR.0)
            .key("terraria:iron_bar")
            .name("铁锭")
            .item_file(22)
            .color([0.7, 0.72, 0.78])
            .register()?;
        registry
            .item_entry(ItemId::GEL.0)
            .key("terraria:gel")
            .name("凝胶")
            .item_file(23)
            .color([0.75, 0.35, 0.85])
            .register()?;
        registry
            .item_entry(ItemId::LESSER_HEALING_POTION.0)
            .key("terraria:lesser_healing_potion")
            .name("弱效治疗药水")
            .item_file(ItemId::LESSER_HEALING_POTION.0)
            .heal(50.0)
            .color([0.9, 0.25, 0.3])
            .register()?;
        registry
            .item_entry(ItemId::LESSER_MANA_POTION.0)
            .key("terraria:lesser_mana_potion")
            .name("弱效魔力药水")
            .item_file(ItemId::LESSER_MANA_POTION.0)
            .mana(50.0)
            .color([0.25, 0.35, 0.9])
            .register()?;
        // 原版 `Item.cs` case 24：damage=7、useTime=20、knockBack=5。
        registry
            .item_entry(ItemId::WOOD_SWORD.0)
            .key("terraria:wood_sword")
            .name("木剑")
            .item_file(24)
            .weapon(WeaponStats {
                kind: WeaponKind::Melee,
                damage: 7.0,
                dtype: DamageType::Kinetic,
                interval: 20.0 / 60.0,
                reach_or_speed: 2.2,
                knockback: 5.0,
                mana_cost: 0.0,
                ammo: None,
                projectile: None,
            })
            .color([0.85, 0.75, 0.4])
            .register()?;
        // 原版新角色初始武器：`Item.cs` case 3507：damage=5、useTime=useAnimation=13、
        // knockBack=4、shoot=938、shootSpeed 继承自 SetDefaults1(6)=2.1，noMelee=true。
        registry
            .item_entry(ItemId::COPPER_SWORD.0)
            .key("terraria:copper_shortsword")
            .name("铜短剑")
            .item_file(3507)
            .weapon(WeaponStats {
                kind: WeaponKind::Melee,
                damage: 5.0,
                dtype: DamageType::Kinetic,
                interval: 13.0 / 60.0,
                reach_or_speed: 2.1,
                knockback: 4.0,
                mana_cost: 0.0,
                ammo: None,
                projectile: Some(938),
            })
            .color([0.85, 0.55, 0.28])
            .register()?;
        // 原版 `Item.cs` case 1：damage=5、pick=40、useTime=13、knockBack=2。
        registry
            .item_entry(ItemId::IRON_PICK.0)
            .key("terraria:iron_pickaxe")
            .name("铁镐")
            .item_file(1)
            .mine_power(40)
            .weapon(WeaponStats {
                kind: WeaponKind::Melee,
                damage: 5.0,
                dtype: DamageType::Kinetic,
                interval: 13.0 / 60.0,
                reach_or_speed: 2.0,
                knockback: 2.0,
                mana_cost: 0.0,
                ammo: None,
                projectile: None,
            })
            .color([0.68, 0.58, 0.48])
            .register()?;
        // 原版 `Item.cs` case 7：hammer = 40、damage = 7、useTime = 20、knockBack = 5.5。
        registry
            .item_entry(ItemId::IRON_HAMMER.0)
            .key("terraria:iron_hammer")
            .name("铁锤")
            .item_file(7)
            .hammer_power(40)
            .weapon(WeaponStats {
                kind: WeaponKind::Melee,
                damage: 7.0,
                dtype: DamageType::Kinetic,
                interval: 20.0 / 60.0,
                reach_or_speed: 1.8,
                knockback: 5.5,
                mana_cost: 0.0,
                ammo: None,
                projectile: None,
            })
            .color([0.68, 0.58, 0.48])
            .register()?;
        // 原版 `Item.cs` case 10：axe = 9、damage = 5、useTime = 19、knockBack = 4.5。
        registry
            .item_entry(ItemId::IRON_AXE.0)
            .key("terraria:iron_axe")
            .name("铁斧")
            .item_file(10)
            .axe_power(9)
            .weapon(WeaponStats {
                kind: WeaponKind::Melee,
                damage: 5.0,
                dtype: DamageType::Kinetic,
                interval: 19.0 / 60.0,
                reach_or_speed: 1.8,
                knockback: 4.5,
                mana_cost: 0.0,
                ammo: None,
                projectile: None,
            })
            .color([0.68, 0.58, 0.48])
            .register()?;
        // 原版 `Item.cs` case 6：damage=8、useTime=12、knockBack=4、shoot=940、shootSpeed=2.1、
        // noMelee=true（伤害来自 Projectile 940 突刺）。
        registry
            .item_entry(ItemId::IRON_SWORD.0)
            .key("terraria:iron_shortsword")
            .name("铁短剑")
            .item_file(6)
            .weapon(WeaponStats {
                kind: WeaponKind::Melee,
                damage: 8.0,
                dtype: DamageType::Kinetic,
                interval: 12.0 / 60.0,
                reach_or_speed: 2.1,
                knockback: 4.0,
                mana_cost: 0.0,
                ammo: None,
                projectile: Some(940),
            })
            .color([0.68, 0.58, 0.48])
            .register()?;
        registry
            .item_entry(ItemId::STONE_WALL.0)
            .key("terraria:stone_wall")
            .name("石墙")
            .item_file(26)
            .wall(WallId::STONE)
            .color([0.48, 0.5, 0.55])
            .register()?;
        registry
            .item_entry(ItemId::SAPLING.0)
            .key("terraria:sapling")
            .name("树苗")
            .item_file(27)
            .places(BlockId::SAPLING)
            .color([0.4, 0.85, 0.35])
            .register()?;
        registry
            .item_entry(ItemId::FURNACE.0)
            .key("terraria:furnace")
            .name("熔炉")
            .item_file(33)
            .places(BlockId::FURNACE)
            .color([0.45, 0.4, 0.38])
            .register()?;
        registry
            .item_entry(ItemId::WORKBENCH.0)
            .key("terraria:workbench")
            .name("工作台")
            .item_file(36)
            .places(BlockId::WORKBENCH)
            .color([0.8, 0.55, 0.3])
            .register()?;
        registry
            .item_entry(ItemId::IRON_ANVIL.0)
            .key("terraria:iron_anvil")
            .name("铁砧")
            .item_file(35)
            .places(BlockId::ANVIL)
            .color([0.55, 0.55, 0.58])
            .register()?;
        // 原版 `Item.cs` case 39：damage=4、useTime=30、shootSpeed=6.1（px/tick）；击退取木箭
        // （case 40：knockBack=2）。远程 `reach_or_speed` 统一为原版 px/tick。
        registry
            .item_entry(ItemId::WOOD_BOW.0)
            .key("terraria:wood_bow")
            .name("木弓")
            .item_file(39)
            .weapon(WeaponStats {
                kind: WeaponKind::Ranged,
                damage: 4.0,
                dtype: DamageType::Kinetic,
                interval: 30.0 / 60.0,
                reach_or_speed: 6.1,
                knockback: 2.0,
                mana_cost: 0.0,
                ammo: Some(ItemId::WOOD_ARROW),
                projectile: Some(1),
            })
            .color([0.6, 0.45, 0.3])
            .register()?;
        registry
            .item_entry(ItemId::WOOD_ARROW.0)
            .key("terraria:wood_arrow")
            .name("木箭")
            .item_file(40)
            .color([0.7, 0.55, 0.3])
            .register()?;
        registry
            .item_entry(ItemId::CHEST.0)
            .key("terraria:chest")
            .name("木箱")
            .item_file(48)
            .places(BlockId::CHEST)
            .color([0.85, 0.6, 0.28])
            .register()?;
        registry
            .item_entry(ItemId::MAGIC_MIRROR.0)
            .key("terraria:magic_mirror")
            .name("魔镜")
            .item_file(50)
            .color([0.55, 0.7, 0.95])
            .register()?;
        registry
            .item_entry(ItemId::CLOUD_BOTTLE.0)
            .key("terraria:cloud_bottle")
            .name("云朵瓶")
            .item_file(53)
            .accessory()
            .color([0.55, 0.78, 0.95])
            .register()?;
        registry
            .item_entry(ItemId::COPPER_COIN.0)
            .key("terraria:copper_coin")
            .name("铜币")
            .item_file(71)
            .color([0.85, 0.55, 0.28])
            .register()?;
        registry
            .item_entry(ItemId::GRAPPLE.0)
            .key("terraria:grapple")
            .name("钩爪")
            .item_file(84)
            .grapple()
            .color([0.7, 0.72, 0.78])
            .register()?;
        registry
            .item_entry(ItemId::WOOD_WALL.0)
            .key("terraria:wood_wall")
            .name("木墙")
            .item_file(93)
            .wall(WallId::WOOD)
            .color([0.62, 0.42, 0.22])
            .register()?;
        registry
            .item_entry(ItemId::PLATFORM.0)
            .key("terraria:platform")
            .name("木平台")
            .item_file(94)
            .places(BlockId::PLATFORM)
            .color([0.7, 0.48, 0.25])
            .register()?;
        registry
            .item_entry(ItemId::SAND.0)
            .key("terraria:sand")
            .name("沙")
            .item_file(ItemId::SAND.0)
            .places(BlockId::SAND)
            .color([0.82, 0.72, 0.42])
            .register()?;
        registry
            .item_entry(ItemId::SNOW.0)
            .key("terraria:snow")
            .name("雪块")
            .item_file(ItemId::SNOW.0)
            .places(BlockId::SNOW)
            .color([0.88, 0.92, 0.96])
            .register()?;
        registry
            .item_entry(ItemId::BED.0)
            .key("terraria:bed")
            .name("床")
            .item_file(ItemId::BED.0)
            .places(BlockId::BED)
            .color([0.7, 0.25, 0.3])
            .register()?;
        registry
            .item_entry(ItemId::ROPE.0)
            .key("terraria:rope")
            .name("绳索")
            .item_file(ItemId::ROPE.0)
            .places(BlockId::ROPE)
            .color([0.72, 0.55, 0.28])
            .register()?;
        registry
            .item_entry(ItemId::WOOD_HAMMER.0)
            .key("terraria:wood_hammer")
            .name("木锤")
            .item_file(ItemId::WOOD_HAMMER.0)
            // 原版 `Item.cs` case 196：hammer = 25、damage = 2、useTime = 25、knockBack = 5.5。
            .hammer_power(25)
            .weapon(WeaponStats {
                kind: WeaponKind::Melee,
                damage: 2.0,
                dtype: DamageType::Kinetic,
                interval: 25.0 / 60.0,
                reach_or_speed: 1.8,
                knockback: 5.5,
                mana_cost: 0.0,
                ammo: None,
                projectile: None,
            })
            .color([0.65, 0.5, 0.35])
            .register()?;
        registry
            .item_entry(ItemId::COPPER_PICK.0)
            .key("terraria:copper_pick")
            .name("铜镐")
            .item_file(ItemId::COPPER_PICK.0)
            .mine_power(35)
            .weapon(pick_weapon)
            .color([0.85, 0.55, 0.28])
            .register()?;
        // 原版 `Item.cs` case 3505：hammer = 35、damage = 4、useTime = 23，
// 继承 `SetDefaults1(7)` 的 knockBack = 5.5。
        registry
            .item_entry(ItemId::COPPER_HAMMER.0)
            .key("terraria:copper_hammer")
            .name("铜锤")
            .item_file(3505)
            .hammer_power(35)
            .weapon(WeaponStats {
                kind: WeaponKind::Melee,
                damage: 4.0,
                dtype: DamageType::Kinetic,
                interval: 23.0 / 60.0,
                reach_or_speed: 1.8,
                knockback: 5.5,
                mana_cost: 0.0,
                ammo: None,
                projectile: None,
            })
            .color([0.85, 0.55, 0.28])
            .register()?;
        // 原版 `Item.cs` case 3506：继承 `SetDefaults1(10)` 的 knockBack = 4.5，
// 覆写 axe = 7、damage = 3、useTime = 21。
        registry
            .item_entry(ItemId::COPPER_AXE.0)
            .key("terraria:copper_axe")
            .name("铜斧")
            .item_file(3506)
            .axe_power(7)
            .weapon(WeaponStats {
                kind: WeaponKind::Melee,
                damage: 3.0,
                dtype: DamageType::Kinetic,
                interval: 21.0 / 60.0,
                reach_or_speed: 1.8,
                knockback: 4.5,
                mana_cost: 0.0,
                ammo: None,
                projectile: None,
            })
            .color([0.85, 0.55, 0.28])
            .register()?;
        // 原版铜护甲三件套：`Item.cs case 89/80/76`，防御 1/2/1。
        registry
            .item_entry(ItemId::COPPER_HELMET.0)
            .key("terraria:copper_helmet")
            .name("铜头盔")
            .item_file(89)
            .armor(ArmorSlot::Head, 1)
            .color([0.85, 0.55, 0.28])
            .register()?;
        registry
            .item_entry(ItemId::COPPER_CHAINMAIL.0)
            .key("terraria:copper_chainmail")
            .name("铜链甲")
            .item_file(80)
            .armor(ArmorSlot::Body, 2)
            .color([0.85, 0.55, 0.28])
            .register()?;
        registry
            .item_entry(ItemId::COPPER_GREAVES.0)
            .key("terraria:copper_greaves")
            .name("铜护胫")
            .item_file(76)
            .armor(ArmorSlot::Legs, 1)
            .color([0.85, 0.55, 0.28])
            .register()?;
        // 原版商人货架（`Chest.cs SetupShop case 1`）：价格取 `Item.cs` 的 `value`。
        // 猪猪存钱罐：case 87，value=10000（1 金币），createTile=29；放置待存钱罐系统接入。
        registry
            .item_entry(ItemId::PIGGY_BANK.0)
            .key("terraria:piggy_bank")
            .name("猪猪存钱罐")
            .item_file(87)
            .color([0.85, 0.55, 0.45])
            .register()?;
        // 挖矿头盔：case 88，defense=2、headSlot=11、value=buyPrice(0,4)=40000。
        registry
            .item_entry(ItemId::MINING_HELMET.0)
            .key("terraria:mining_helmet")
            .name("挖矿头盔")
            .item_file(88)
            .armor(ArmorSlot::Head, 2)
            .color([0.95, 0.78, 0.25])
            .register()?;
        // 虫网：case 1991，value=buyPrice(0,0,25)=2500；捕虫玩法待接入。
        registry
            .item_entry(ItemId::BUG_NET.0)
            .key("terraria:bug_net")
            .name("虫网")
            .item_file(1991)
            .color([0.72, 0.78, 0.62])
            .register()?;
        // 手里剑：case 42，damage=10、useTime=15、shoot=3、value=15；投掷弹道待接入。
        registry
            .item_entry(ItemId::SHURIKEN.0)
            .key("terraria:shuriken")
            .name("手里剑")
            .item_file(42)
            .color([0.72, 0.74, 0.78])
            .register()?;
        // 镰刀：case 1786，damage=9、useTime=useAnimation=24、knockBack=2.25、melee、
        // value=buyPrice(0,0,60)=6000。
        registry
            .item_entry(ItemId::SICKLE.0)
            .key("terraria:sickle")
            .name("镰刀")
            .item_file(1786)
            .weapon(WeaponStats {
                kind: WeaponKind::Melee,
                damage: 9.0,
                dtype: DamageType::Kinetic,
                interval: 24.0 / 60.0,
                reach_or_speed: 2.0,
                knockback: 2.25,
                mana_cost: 0.0,
                ammo: None,
                projectile: None,
            })
            .color([0.72, 0.74, 0.78])
            .register()?;
        // 原版掉落物：名称取自中文 `ItemName` 表，身份号与 `ItemID` 一致。
        registry
            .item_entry(ItemId::SILVER_COIN.0)
            .key("terraria:silver_coin")
            .name("银币")
            .item_file(72)
            .color([0.82, 0.86, 0.92])
            .register()?;
        registry
            .item_entry(ItemId::GOLD_COIN.0)
            .key("terraria:gold_coin")
            .name("金币")
            .item_file(73)
            .color([1.0, 0.82, 0.25])
            .register()?;
        registry
            .item_entry(ItemId::PLATINUM_COIN.0)
            .key("terraria:platinum_coin")
            .name("铂金币")
            .item_file(74)
            .color([0.86, 0.9, 0.96])
            .register()?;
        registry
            .item_entry(ItemId::LENS.0)
            .key("terraria:lens")
            .name("晶状体")
            .item_file(38)
            .color([0.78, 0.84, 0.92])
            .register()?;
        registry
            .item_entry(ItemId::BLACK_LENS.0)
            .key("terraria:black_lens")
            .name("黑晶状体")
            .item_file(236)
            .color([0.16, 0.12, 0.2])
            .register()?;
        registry
            .item_entry(ItemId::SUSPICIOUS_LOOKING_EYE.0)
            .key("terraria:suspicious_looking_eye")
            .name("可疑眼球")
            .item_file(43)
            .color([0.82, 0.32, 0.34])
            .register()?;
        registry
            .item_entry(ItemId::HEART.0)
            .key("terraria:heart")
            .name("心")
            .item_file(58)
            .color([0.9, 0.28, 0.34])
            .register()?;
        registry
            .item_entry(ItemId::STAR.0)
            .key("terraria:star")
            .name("星星")
            .item_file(184)
            .color([0.92, 0.82, 0.3])
            .register()?;
        registry
            .item_entry(ItemId::SHACKLE.0)
            .key("terraria:shackle")
            .name("镣铐")
            .item_file(216)
            .color([0.62, 0.62, 0.66])
            .register()?;
        // 原版 `Item.cs` case 1304：damage=15、useTime=22、knockBack=5.5、melee。
        registry
            .item_entry(ItemId::ZOMBIE_ARM.0)
            .key("terraria:zombie_arm")
            .name("僵尸臂")
            .item_file(1304)
            .weapon(WeaponStats {
                kind: WeaponKind::Melee,
                damage: 15.0,
                dtype: DamageType::Kinetic,
                interval: 22.0 / 60.0,
                reach_or_speed: 2.0,
                knockback: 5.5,
                mana_cost: 0.0,
                ammo: None,
                projectile: None,
            })
            .color([0.52, 0.64, 0.42])
            .register()?;
        registry
            .item_entry(ItemId::SLIME_STAFF.0)
            .key("terraria:slime_staff")
            .name("史莱姆法杖")
            .item_file(1309)
            .color([0.55, 0.72, 0.98])
            .register()?;
        registry
            .item_entry(ItemId::SPIFFO_PLUSH.0)
            .key("terraria:spiffo_plush")
            .name("毛绒Spiffo")
            .item_file(5332)
            .color([0.72, 0.46, 0.3])
            .register()?;
        Ok(())
    }
}

/// 墙类型登记。
pub struct VanillaWalls;

impl ContentModule for VanillaWalls {
    fn name(&self) -> &str {
        "vanilla_walls"
    }

    fn register(&self, registry: &mut ContentRegistry) -> Result<(), String> {
        registry
            .wall_entry(1)
            .key("terraria:stone_wall")
            .name("石墙")
            .max_hp(70)
            .drop(ItemId::STONE)
            .register()?;
        registry
            .wall_entry(2)
            .key("terraria:dirt_wall")
            .name("泥土墙")
            .max_hp(40)
            .drop(ItemId::DIRT)
            .register()?;
        registry
            .wall_entry(4)
            .key("terraria:wood_wall")
            .name("木墙")
            .max_hp(50)
            .drop(ItemId::WOOD)
            .register()?;
        Ok(())
    }
}
