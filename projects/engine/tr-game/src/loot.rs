//! 原版 1.4.5.6 普通敌怪击杀掉落（Classic）。
//!
//! 逐项对齐 `ItemDropDatabase.RegisterMiscDrops`、`NPC.NPCLoot_DropMoney`
//! 与 `NPC.NPCLoot_DropCommonLifeAndMana`。随机数由游玩状态持久持有，
//! 不再用种子/坐标拼凑固定掉落。

use tr_types::ItemId;

use crate::enemy::EnemyKind;

/// 掉落随机源（splitmix64）。只服务掉落掷骰，状态随存档会话推进。
#[derive(Debug, Clone, Copy)]
pub struct LootRng(u64);

impl LootRng {
    pub fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// 等价 `Main.rand.Next(minInclusive, maxExclusive)`。
    pub fn next_range(&mut self, min_inclusive: i32, max_exclusive: i32) -> i32 {
        let span = (max_exclusive - min_inclusive).max(1) as u64;
        min_inclusive + (self.next_u64() % span) as i32
    }

    fn next_float(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }

    /// `Main.rand.Next(denominator) == 0`。
    fn chance_one_in(&mut self, denominator: u32) -> bool {
        self.next_range(0, denominator.max(1) as i32) == 0
    }
}

/// 击杀时的玩家状态，过滤生命/魔力掉落。
#[derive(Debug, Clone, Copy)]
pub struct LootContext {
    pub hp: f32,
    pub max_hp: f32,
    pub mp: f32,
    pub max_mp: f32,
}

impl Default for LootContext {
    fn default() -> Self {
        Self {
            hp: 100.0,
            max_hp: 100.0,
            mp: 20.0,
            max_mp: 100.0,
        }
    }
}

/// 一次击杀产出的单堆物品。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drop {
    pub id: ItemId,
    pub count: u32,
}

/// 完整击杀掉落，按原版 `NPCLoot` 结算顺序：条目 → 钱币 → 心/星。
pub fn roll_npc_drops(kind: EnemyKind, rng: &mut LootRng, ctx: &LootContext) -> Vec<Drop> {
    let mut out = Vec::new();
    roll_item_rules(kind, rng, &mut out);
    roll_coins(kind.value(), rng, &mut out);
    roll_hearts_and_stars(kind.max_hp(), kind.touch_damage(), ctx, rng, &mut out);
    out
}

fn push(out: &mut Vec<Drop>, id: ItemId, count: i32) {
    if count > 0 {
        out.push(Drop {
            id,
            count: count as u32,
        });
    }
}

/// `ItemDropDatabase.RegisterMiscDrops` 中 NPC 1/2/3 的条目。
fn roll_item_rules(kind: EnemyKind, rng: &mut LootRng, out: &mut Vec<Drop>) {
    match kind {
        EnemyKind::BlueSlime => {
            // npcNetIds11：`ItemDropRule.Gel(1, 1, 2)`（普通世界不翻倍）。
            if rng.chance_one_in(1) {
                push(out, ItemId::GEL, rng.next_range(1, 3));
            }
            // `NormalvsExpert(1309, 10000, 7000)`，Classic 1/10000。
            if rng.chance_one_in(10_000) {
                push(out, ItemId::SLIME_STAFF, 1);
            }
        }
        EnemyKind::GreenSlime => {
            // `ItemDropDatabase.cs:1073-1085`：npcNetIds11/12 均不含 -3，原版不掉条目物品
            // （钱币与心/星仍走通用 NPCLoot_DropMoney / NPCLoot_DropCommonLifeAndMana）。
        }
        EnemyKind::PurpleSlime => {
            // npcNetIds12：`Gel(1, 2, 5)` + `NormalvsExpert(1309, 10000, 7000)`。
            if rng.chance_one_in(1) {
                push(out, ItemId::GEL, rng.next_range(2, 6));
            }
            if rng.chance_one_in(10_000) {
                push(out, ItemId::SLIME_STAFF, 1);
            }
        }
        EnemyKind::Zombie => {
            // npcNetIds15：三条独立 Common(1)。
            if rng.chance_one_in(50) {
                push(out, ItemId::SHACKLE, 1);
            }
            if rng.chance_one_in(250) {
                push(out, ItemId::ZOMBIE_ARM, 1);
            }
            if rng.chance_one_in(1500) {
                push(out, ItemId::SPIFFO_PLUSH, 1);
            }
        }
        EnemyKind::DemonEye => {
            // npcNetIds14：黑晶状体 1/100，失败后再判晶状体 1/3。
            if rng.chance_one_in(100) {
                push(out, ItemId::BLACK_LENS, 1);
            } else if rng.chance_one_in(3) {
                push(out, ItemId::LENS, 1);
            }
        }
    }
}

/// `NPC.NPCLoot_DropMoney`（Classic、无幸运、无金药剂、非血月）。
fn roll_coins(value: f32, rng: &mut LootRng, out: &mut Vec<Drop>) {
    let mut num = value;
    // 原版 `Main.rand.Next(-20, 76)` 左闭右开。
    num *= 1.0 + rng.next_range(-20, 76) as f32 * 0.01;
    if rng.next_range(0, 2) == 0 {
        num *= 1.0 + rng.next_range(5, 11) as f32 * 0.01;
    }
    if rng.next_range(0, 4) == 0 {
        num *= 1.0 + rng.next_range(10, 21) as f32 * 0.01;
    }
    if rng.next_range(0,8) == 0 {
        num *= 1.0 + rng.next_range(15, 31) as f32 * 0.01;
    }
    if rng.next_range(0,16) == 0 {
        num *= 1.0 + rng.next_range(20, 41) as f32 * 0.01;
    }
    if rng.next_range(0,32) == 0 {
        num *= 1.0 + rng.next_range(25, 51) as f32 * 0.01;
    }
    if rng.next_range(0,64) == 0 {
        num *= 1.0 + rng.next_range(50, 101) as f32 * 0.01;
    }
    while (num as i32) > 0 {
        if num > 1_000_000.0 {
            let mut n = (num / 1_000_000.0) as i32;
            if n > 50 && rng.next_range(0, 5) == 0 {
                n /= rng.next_range(0, 3) + 1;
            }
            if rng.next_range(0, 5) == 0 {
                n /= rng.next_range(0, 3) + 1;
            }
            let mut rest = n;
            while rest > 999 {
                rest -= 999;
                push(out, ItemId::PLATINUM_COIN, 999);
            }
            num -= 1_000_000.0 * n as f32;
            push(out, ItemId::PLATINUM_COIN, rest);
        } else if num > 10_000.0 {
            let mut n = (num / 10_000.0) as i32;
            if n > 50 && rng.next_range(0, 5) == 0 {
                n /= rng.next_range(0, 3) + 1;
            }
            if rng.next_range(0, 5) == 0 {
                n /= rng.next_range(0, 3) + 1;
            }
            num -= 10_000.0 * n as f32;
            push(out, ItemId::GOLD_COIN, n);
        } else if num > 100.0 {
            let mut n = (num / 100.0) as i32;
            if n > 50 && rng.next_range(0, 5) == 0 {
                n /= rng.next_range(0, 3) + 1;
            }
            if rng.next_range(0, 5) == 0 {
                n /= rng.next_range(0, 3) + 1;
            }
            num -= 100.0 * n as f32;
            push(out, ItemId::SILVER_COIN, n);
        } else {
            let mut n = num as i32;
            if n > 50 && rng.next_range(0, 5) == 0 {
                n /= rng.next_range(0, 3) + 1;
            }
            if rng.next_range(0, 5) == 0 {
                n /= rng.next_range(0, 4) + 1;
            }
            num -= n as f32;
            push(out, ItemId::COPPER_COIN, n);
        }
    }
}

/// `NPC.NPCLoot_DropCommonLifeAndMana`（Classic、幸运 0）。
fn roll_hearts_and_stars(
    life_max: f32,
    damage: f32,
    ctx: &LootContext,
    rng: &mut LootRng,
    out: &mut Vec<Drop>,
) {
    let eligible = life_max > 1.0 && damage > 0.0;
    if eligible && rng.next_range(0, 6) == 0 {
        if rng.next_range(0, 2) == 0 && ctx.mp < ctx.max_mp {
            push(out, ItemId::STAR, 1);
        } else if rng.next_range(0, 2) == 0 && ctx.hp < ctx.max_hp {
            push(out, ItemId::HEART, 1);
        }
    }
    if eligible && rng.next_range(0, 2) == 0 && ctx.mp < ctx.max_mp {
        push(out, ItemId::STAR, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count_of(drops: &[Drop], id: ItemId) -> u32 {
        drops.iter().filter(|d| d.id == id).map(|d| d.count).sum()
    }

    fn copper_value(drops: &[Drop]) -> u32 {
        drops
            .iter()
            .map(|d| match d.id {
                ItemId::COPPER_COIN => d.count,
                ItemId::SILVER_COIN => d.count * 100,
                ItemId::GOLD_COIN => d.count * 10_000,
                ItemId::PLATINUM_COIN => d.count * 1_000_000,
                _ => 0,
            })
            .sum()
    }

    #[test]
    fn blue_slime_always_drops_one_or_two_gel_and_rare_staff() {
        let mut rng = LootRng::new(1);
        let mut staffs = 0;
        for _ in 0..100_000 {
            let drops = roll_npc_drops(
                EnemyKind::BlueSlime,
                &mut rng,
                &LootContext {
                    hp: 1.0,
                    max_hp: 100.0,
                    mp: 100.0,
                    max_mp: 100.0,
                },
            );
            let gel = count_of(&drops, ItemId::GEL);
            assert!((1..=2).contains(&gel), "凝胶应为 1..=2，实际 {gel}");
            assert_eq!(count_of(&drops, ItemId::SLIME_STAFF) <= 1, true);
            if drops.iter().any(|d| d.id == ItemId::SLIME_STAFF) {
                staffs += 1;
            }
        }
        // 期望 10 次；固定种子下给出宽区间防止偶然漂移。
        assert!((2..=30).contains(&staffs), "1/10000 法杖样本数异常：{staffs}");
    }

    #[test]
    fn green_and_purple_slime_drops_match_vanilla_database() {
        let mut rng = LootRng::new(41);
        let ctx = LootContext::default();
        for _ in 0..20_000 {
            let drops = roll_npc_drops(EnemyKind::GreenSlime, &mut rng, &ctx);
            assert_eq!(count_of(&drops, ItemId::GEL), 0, "绿史莱姆原版无条目掉落");
            assert_eq!(count_of(&drops, ItemId::SLIME_STAFF), 0);
        }
        let mut staffs = 0;
        for _ in 0..100_000 {
            let drops = roll_npc_drops(EnemyKind::PurpleSlime, &mut rng, &ctx);
            let gel = count_of(&drops, ItemId::GEL);
            assert!((2..=5).contains(&gel), "紫史莱姆凝胶应为 2..=5，实际 {gel}");
            if drops.iter().any(|d| d.id == ItemId::SLIME_STAFF) {
                staffs += 1;
            }
        }
        assert!((2..=30).contains(&staffs), "紫史莱姆 1/10000 法杖样本异常：{staffs}");
    }

    #[test]
    fn zombie_common_drops_match_vanilla_denominators() {
        let mut rng = LootRng::new(7);
        let mut shackles = 0;
        let mut arms = 0;
        let mut plush = 0;
        for _ in 0..200_000 {
            let drops = roll_npc_drops(EnemyKind::Zombie, &mut rng, &LootContext::default());
            if drops.iter().any(|d| d.id == ItemId::SHACKLE) {
                shackles += 1;
            }
            if drops.iter().any(|d| d.id == ItemId::ZOMBIE_ARM) {
                arms += 1;
            }
            if drops.iter().any(|d| d.id == ItemId::SPIFFO_PLUSH) {
                plush += 1;
            }
        }
        assert!((3200..=4800).contains(&shackles), "1/50 镣铐样本：{shackles}");
        assert!((550..=1050).contains(&arms), "1/250 僵尸臂样本：{arms}");
        assert!((60..=210).contains(&plush), "1/1500 毛绒 Spiffo 样本：{plush}");
    }

    #[test]
    fn demon_eye_rolls_black_lens_first_then_lens_on_failure() {
        let mut rng = LootRng::new(11);
        let mut black = 0;
        let mut lens = 0;
        let mut both = 0;
        for _ in 0..100_000 {
            let drops = roll_npc_drops(EnemyKind::DemonEye, &mut rng, &LootContext::default());
            let b = drops.iter().any(|d| d.id == ItemId::BLACK_LENS);
            let l = drops.iter().any(|d| d.id == ItemId::LENS);
            if b {
                black += 1;
            }
            if l {
                lens += 1;
            }
            if b && l {
                both += 1;
            }
        }
        assert!((700..=1300).contains(&black), "1/100 黑晶状体样本：{black}");
        assert!((30_000..=36_000).contains(&lens), "失败后 1/3 晶状体样本：{lens}");
        assert_eq!(both, 0, "黑晶状体命中后不应再掉晶状体");
    }

    #[test]
    fn classic_coin_pipeline_splits_denominations_in_copper_units() {
        let mut rng = LootRng::new(23);
        let mut min = u32::MAX;
        let mut max = 0;
        for _ in 0..20_000 {
            let mut out = Vec::new();
            roll_coins(60.0, &mut rng, &mut out);
            let total = copper_value(&out);
            assert!(total >= 1, "击杀应至少掉 1 铜");
            assert!(
                out.iter().all(|d| matches!(
                    d.id,
                    ItemId::COPPER_COIN
                        | ItemId::SILVER_COIN
                        | ItemId::GOLD_COIN
                        | ItemId::PLATINUM_COIN
                )),
                "钱币管线只能产出四种钱币"
            );
            min = min.min(total);
            max = max.max(total);
        }
        assert!(min >= 40 && max <= 320, "价值 60 的钱币范围异常：{min}..{max}");
    }

    #[test]
    fn hearts_and_stars_only_drop_when_player_not_full() {
        let mut rng = LootRng::new(31);
        let full = LootContext {
            hp: 100.0,
            max_hp: 100.0,
            mp: 100.0,
            max_mp: 100.0,
        };
        for _ in 0..1000 {
            let drops = roll_npc_drops(EnemyKind::BlueSlime, &mut rng, &full);
            assert!(!drops
                .iter()
                .any(|d| d.id == ItemId::HEART || d.id == ItemId::STAR));
        }
    }
}