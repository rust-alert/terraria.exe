//! 当前会用物品的登记。数值身份与ItemID 对齐，贴图文件号即该编号。

use tr_types::{BlockId, DamageType, ItemId, WallId, WeaponKind, WeaponStats};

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
            damage: 8.0,
            dtype: DamageType::Kinetic,
            interval: 0.22,
            reach_or_speed: 2.0,
            knockback: 6.0,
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
            .heal(18.0)
            .color([0.75, 0.35, 0.85])
            .register()?;
        registry
            .item_entry(ItemId::WOOD_SWORD.0)
            .key("terraria:wood_sword")
            .name("木剑")
            .item_file(24)
            .durability(100)
            .weapon(WeaponStats {
                kind: WeaponKind::Melee,
                damage: 18.0,
                dtype: DamageType::Kinetic,
                interval: 0.22,
                reach_or_speed: 2.2,
                knockback: 10.0,
                mana_cost: 0.0,
                ammo: None,
                projectile: None,
            })
            .color([0.85, 0.75, 0.4])
            .register()?;
        // 原版新角色初始武器：`Item.cs` case 3507：damage=5、useTime=useAnimation=13、
        // knockBack=4、shoot=938。这里只登记可战斗的短剑参数；原版 938 的突刺投射物由挥动表现另行接入。
        registry
            .item_entry(ItemId::COPPER_SWORD.0)
            .key("terraria:copper_shortsword")
            .name("铜短剑")
            .item_file(3507)
            .durability(100)
            .weapon(WeaponStats {
                kind: WeaponKind::Melee,
                damage: 5.0,
                dtype: DamageType::Kinetic,
                interval: 13.0 / 60.0,
                reach_or_speed: 1.5,
                knockback: 4.0,
                mana_cost: 0.0,
                ammo: None,
                projectile: None,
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
            .durability(200)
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
            .durability(200)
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
            .durability(200)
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
        // 原版 `Item.cs` case 6：damage=8、useTime=12、knockBack=4、shoot=940；
        // 与铜短剑一样，原版突刺投射物表现尚未接入。
        registry
            .item_entry(ItemId::IRON_SWORD.0)
            .key("terraria:iron_shortsword")
            .name("铁短剑")
            .item_file(6)
            .durability(100)
            .weapon(WeaponStats {
                kind: WeaponKind::Melee,
                damage: 8.0,
                dtype: DamageType::Kinetic,
                interval: 12.0 / 60.0,
                reach_or_speed: 1.5,
                knockback: 4.0,
                mana_cost: 0.0,
                ammo: None,
                projectile: None,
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
        registry
            .item_entry(ItemId::WOOD_BOW.0)
            .key("terraria:wood_bow")
            .name("木弓")
            .item_file(39)
            .durability(120)
            .weapon(WeaponStats {
                kind: WeaponKind::Ranged,
                damage: 14.0,
                dtype: DamageType::Kinetic,
                interval: 0.38,
                reach_or_speed: 22.0,
                knockback: 4.0,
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
            .name("凝胶云瓶")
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
            .durability(100)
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
            .durability(140)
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
            .durability(140)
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
            .durability(140)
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
        registry
            .item_entry(ItemId::LADDER.0)
            .key("terraria:ladder")
            .name("木梯")
            .places(BlockId::LADDER)
            .color([0.65, 0.42, 0.2])
            .register()?;
        registry
            .item_entry(ItemId::WOOD_PICK.0)
            .key("terraria:wood_pick")
            .name("木镐")
            .mine_power(25)
            .durability(80)
            .weapon(pick_weapon)
            .color([0.65, 0.5, 0.35])
            .register()?;
        registry
            .item_entry(ItemId::STONE_PICK.0)
            .key("terraria:stone_pick")
            .name("石镐")
            .mine_power(40)
            .durability(180)
            .weapon(pick_weapon)
            .color([0.7, 0.72, 0.78])
            .register()?;
        registry
            .item_entry(ItemId::GEL_STAFF.0)
            .key("terraria:gel_staff")
            .name("凝胶法杖")
            .durability(90)
            .weapon(WeaponStats {
                kind: WeaponKind::Magic,
                damage: 22.0,
                dtype: DamageType::Elemental,
                interval: 0.42,
                reach_or_speed: 16.0,
                knockback: 3.0,
                mana_cost: 12.0,
                ammo: None,
                // 本作自定义起手法杖沿用原版蓝宝石弹 `Projectile_123` 贴图，避免自造投射物。
                projectile: Some(123),
            })
            .color([0.45, 0.7, 1.0])
            .register()?;
        registry
            .item_entry(ItemId::CLOTH_BAG.0)
            .key("terraria:cloth_bag")
            .name("布袋")
            .bag_slots(8)
            .color([0.7, 0.6, 0.45])
            .register()?;
        registry
            .item_entry(ItemId::TRAVEL_PACK.0)
            .key("terraria:travel_pack")
            .name("旅行包")
            .bag_slots(16)
            .color([0.45, 0.55, 0.4])
            .register()?;
        registry
            .item_entry(ItemId::WOOD_ARMOR.0)
            .key("terraria:wood_armor")
            .name("树脂甲")
            .color([0.55, 0.4, 0.25])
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
