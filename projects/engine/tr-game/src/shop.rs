//! 商人商店：货架、价格与多币种扣款均按原版。
//!
//! 货架来自 `Chest.cs::SetupShop` 的 `case 1`（商人，`NPCInteractions.cs` 中
//! `Shop(17, 1)`），价格来自 `Item.cs` 各 `SetDefaults` 的 `value`（铜币）。
//! 当前只开放无世界条件的基础货架；雪地/丛林/困难模式/血月等条件货架待对应
//! 世界状态接入后再加，不伪造替代品。

use tr_types::ItemId;

use crate::player::{Inventory, ItemStack};

/// 一条商品。原版商店每次买 1 件，不打包。
#[derive(Debug, Clone, Copy)]
pub struct ShopOffer {
    pub item: ItemId,
    pub count: u32,
    /// 原版 `Item.value`，单位铜币。
    pub price: u64,
    pub label: &'static str,
}

/// 商人基础货架，顺序与 `Chest.cs::SetupShop case 1` 的 `SetDefaults` 一致。
pub const MERCHANT_OFFERS: &[ShopOffer] = &[
    // Item 88：MiningHelmet，defense=2、headSlot=11、value=buyPrice(0,4)=4 金币。
    ShopOffer {
        item: ItemId::MINING_HELMET,
        count: 1,
        price: 40_000,
        label: "挖矿头盔",
    },
    // Item 87：PiggyBank，createTile=29、value=10000=1 金币。
    ShopOffer {
        item: ItemId::PIGGY_BANK,
        count: 1,
        price: 10_000,
        label: "猪猪存钱罐",
    },
    // Item 35：IronAnvil，value=5000=50 银币。
    ShopOffer {
        item: ItemId::IRON_ANVIL,
        count: 1,
        price: 5_000,
        label: "铁砧",
    },
    // Item 1991：BugNet，value=buyPrice(0,0,25)=25 银币。
    ShopOffer {
        item: ItemId::BUG_NET,
        count: 1,
        price: 2_500,
        label: "虫网",
    },
    // Item 3509：CopperPickaxe，pick=35、useTime=15、damage=4、value=500=5 银币。
    ShopOffer {
        item: ItemId::COPPER_PICK,
        count: 1,
        price: 500,
        label: "铜镐",
    },
    // Item 3506：CopperAxe，axe=7、useTime=21、damage=3、value=400=4 银币。
    ShopOffer {
        item: ItemId::COPPER_AXE,
        count: 1,
        price: 400,
        label: "铜斧",
    },
    // Item 8：Torch，createTile=4、value=50 铜币。
    ShopOffer {
        item: ItemId::TORCH,
        count: 1,
        price: 50,
        label: "火把",
    },
    // Item 28：LesserHealingPotion，healLife=50、value=300=3 银币。
    ShopOffer {
        item: ItemId::LESSER_HEALING_POTION,
        count: 1,
        price: 300,
        label: "弱效治疗药水",
    },
    // Item 110：LesserManaPotion，value=buyPrice(0,0,1)=1 银币。
    ShopOffer {
        item: ItemId::LESSER_MANA_POTION,
        count: 1,
        price: 100,
        label: "弱效魔力药水",
    },
    // Item 40：WoodenArrow，damage=5、value=5 铜币。
    ShopOffer {
        item: ItemId::WOOD_ARROW,
        count: 1,
        price: 5,
        label: "木箭",
    },
    // Item 42：Shuriken，damage=10、useTime=15、value=15 铜币。
    ShopOffer {
        item: ItemId::SHURIKEN,
        count: 1,
        price: 15,
        label: "手里剑",
    },
    // Item 965：Rope，createTile=213、value=10 铜币。
    ShopOffer {
        item: ItemId::ROPE,
        count: 1,
        price: 10,
        label: "绳索",
    },
    // Item 1786：Sickle，damage=9、useTime=24、value=buyPrice(0,0,60)=60 银币。
    ShopOffer {
        item: ItemId::SICKLE,
        count: 1,
        price: 6_000,
        label: "镰刀",
    },
];

/// 硬币面额（铜币）：`ItemID.CopperCoin=71` .. `PlatinumCoin=74`。
pub fn coin_value(id: ItemId) -> Option<u64> {
    match id {
        ItemId::COPPER_COIN => Some(1),
        ItemId::SILVER_COIN => Some(100),
        ItemId::GOLD_COIN => Some(10_000),
        ItemId::PLATINUM_COIN => Some(1_000_000),
        _ => None,
    }
}

/// 快捷栏与背包中所有硬币的总价值（铜币）。原版 `Utils.CoinsCount` 只数背包钱币槽。
pub fn coins_total(inv: &Inventory) -> u64 {
    inv.hotbar
        .iter()
        .chain(inv.bag.iter())
        .flatten()
        .filter_map(|s| coin_value(s.id).map(|v| v.saturating_mul(s.count as u64)))
        .fold(0u64, u64::saturating_add)
}

/// 按原版面额文本输出（铂金币/金币/银币/铜币）。
pub fn format_coins(copper: u64) -> String {
    if copper == 0 {
        return "0铜币".to_string();
    }
    let mut rest = copper;
    let mut out = String::new();
    for (unit, name) in [
        (1_000_000u64, "铂金币"),
        (10_000, "金币"),
        (100, "银币"),
        (1, "铜币"),
    ] {
        let n = rest / unit;
        if n > 0 {
            out.push_str(&format!("{n}{name}"));
            rest %= unit;
        }
    }
    out
}

#[derive(Clone, Copy)]
enum CoinSlot {
    Hotbar(usize),
    Bag(usize),
}

fn clear_slot(inv: &mut Inventory, slot: CoinSlot) {
    match slot {
        CoinSlot::Hotbar(i) => inv.hotbar[i] = None,
        CoinSlot::Bag(i) => inv.bag[i] = None,
    }
}

fn set_slot(inv: &mut Inventory, slot: CoinSlot, stack: ItemStack) {
    match slot {
        CoinSlot::Hotbar(i) => inv.hotbar[i] = Some(stack),
        CoinSlot::Bag(i) => inv.bag[i] = Some(stack),
    }
}

fn empty_slot(inv: &mut Inventory, slot: CoinSlot) -> bool {
    match slot {
        CoinSlot::Hotbar(i) => inv.hotbar[i].is_none(),
        CoinSlot::Bag(i) => inv.bag[i].is_none(),
    }
}

/// 从快捷栏+背包的硬币中扣除 `price` 铜币价值，并找零为原版面额。
/// 原版 `Player.TryPurchasing` 会拆大币找零；这里在钱币所在格与空格中完成同样结果。
pub fn pay_coins(inv: &mut Inventory, price: u64) -> bool {
    let total = coins_total(inv);
    if total < price {
        return false;
    }
    if price == 0 {
        return true;
    }

    let mut coin_slots = Vec::new();
    for (i, slot) in inv.hotbar.iter().enumerate() {
        if slot.as_ref().is_some_and(|s| coin_value(s.id).is_some()) {
            coin_slots.push(CoinSlot::Hotbar(i));
        }
    }
    for (i, slot) in inv.bag.iter().enumerate() {
        if slot.as_ref().is_some_and(|s| coin_value(s.id).is_some()) {
            coin_slots.push(CoinSlot::Bag(i));
        }
    }
    for &slot in &coin_slots {
        clear_slot(inv, slot);
    }

    // 找零：把剩余价值拆成原版四种硬币。
    let mut remaining = total - price;
    let mut stacks = Vec::new();
    for (value, id) in [
        (1_000_000u64, ItemId::PLATINUM_COIN),
        (10_000, ItemId::GOLD_COIN),
        (100, ItemId::SILVER_COIN),
        (1, ItemId::COPPER_COIN),
    ] {
        let n = remaining / value;
        if n > 0 {
            remaining %= value;
            stacks.push(ItemStack::new(id, n.min(u32::MAX as u64) as u32));
        }
    }

    // 先放回原来的硬币格；不够再找空格（原版也要空格才能找零）。
    let mut write_slots = coin_slots;
    if stacks.len() > write_slots.len() {
        for i in 0..inv.hotbar.len() {
            if write_slots.len() >= stacks.len() {
                break;
            }
            let s = CoinSlot::Hotbar(i);
            if empty_slot(inv, s) && !write_slots.iter().any(|x| matches!(x, CoinSlot::Hotbar(j) if *j == i)) {
                write_slots.push(s);
            }
        }
        for i in 0..inv.bag.len() {
            if write_slots.len() >= stacks.len() {
                break;
            }
            let s = CoinSlot::Bag(i);
            if empty_slot(inv, s) && !write_slots.iter().any(|x| matches!(x, CoinSlot::Bag(j) if *j == i)) {
                write_slots.push(s);
            }
        }
    }

    if stacks.len() <= write_slots.len() {
        for (slot, stack) in write_slots.into_iter().zip(stacks) {
            set_slot(inv, slot, stack);
        }
    } else {
        // 格子确实不够时，把余下价值并入最后一枚铜币栈；系统当前允许硬币栈超 100。
        let keep = write_slots.len().saturating_sub(1);
        let mut carry = 0u64;
        for (i, stack) in stacks.iter().enumerate() {
            let v = coin_value(stack.id).unwrap_or(0).saturating_mul(stack.count as u64);
            if i >= keep {
                carry = carry.saturating_add(v);
            }
        }
        for (slot, stack) in write_slots
            .iter()
            .copied()
            .take(keep)
            .zip(stacks.iter().take(keep).cloned())
        {
            set_slot(inv, slot, stack);
        }
        if let Some(&last) = write_slots.last() {
            set_slot(
                inv,
                last,
                ItemStack::new(ItemId::COPPER_COIN, carry.min(u32::MAX as u64) as u32),
            );
        }
    }
    inv.sync_bag_len();
    true
}

/// 尝试购买。成功返回提示，失败返回原因；背包放不下时不扣钱。
pub fn try_buy(inv: &mut Inventory, offer_i: usize) -> Result<String, String> {
    let offer = MERCHANT_OFFERS
        .get(offer_i)
        .ok_or_else(|| "没有这件货".to_string())?;
    let total = coins_total(inv);
    if total < offer.price {
        return Err(format!(
            "钱币不足（需要 {}，现有 {}）",
            format_coins(offer.price),
            format_coins(total)
        ));
    }
    let snapshot = inv.clone();
    if !pay_coins(inv, offer.price) {
        *inv = snapshot;
        return Err("扣款失败".into());
    }
    let left = inv.add(offer.item, offer.count);
    if left > 0 {
        *inv = snapshot;
        return Err("背包已满，买不下这件货".into());
    }
    Ok(format!(
        "购入 {}（−{}）",
        offer.label,
        format_coins(offer.price)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stock_coin(inv: &mut Inventory, id: ItemId, count: u32) {
        inv.hotbar[8] = Some(ItemStack::new(id, count));
    }

    #[test]
    fn merchant_shelf_matches_vanilla_case_1_order_and_prices() {
        let expected = [
            (88, 40_000u64),
            (87, 10_000),
            (35, 5_000),
            (1991, 2_500),
            (3509, 500),
            (3506, 400),
            (8, 50),
            (28, 300),
            (110, 100),
            (40, 5),
            (42, 15),
            (965, 10),
            (1786, 6_000),
        ];
        assert_eq!(MERCHANT_OFFERS.len(), expected.len());
        for (offer, (id, price)) in MERCHANT_OFFERS.iter().zip(expected) {
            assert_eq!(offer.item.0, id);
            assert_eq!(offer.count, 1);
            assert_eq!(offer.price, price);
        }
    }

    #[test]
    fn pays_with_mixed_coin_denominations_and_gives_change() {
        let mut inv = Inventory::default();
        stock_coin(&mut inv, ItemId::SILVER_COIN, 1);
        let msg = try_buy(&mut inv, 6).unwrap(); // 火把 50 铜币
        assert!(msg.contains("50铜币"));
        assert_eq!(inv.get(ItemId::TORCH), 1);
        assert_eq!(coins_total(&inv), 50);
        assert_eq!(inv.get(ItemId::SILVER_COIN), 0);
        assert_eq!(inv.get(ItemId::COPPER_COIN), 50);
    }

    #[test]
    fn pays_gold_coin_and_splits_remaining_change() {
        let mut inv = Inventory::default();
        stock_coin(&mut inv, ItemId::GOLD_COIN, 1);
        try_buy(&mut inv, 6).unwrap(); // 1 金币(10000 铜) - 50 铜 = 99 银币 50 铜币
        assert_eq!(coins_total(&inv), 9_950);
        assert_eq!(inv.get(ItemId::GOLD_COIN), 0);
        assert_eq!(inv.get(ItemId::SILVER_COIN), 99);
        assert_eq!(inv.get(ItemId::COPPER_COIN), 50);
    }

    #[test]
    fn exact_multidenomination_purchase_leaves_zero_coins() {
        let mut inv = Inventory::default();
        stock_coin(&mut inv, ItemId::SILVER_COIN, 10);
        // 铜镐 500 + 铜斧 400 + 弱效魔力 100 = 1000 铜币。
        try_buy(&mut inv, 4).unwrap();
        try_buy(&mut inv, 5).unwrap();
        try_buy(&mut inv, 8).unwrap();
        assert_eq!(coins_total(&inv), 0);
        assert_eq!(inv.get(ItemId::COPPER_PICK), 1);
        assert_eq!(inv.get(ItemId::COPPER_AXE), 1);
        assert_eq!(inv.get(ItemId::LESSER_MANA_POTION), 1);
    }

    #[test]
    fn insufficient_funds_does_not_mutate_inventory() {
        let mut inv = Inventory::default();
        stock_coin(&mut inv, ItemId::COPPER_COIN, 49);
        let before = inv.clone();
        let err = try_buy(&mut inv, 6).unwrap_err();
        assert!(err.contains("钱币不足"));
        assert_eq!(inv.hotbar, before.hotbar);
        assert_eq!(inv.bag, before.bag);
    }

    #[test]
    fn coin_text_uses_vanilla_denominations() {
        assert_eq!(format_coins(0), "0铜币");
        assert_eq!(format_coins(50), "50铜币");
        assert_eq!(format_coins(500), "5银币");
        assert_eq!(format_coins(40_000), "4金币");
        assert_eq!(format_coins(1_234_567), "1铂金币23金币45银币67铜币");
    }
}