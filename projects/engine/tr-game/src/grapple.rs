//! 钩爪：发射 → 挂点 → 牵引。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use spark_types::{Color, Rect};
use spark_renderer::DrawList;
use tr_types::ItemId;

use crate::player::Player;
use tr_world::{
    LightMap, TILE, World, screen_len, screen_of, wrap_delta_x,
};

const HOOK_SPEED: f32 = TILE * 38.0;
const MAX_LEN: f32 = TILE * 18.0;
const PULL_SPEED: f32 = TILE * 24.0;
const LATCH_STICK: f32 = TILE * 0.7;

#[derive(Debug, Clone)]
pub enum GrapplePhase {
    Flying { x: f32, y: f32, vx: f32, vy: f32 },
    Latched { ax: f32, ay: f32 },
}

#[derive(Debug, Clone)]
pub struct Grapple {
    pub phase: GrapplePhase,
}

impl Grapple {
    pub fn tip(&self) -> (f32, f32) {
        match self.phase {
            GrapplePhase::Flying { x, y, .. } => (x, y),
            GrapplePhase::Latched { ax, ay } => (ax, ay),
        }
    }

    pub fn is_latched(&self) -> bool {
        matches!(self.phase, GrapplePhase::Latched { .. })
    }
}

/// 钩爪操作结果：宿主按枚举播放音效，不靠文本匹配。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrappleOutcome {
    NoGrapple,
    Retracted,
    Thrown,
}

impl GrappleOutcome {
    pub fn message(self, lang: crate::text::GameLang) -> String {
        match self {
            Self::NoGrapple => crate::text::text(lang, "grapple_none").into(),
            Self::Retracted => crate::text::text(lang, "grapple_retract").into(),
            Self::Thrown => crate::text::text(lang, "grapple_throw").into(),
        }
    }
}

/// 手持钩爪时按 Q：有绳则收回，否则朝瞄准点发射。
pub fn try_use_result(player: &mut Player, aim_x: f32, aim_y: f32) -> Option<GrappleOutcome> {
    if !player.selected_item().is_grapple() {
        return None;
    }
    if player.inv.get(ItemId::GRAPPLE) == 0 {
        return Some(GrappleOutcome::NoGrapple);
    }
    if player.grapple.is_some() {
        player.grapple = None;
        return Some(GrappleOutcome::Retracted);
    }
    let (px, py, pw, ph) = player.hitbox();
    let ox = px + pw * 0.5;
    let oy = py + ph * 0.35;
    let dx = wrap_delta_x(ox, aim_x);
    let dy = aim_y - oy;
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let vx = dx / len * HOOK_SPEED;
    let vy = dy / len * HOOK_SPEED;
    player.facing = if dx >= 0.0 { 1.0 } else { -1.0 };
    player.grapple = Some(Grapple {
        phase: GrapplePhase::Flying {
            x: ox,
            y: oy,
            vx,
            vy,
        },
    });
    player.mark_swing_for(0.18);
    Some(GrappleOutcome::Thrown)
}

/// 旧文本接口。
pub fn try_use(player: &mut Player, aim_x: f32, aim_y: f32) -> Option<String> {
    let lang = player.lang;
    try_use_result(player, aim_x, aim_y).map(|out| out.message(lang))
}

/// 挂点时覆盖本帧速度（在 `move_axis` 之前调用）。
pub fn apply_pull(player: &mut Player) {
    let Some(g) = player.grapple.as_ref() else {
        return;
    };
    let GrapplePhase::Latched { ax, ay } = g.phase else {
        return;
    };
    let (px, py, pw, ph) = player.hitbox();
    let ox = px + pw * 0.5;
    let oy = py + ph * 0.35;
    let dx = wrap_delta_x(ox, ax);
    let dy = ay - oy;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist > MAX_LEN * 1.15 {
        player.grapple = None;
        return;
    }
    if dist > LATCH_STICK {
        let nx = dx / dist;
        let ny = dy / dist;
        player.vx = nx * PULL_SPEED;
        player.vy = ny * PULL_SPEED;
        player.on_ground = false;
        player.fall_start_y = None;
    } else {
        player.vx *= 0.55;
        player.vy *= 0.55;
        player.fall_start_y = None;
    }
}

/// 推进飞钩并检测挂墙（在位移之后调用）。
pub fn advance_hook(player: &mut Player, world: &World, dt: f32) {
    if player.selected_item() != ItemId::GRAPPLE {
        player.grapple = None;
        return;
    }
    let Some(g) = player.grapple.take() else {
        return;
    };
    let (px, py, pw, ph) = player.hitbox();
    let ox = px + pw * 0.5;
    let oy = py + ph * 0.35;
    let world_h_px = world.height() as f32 * TILE;

    match g.phase {
        GrapplePhase::Flying {
            mut x,
            mut y,
            vx,
            vy,
        } => {
            let steps = ((HOOK_SPEED * dt) / (TILE * 0.2)).ceil().max(1.0) as i32;
            let step_dt = dt / steps as f32;
            let mut latched = None;
            for _ in 0..steps {
                x = world.wrap_xf(x + vx * step_dt);
                y += vy * step_dt;
                if y < 0.0 || y >= world_h_px {
                    player.grapple = None;
                    return;
                }
                let dist = wrap_delta_x(ox, x).hypot(y - oy);
                if dist > MAX_LEN {
                    player.grapple = None;
                    return;
                }
                let tx = world.wrap_tx((x / TILE).floor() as i32);
                let ty = (y / TILE).floor() as i32;
                if world.in_bounds(tx, ty) && world.get(tx, ty).blocks_motion() {
                    latched = Some((
                        world.wrap_xf(tx as f32 * TILE + TILE * 0.5),
                        ty as f32 * TILE + TILE * 0.5,
                    ));
                    break;
                }
            }
            if let Some((ax, ay)) = latched {
                player.fall_start_y = None;
                player.grapple = Some(Grapple {
                    phase: GrapplePhase::Latched { ax, ay },
                });
            } else {
                player.grapple = Some(Grapple {
                    phase: GrapplePhase::Flying { x, y, vx, vy },
                });
            }
        }
        GrapplePhase::Latched { ax, ay } => {
            let dist = wrap_delta_x(ox, ax).hypot(ay - oy);
            if dist > MAX_LEN * 1.15 {
                player.grapple = None;
            } else {
                player.grapple = Some(Grapple {
                    phase: GrapplePhase::Latched { ax, ay },
                });
            }
        }
    }
}

/// 画原版抓钩：`Main.DrawProjDirect` 的 `aiStyle == 7` 分支每 12px 铺一段
/// `Chain.xnb`，钩头为 `Projectile_13.xnb`，均按 `atan2(player - hook) - PI/2`
/// 旋转并逐段乘所在格光照。
pub fn draw(
    player: &Player,
    draw: &mut DrawList,
    cam_x: f32,
    cam_y: f32,
    grapple_atlas: &crate::render::grapple::GrappleAtlas,
    projectile_atlas: &crate::render::projectile::ProjectileAtlas,
    lmap: &LightMap,
) {
    let Some(g) = player.grapple.as_ref() else {
        return;
    };
    let (tx, ty) = g.tip();
    let (px, py, pw, ph) = player.hitbox();
    let ox = px + pw * 0.5;
    let oy = py + ph * 0.35;
    let mut vx = tx;
    let mut vy = ty;
    if let Some((tex, w, h)) = grapple_atlas.chain() {
        let sw = screen_len(w as f32);
        let sh = screen_len(h as f32);
        let rotation = (oy - ty).atan2(wrap_delta_x(tx, ox)) - std::f32::consts::FRAC_PI_2;
        loop {
            let mut dx = wrap_delta_x(vx, ox);
            let mut dy = oy - vy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 25.0 || !dist.is_finite() {
                break;
            }
            let step = 12.0 / dist;
            dx *= step;
            dy *= step;
            vx += dx;
            vy += dy;
            let l = lmap.sample(
                (vx / TILE).floor() as i32,
                (vy / TILE).floor() as i32,
            );
            let tint = Color::rgba(
                l.r.clamp(0.0, 1.0),
                l.g.clamp(0.0, 1.0),
                l.b.clamp(0.0, 1.0),
                1.0,
            );
            let sx = screen_of(vx, cam_x) - sw * 0.5;
            let sy = screen_of(vy, cam_y) - sh * 0.5;
            draw.tex_rect_rot(
                tex,
                Rect::new(sx, sy, sw, sh),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                tint,
                rotation,
                sw * 0.5,
                sh * 0.5,
            );
        }
    }

    if let Some((tex, w, h)) = projectile_atlas.sprite(13) {
        let sw = screen_len(w as f32);
        let sh = screen_len(h as f32);
        let rotation = (oy - ty).atan2(wrap_delta_x(tx, ox)) - std::f32::consts::FRAC_PI_2;
        let l = lmap.sample(
            (tx / TILE).floor() as i32,
            (ty / TILE).floor() as i32,
        );
        let tint = Color::rgba(
            l.r.clamp(0.0, 1.0),
            l.g.clamp(0.0, 1.0),
            l.b.clamp(0.0, 1.0),
            1.0,
        );
        let sx = screen_of(tx, cam_x) - sw * 0.5;
        let sy = screen_of(ty, cam_y) - sh * 0.5;
        draw.tex_rect_rot(
            tex,
            Rect::new(sx, sy, sw, sh),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            tint,
            rotation,
            sw * 0.5,
            sh * 0.5,
        );
    }
}
