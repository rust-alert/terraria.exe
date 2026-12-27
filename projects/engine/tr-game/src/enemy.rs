//! 地表敌怪：史莱姆、夜间僵尸与恶魔眼（`NPC_1` / `NPC_3` / `NPC_2`）。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use spark_types::{Color, Rect};
use spark_renderer::DrawList;
use tr_types::{DamageHit, ItemId};

use crate::loot::{LootContext, LootRng, roll_npc_drops};
use crate::player::Player;
use tr_world::{
    LightSample, TILE, World, screen_len, screen_of, wrap_delta_x,
};

const GRAVITY: f32 = TILE * 40.0;
/// 原版 `NPC.SetDefaults`：蓝史莱姆 24×18、僵尸 18×40、恶魔眼 30×32（像素）。
const SLIME_W: f32 = TILE * 24.0 / 16.0;
const SLIME_H: f32 = TILE * 18.0 / 16.0;
const ZOMBIE_W: f32 = TILE * (18.0 / 16.0);
const ZOMBIE_H: f32 = TILE * (40.0 / 16.0);
const EYE_W: f32 = TILE * (30.0 / 16.0);
const EYE_H: f32 = TILE * (32.0 / 16.0);
/// 原版接触伤害受玩家无敌帧约束：`Player.immuneTime` 40 tick ≈ 0.7 s。
const TOUCH_CD: f32 = 0.7;

/// 敌怪身份（AI / 视觉 / 抗性绑定）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    /// 蓝史莱姆：`AI Style 1`。
    BlueSlime,
    /// 僵尸：`AI Style 3` Fighter。
    Zombie,
    /// 恶魔眼：`AI Style 2`。
    DemonEye,
}

impl EnemyKind {
    fn label(self) -> &'static str {
        match self {
            Self::BlueSlime => "蓝史莱姆",
            Self::Zombie => "僵尸",
            Self::DemonEye => "恶魔眼",
        }
    }

    fn body(self) -> Color {
        match self {
            Self::BlueSlime => Color::rgb(0.35, 0.55, 0.95),
            Self::Zombie => Color::rgb(0.45, 0.55, 0.35),
            Self::DemonEye => Color::rgb(0.85, 0.25, 0.35),
        }
    }

    fn rim(self) -> Color {
        match self {
            Self::BlueSlime => Color::rgb(0.55, 0.75, 1.0),
            Self::Zombie => Color::rgb(0.65, 0.75, 0.45),
            Self::DemonEye => Color::rgb(0.95, 0.45, 0.4),
        }
    }

    fn core(self) -> Color {
        match self {
            Self::BlueSlime => Color::rgb(0.85, 0.92, 1.0),
            Self::Zombie => Color::rgb(0.9, 0.85, 0.7),
            Self::DemonEye => Color::rgb(1.0, 0.85, 0.4),
        }
    }

    fn defense(self) -> f32 {
        // `NPC.SetDefaults`：type 1 = 2、type 2 = 2、type 3 = 6。
        match self {
            Self::BlueSlime | Self::DemonEye => 2.0,
            Self::Zombie => 6.0,
        }
    }

    /// 原版 `knockBackResist`：未覆写默认 1.0；恶魔眼 0.8、僵尸 0.5。
    fn knock_back_resist(self) -> f32 {
        match self {
            Self::BlueSlime => 1.0,
            Self::DemonEye => 0.8,
            Self::Zombie => 0.5,
        }
    }

    /// 原版 `NPC.value`（铜币计价）。
    pub(crate) fn value(self) -> f32 {
        match self {
            Self::BlueSlime => 25.0,
            Self::DemonEye => 75.0,
            Self::Zombie => 60.0,
        }
    }

    pub(crate) fn width(self) -> f32 {
        match self {
            Self::BlueSlime => SLIME_W,
            Self::Zombie => ZOMBIE_W,
            Self::DemonEye => EYE_W,
        }
    }

    pub(crate) fn height(self) -> f32 {
        match self {
            Self::BlueSlime => SLIME_H,
            Self::Zombie => ZOMBIE_H,
            Self::DemonEye => EYE_H,
        }
    }

    /// 接触伤害（原版 `NPC.damage`）。
    pub(crate) fn touch_damage(self) -> f32 {
        match self {
            Self::BlueSlime => 7.0,
            Self::Zombie => 14.0,
            Self::DemonEye => 18.0,
        }
    }

    fn flies(self) -> bool {
        matches!(self, Self::DemonEye)
    }

    pub(crate) fn max_hp(self) -> f32 {
        match self {
            Self::BlueSlime => 25.0,
            Self::Zombie => 45.0,
            Self::DemonEye => 60.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub hurt_cd: f32,
    pub touch_cd: f32,
    pub facing: f32,
    /// 弹跳 / 飞行动画相位。
    pub bob: f32,
    /// 史莱姆：受伤或入夜后才追玩家。
    pub aggro: bool,
}

impl Enemy {
    pub fn slime(x: f32, y: f32) -> Self {
        let kind = EnemyKind::BlueSlime;
        let hp = kind.max_hp();
        Self {
            kind,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            hp,
            max_hp: hp,
            hurt_cd: 0.0,
            touch_cd: 0.0,
            facing: 1.0,
            bob: 0.0,
            aggro: false,
        }
    }

    pub fn zombie(x: f32, y: f32) -> Self {
        let kind = EnemyKind::Zombie;
        let hp = kind.max_hp();
        Self {
            kind,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            hp,
            max_hp: hp,
            hurt_cd: 0.0,
            touch_cd: 0.0,
            facing: 1.0,
            bob: 0.0,
            aggro: true,
        }
    }

    pub fn demon_eye(x: f32, y: f32) -> Self {
        let kind = EnemyKind::DemonEye;
        let hp = kind.max_hp();
        Self {
            kind,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            hp,
            max_hp: hp,
            hurt_cd: 0.0,
            touch_cd: 0.0,
            facing: 1.0,
            bob: 0.0,
            aggro: true,
        }
    }

    /// 原版 `Main.CalculateDamageNPCsTake(Damage, defense)`（Classic）：
    /// `max(1, Damage - Defense * 0.5)`；`knockback` 为带方向的原始击退值。
    pub fn apply_hit(&mut self, hit: DamageHit, knockback: f32) -> f32 {
        if hit.amount <= 0.0 {
            return 0.0;
        }
        let actual = (hit.amount - self.kind.defense() * 0.5).max(1.0).floor();
        self.hp -= actual;
        self.hurt_cd = 0.35;
        self.aggro = true;
        let kb = knockback.abs();
        if kb > 0.0 {
            let resist = self.kind.knock_back_resist();
            let mut num = kb * resist;
            // 原版 82214-82241 的击退上限折减。
            if num > 8.0 {
                num = 8.0 + (num - 8.0) * 0.9;
            }
            if num > 10.0 {
                num = 10.0 + (num - 10.0) * 0.8;
            }
            if num > 12.0 {
                num = 12.0 + (num - 12.0) * 0.7;
            }
            if num > 14.0 {
                num = 14.0 + (num - 14.0) * 0.6;
            }
            let num = num.min(16.0);
            // 原版速度为 px/tick，本引擎为 px/s。
            self.vx = num * knockback.signum() * resist * 60.0;
            self.vy = -num * 0.75 * resist * 60.0;
        }
        actual
    }

    pub fn hitbox(&self) -> (f32, f32, f32, f32) {
        (self.x, self.y, self.kind.width(), self.kind.height())
    }

    /// 击杀掉落：按原版条目表/钱币/心星顺序掷骰后逐堆落地。
    pub fn drop_loot(
        &self,
        world: &mut World,
        dust: &mut Vec<crate::fx::DustParticle>,
        ecx: f32,
        ecy: f32,
        tx: i32,
        ty: i32,
        rng: &mut LootRng,
        ctx: &LootContext,
    ) {
        for drop in roll_npc_drops(self.kind, rng, ctx) {
            world.spawn_drop_at_tile(tx, ty, drop.id, drop.count);
        }
        match self.kind {
            EnemyKind::BlueSlime => crate::fx::burst_gel(dust, ecx, ecy),
            EnemyKind::Zombie => crate::fx::burst_dust(dust, ecx, ecy, 0.7),
            EnemyKind::DemonEye => crate::fx::burst_dust(dust, ecx, ecy, 0.45),
        }
    }

    pub fn draw(
        &self,
        draw: &mut DrawList,
        cam_x: f32,
        cam_y: f32,
        slime: Option<crate::sprite_sheet::CharacterSheet>,
        zombie: Option<crate::sprite_sheet::CharacterSheet>,
        eye: Option<crate::sprite_sheet::CharacterSheet>,
        light: LightSample,
    ) {
        match self.kind {
            EnemyKind::Zombie => self.draw_sheet(draw, cam_x, cam_y, zombie, Self::walk_frame, light),
            EnemyKind::DemonEye => self.draw_sheet(draw, cam_x, cam_y, eye, Self::eye_frame, light),
            EnemyKind::BlueSlime => {
                self.draw_sheet(draw, cam_x, cam_y, slime, Self::slime_frame, light)
            }
        }
    }

    fn walk_frame(&self, frames: u32) -> u32 {
        let frames = frames.max(1);
        if frames <= 1 || self.vx.abs() <= 1.0 {
            0
        } else {
            (((self.bob * 3.0).floor() as i32).rem_euclid(frames as i32)) as u32
        }
    }

    fn eye_frame(&self, frames: u32) -> u32 {
        let frames = frames.max(1);
        if frames <= 1 {
            0
        } else if self.bob.sin() > 0.0 {
            0
        } else {
            1.min(frames - 1)
        }
    }

    fn slime_frame(&self, frames: u32) -> u32 {
        let frames = frames.max(1);
        if frames <= 1 {
            0
        } else if self.bob.sin() > 0.25 {
            1.min(frames - 1)
        } else {
            0
        }
    }

    fn screen_x(&self, cam_x: f32) -> f32 {
        screen_of(self.x, cam_x)
    }

    fn draw_sheet(
        &self,
        draw: &mut DrawList,
        cam_x: f32,
        cam_y: f32,
        sheet: Option<crate::sprite_sheet::CharacterSheet>,
        frame_of: impl FnOnce(&Self, u32) -> u32,
        light: LightSample,
    ) {
        let bw = screen_len(self.kind.width());
        let bh = screen_len(self.kind.height());
        let sx = self.screen_x(cam_x);
        let bob = if matches!(self.kind, EnemyKind::DemonEye) {
            screen_len(self.bob.sin() * 6.0)
        } else {
            0.0
        };
        let sy = screen_of(self.y, cam_y) + bob;
        let flash = self.hurt_cd > 0.0;

        // 缺真实贴图时放弃绘制，不用程序化色块伪装敌人。
        let Some(sheet) = sheet else {
            return;
        };
        let frame = frame_of(self, sheet.frames);
        let mut uv = sheet.frame_uv(frame);
        if self.facing < 0.0 {
            uv = crate::sprite_sheet::CharacterSheet::flip_uv_x(uv);
        }
        let dest = sheet.dest_rect(sx, sy, bw, bh);
        let base = if flash {
            Color::rgb(1.0, 0.72, 0.72)
        } else {
            Color::rgb(1.0, 1.0, 1.0)
        };
        let tint = Color::rgba(
            base.r * light.r.clamp(0.0, 1.0),
            base.g * light.g.clamp(0.0, 1.0),
            base.b * light.b.clamp(0.0, 1.0),
            1.0,
        );
        draw.tex_rect(sheet.tex, dest, uv, tint);
    }
}

/// 地表远离出生点刷凝胶。
pub fn spawn_surface_slimes(world: &World, out: &mut Vec<Enemy>) {
    out.clear();
    let spawn_tx = world.spawn_tx;
    let mut x = 20;
    while x < world.width() - 4 {
        let tx = world.wrap_tx(x);
        let near_spawn = (tx - spawn_tx).abs() < 24;
        if !near_spawn && (tx as u64 * 17 + world.seed) % 11 == 0 {
            let sh = world.surface_at(tx);
            let px = tx as f32 * TILE + 2.0;
            let py = sh as f32 * TILE - SLIME_H;
            out.push(Enemy::slime(px, py));
            x += 14;
        } else {
            x += 3;
        }
    }
    if out.is_empty() {
        let a = world.wrap_tx(spawn_tx + 40);
        let b = world.wrap_tx(spawn_tx - 40);
        let sh = world.surface_at(a);
        out.push(Enemy::slime(a as f32 * TILE, sh as f32 * TILE - SLIME_H));
        let sh2 = world.surface_at(b);
        out.push(Enemy::slime(b as f32 * TILE, sh2 as f32 * TILE - SLIME_H));
    }
}

pub fn update_enemies(
    world: &World,
    enemies: &mut Vec<Enemy>,
    player: &mut Player,
    dt: f32,
    night: f32,
    sfx: &crate::sfx::SfxBank,
    audio: &spark_audio::AudioBus,
) {
    let (px, py, pw, ph) = player.hitbox();
    let pcx = px + pw * 0.5;
    enemies.retain_mut(|e| {
        if e.hurt_cd > 0.0 {
            e.hurt_cd -= dt;
        }
        if e.touch_cd > 0.0 {
            e.touch_cd -= dt;
        }
        e.bob += dt * (6.0 + night * 2.0);
        if e.kind.flies() && night < 0.28 {
            // 日出灼烧：恶魔眼不会在白天停留。
            e.hp -= dt * 24.0;
        }

        let ew = e.kind.width();
        let eh = e.kind.height();
        let ecx = e.x + ew * 0.5;
        let dx = wrap_delta_x(ecx, pcx);
        e.facing = if dx.abs() > 4.0 {
            dx.signum()
        } else {
            e.facing
        };
        match e.kind {
            EnemyKind::DemonEye => {
                // AI Style 2：夜间飞向玩家，白天灼烧已在上方处理。
                let ecy = e.y + eh * 0.5;
                let pcy = py + ph * 0.5;
                let dy = pcy - ecy;
                let engage = dx.abs() < TILE * 36.0;
                let speed = if engage {
                    TILE * 3.8
                } else {
                    TILE * 1.6
                };
                e.vx = speed * e.facing;
                e.vy = if engage {
                    (dy.signum() * TILE * 2.2 + (e.bob * 2.1).sin() * TILE * 0.25)
                        .clamp(-TILE * 4.0, TILE * 4.0)
                } else {
                    e.bob.sin() * TILE * 0.4
                };
            }
            EnemyKind::Zombie => {
                // AI Style 3 Fighter：只在夜间追玩家，白天灼烧消亡。
                if night < 0.35 {
                    e.hp -= dt * 40.0;
                }
                let chase = night > 0.35;
                e.vx = if chase {
                    TILE * (1.8 + night * 1.0) * e.facing
                } else {
                    TILE * 0.6 * e.facing
                };
                e.vy += GRAVITY * dt;
            }
            EnemyKind::BlueSlime => {
                // AI Style 1：无 aggro 时原地小跳；受伤或入夜后朝玩家跳。
                if night > 0.55 {
                    e.aggro = true;
                }
                e.vy += GRAVITY * dt;
                let on_ground = e.vy == 0.0
                    || world
                        .get(
                            world.wrap_tx(((e.x + ew * 0.5) / TILE).floor() as i32),
                            ((e.y + eh + 1.0) / TILE).floor() as i32,
                        )
                        .blocks_motion();
                if on_ground && e.vy >= 0.0 {
                    if e.aggro {
                        let hop = if dx.abs() < TILE * 18.0 {
                            TILE * 7.2
                        } else {
                            TILE * 5.2
                        };
                        e.vy = -hop;
                        e.vx = e.facing * TILE * 2.6;
                    } else {
                        // 闲逛：低跳 + 偶发换向。
                        e.vy = -TILE * 3.2;
                        if (e.bob * 0.37).sin().abs() < 0.08 {
                            e.facing = -e.facing;
                        }
                        e.vx = e.facing * TILE * 1.1;
                    }
                }
            }
        }

        move_enemy(world, e, e.vx * dt, 0.0);
        move_enemy(world, e, 0.0, e.vy * dt);

        let (ex, ey, ew, eh) = e.hitbox();
        let touching = aabb(px, py, pw, ph, ex, ey, ew, eh);
        // 原版接触伤害立即结算，由玩家无敌帧约束频率。
        if touching && e.touch_cd <= 0.0 && player.iframes <= 0.0 {
            player.hurt_hit(DamageHit::kinetic(e.kind.touch_damage()));
            crate::sfx::player_hurt(sfx, audio);
            e.touch_cd = TOUCH_CD;
            player.vx = -e.facing * TILE * 8.0;
        }

        e.hp > 0.0
    });
}

fn move_enemy(world: &World, e: &mut Enemy, dx: f32, dy: f32) {
    let ew = e.kind.width();
    let eh = e.kind.height();
    e.x += dx;
    e.y += dy;
    if dx != 0.0 {
        e.x = e.x.clamp(0.0, world.pixel_w() - ew);
    }
    let min_tx = (e.x / TILE).floor() as i32 - 1;
    let max_tx = ((e.x + ew) / TILE).floor() as i32 + 1;
    let min_ty = (e.y / TILE).floor() as i32;
    let max_ty = ((e.y + eh) / TILE).floor() as i32;
    for ty in min_ty..=max_ty {
        if ty < 0 || ty >= world.height() {
            continue;
        }
        for tx in min_tx..=max_tx {
            if !world.get(tx, ty).blocks_motion() {
                continue;
            }
            let bx = world.wrap_tx(tx) as f32 * TILE;
            let by = ty as f32 * TILE;
            if !aabb(e.x, e.y, ew, eh, bx, by, TILE, TILE) {
                continue;
            }
            if dx > 0.0 {
                e.x = (bx - ew).clamp(0.0, world.pixel_w() - ew);
                e.vx = 0.0;
                e.facing = -1.0;
            } else if dx < 0.0 {
                e.x = (bx + TILE).clamp(0.0, world.pixel_w() - ew);
                e.vx = 0.0;
                e.facing = 1.0;
            }
            if dy > 0.0 {
                e.y = by - eh;
                e.vy = 0.0;
            } else if dy < 0.0 {
                e.y = by + TILE;
                e.vy = 0.0;
            }
        }
    }
    e.y = e.y.clamp(0.0, world.height() as f32 * TILE - eh);
}

fn aabb(ax: f32, ay: f32, aw: f32, ah: f32, bx: f32, by: f32, bw: f32, bh: f32) -> bool {
    ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by
}

/// 玩家近战命中：返回击杀掉落描述。
pub fn try_melee(
    player: &Player,
    enemies: &mut Vec<Enemy>,
    world: &mut World,
    floaters: &mut Vec<crate::fx::DamageFloater>,
    dust: &mut Vec<crate::fx::DustParticle>,
    rng: &mut LootRng,
) -> Option<String> {
    let wpn = player
        .selected_item()
        .weapon()
        .filter(|w| matches!(w.kind, tr_types::WeaponKind::Melee))?;
    let reach = TILE * wpn.reach_or_speed;
    let hit = DamageHit::new(wpn.damage, wpn.dtype);
    let (px, py, pw, ph) = player.hitbox();
    let pcx = px + pw * 0.5;
    let pcy = py + ph * 0.5;
    let mut hit_any = false;
    let mut killed = None;
    let mut last_actual = 0.0;
    for e in enemies.iter_mut() {
        if e.hurt_cd > 0.0 {
            continue;
        }
        let (ex, ey, ew, eh) = e.hitbox();
        let ecx = ex + ew * 0.5;
        let ecy = ey + eh * 0.5;
        let dx = wrap_delta_x(pcx, ecx);
        // 须朝向目标大致一侧
        if dx.signum() != 0.0 && dx.signum() != player.facing.signum() && dx.abs() > TILE * 0.4 {
            continue;
        }
        let dy = ecy - pcy;
        if dx.hypot(dy) > reach {
            continue;
        }
        let actual = e.apply_hit(hit, player.facing * wpn.knockback);
        crate::fx::push_hit(floaters, ecx, ey, actual);
        last_actual = actual;
        hit_any = true;
        if e.hp <= 0.0 {
            let tx = world.wrap_tx((ecx / TILE).floor() as i32);
            let ty = (ecy / TILE).floor() as i32;
            let ctx = LootContext {
                hp: player.hp,
                max_hp: player.max_hp,
                mp: player.mp,
                max_mp: player.max_mp,
            };
            e.drop_loot(world, dust, ecx, ecy, tx, ty, rng, &ctx);
            killed = Some(format!(
                "{}碎裂（{} −{actual:.0}）",
                e.kind.label(),
                wpn.dtype.name()
            ));
        }
        break;
    }
    if killed.is_some() {
        enemies.retain(|e| e.hp > 0.0);
        killed
    } else if hit_any {
        Some(format!("{} −{last_actual:.0}", wpn.dtype.name()))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vanilla_npc_stats_and_hitboxes() {
        let slime = Enemy::slime(0.0, 0.0);
        let eye = Enemy::demon_eye(0.0, 0.0);
        let zombie = Enemy::zombie(0.0, 0.0);
        assert_eq!(
            (slime.kind.width(), slime.kind.height()),
            (TILE * 24.0 / 16.0, TILE * 18.0 / 16.0)
        );
        assert_eq!(
            (eye.kind.width(), eye.kind.height()),
            (TILE * 30.0 / 16.0, TILE * 32.0 / 16.0)
        );
        assert_eq!(
            (zombie.kind.width(), zombie.kind.height()),
            (TILE * 18.0 / 16.0, TILE * 40.0 / 16.0)
        );
        assert_eq!(slime.max_hp, 25.0);
        assert_eq!(eye.max_hp, 60.0);
        assert_eq!(zombie.max_hp, 45.0);
        assert_eq!(slime.kind.touch_damage(), 7.0);
        assert_eq!(eye.kind.touch_damage(), 18.0);
        assert_eq!(zombie.kind.touch_damage(), 14.0);
        assert_eq!(slime.kind.defense(), 2.0);
        assert_eq!(eye.kind.defense(), 2.0);
        assert_eq!(zombie.kind.defense(), 6.0);
    }

    #[test]
    fn classic_defense_mitigates_by_half_defense_with_floor_one() {
        let mut slime = Enemy::slime(0.0, 0.0);
        assert_eq!(slime.apply_hit(DamageHit::kinetic(7.0), 5.0), 6.0);
        let mut zombie = Enemy::zombie(0.0, 0.0);
        assert_eq!(zombie.apply_hit(DamageHit::kinetic(7.0), 5.0), 4.0);
        let mut eye = Enemy::demon_eye(0.0, 0.0);
        assert_eq!(eye.apply_hit(DamageHit::kinetic(1.0), 0.0), 1.0);
        assert_eq!(eye.hp, 59.0);
    }

    #[test]
    fn knockback_uses_vanilla_resistance_and_tick_to_second_scale() {
        let mut slime = Enemy::slime(0.0, 0.0);
        slime.apply_hit(DamageHit::kinetic(5.0), 5.0);
        assert!((slime.vx - 300.0).abs() < 0.01, "蓝史莱姆击退 {}", slime.vx);
        let mut zombie = Enemy::zombie(0.0, 0.0);
        zombie.apply_hit(DamageHit::kinetic(5.0), 5.0);
        // 5 * 0.5 = 2.5 px/tick，第二次乘 0.5 → 1.25 px/tick → 75 px/s
        assert!((zombie.vx - 75.0).abs() < 0.01, "僵尸击退 {}", zombie.vx);
    }
}
