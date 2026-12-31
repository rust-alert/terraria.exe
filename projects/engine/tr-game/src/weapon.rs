//! 武器使用：近战已由 `enemy::try_melee`；此处管投射物。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use spark_types::{Color, Rect};
use spark_renderer::DrawList;
use tr_types::{DamageHit, DamageType, ItemId, WeaponKind, WeaponStats};

use crate::enemy::Enemy;
use crate::player::Player;
use crate::text::{self, fmt};
use tr_world::{LightMap, TILE, World, screen_len, screen_of, wrap_delta_x};

#[derive(Debug, Clone)]
pub enum ProjectileMotion {
    /// 普通弹道：按速度自由飞行。
    Ballistic,
    /// 原版 `Projectile.type = 1` 木箭（`aiStyle = 1`，`arrow = true`）：
    /// 宽高 10×10、`timeLeft = 1200`、`ai[0]` 每 tick +1，第 15 tick 起 `vy += 0.1`，
    /// `rotation = atan2(vy, vx) + π/2`，`tileCollide`。
    Arrow {
        /// 原版 `ai[0]`（tick 计数，封顶 15）。
        ai0: f32,
        /// 剩余帧时间累加器；每满 1/60 s 推进一个原版 tick。
        acc: f32,
        /// 原版 `timeLeft`（tick）。
        time_left: f32,
    },
    /// 原版 `aiStyle = 161` 短剑突刺：跟随玩家，`ai[0]` 0→16 后消失。
    Shortsword {
        /// 原版 `ai[0]`（`extraUpdates = 1`，每游戏刻 +2）。
        ai0: f32,
        /// 原版 `Opacity = Lerp(0,7,ai0) * Lerp(16,12,ai0)`。
        opacity: f32,
        /// 原版 `spriteDirection`。
        sprite_dir: i32,
        /// 本次突刺已命中的敌怪下标（每次挥击每怪只结算一次）。
        hit: Vec<usize>,
    },
}

#[derive(Debug, Clone)]
pub struct Projectile {
    /// TR-9E：弹幕实体稳定标识。
    pub uid: u64,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: f32,
    pub dtype: DamageType,
    pub knockback: f32,
    pub life: f32,
    /// 原版 `ProjectileID` 类型号，对应 `Projectile_<id>.xnb`。
    pub type_id: u16,
    pub motion: ProjectileMotion,
}

/// 原版 `Projectile.cs`：938..=945 为短剑类突刺投射物（`DefaultToShortsword`）。
pub fn is_shortsword_projectile(type_id: u16) -> bool {
    (938..=945).contains(&type_id) || type_id == 1127
}

/// 开火结果：成功附带攻击报告，失败按原因枚举给出本地化提示。
#[derive(Debug, Clone, PartialEq)]
pub enum FireOutcome {
    Fired { report: String },
    MissingItem(ItemId),
    NoProjectile,
    MissingAmmo(ItemId),
    ManaLow(f32),
}

impl FireOutcome {
    pub fn is_fired(&self) -> bool {
        matches!(self, Self::Fired { .. })
    }

    pub fn message(&self, lang: crate::text::GameLang) -> Option<String> {
        match self {
            Self::Fired { report } => Some(report.clone()),
            Self::MissingItem(id) => Some(fmt(
                lang,
                "missing_item",
                &[&text::item_name(lang, *id)],
            )),
            Self::NoProjectile => Some(text::text(lang, "weapon_no_projectile").into()),
            Self::MissingAmmo(id) => Some(fmt(
                lang,
                "missing_ammo",
                &[&text::item_name(lang, *id)],
            )),
            Self::ManaLow(cost) => {
                Some(fmt(lang, "mana_low", &[&format!("{cost:.0}")]))
            }
        }
    }
}

/// 朝世界坐标瞄准点开火；成功时推入 `out` 并扣弹药 / 魔力。
pub fn try_fire_result(
    player: &mut Player,
    world: &World,
    aim_x: f32,
    aim_y: f32,
    out: &mut Vec<Projectile>,
) -> Option<FireOutcome> {
    let item = player.selected_item();
    let Some(wpn) = item.weapon() else {
        return None;
    };
    if !player.can_swing() {
        return None;
    }
    if player.inv.get(item) == 0 {
        return Some(FireOutcome::MissingItem(item));
    }
    // 先确认武器有原版投射物，再扣除弹药与魔力，避免失败时白扣资源。
    let Some(type_id) = wpn.projectile else {
        if wpn.kind == WeaponKind::Melee {
            return None;
        }
        return Some(FireOutcome::NoProjectile);
    };
    let thrust = wpn.kind == WeaponKind::Melee && is_shortsword_projectile(type_id);
    if !thrust && !matches!(wpn.kind, WeaponKind::Ranged | WeaponKind::Magic) {
        return None;
    }
    if let Some(ammo) = wpn.ammo {
        if player.inv.get(ammo) == 0 {
            return Some(FireOutcome::MissingAmmo(ammo));
        }
    }
    if wpn.mana_cost > 0.0 && !player.try_spend_mana(wpn.mana_cost) {
        return Some(FireOutcome::ManaLow(wpn.mana_cost));
    }

    let (px, py, pw, ph) = player.hitbox();
    let ox = px + pw * 0.5;
    let oy = if thrust {
        py + ph * 0.5
    } else {
        py + ph * 0.35
    };
    let dx = wrap_delta_x(ox, aim_x);
    let dy = aim_y - oy;
    let raw_len = dx.hypot(dy);
    let len = raw_len.max(1.0);

    if thrust {
        // 原版短剑 `shootSpeed = 2.1`：速度单位为像素/更新，中心 = 玩家中心 + velocity*(ai0-1)。
        let (nx, ny) = if raw_len > 0.01 {
            (dx / len, dy / len)
        } else {
            (player.facing, 0.0)
        };
        let vx = nx * wpn.reach_or_speed;
        let vy = ny * wpn.reach_or_speed;
        if vx != 0.0 {
            player.facing = vx.signum();
        }
        let sprite_dir = if vx < 0.0 { -1 } else { 1 };
        out.push(Projectile {
            uid: crate::entity_id::next_entity_uid(),
            x: ox,
            y: oy,
            vx,
            vy,
            damage: wpn.damage,
            dtype: wpn.dtype,
            knockback: wpn.knockback,
            life: 16.0 / 120.0,
            type_id,
            motion: ProjectileMotion::Shortsword {
                ai0: 0.0,
                opacity: 0.0,
                sprite_dir,
                hit: Vec::new(),
            },
        });
        player.mark_swing_for(wpn.interval);
        return Some(FireOutcome::Fired {
            report: fmt(
                player.lang,
                "attack_report",
                &[
                    text::weapon_kind_name(player.lang, wpn.kind),
                    text::damage_name(player.lang, wpn.dtype),
                    &format!("{:.0}", wpn.damage),
                ],
            ),
        });
    }

    // 原版 `Projectile.NewProjectile` 的 `shootSpeed` 单位是像素 / 游戏刻。
    let speed = wpn.reach_or_speed;
    let vx = dx / len * speed;
    let vy = dy / len * speed;
    // 面朝方向同步
    if dx.abs() > 1.0 {
        player.facing = dx.signum();
    }

    if let Some(ammo) = wpn.ammo {
        let _ = player.inv.try_take(ammo, 1);
    }

    let is_wood_arrow = type_id == 1;
    out.push(Projectile {
        uid: crate::entity_id::next_entity_uid(),
        x: ox,
        y: oy,
        vx,
        vy,
        damage: wpn.damage,
        dtype: wpn.dtype,
        knockback: wpn.knockback,
        life: if is_wood_arrow { 20.0 } else { 1.8 },
        type_id,
        motion: if is_wood_arrow {
            ProjectileMotion::Arrow {
                ai0: 0.0,
                acc: 0.0,
                time_left: 1200.0,
            }
        } else {
            ProjectileMotion::Ballistic
        },
    });
    player.mark_swing_for(wpn.interval);
    let _ = world; // 预留：日后穿墙判定按武器
    Some(FireOutcome::Fired {
        report: fmt(
            player.lang,
            "attack_report",
            &[
                text::weapon_kind_name(player.lang, wpn.kind),
                text::damage_name(player.lang, wpn.dtype),
                &format!("{:.0}", wpn.damage),
            ],
        ),
    })
}

/// 旧文本接口：保留给既有测试与调用方。
pub fn try_fire(
    player: &mut Player,
    world: &World,
    aim_x: f32,
    aim_y: f32,
    out: &mut Vec<Projectile>,
) -> Option<String> {
    let lang = player.lang;
    try_fire_result(player, world, aim_x, aim_y, out).and_then(|f| f.message(lang))
}

fn lerp_value(min: f32, max: f32, value: f32) -> f32 {
    ((value - min) / (max - min)).clamp(0.0, 1.0)
}

#[allow(clippy::too_many_arguments)]
fn hit_enemy(
    damage: f32,
    dtype: DamageType,
    lang: crate::text::GameLang,
    knockback: f32,
    vx: f32,
    e: &mut Enemy,
    idx: usize,
    hit: &mut Vec<usize>,
    world: &mut World,
    floaters: &mut Vec<crate::fx::DamageFloater>,
    dust: &mut Vec<crate::fx::DustParticle>,
    kill_msg: &mut Option<String>,
    loot_rng: &mut crate::loot::LootRng,
    loot_ctx: &crate::loot::LootContext,
) {
    let (ex, ey, ew, eh) = e.hitbox();
    let hit_d = DamageHit::new(damage, dtype);
    let actual = e.apply_hit(hit_d, knockback * (if vx >= 0.0 { 1.0 } else { -1.0 }));
    crate::fx::push_hit(floaters, ex + ew * 0.5, ey, actual);
    if e.hp <= 0.0 {
        let ecx = ex + ew * 0.5;
        let ecy = ey + eh * 0.5;
        let etx = world.wrap_tx((ecx / TILE).floor() as i32);
        let ety = (ecy / TILE).floor() as i32;
        e.drop_loot(world, dust, ecx, ecy, etx, ety, loot_rng, loot_ctx);
        *kill_msg = Some(fmt(
            lang,
            "enemy_killed_weapon",
            &[text::damage_name(lang, dtype), &format!("{actual:.0}")],
        ));
    } else {
        *kill_msg = Some(fmt(
            lang,
            "enemy_hit",
            &[text::damage_name(lang, dtype), &format!("{actual:.0}")],
        ));
    }
    hit.push(idx);
}

/// 原版木箭 10×10 碰撞盒（中心 `(x, y)`）是否碰到实心物块。
fn arrow_hits_tile(world: &World, x: f32, y: f32) -> bool {
    const HW: f32 = 5.0;
    let tx0 = ((x - HW) / TILE).floor() as i32;
    let tx1 = ((x + HW) / TILE).floor() as i32;
    let ty0 = ((y - HW) / TILE).floor() as i32;
    let ty1 = ((y + HW) / TILE).floor() as i32;
    for ty in ty0..=ty1 {
        for tx in tx0..=tx1 {
            let wx = world.wrap_tx(tx);
            if world.in_bounds(wx, ty) && world.get(wx, ty).blocks_motion() {
                return true;
            }
        }
    }
    false
}

pub fn update_projectiles(
    world: &mut World,
    player: &Player,
    projectiles: &mut Vec<Projectile>,
    enemies: &mut Vec<Enemy>,
    floaters: &mut Vec<crate::fx::DamageFloater>,
    dust: &mut Vec<crate::fx::DustParticle>,
    loot_rng: &mut crate::loot::LootRng,
    dt: f32,
) -> Option<String> {
    let mut kill_msg = None;
    let loot_ctx = crate::loot::LootContext {
        hp: player.hp,
        max_hp: player.max_hp,
        mp: player.mp,
        max_mp: player.max_mp,
    };
    projectiles.retain_mut(|p| match &mut p.motion {
        ProjectileMotion::Ballistic => {
            p.life -= dt;
            if p.life <= 0.0 {
                return false;
            }
            p.x = world.wrap_xf(p.x + p.vx * dt);
            p.y += p.vy * dt;
            if p.y < 0.0 || p.y > world.height() as f32 * TILE {
                return false;
            }
            let tx = world.wrap_tx((p.x / TILE).floor() as i32);
            let ty = (p.y / TILE).floor() as i32;
            if world.in_bounds(tx, ty) && world.get(tx, ty).blocks_motion() {
                return false;
            }

            for (idx, e) in enemies.iter_mut().enumerate() {
                if e.hurt_cd > 0.0 {
                    continue;
                }
                let (ex, ey, ew, eh) = e.hitbox();
                if p.x >= ex && p.x <= ex + ew && p.y >= ey && p.y <= ey + eh {
                    let mut one = vec![idx];
                    hit_enemy(
                        p.damage,
                        p.dtype,
                        player.lang,
                        p.knockback,
                        p.vx,
                        e,
                        idx,
                        &mut one,
                        world,
                        floaters,
                        dust,
                        &mut kill_msg,
                        loot_rng,
                        &loot_ctx,
                    );
                    return false;
                }
            }
            true
        }
        ProjectileMotion::Arrow {
            ai0,
            acc,
            time_left,
        } => {
            *acc += dt * 60.0;
            let bottom = world.height() as f32 * TILE;
            let mut alive = true;
            while *acc >= 1.0 {
                *acc -= 1.0;
                *time_left -= 1.0;
                if *time_left <= 0.0 {
                    alive = false;
                    break;
                }
                // `AI_001` 通用段：`flag3=true` 时 ai[0] 每 tick +1；>=15 后每 tick
                // 施加 0.1 重力（`velocity.Y += 0.1f`），`flag7` 将 vy 封顶 16。
                *ai0 = (*ai0 + 1.0).min(15.0);
                if *ai0 >= 15.0 && p.vy < 16.0 {
                    p.vy = (p.vy + 0.1).min(16.0);
                }
                p.x = world.wrap_xf(p.x + p.vx);
                p.y += p.vy;
                if p.y > bottom {
                    alive = false;
                    break;
                }
                // `tileCollide`：命中实心物块即销毁。
                if arrow_hits_tile(world, p.x, p.y) {
                    alive = false;
                    break;
                }
                for (idx, e) in enemies.iter_mut().enumerate() {
                    if e.hurt_cd > 0.0 {
                        continue;
                    }
                    let (ex, ey, ew, eh) = e.hitbox();
                    if p.x + 5.0 >= ex
                        && p.x - 5.0 <= ex + ew
                        && p.y + 5.0 >= ey
                        && p.y - 5.0 <= ey + eh
                    {
                        let mut one = vec![idx];
                        hit_enemy(
                            p.damage,
                            p.dtype,
                            player.lang,
                            p.knockback,
                            p.vx,
                            e,
                            idx,
                            &mut one,
                            world,
                            floaters,
                            dust,
                            &mut kill_msg,
                            loot_rng,
                            &loot_ctx,
                        );
                        alive = false;
                        break;
                    }
                }
                if !alive {
                    break;
                }
            }
            alive
        }
        ProjectileMotion::Shortsword {
            ai0,
            opacity,
            sprite_dir,
            hit,
        } => {
            let old = *ai0;
            let next = old + dt * 120.0;
            *ai0 = next;
            *sprite_dir = if p.vx < 0.0 { -1 } else { 1 };
            let (px, py, pw, ph) = player.hitbox();
            let cx = px + pw * 0.5;
            let cy = py + ph * 0.5;
            let first = old.floor() as i32 + 1;
            let last = (next.floor() as i32).min(15);
            let hw = TILE * 9.0 / 16.0;
            for k in first..=last {
                let ak = k as f32;
                p.x = world.wrap_xf(cx + p.vx * (ak - 1.0));
                p.y = cy + p.vy * (ak - 1.0);
                for (idx, e) in enemies.iter_mut().enumerate() {
                    if e.hurt_cd > 0.0 || hit.contains(&idx) {
                        continue;
                    }
                    let (ex, ey, ew, eh) = e.hitbox();
                    if p.x + hw >= ex
                        && p.x - hw <= ex + ew
                        && p.y + hw >= ey
                        && p.y - hw <= ey + eh
                    {
                        hit_enemy(
                            p.damage,
                            p.dtype,
                            player.lang,
                            p.knockback,
                            p.vx,
                            e,
                            idx,
                            hit,
                            world,
                            floaters,
                            dust,
                            &mut kill_msg,
                            loot_rng,
                            &loot_ctx,
                        );
                    }
                }
            }
            if next >= 16.0 {
                return false;
            }
            let adraw = next.clamp(1.0, 15.0);
            p.x = world.wrap_xf(cx + p.vx * (adraw - 1.0));
            p.y = cy + p.vy * (adraw - 1.0);
            *opacity =
                lerp_value(0.0, 7.0, next) * lerp_value(16.0, 12.0, next);
            true
        }
    });
    enemies.retain(|e| e.hp > 0.0);
    kill_msg
}

pub fn draw_projectiles(
    projectiles: &[Projectile],
    draw: &mut DrawList,
    cam_x: f32,
    cam_y: f32,
    atlas: &crate::render::projectile::ProjectileAtlas,
    lmap: &LightMap,
) {
    for p in projectiles {
        let Some((tex, w, h)) = atlas.sprite(p.type_id) else {
            continue;
        };
        let sw = screen_len(w as f32);
        let sh = screen_len(h as f32);
        let sx = screen_of(p.x, cam_x) - sw * 0.5;
        let sy = screen_of(p.y, cam_y) - sh * 0.5;
        let l = lmap.sample(
            (p.x / TILE).floor() as i32,
            (p.y / TILE).floor() as i32,
        );
        let mut rot = p.vy.atan2(p.vx) + std::f32::consts::FRAC_PI_2;
        let mut alpha = 1.0;
        if let ProjectileMotion::Shortsword {
            opacity,
            sprite_dir,
            ..
        } = &p.motion
        {
            rot -= std::f32::consts::FRAC_PI_4 * *sprite_dir as f32;
            alpha = opacity.clamp(0.0, 1.0);
        }
        let tint = Color::rgba(
            l.r.clamp(0.0, 1.0),
            l.g.clamp(0.0, 1.0),
            l.b.clamp(0.0, 1.0),
            alpha,
        );
        draw.tex_rect_rot(
            tex,
            Rect::new(sx, sy, sw, sh),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            tint,
            rot,
            sw * 0.5,
            sh * 0.5,
        );
    }
}

/// 近战挥击参数（从手持武器读取）。
pub fn active_melee(player: &Player) -> Option<WeaponStats> {
    let w = player.selected_item().weapon()?;
    (w.kind == WeaponKind::Melee).then_some(w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copper_shortsword_uses_vanilla_thrust_projectile_938() {
        tr_content::register_play_content();
        let mut player = Player::new(100.0, 100.0);
        player.inv.give_starter_kit();
        let (px, py, pw, ph) = player.hitbox();
        let cx = px + pw * 0.5;
        let cy = py + ph * 0.5;
        let mut world = World::generate(11);
        let mut out = Vec::new();
        let msg = try_fire(&mut player, &world, cx + 100.0, cy, &mut out).unwrap();
        assert!(msg.contains("近战") && msg.contains("−5"), "{msg}");
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].type_id, 938);
        assert!(matches!(
            out[0].motion,
            ProjectileMotion::Shortsword { ai0: 0.0, .. }
        ));
        assert!(!player.can_swing());

        let mut enemies = vec![Enemy::slime(cx + 10.0, cy - 5.0)];
        let hp0 = enemies[0].hp;
        let mut floaters = Vec::new();
        let mut dust = Vec::new();
        let mut rng = crate::loot::LootRng::new(1);
        for _ in 0..8 {
            update_projectiles(
                &mut world,
                &player,
                &mut out,
                &mut enemies,
                &mut floaters,
                &mut dust,
                &mut rng,
                1.0 / 60.0,
            );
        }
        assert!(out.is_empty(), "ai[0] >= 16 后突刺应结束");
        assert_eq!(enemies.len(), 1);
        let lost = hp0 - enemies[0].hp;
        assert!(lost > 0.0 && lost <= 5.01, "短剑应只命中一次，实扣 {lost}");
    }

    fn bow_player() -> Player {
        tr_content::register_play_content();
        let mut player = Player::new(100.0, 100.0);
        player.inv.add(ItemId::WOOD_BOW, 1);
        player.inv.add(ItemId::WOOD_ARROW, 5);
        assert!(player.inv.select_first(ItemId::WOOD_BOW));
        player
    }

    fn sky_arrow(world: &World) -> Vec<Projectile> {
        let mut player = bow_player();
        let mut out = Vec::new();
        let (px, py, pw, ph) = player.hitbox();
        let msg = try_fire(
            &mut player,
            world,
            px + pw * 0.5 + 200.0,
            py + ph * 0.35,
            &mut out,
        )
        .unwrap();
        assert!(msg.contains("远程"), "{msg}");
        out[0].x = 100.0;
        out[0].y = -2000.0;
        out[0].vy = 0.0;
        out
    }

    #[test]
    fn wood_bow_fires_vanilla_wood_arrow_type_1_in_tick_units() {
        let mut player = bow_player();
        let world = World::generate(11);
        let (px, py, pw, ph) = player.hitbox();
        let mut out = Vec::new();
        let msg = try_fire(
            &mut player,
            &world,
            px + pw * 0.5 + 200.0,
            py + ph * 0.35,
            &mut out,
        )
        .unwrap();
        assert!(msg.contains("远程") && msg.contains("−4"), "{msg}");
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].type_id, 1);
        assert_eq!(out[0].damage, 4.0);
        assert!((out[0].vx - 6.1).abs() < 1e-4, "vx={}", out[0].vx);
        assert_eq!(out[0].vy, 0.0);
        assert!(matches!(
            out[0].motion,
            ProjectileMotion::Arrow { time_left: 1200.0, .. }
        ));
        assert_eq!(player.inv.get(ItemId::WOOD_ARROW), 4, "每次射击扣 1 支木箭");
    }

    #[test]
    fn wood_arrow_gravity_starts_on_tick_15_and_runs_at_fixed_60hz() {
        let mut player = bow_player();
        let mut world = World::generate(11);
        let mut enemies = Vec::new();
        let mut floaters = Vec::new();
        let mut dust = Vec::new();
        let mut rng = crate::loot::LootRng::new(1);
        let mut out = sky_arrow(&world);
        for _ in 0..14 {
            update_projectiles(
                &mut world,
                &player,
                &mut out,
                &mut enemies,
                &mut floaters,
                &mut dust,
                &mut rng,
                1.0 / 60.0,
            );
        }
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].vy, 0.0, "前 14 tick 不施加重力");
        assert!((out[0].x - (100.0 + 14.0 * 6.1)).abs() < 0.01, "x={}", out[0].x);
        assert_eq!(out[0].y, -2000.0);
        // 第 15 tick：ai[0] 到 15，立即 vy += 0.1。
        update_projectiles(
            &mut world,
            &player,
            &mut out,
            &mut enemies,
            &mut floaters,
            &mut dust,
            &mut rng,
            1.0 / 60.0,
        );
        assert!((out[0].vy - 0.1).abs() < 1e-5, "vy={}", out[0].vy);
        assert!((out[0].y - (-1999.9)).abs() < 0.01, "y={}", out[0].y);
        for _ in 0..5 {
            update_projectiles(
                &mut world,
                &player,
                &mut out,
                &mut enemies,
                &mut floaters,
                &mut dust,
                &mut rng,
                1.0 / 60.0,
            );
        }
        assert!((out[0].vy - 0.6).abs() < 1e-4, "20 tick 后 vy={}", out[0].vy);

        // 30 FPS（dt=1/30）下每帧推进 2 tick，20 tick 结果应与 60 FPS 一致。
        let mut slow = sky_arrow(&world);
        for _ in 0..10 {
            update_projectiles(
                &mut world,
                &player,
                &mut slow,
                &mut enemies,
                &mut floaters,
                &mut dust,
                &mut rng,
                1.0 / 30.0,
            );
        }
        assert_eq!(slow.len(), 1);
        assert!((slow[0].vy - 0.6).abs() < 1e-4, "低速帧率 vy={}", slow[0].vy);
        assert!((slow[0].x - out[0].x).abs() < 0.01, "x 应与 60Hz 一致");
        assert!((slow[0].y - out[0].y).abs() < 0.01, "y 应与 60Hz 一致");
    }

    #[test]
    fn wood_arrow_hits_one_enemy_and_dies_on_solid_tile_or_timeout() {
        let mut player = bow_player();
        let world0 = World::generate(11);
        let mut enemies = Vec::new();
        let mut floaters = Vec::new();
        let mut dust = Vec::new();
        let mut rng = crate::loot::LootRng::new(1);

        // 命中蓝史莱姆：4 伤害经防御 2 折减为 3，只结算一次后箭销毁。
        let mut world = world0.clone();
        let mut out = sky_arrow(&world);
        out[0].y = -1995.0;
        let mut slime = Enemy::slime(130.0, -2005.0);
        slime.hurt_cd = 0.0;
        enemies.push(slime);
        for _ in 0..20 {
            update_projectiles(
                &mut world,
                &player,
                &mut out,
                &mut enemies,
                &mut floaters,
                &mut dust,
                &mut rng,
                1.0 / 60.0,
            );
        }
        assert!(out.is_empty(), "命中敌怪后箭应销毁");
        assert_eq!(enemies.len(), 1);
        assert_eq!(enemies[0].hp, 22.0, "4 伤害 − 蓝史莱姆 2 防御的一半 = 3");

        // 撞实心物块销毁。
        let mut world = world0.clone();
        world.set(10, 10, tr_types::BlockId::STONE);
        let mut out = sky_arrow(&world);
        out[0].y = 10.0 * TILE + 8.0;
        enemies.clear();
        for _ in 0..20 {
            update_projectiles(
                &mut world,
                &player,
                &mut out,
                &mut enemies,
                &mut floaters,
                &mut dust,
                &mut rng,
                1.0 / 60.0,
            );
        }
        assert!(out.is_empty(), "木箭 tileCollide 应被实心块销毁");

        // timeLeft=1200 tick（20 秒）后自动销毁。
        let mut world = world0.clone();
        let mut out = sky_arrow(&world);
        // 远离地表的高空：1200 tick 内下坠不足以碰到地形，验证自然到期。
        out[0].y = -1_000_000.0;
        out[0].vx = 0.0;
        for _ in 0..1199 {
            update_projectiles(
                &mut world,
                &player,
                &mut out,
                &mut enemies,
                &mut floaters,
                &mut dust,
                &mut rng,
                1.0 / 60.0,
            );
        }
        assert_eq!(out.len(), 1, "1200 tick 前仍存活");
        update_projectiles(
            &mut world,
            &player,
            &mut out,
            &mut enemies,
            &mut floaters,
            &mut dust,
            &mut rng,
            1.0 / 60.0,
        );
        assert!(out.is_empty(), "timeLeft 归零应销毁");
    }
}
