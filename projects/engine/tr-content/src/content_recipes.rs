//! 过渡期配方模块。通过 [ContentModule] 登记，删除平行 RECIPES 数组。
//!
//! 条目逐一对照原版 `Terraria/Recipe.cs` 的 `createItem`、`requiredItem` 与
//! `requiredTile`。尚未具备原版站点的配方（床需要锯木机与丝绸）并不以假配方替代。

use tr_types::ItemId;

use crate::module::ContentModule;
use crate::recipes::RecipeStation;
use crate::registry::ContentRegistry;

pub struct BootstrapRecipes;

impl ContentModule for BootstrapRecipes {
    fn name(&self) -> &str {
        "bootstrap_recipes"
    }

    fn depends_on(&self) -> &[&str] {
        &["bootstrap_items"]
    }

    fn register(&self, registry: &mut ContentRegistry) -> Result<(), String> {
        // 工作台：10 木材，徒手（Recipe.cs 36）。
        registry
            .recipe(ItemId::WORKBENCH, 1)
            .key("terraria:workbench")
            .label("工作台 ×1")
            .station(RecipeStation::Hand)
            .ingredient(ItemId::WOOD, 10)
            .register()?;
        // 铁砧：5 铁锭，工作台（Recipe.cs 35）。
        registry
            .recipe(ItemId::IRON_ANVIL, 1)
            .key("terraria:iron_anvil")
            .label("铁砧 ×1")
            .station(RecipeStation::Workbench)
            .ingredient(ItemId::IRON_BAR, 5)
            .register()?;
        // 铜工具：铁砧（Recipe.cs 3509/3506/3505/3507）。
        registry
            .recipe(ItemId::COPPER_PICK, 1)
            .key("terraria:copper_pickaxe")
            .label("铜镐 ×1")
            .station(RecipeStation::Anvil)
            .ingredient(ItemId::COPPER_BAR, 8)
            .ingredient(ItemId::WOOD, 4)
            .register()?;
        registry
            .recipe(ItemId::COPPER_AXE, 1)
            .key("terraria:copper_axe")
            .label("铜斧 ×1")
            .station(RecipeStation::Anvil)
            .ingredient(ItemId::COPPER_BAR, 6)
            .ingredient(ItemId::WOOD, 3)
            .register()?;
        registry
            .recipe(ItemId::COPPER_HAMMER, 1)
            .key("terraria:copper_hammer")
            .label("铜锤 ×1")
            .station(RecipeStation::Anvil)
            .ingredient(ItemId::COPPER_BAR, 8)
            .ingredient(ItemId::WOOD, 3)
            .register()?;
        registry
            .recipe(ItemId::COPPER_SWORD, 1)
            .key("terraria:copper_shortsword")
            .label("铜短剑 ×1")
            .station(RecipeStation::Anvil)
            .ingredient(ItemId::COPPER_BAR, 5)
            .register()?;
        // 铜护甲：铁砧（Recipe.cs 铜头盔 12 / 铜链甲 20 / 铜护胫 16 铜锭）。
        registry
            .recipe(ItemId::COPPER_HELMET, 1)
            .key("terraria:copper_helmet")
            .label("铜头盔 ×1")
            .station(RecipeStation::Anvil)
            .ingredient(ItemId::COPPER_BAR, 12)
            .register()?;
        registry
            .recipe(ItemId::COPPER_CHAINMAIL, 1)
            .key("terraria:copper_chainmail")
            .label("铜链甲 ×1")
            .station(RecipeStation::Anvil)
            .ingredient(ItemId::COPPER_BAR, 20)
            .register()?;
        registry
            .recipe(ItemId::COPPER_GREAVES, 1)
            .key("terraria:copper_greaves")
            .label("铜护胫 ×1")
            .station(RecipeStation::Anvil)
            .ingredient(ItemId::COPPER_BAR, 16)
            .register()?;
        // 铁工具：铁砧（Recipe.cs 1/10/7/6）。
        registry
            .recipe(ItemId::IRON_PICK, 1)
            .key("terraria:iron_pickaxe")
            .label("铁镐 ×1")
            .station(RecipeStation::Anvil)
            .ingredient(ItemId::IRON_BAR, 10)
            .ingredient(ItemId::WOOD, 3)
            .register()?;
        registry
            .recipe(ItemId::IRON_AXE, 1)
            .key("terraria:iron_axe")
            .label("铁斧 ×1")
            .station(RecipeStation::Anvil)
            .ingredient(ItemId::IRON_BAR, 8)
            .ingredient(ItemId::WOOD, 3)
            .register()?;
        registry
            .recipe(ItemId::IRON_HAMMER, 1)
            .key("terraria:iron_hammer")
            .label("铁锤 ×1")
            .station(RecipeStation::Anvil)
            .ingredient(ItemId::IRON_BAR, 8)
            .ingredient(ItemId::WOOD, 3)
            .register()?;
        registry
            .recipe(ItemId::IRON_SWORD, 1)
            .key("terraria:iron_shortsword")
            .label("铁短剑 ×1")
            .station(RecipeStation::Anvil)
            .ingredient(ItemId::IRON_BAR, 6)
            .register()?;
        // 木制武器与家具：工作台（Recipe.cs 24/196/39）。
        registry
            .recipe(ItemId::WOOD_HAMMER, 1)
            .key("terraria:wood_hammer")
            .label("木锤 ×1")
            .station(RecipeStation::Workbench)
            .ingredient(ItemId::WOOD, 8)
            .register()?;
        registry
            .recipe(ItemId::WOOD_SWORD, 1)
            .key("terraria:wood_sword")
            .label("木剑 ×1")
            .station(RecipeStation::Workbench)
            .ingredient(ItemId::WOOD, 7)
            .register()?;
        registry
            .recipe(ItemId::PLATFORM, 2)
            .key("terraria:platform")
            .label("木平台 ×2")
            .station(RecipeStation::Hand)
            .ingredient(ItemId::WOOD, 1)
            .register()?;
        registry
            .recipe(ItemId::WOOD_WALL, 4)
            .key("terraria:wood_wall")
            .label("木墙 ×4")
            .station(RecipeStation::Workbench)
            .ingredient(ItemId::WOOD, 1)
            .register()?;
        registry
            .recipe(ItemId::STONE_WALL, 4)
            .key("terraria:stone_wall")
            .label("石墙 ×4")
            .station(RecipeStation::Workbench)
            .ingredient(ItemId::STONE, 1)
            .register()?;
        registry
            .recipe(ItemId::CHEST, 1)
            .key("terraria:chest")
            .label("木箱 ×1")
            .station(RecipeStation::Workbench)
            .ingredient(ItemId::WOOD, 8)
            .ingredient(ItemId::IRON_BAR, 2)
            .register()?;
        // 火把：1 木材 + 1 凝胶 → 3，徒手（Recipe.cs 8）。
        registry
            .recipe(ItemId::TORCH, 3)
            .key("terraria:torch")
            .label("火把 ×3")
            .station(RecipeStation::Hand)
            .ingredient(ItemId::WOOD, 1)
            .ingredient(ItemId::GEL, 1)
            .register()?;
        // 木弓：10 木材，工作台（Recipe.cs 39）。
        registry
            .recipe(ItemId::WOOD_BOW, 1)
            .key("terraria:wood_bow")
            .label("木弓 ×1")
            .station(RecipeStation::Workbench)
            .ingredient(ItemId::WOOD, 10)
            .register()?;
        // 木箭：1 木材 + 1 石 → 25，工作台（Recipe.cs 40）。
        registry
            .recipe(ItemId::WOOD_ARROW, 25)
            .key("terraria:wood_arrow")
            .label("木箭 ×25")
            .station(RecipeStation::Workbench)
            .ingredient(ItemId::WOOD, 1)
            .ingredient(ItemId::STONE, 1)
            .register()?;
        // 熔炉：20 石 + 4 木材 + 3 火把，工作台（Recipe.cs 33）。
        registry
            .recipe(ItemId::FURNACE, 1)
            .key("terraria:furnace")
            .label("熔炉 ×1")
            .station(RecipeStation::Workbench)
            .ingredient(ItemId::STONE, 20)
            .ingredient(ItemId::WOOD, 4)
            .ingredient(ItemId::TORCH, 3)
            .register()?;
        // 熔炼：3 矿石 → 1 锭，熔炉。
        registry
            .recipe(ItemId::COPPER_BAR, 1)
            .key("terraria:smelt_copper")
            .label("铜锭 ×1")
            .station(RecipeStation::Furnace)
            .ingredient(ItemId::COPPER_ORE, 3)
            .register()?;
        registry
            .recipe(ItemId::IRON_BAR, 1)
            .key("terraria:smelt_iron")
            .label("铁锭 ×1")
            .station(RecipeStation::Furnace)
            .ingredient(ItemId::IRON_ORE, 3)
            .register()?;
        Ok(())
    }
}