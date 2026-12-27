//! 当前会用到的物块，按公开类型 id 注册。
//!
//! 与模组走同一个 [ContentModule]。这里只登记本客户端已经实现交互的类型，
//! 不是从安装目录导出的全表。贴图文件号与类型 id 相同，运行时再打开 Tiles_{id}.xnb。

use tr_types::{BlockId, ItemId};

use crate::module::ContentModule;
use crate::recipes::RecipeStation;
use crate::registry::{ContentRegistry, DoorRole, InteractKind};

pub struct VanillaTiles;

impl ContentModule for VanillaTiles {
    fn name(&self) -> &str {
        "vanilla_tiles"
    }

    fn register(&self, registry: &mut ContentRegistry) -> Result<(), String> {
        registry
            .tile(0)
            .key("terraria:dirt")
            .name("泥土")
            .solid(true)
            .merge_dirt(true)
            .max_hp(50)
            .drop(ItemId::DIRT)
            .color([0.55, 0.38, 0.22, 1.0])
            .register()?;
        registry
            .tile(1)
            .key("terraria:stone")
            .name("石头")
            .solid(true)
            .merge_dirt(true)
            .max_hp(100)
            .drop(ItemId::STONE)
            .color([0.55, 0.58, 0.62, 1.0])
            .register()?;
        registry
            .tile(2)
            .key("terraria:grass")
            .name("草")
            .solid(true)
            .merge_dirt(true)
            .max_hp(50)
            .drop(ItemId::DIRT)
            .color([0.28, 0.62, 0.28, 1.0])
            .register()?;
        registry
            .tile(4)
            .key("terraria:torch")
            .name("火把")
            .frame_important(true)
            .replaceable(true)
            .light_radius(8)
            .max_hp(10)
            .drop(ItemId::TORCH)
            .house_space(true)
            .color([0.55, 0.32, 0.12, 1.0])
            .register()?;
        registry
            .tile(5)
            .key("terraria:trees")
            .name("树")
            .tree(true)
            .frame_important(true)
            .max_hp(60)
            .drop(ItemId::WOOD)
            .house_space(true)
            .color([0.55, 0.35, 0.18, 1.0])
            .register()?;
        registry
            .tile(9)
            .key("terraria:clay")
            .name("粘土")
            .solid(true)
            .merge_dirt(true)
            .max_hp(50)
            .color([0.72, 0.42, 0.32, 1.0])
            .register()?;
        registry
            .tile(10)
            .key("terraria:closed_door")
            .name("关着的门")
            .solid(true)
            .frame_important(true)
            .max_hp(50)
            .interact(InteractKind::Door)
            .door_role(DoorRole::Closed {
                opens_to: BlockId::OPEN_DOOR,
            })
            .color([0.55, 0.35, 0.18, 1.0])
            .register()?;
        registry
            .tile(11)
            .key("terraria:open_door")
            .name("开着的门")
            .solid(false)
            .frame_important(true)
            .max_hp(50)
            .house_space(true)
            .interact(InteractKind::Door)
            .door_role(DoorRole::Open {
                closes_to: BlockId::CLOSED_DOOR,
            })
            .color([0.55, 0.35, 0.18, 1.0])
            .register()?;
        registry
            .tile(161)
            .key("terraria:ice")
            .name("冰雪块")
            .solid(true)
            .merge_dirt(true)
            .max_hp(50)
            .color([0.72, 0.86, 0.95, 1.0])
            .register()?;
        registry
            .tile(6)
            .key("terraria:iron")
            .name("铁矿")
            .solid(true)
            .merge_dirt(true)
            .max_hp(150)
            .mine_power(35)
            .drop(ItemId::IRON_ORE)
            .color([0.55, 0.58, 0.62, 1.0])
            .register()?;
        registry
            .tile(7)
            .key("terraria:copper")
            .name("铜矿")
            .solid(true)
            .merge_dirt(true)
            .max_hp(80)
            .mine_power(20)
            .drop(ItemId::COPPER_ORE)
            .color([0.72, 0.48, 0.28, 1.0])
            .register()?;
        registry
            .tile(16)
            .key("terraria:iron_anvil")
            .name("铁砧")
            .solid(true)
            .frame_important(true)
            .max_hp(100)
            .drop(ItemId::IRON_ANVIL)
            .house_space(true)
            .interact(InteractKind::CraftStation(RecipeStation::Anvil))
            .color([0.42, 0.42, 0.44, 1.0])
            .register()?;
        registry
            .tile(17)
            .key("terraria:furnace")
            .name("熔炉")
            .solid(true)
            .frame_important(true)
            .light_radius(5)
            .max_hp(100)
            .drop(ItemId::FURNACE)
            .house_space(true)
            .interact(InteractKind::CraftStation(RecipeStation::Furnace))
            .color([0.35, 0.32, 0.30, 1.0])
            .register()?;
        registry
            .tile(18)
            .key("terraria:workbench")
            .name("工作台")
            .solid(true)
            .frame_important(true)
            .max_hp(100)
            .drop(ItemId::WORKBENCH)
            .house_space(true)
            .house_furniture(true)
            .interact(InteractKind::CraftStation(RecipeStation::Workbench))
            .color([0.62, 0.42, 0.22, 1.0])
            .register()?;
        registry
            .tile(19)
            .key("terraria:platform")
            .name("木平台")
            .solid_top(true)
            .frame_important(true)
            .max_hp(40)
            .drop(ItemId::PLATFORM)
            .house_space(true)
            .color([0.5, 0.32, 0.16, 1.0])
            .register()?;
        registry
            .tile(20)
            .key("terraria:sapling")
            .name("树苗")
            .frame_important(true)
            .replaceable(true)
            .max_hp(10)
            .drop(ItemId::SAPLING)
            .house_space(true)
            .color([0.35, 0.72, 0.28, 1.0])
            .register()?;
        registry
            .tile(21)
            .key("terraria:chest")
            .name("木箱")
            .solid(true)
            .frame_important(true)
            .max_hp(60)
            .drop(ItemId::CHEST)
            .house_space(true)
            .house_furniture(true)
            .interact(InteractKind::Chest)
            .color([0.58, 0.38, 0.18, 1.0])
            .register()?;
        registry
            .tile(30)
            .key("terraria:wood")
            .name("木材")
            .solid(true)
            .max_hp(60)
            .drop(ItemId::WOOD)
            .color([0.55, 0.35, 0.18, 1.0])
            .register()?;
        registry
            .tile(53)
            .key("terraria:sand")
            .name("沙子")
            .solid(true)
            .merge_dirt(true)
            .max_hp(50)
            .drop(ItemId::SAND)
            .color([0.82, 0.72, 0.42, 1.0])
            .register()?;
        registry
            .tile(55)
            .key("terraria:sign")
            .name("告示牌")
            .frame_important(true)
            .max_hp(40)
            .house_space(true)
            .interact(InteractKind::Sign)
            .color([0.7, 0.5, 0.28, 1.0])
            .register()?;
        registry
            .tile(79)
            .key("terraria:bed")
            .name("床")
            .solid(true)
            .frame_important(true)
            .max_hp(40)
            .drop(ItemId::BED)
            .house_space(true)
            .house_furniture(true)
            .interact(InteractKind::Bed)
            .color([0.7, 0.25, 0.3, 1.0])
            .register()?;
        registry
            .tile(147)
            .key("terraria:snow")
            .name("雪块")
            .solid(true)
            .merge_dirt(true)
            .max_hp(50)
            .drop(ItemId::SNOW)
            .color([0.88, 0.92, 0.96, 1.0])
            .register()?;
        registry
            .tile(192)
            .key("terraria:leaf")
            .name("树叶")
            .replaceable(true)
            .max_hp(20)
            .tiles_file(Some(192))
            .house_space(true)
            .color([0.22, 0.55, 0.22, 0.85])
            .register()?;
        registry
            .tile(213)
            .key("terraria:rope")
            .name("绳索")
            .ladder(true)
            .frame_important(true)
            .replaceable(true)
            .max_hp(10)
            .drop(ItemId::ROPE)
            .house_space(true)
            .color([0.68, 0.5, 0.26, 1.0])
            .register()?;
        // 地狱 / 丛林高频块：保证碰撞与挖矿，贴图按类型 id 对齐 Tiles_N。
        registry
            .tile(56)
            .key("terraria:obsidian")
            .name("黑曜石")
            .solid(true)
            .merge_dirt(true)
            .max_hp(200)
            .mine_power(55)
            .color([0.22, 0.18, 0.28, 1.0])
            .register()?;
        registry
            .tile(57)
            .key("terraria:ash")
            .name("灰烬")
            .solid(true)
            .merge_dirt(true)
            .max_hp(50)
            .color([0.42, 0.38, 0.36, 1.0])
            .register()?;
        registry
            .tile(58)
            .key("terraria:hellstone")
            .name("狱石")
            .solid(true)
            .merge_dirt(true)
            .max_hp(200)
            .mine_power(65)
            .color([0.72, 0.28, 0.12, 1.0])
            .register()?;
        registry
            .tile(59)
            .key("terraria:mud")
            .name("泥")
            .solid(true)
            .merge_dirt(true)
            .max_hp(50)
            .color([0.38, 0.28, 0.2, 1.0])
            .register()?;
        registry
            .tile(60)
            .key("terraria:jungle_grass")
            .name("丛林草")
            .solid(true)
            .merge_dirt(true)
            .max_hp(50)
            .color([0.22, 0.55, 0.28, 1.0])
            .register()?;
        // 公开资料中没有独立木梯 Tile。本重写暂用本地编号 1000，贴图复用绳索图集。
        registry
            .tile(1000)
            .key("terraria:ladder")
            .name("木梯")
            .ladder(true)
            .frame_important(true)
            .replaceable(true)
            .max_hp(10)
            .drop(ItemId::LADDER)
            .tiles_file(Some(213))
            .house_space(true)
            .color([0.48, 0.3, 0.14, 1.0])
            .register()?;
        Ok(())
    }
}
