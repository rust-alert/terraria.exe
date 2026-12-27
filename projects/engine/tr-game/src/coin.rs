//! 钱币面额与显示。数值与 `ItemID.CopperCoin=71` 至 `PlatinumCoin=74` 对齐。

use tr_types::ItemId;

/// 原版硬币单格堆叠上限（`Item.maxStack = 100`）。
pub const COIN_STACK_MAX: u32 = 100;

/// 单枚硬币价值（铜币）：铜 1、银 100、金 10000、铂金 1000000。
pub fn coin_value(id: ItemId) -> Option<u64> {
    match id {
        ItemId::COPPER_COIN => Some(1),
        ItemId::SILVER_COIN => Some(100),
        ItemId::GOLD_COIN => Some(10_000),
        ItemId::PLATINUM_COIN => Some(1_000_000),
        _ => None,
    }
}

/// 按原版面额输出：铂金币 / 金币 / 银币 / 铜币。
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coin_values_match_vanilla_item_ids() {
        assert_eq!(coin_value(ItemId::COPPER_COIN), Some(1));
        assert_eq!(coin_value(ItemId::SILVER_COIN), Some(100));
        assert_eq!(coin_value(ItemId::GOLD_COIN), Some(10_000));
        assert_eq!(coin_value(ItemId::PLATINUM_COIN), Some(1_000_000));
        assert_eq!(coin_value(ItemId::TORCH), None);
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