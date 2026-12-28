//! 统一「使用当前手持物」：左键主用，右键次要用。

use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use tr_types::{ItemId, WeaponKind};

use crate::enemy::{Enemy, try_melee};
use crate::fx::{DamageFloater, DustParticle};
use crate::player::{
    DigOutcome, EatOutcome, PlaceOutcome, Player,
};
use crate::text::{self, GameLang};
use crate::weapon::{self, FireOutcome};
use tr_world::World;

/// 主用结果：结构化事件，宿主播特效/音效与 toast 时不需要反解文本。
#[derive(Debug)]
pub enum PrimaryOutcome {
    Dig { outcome: DigOutcome, tx: i32, ty: i32 },
    Place { outcome: PlaceOutcome, tx: i32, ty: i32 },
    Melee(String),
    Ranged(FireOutcome),
    Eat(EatOutcome),
    Teleport,
}

impl PrimaryOutcome {
    /// 对应 toast 文本；`Eat` 不产生提示，返回 `None`。
    pub fn message(&self, lang: GameLang) -> Option<String> {
        match self {
            Self::Dig { outcome, .. } => Some(outcome.message(lang)),
            Self::Place { outcome, .. } => Some(text::fmt(
                lang,
                "place_result",
                &[&outcome.message(lang)],
            )),
            Self::Melee(msg) => Some(msg.clone()),
            Self::Ranged(fire) => fire.message(lang),
            Self::Eat(outcome) => Some(outcome.message(lang)),
            Self::Teleport => Some(text::text(lang, "teleport_home").into()),
        }
    }
}

/// 左键：使用当前手持物。
#[allow(clippy::too_many_arguments)]
pub fn primary_use(
    player: &mut Player,
    world: &mut World,
    enemies: &mut Vec<Enemy>,
    damage_fx: &mut Vec<DamageFloater>,
    dust_fx: &mut Vec<DustParticle>,
    projectiles: &mut Vec<weapon::Projectile>,
    loot_rng: &mut crate::loot::LootRng,
    tx: i32,
    ty: i32,
    aim_x: f32,
    aim_y: f32,
    pressed: bool,
    held: bool,
) -> Option<PrimaryOutcome> {
    let sel = player.selected_item();

    // 钩爪由 Q 专用，左键忽略。
    if sel.is_grapple() {
        return None;
    }

    // 魔镜：传回出生点 / 床铺家园。
    if pressed && sel == ItemId::MAGIC_MIRROR {
        let (hx, hy) = player
            .home_spawn
            .unwrap_or_else(|| world.spawn_pos());
        player.x = hx;
        player.y = hy;
        player.vx = 0.0;
        player.vy = 0.0;
        return Some(PrimaryOutcome::Teleport);
    }

    // 药水：按下沿饮用（治疗或魔力）。
    if pressed && sel.heal_amount().is_some() {
        return player.try_eat_result().map(PrimaryOutcome::Eat);
    }
    if pressed && sel.mana_amount().is_some() {
        return player.try_drink_mana_result().map(PrimaryOutcome::Eat);
    }

    // 专用墙物品：左键直接铺背景墙。
    if pressed && sel.as_wall().is_some() && sel.as_block().is_none() {
        return player
            .try_place_wall_result(world, tx, ty)
            .map(|outcome| PrimaryOutcome::Place { outcome, tx, ty });
    }

    // 可放置方块：按下沿放置。
    if pressed && sel.as_block().is_some() {
        return player
            .try_place_result(world, tx, ty)
            .map(|outcome| PrimaryOutcome::Place { outcome, tx, ty });
    }

    // 斧：对树格执行砍伐；否则继续走下方近战攻击。
    if sel.axe_power().is_some() && world.get(world.wrap_tx(tx), ty).is_tree() {
        if !held || !player.can_swing() {
            return None;
        }
        return player
            .chop_tree_result(world, tx, ty)
            .map(|outcome| PrimaryOutcome::Dig { outcome, tx, ty });
    }

    // 锤：目标有可拆背景墙时拆墙，否则继续走下方近战攻击。
    if sel.is_hammer() {
        if !held || !player.can_swing() {
            return None;
        }
        if world.get_wall(world.wrap_tx(tx), ty).mineable() {
            return player
                .dig_wall_at_result(world, tx, ty)
                .map(|outcome| PrimaryOutcome::Dig { outcome, tx, ty });
        }
    }

    let wpn = sel.weapon();
    let is_ranged = wpn
        .map(|w| matches!(w.kind, WeaponKind::Ranged | WeaponKind::Magic))
        .unwrap_or(false);
    // 原版短剑 `noMelee = true`，伤害全部来自突刺投射物（Projectile 938..=945）。
    let is_thrust = wpn.is_some_and(|w| {
        w.kind == WeaponKind::Melee
            && w.projectile.is_some_and(weapon::is_shortsword_projectile)
    });

    if is_ranged || is_thrust {
        if !held || !player.can_swing() {
            return None;
        }
        return weapon::try_fire_result(player, world, aim_x, aim_y, projectiles)
            .map(PrimaryOutcome::Ranged);
    }

    // 近战优先打怪，否则挖掘。
    if sel.melee_damage().is_some() || sel.is_tool() {
        if !held || !player.can_swing() {
            return None;
        }
        if let Some(msg) = try_melee(player, enemies, world, damage_fx, dust_fx, loot_rng) {
            player.mark_swing();
            return Some(PrimaryOutcome::Melee(msg));
        }
        if sel.mine_power().is_some() || !sel.is_tool() {
            return player
                .dig_hold_result(world, tx, ty)
                .map(|outcome| PrimaryOutcome::Dig { outcome, tx, ty });
        }
        return None;
    }

    if held {
        return player
            .dig_hold_result(world, tx, ty)
            .map(|outcome| PrimaryOutcome::Dig { outcome, tx, ty });
    }
    None
}

/// 右键次要使用：手持墙材时铺背景墙。
pub fn secondary_use_result(
    player: &mut Player,
    world: &mut World,
    tx: i32,
    ty: i32,
) -> Option<PlaceOutcome> {
    let sel = player.selected_item();
    if sel.as_wall().is_some() {
        return player.try_place_wall_result(world, tx, ty);
    }
    // 锤持有时右键也可铺墙（需背包有墙材——仍用手持材料语义，故仅墙材生效）。
    None
}

/// 旧文本接口。
pub fn secondary_use(player: &mut Player, world: &mut World, tx: i32, ty: i32) -> Option<String> {
    let lang = player.lang;
    secondary_use_result(player, world, tx, ty).map(|out| out.message(lang))
}
