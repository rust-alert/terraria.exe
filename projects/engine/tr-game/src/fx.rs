//! 战斗飘字与短时粒子特效。

use spark_types::Color;
use spark_renderer::DrawList;

#[derive(Debug, Clone)]
pub struct DamageFloater {
    pub x: f32,
    pub y: f32,
    pub amount: f32,
    /// 原版 `CombatText.lifeTime`，以 60Hz tick 计（敌对伤害 60 tick）。
    pub life_ticks: f32,
    pub vx: f32,
    pub vy: f32,
    /// 原版 `CombatText.scale`：从 0 每 tick +0.1 到 1，结束后每 tick -0.1。
    pub scale: f32,
    /// 原版 `CombatText.alpha`：在 1.0 与 0.6 之间往返。
    pub alpha: f32,
    pub alpha_dir: f32,
}

impl DamageFloater {
    pub fn hit(x: f32, y: f32, amount: f32) -> Self {
        Self {
            x,
            y,
            amount: amount.max(1.0),
            life_ticks: 60.0,
            vx: 0.0,
            vy: -7.0,
            scale: 0.0,
            alpha: 1.0,
            alpha_dir: -1.0,
        }
    }
}

pub fn push_hit(out: &mut Vec<DamageFloater>, x: f32, y: f32, amount: f32) {
    if amount <= 0.0 {
        return;
    }
    out.push(DamageFloater::hit(x, y, amount));
}

pub fn tick_floaters(list: &mut Vec<DamageFloater>, dt: f32) {
    let ticks = (dt * 60.0).max(0.0);
    for f in list.iter_mut() {
        // 原版 `CombatText.Update` 的逐 tick 行为按 dt 折算。
        f.alpha += f.alpha_dir * 0.05 * ticks;
        if f.alpha <= 0.6 {
            f.alpha_dir = 1.0;
        }
        if f.alpha >= 1.0 {
            f.alpha = 1.0;
            f.alpha_dir = -1.0;
        }
        let damp_y = 0.92_f32.powf(ticks);
        let damp_x = 0.93_f32.powf(ticks);
        f.vy *= damp_y;
        f.vx *= damp_x;
        f.x += f.vx * ticks;
        f.y += f.vy * ticks;
        if f.life_ticks > 0.0 {
            f.life_ticks -= ticks;
            if f.scale < 1.0 {
                f.scale = (f.scale + 0.1 * ticks).min(1.0);
            }
        } else {
            f.scale -= 0.1 * ticks;
        }
    }
    list.retain(|f| !(f.life_ticks <= 0.0 && f.scale < 0.1));
}

pub fn draw_floaters(list: &[DamageFloater], draw: &mut DrawList, cam_x: f32, cam_y: f32) {
    for f in list {
        let sx = f.x - cam_x;
        let sy = f.y - cam_y;
        let text = format!("{:.0}", f.amount);
        // 原版 `CombatText.DamagedHostile = (255, 160, 80)`。
        draw.text(
            sx,
            sy,
            16.0 * f.scale.max(0.0),
            Color::rgba(1.0, 160.0 / 255.0, 80.0 / 255.0, f.alpha.clamp(0.0, 1.0)),
            &text,
        );
    }
}

/// 落地 / 挖掘尘粒。位置、速度与原版 `Dust` 一致：逻辑像素、每 60Hz tick。
#[derive(Debug, Clone)]
pub struct DustParticle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// 原版 `Dust.scale`；小于 0.1 时移除。
    pub scale: f32,
    /// 原版 `Dust.rotation`（弧度）。
    pub rotation: f32,
    /// 原版 `frame.Y = 10 * rand.Next(3)` 的随机行。
    pub variant: u8,
    /// 0 尘土，1 碎屑，2 凝胶，3 落叶。
    pub tint: u8,
}

/// 脚底扬尘：`impact` 0..=1 控制数量与初速。
pub fn burst_dust(out: &mut Vec<DustParticle>, x: f32, y: f32, impact: f32) {
    let impact = impact.clamp(0.15, 1.0);
    let n = (4.0 + impact * 6.0) as i32;
    for i in 0..n {
        let t = i as f32 / n.max(1) as f32;
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        out.push(DustParticle {
            x: x + side * (2.0 + t * 6.0),
            y: y - 1.0,
            vx: side * (0.45 + impact * 0.85) * (0.55 + t * 0.45),
            vy: -0.3 - impact * 0.55 * (1.0 - t),
            scale: 0.8 + impact * 0.4 * (1.0 - t * 0.4),
            rotation: 0.0,
            variant: (i % 3) as u8,
            tint: 0,
        });
    }
}

/// 挖掘碎屑（偏暖色）。
pub fn burst_chips(out: &mut Vec<DustParticle>, x: f32, y: f32) {
    for i in 0..5 {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let t = i as f32 * 0.18;
        out.push(DustParticle {
            x: x + side * 3.0,
            y,
            vx: side * (0.65 + t * 0.5),
            vy: -0.65 - t * 0.4,
            scale: 0.75 + t * 0.1,
            rotation: 0.0,
            variant: (i % 3) as u8,
            tint: 1,
        });
    }
}

/// 凝胶碎裂：紫色溅点。
pub fn burst_gel(out: &mut Vec<DustParticle>, x: f32, y: f32) {
    for i in 0..7 {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let t = i as f32 * 0.13;
        out.push(DustParticle {
            x: x + side * (1.0 + t * 8.0),
            y: y - t * 4.0,
            vx: side * (0.55 + t * 0.65),
            vy: -0.4 - t * 0.45,
            scale: 0.9 + t * 0.1,
            rotation: 0.0,
            variant: (i % 3) as u8,
            tint: 2,
        });
    }
}

pub fn tick_dust(list: &mut Vec<DustParticle>, dt: f32) {
    let ticks = (dt * 60.0).max(0.0);
    for p in list.iter_mut() {
        // 原版 `Dust.UpdateDust` 默认分支：position += velocity，
        // 非 noGravity 时 velocity.Y += 0.1，velocity.X *= 0.99，
        // rotation += velocity.X * 0.5，scale -= 0.01，scale < 0.1 移除。
        p.x += p.vx * ticks;
        p.y += p.vy * ticks;
        p.vy += 0.1 * ticks;
        p.vx *= 0.99_f32.powf(ticks);
        p.rotation += p.vx * 0.5 * ticks;
        p.scale -= 0.01 * ticks;
    }
    list.retain(|p| p.scale >= 0.1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damage_floater_follows_vanilla_combat_text_ticks() {
        let mut list = vec![DamageFloater::hit(0.0, 0.0, 5.0)];
        tick_floaters(&mut list, 1.0 / 60.0);
        assert!((list[0].scale - 0.1).abs() < 1e-5);
        assert!((list[0].life_ticks - 59.0).abs() < 1e-4);
        assert!((list[0].vy - -7.0 * 0.92).abs() < 1e-4);
        for _ in 0..59 {
            tick_floaters(&mut list, 1.0 / 60.0);
        }
        assert!((list[0].scale - 1.0).abs() < 1e-5);
        for _ in 0..10 {
            tick_floaters(&mut list, 1.0 / 60.0);
        }
        assert!(list.is_empty());
    }

    #[test]
    fn dust_ticks_follow_vanilla_gravity_drag_and_scale() {
        let mut list = vec![DustParticle {
            x: 0.0,
            y: 0.0,
            vx: 1.0,
            vy: 0.0,
            scale: 1.0,
            rotation: 0.0,
            variant: 0,
            tint: 0,
        }];
        tick_dust(&mut list, 1.0 / 60.0);
        assert!((list[0].x - 1.0).abs() < 1e-5);
        assert!((list[0].vy - 0.1).abs() < 1e-5);
        assert!((list[0].vx - 0.99).abs() < 1e-5);
        assert!((list[0].rotation - 0.495).abs() < 1e-5);
        assert!((list[0].scale - 0.99).abs() < 1e-5);
        list[0].scale = 0.105;
        tick_dust(&mut list, 1.0 / 60.0);
        assert!(list.is_empty());
    }
}

