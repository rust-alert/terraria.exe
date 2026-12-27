//! 武器使用：近战已由 `enemy::try_melee`；此处管投射物。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use spark_types::{Color, Rect};
use spark_renderer::DrawList;
use tr_types::{DamageHit, DamageType, ItemId, WeaponKind, WeaponStats};

use crate::enemy::Enemy;
use crate::player::Player;
use tr_world::{LightMap, TILE, World, screen_len, screen_of, wrap_delta_x};

#[derive(Debug, Clone)]
pub enum ProjectileMotion {
    /// 普通弹道：按速度自由飞行。
    Ballistic,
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

/// 朝世界坐标瞄准点开火；成功时推入 `out` 并扣弹药 / 魔力。
pub fn try_fire(
    player: &mut Player,
    world: &World,
    aim_x: f32,
    aim_y: f32,
    out: &mut Vec<Projectile>,
) -> Option<String> {
    let item = player.selected_item();
    let Some(wpn) = item.weapon() else {
        return None;
    };
    if !player.can_swing() {
        return None;
    }
    if player.inv.get(item) == 0 {
        return Some(format!("没有{}", item.label()));
    }
    // 先确认武器有原版投射物，再扣除弹药与魔力，避免失败时白扣资源。
    let Some(type_id) = wpn.projectile else {
        if wpn.kind == WeaponKind::Melee {
            return None;
        }
        return Some("该武器未配置原版投射物".into());
    };
    let thrust = wpn.kind == WeaponKind::Melee && is_shortsword_projectile(type_id);
    if !thrust && !matches!(wpn.kind, WeaponKind::Ranged | WeaponKind::Magic) {
        return None;
    }
    if let Some(ammo) = wpn.ammo {
        if player.inv.get(ammo) == 0 {
            return Some(format!("缺少{}", ammo.label()));
        }
    }
    if wpn.mana_cost > 0.0 && !player.try_spend_mana(wpn.mana_cost) {
        return Some(format!("魔力不足（需 {:.0}）", wpn.mana_cost));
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
        return Some(format!(
            "{}·{} −{:.0}",
            wpn.kind.name(),
            wpn.dtype.name(),
            wpn.damage
        ));
    }

    let speed = wpn.reach_or_speed * TILE;
    let vx = dx / len * speed;
    let vy = dy / len * speed;
    // 面朝方向同步
    if dx.abs() > 1.0 {
        player.facing = dx.signum();
    }

    if let Some(ammo) = wpn.ammo {
        let _ = player.inv.try_take(ammo, 1);
    }

    out.push(Projectile {
        x: ox,
        y: oy,
        vx,
        vy,
        damage: wpn.damage,
        dtype: wpn.dtype,
        knockback: wpn.knockback,
        life: 1.8,
        type_id,
        motion: ProjectileMotion::Ballistic,
    });
    player.mark_swing_for(wpn.interval);
    let _ = world; // 预留：日后穿墙判定按武器
    let kind = wpn.kind.name();
    let dtype = wpn.dtype.name();
    Some(format!("{kind}·{dtype} −{:.0}", wpn.damage))
}

fn lerp_value(min: f32, max: f32, value: f32) -> f32 {
    ((value - min) / (max - min)).clamp(0.0, 1.0)
}

#[allow(clippy::too_many_arguments)]
fn hit_enemy(
    damage: f32,
    dtype: DamageType,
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
        *kill_msg = Some(format!("击杀（{} −{actual:.0}）", dtype.name()));
    } else {
        *kill_msg = Some(format!("{} −{actual:.0}", dtype.name()));
    }
    hit.push(idx);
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
}
