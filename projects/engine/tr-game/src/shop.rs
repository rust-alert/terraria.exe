//! 商人商店：货架、价格与多币种扣款均按原版。
//!
//! 货架来自 `Chest.cs::SetupShop` 的 `case 1`（商人，`NPCInteractions.cs` 中
//! `Shop(17, 1)`），价格来自 `Item.cs` 各 `SetDefaults` 的 `value`（铜币）。
//! 当前只开放无世界条件的基础货架；雪地/丛林/困难模式/血月等条件货架待对应
//! 世界状态接入后再加，不伪造替代品。

use tr_types::ItemId;

use crate::player::{Inventory, ItemStack};
pub use crate::coin::{coin_value, format_coins};

/// 一条商品。原版商店每次买 1 件，不打包。
#[derive(Debug, Clone, Copy)]
pub struct ShopOffer {
    pub item: ItemId,
    pub count: u32,
    /// 原版 `Item.value`，单位铜币。
    pub price: u64,
}

/// 商人基础货架，顺序与 `Chest.cs::SetupShop case 1` 的 `SetDefaults` 一致。
pub const MERCHANT_OFFERS: &[ShopOffer] = &[
    // Item 88：MiningHelmet，defense=2、headSlot=11、value=buyPrice(0,4)=4 金币。
    ShopOffer {
        item: ItemId::MINING_HELMET,
        count: 1,
        price: 40_000,
    },
    // Item 87：PiggyBank，createTile=29、value=10000=1 金币。
    ShopOffer {
        item: ItemId::PIGGY_BANK,
        count: 1,
        price: 10_000,
    },
    // Item 35：IronAnvil，value=5000=50 银币。
    ShopOffer {
        item: ItemId::IRON_ANVIL,
        count: 1,
        price: 5_000,
    },
    // Item 1991：BugNet，value=buyPrice(0,0,25)=25 银币。
    ShopOffer {
        item: ItemId::BUG_NET,
        count: 1,
        price: 2_500,
    },
    // Item 3509：CopperPickaxe，pick=35、useTime=15、damage=4、value=500=5 银币。
    ShopOffer {
        item: ItemId::COPPER_PICK,
        count: 1,
        price: 500,
    },
    // Item 3506：CopperAxe，axe=7、useTime=21、damage=3、value=400=4 银币。
    ShopOffer {
        item: ItemId::COPPER_AXE,
        count: 1,
        price: 400,
    },
    // Item 8：Torch，createTile=4、value=50 铜币。
    ShopOffer {
        item: ItemId::TORCH,
        count: 1,
        price: 50,
    },
    // Item 28：LesserHealingPotion，healLife=50、value=300=3 银币。
    ShopOffer {
        item: ItemId::LESSER_HEALING_POTION,
        count: 1,
        price: 300,
    },
    // Item 110：LesserManaPotion，value=buyPrice(0,0,1)=1 银币。
    ShopOffer {
        item: ItemId::LESSER_MANA_POTION,
        count: 1,
        price: 100,
    },
    // Item 40：WoodenArrow，damage=5、value=5 铜币。
    ShopOffer {
        item: ItemId::WOOD_ARROW,
        count: 1,
        price: 5,
    },
    // Item 42：Shuriken，damage=10、useTime=15、value=15 铜币。
    ShopOffer {
        item: ItemId::SHURIKEN,
        count: 1,
        price: 15,
    },
    // Item 965：Rope，createTile=213、value=10 铜币。
    ShopOffer {
        item: ItemId::ROPE,
        count: 1,
        price: 10,
    },
    // Item 1786：Sickle，damage=9、useTime=24、value=buyPrice(0,0,60)=60 银币。
    ShopOffer {
        item: ItemId::SICKLE,
        count: 1,
        price: 6_000,
    },
];

/// 快捷栏与背包中所有硬币的总价值（铜币）。原版 `Utils.CoinsCount` 只数背包钱币槽。
pub fn coins_total(inv: &Inventory) -> u64 {
    inv.all_slots()
        .flatten()
        .filter_map(|s| coin_value(s.id).map(|v| v.saturating_mul(s.count as u64)))
        .fold(0u64, u64::saturating_add)
}

#[derive(Clone, Copy)]
enum CoinSlot {
    Hotbar(usize),
    Bag(usize),
    Coins(usize),
}

fn clear_slot(inv: &mut Inventory, slot: CoinSlot) {
    match slot {
        CoinSlot::Hotbar(i) => inv.hotbar[i] = None,
        CoinSlot::Bag(i) => inv.bag[i] = None,
        CoinSlot::Coins(i) => inv.coins[i] = None,
    }
}

fn set_slot(inv: &mut Inventory, slot: CoinSlot, stack: ItemStack) {
    match slot {
        CoinSlot::Hotbar(i) => inv.hotbar[i] = Some(stack),
        CoinSlot::Bag(i) => inv.bag[i] = Some(stack),
        CoinSlot::Coins(i) => inv.coins[i] = Some(stack),
    }
}

fn empty_slot(inv: &mut Inventory, slot: CoinSlot) -> bool {
    match slot {
        CoinSlot::Hotbar(i) => inv.hotbar[i].is_none(),
        CoinSlot::Bag(i) => inv.bag[i].is_none(),
        CoinSlot::Coins(i) => inv.coins[i].is_none(),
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
    for (i, slot) in inv.coins.iter().enumerate() {
        if slot.as_ref().is_some_and(|s| coin_value(s.id).is_some()) {
            coin_slots.push(CoinSlot::Coins(i));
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

    // 找零：优先放回原钱币槽/钱币列，再占用其余空格（原版也要空格才能找零）。
    let mut write_slots = coin_slots;
    if stacks.len() > write_slots.len() {
        for i in 0..inv.coins.len() {
            if write_slots.len() >= stacks.len() {
                break;
            }
            let s = CoinSlot::Coins(i);
            if empty_slot(inv, s) {
                write_slots.push(s);
            }
        }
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
    true
}

/// 尝试购买。成功返回提示，失败返回原因；背包放不下时不扣钱（中文兼容入口）。
pub fn try_buy(inv: &mut Inventory, offer_i: usize) -> Result<String, String> {
    try_buy_lang(inv, offer_i, crate::text::GameLang::ZhHans)
}

/// 按会话语言购买，钱币与物品名走统一文本表。
pub fn try_buy_lang(
    inv: &mut Inventory,
    offer_i: usize,
    lang: crate::text::GameLang,
) -> Result<String, String> {
    use crate::coin::format_coins_lang;
    use crate::text::{fmt, item_name, text};
    let offer = MERCHANT_OFFERS
        .get(offer_i)
        .ok_or_else(|| text(lang, "shop_no_item").to_string())?;
    let total = coins_total(inv);
    if total < offer.price {
        return Err(fmt(
            lang,
            "shop_not_enough",
            &[
                &format_coins_lang(offer.price, lang),
                &format_coins_lang(total, lang),
            ],
        ));
    }
    let snapshot = inv.clone();
    if !pay_coins(inv, offer.price) {
        *inv = snapshot;
        return Err(text(lang, "shop_pay_failed").into());
    }
    let left = inv.add(offer.item, offer.count);
    if left > 0 {
        *inv = snapshot;
        return Err(text(lang, "shop_bag_full").into());
    }
    let item = item_name(lang, offer.item);
    Ok(fmt(
        lang,
        "shop_bought",
        &[&item, &format_coins_lang(offer.price, lang)],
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