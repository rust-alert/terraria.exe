//! 地表敌怪：史莱姆、夜间僵尸与恶魔眼（`NPC_1` / `NPC_3` / `NPC_2`）。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use spark_types::Color;
use spark_renderer::DrawList;
use tr_types::{DamageHit, ItemId};

use crate::loot::{LootContext, LootRng, roll_npc_drops};
use crate::player::Player;
use tr_world::{
    LightSample, TILE, World, screen_len, screen_of, wrap_delta_x,
};

/// 原版 `NPC.SetDefaults`：蓝史莱姆 24×18、僵尸 18×40、恶魔眼 30×32（像素）。
const SLIME_W: f32 = TILE * 24.0 / 16.0;
const SLIME_H: f32 = TILE * 18.0 / 16.0;
/// 绿史莱姆：`NPC_1` 24×18 按 `sizeScaleOverride=0.9` 得 21×16，原版对 16 高 +1 → 21×17。
const GREEN_SLIME_W: f32 = TILE * 21.0 / 16.0;
const GREEN_SLIME_H: f32 = TILE * 17.0 / 16.0;
/// 紫史莱姆：`sizeScaleOverride=1.2` → 28×21。
const PURPLE_SLIME_W: f32 = TILE * 28.0 / 16.0;
const PURPLE_SLIME_H: f32 = TILE * 21.0 / 16.0;
const ZOMBIE_W: f32 = TILE * (18.0 / 16.0);
const ZOMBIE_H: f32 = TILE * (40.0 / 16.0);
const EYE_W: f32 = TILE * (30.0 / 16.0);
const EYE_H: f32 = TILE * (32.0 / 16.0);
/// 原版接触伤害受玩家无敌帧约束：`Player.immuneTime` 40 tick ≈ 0.7 s。
const TOUCH_CD: f32 = 0.7;

/// 敌怪身份（AI / 视觉 / 抗性绑定）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    /// 蓝史莱姆（netID 1）：`AI Style 1`。
    BlueSlime,
    /// 绿史莱姆（netID -3，scale 0.9）：`AI Style 1`。
    GreenSlime,
    /// 紫史莱姆（netID -7，scale 1.2）：`AI Style 1`。
    PurpleSlime,
    /// 僵尸（netID 3）：`AI Style 3` Fighter。
    Zombie,
    /// 恶魔眼（netID 2）：`AI Style 2`。
    DemonEye,
}

impl EnemyKind {
    fn label(self) -> &'static str {
        match self {
            Self::BlueSlime => "蓝史莱姆",
            Self::GreenSlime => "绿史莱姆",
            Self::PurpleSlime => "紫史莱姆",
            Self::Zombie => "僵尸",
            Self::DemonEye => "恶魔眼",
        }
    }

    fn label_lang(self, lang: crate::text::GameLang) -> &'static str {
        use crate::text::GameLang;
        match (self, lang) {
            (_, GameLang::ZhHans) => self.label(),
            (Self::BlueSlime, GameLang::EnUs) => "Blue Slime",
            (Self::GreenSlime, GameLang::EnUs) => "Green Slime",
            (Self::PurpleSlime, GameLang::EnUs) => "Purple Slime",
            (Self::Zombie, GameLang::EnUs) => "Zombie",
            (Self::DemonEye, GameLang::EnUs) => "Demon Eye",
            (Self::BlueSlime, GameLang::DeDe) => "Blauer Schleim",
            (Self::GreenSlime, GameLang::DeDe) => "Grüner Schleim",
            (Self::PurpleSlime, GameLang::DeDe) => "Violetter Schleim",
            (Self::Zombie, GameLang::DeDe) => "Zombie",
            (Self::DemonEye, GameLang::DeDe) => "Dämonenauge",
        }
    }

    fn body(self) -> Color {
        match self {
            Self::BlueSlime => Color::rgb(0.35, 0.55, 0.95),
            Self::GreenSlime => Color::rgb(0.25, 0.85, 0.3),
            Self::PurpleSlime => Color::rgb(0.7, 0.25, 0.95),
            Self::Zombie => Color::rgb(0.45, 0.55, 0.35),
            Self::DemonEye => Color::rgb(0.85, 0.25, 0.35),
        }
    }

    fn rim(self) -> Color {
        match self {
            Self::BlueSlime => Color::rgb(0.55, 0.75, 1.0),
            Self::GreenSlime => Color::rgb(0.55, 1.0, 0.55),
            Self::PurpleSlime => Color::rgb(0.9, 0.55, 1.0),
            Self::Zombie => Color::rgb(0.65, 0.75, 0.45),
            Self::DemonEye => Color::rgb(0.95, 0.45, 0.4),
        }
    }

    fn core(self) -> Color {
        match self {
            Self::BlueSlime => Color::rgb(0.85, 0.92, 1.0),
            Self::GreenSlime => Color::rgb(0.85, 1.0, 0.85),
            Self::PurpleSlime => Color::rgb(0.96, 0.85, 1.0),
            Self::Zombie => Color::rgb(0.9, 0.85, 0.7),
            Self::DemonEye => Color::rgb(1.0, 0.85, 0.4),
        }
    }

    /// 原版 `NPC.color`（对共享 `NPC_1` 贴图做逐像素 RGB 染色）。
    fn tint(self) -> Option<[f32; 3]> {
        match self {
            Self::BlueSlime => Some([0.0, 80.0 / 255.0, 1.0]),
            Self::GreenSlime => Some([0.0, 220.0 / 255.0, 40.0 / 255.0]),
            Self::PurpleSlime => Some([200.0 / 255.0, 0.0, 1.0]),
            _ => None,
        }
    }

    fn is_slime(self) -> bool {
        matches!(self, Self::BlueSlime | Self::GreenSlime | Self::PurpleSlime)
    }

    fn defense(self) -> f32 {
        // `NPC.SetDefaults` / `SetDefaultsFromNetId`：1=2、2=2、3=6、-3=0、-7=6。
        match self {
            Self::BlueSlime | Self::DemonEye => 2.0,
            Self::GreenSlime => 0.0,
            Self::PurpleSlime => 6.0,
            Self::Zombie => 6.0,
        }
    }

    /// 原版 `knockBackResist`：未覆写默认 1.0；恶魔眼 0.8、僵尸 0.5；
    /// 绿史莱姆 `1.0 * 1.2 = 1.2`、紫史莱姆 `1.0 * 0.9 = 0.9`。
    fn knock_back_resist(self) -> f32 {
        match self {
            Self::BlueSlime => 1.0,
            Self::GreenSlime => 1.2,
            Self::PurpleSlime => 0.9,
            Self::DemonEye => 0.8,
            Self::Zombie => 0.5,
        }
    }

    /// 原版 `NPC.value`（铜币计价）。
    pub(crate) fn value(self) -> f32 {
        match self {
            Self::BlueSlime => 25.0,
            Self::GreenSlime => 3.0,
            Self::PurpleSlime => 10.0,
            Self::DemonEye => 75.0,
            Self::Zombie => 60.0,
        }
    }

    pub(crate) fn width(self) -> f32 {
        match self {
            Self::BlueSlime => SLIME_W,
            Self::GreenSlime => GREEN_SLIME_W,
            Self::PurpleSlime => PURPLE_SLIME_W,
            Self::Zombie => ZOMBIE_W,
            Self::DemonEye => EYE_W,
        }
    }

    pub(crate) fn height(self) -> f32 {
        match self {
            Self::BlueSlime => SLIME_H,
            Self::GreenSlime => GREEN_SLIME_H,
            Self::PurpleSlime => PURPLE_SLIME_H,
            Self::Zombie => ZOMBIE_H,
            Self::DemonEye => EYE_H,
        }
    }

    /// 接触伤害（原版 `NPC.damage`）。
    pub(crate) fn touch_damage(self) -> f32 {
        match self {
            Self::BlueSlime => 7.0,
            Self::GreenSlime => 6.0,
            Self::PurpleSlime => 12.0,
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
            Self::GreenSlime => 14.0,
            Self::PurpleSlime => 40.0,
            Self::Zombie => 45.0,
            Self::DemonEye => 60.0,
        }
    }
}

/// 原版逻辑固定 60 tick/s；速度与加速度均以 px/tick 存储。
const TICK_SEC: f32 = 1.0 / 60.0;
/// 原版 `NPC.gravity` 默认值 0.1 px/tick²。
const NPC_GRAVITY: f32 = 0.1;

#[derive(Debug, Clone)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub x: f32,
    pub y: f32,
    /// 像素 / tick（原版 `NPC.velocity`）。
    pub vx: f32,
    pub vy: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub hurt_cd: f32,
    pub touch_cd: f32,
    pub facing: f32,
    /// 弹跳 / 飞行动画相位。
    pub bob: f32,
    /// 尚未消化的帧时间，达到 1/60 s 推进一个原版逻辑 tick。
    pub tick_acc: f32,
    /// 原版 `ai[0]`：史莱姆跳频累计。
    pub ai0: f32,
    /// 原版 `ai[2]`：史莱姆卡墙冷却 / 战士攻门计数。
    pub ai2: f32,
    /// 原版 `ai[3]`：战士卡死计数。
    pub ai3: f32,
    /// 战士游荡计时。
    pub wander_state: i32,
    /// 上一 tick 移动前 X（`fighterPrevX`）。
    pub prev_x: f32,
    /// `SetTargetTrackingValues` 的 directionY。
    pub dir_y: f32,
    pub on_ground: bool,
    pub hit_wall: bool,
    pub hit_head: bool,
    /// 史莱姆大跳起点 Center.X（原版 `ai[3]`）。
    pub jump_start_x: f32,
}

impl Enemy {
    fn fresh(kind: EnemyKind, x: f32, y: f32) -> Self {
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
            tick_acc: 0.0,
            ai0: 0.0,
            ai2: 0.0,
            ai3: 0.0,
            wander_state: 0,
            prev_x: x,
            dir_y: -1.0,
            on_ground: false,
            hit_wall: false,
            hit_head: false,
            jump_start_x: 0.0,
        }
    }

    pub fn slime(x: f32, y: f32) -> Self {
        Self::fresh(EnemyKind::BlueSlime, x, y)
    }

    pub fn green_slime(x: f32, y: f32) -> Self {
        Self::fresh(EnemyKind::GreenSlime, x, y)
    }

    pub fn purple_slime(x: f32, y: f32) -> Self {
        Self::fresh(EnemyKind::PurpleSlime, x, y)
    }

    /// 原版 `NPC.netID` 编码（存档/网络同步身份）。
    pub fn net_id(&self) -> i32 {
        match self.kind {
            EnemyKind::BlueSlime => 1,
            EnemyKind::DemonEye => 2,
            EnemyKind::Zombie => 3,
            EnemyKind::GreenSlime => -3,
            EnemyKind::PurpleSlime => -7,
        }
    }

    /// 由原版 `NPC.netID` 构造敌怪；未知 netID 返回 `None`。
    pub fn from_net_id(net_id: i32, x: f32, y: f32) -> Option<Self> {
        Some(match net_id {
            1 => Self::slime(x, y),
            2 => Self::demon_eye(x, y),
            3 => Self::zombie(x, y),
            -3 => Self::green_slime(x, y),
            -7 => Self::purple_slime(x, y),
            _ => return None,
        })
    }

    pub fn zombie(x: f32, y: f32) -> Self {
        Self::fresh(EnemyKind::Zombie, x, y)
    }

    pub fn demon_eye(x: f32, y: f32) -> Self {
        Self::fresh(EnemyKind::DemonEye, x, y)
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
            // 原版速度为 px/tick，AI 与物理也统一使用 tick 单位。
            self.vx = num * knockback.signum() * resist;
            self.vy = -num * 0.75 * resist;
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
            EnemyKind::BlueSlime | EnemyKind::GreenSlime | EnemyKind::PurpleSlime => {
                crate::fx::burst_gel(dust, ecx, ecy)
            }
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
            k if k.is_slime() => {
                self.draw_sheet(draw, cam_x, cam_y, slime, Self::slime_frame, light)
            }
            _ => {}
        }
    }

    fn walk_frame(&self, frames: u32) -> u32 {
        let frames = frames.max(1);
        if frames <= 1 || self.vx.abs() < 0.05 {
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
        let kt = self.kind.tint().unwrap_or([1.0, 1.0, 1.0]);
        let tint = Color::rgba(
            base.r * kt[0] * light.r.clamp(0.0, 1.0),
            base.g * kt[1] * light.g.clamp(0.0, 1.0),
            base.b * kt[2] * light.b.clamp(0.0, 1.0),
            1.0,
        );
        draw.tex_rect(sheet.tex, dest, uv, tint);
    }
}

/// 原版 `NPC.Spawner` 自然刷怪（Classic、普通森林地表、无事件）：
/// 每 tick 每名玩家按 `GetSpawnRate` 掷 `Next(spawnRate)==0`，再进行
/// `FindSpawnTile`（50 次随机落点尝试）+ 离屏/逃生空间/两格高空间检查，
/// 最后按昼夜怪池选择。未实现的地下/天空/事件池直接拒绝，不生成替代品。
#[allow(clippy::too_many_arguments)]
pub fn tick_natural_spawns(
    world: &World,
    enemies: &mut Vec<Enemy>,
    rng: &mut LootRng,
    player: &Player,
    night: f32,
    dt: f32,
    acc: &mut f32,
) {
    if player.hp <= 0.0 {
        return;
    }
    *acc = (*acc + dt).min(0.1);
    while *acc >= TICK_SEC {
        *acc -= TICK_SEC;
        natural_spawn_tick(world, enemies, rng, player, night);
    }
}

fn natural_spawn_tick(
    world: &World,
    enemies: &mut Vec<Enemy>,
    rng: &mut LootRng,
    player: &Player,
    night: f32,
) {
    let day = is_day(night);
    // NPC.GetSpawnRate：地表经典 白天 600/5；夜晚 ×0.6 / ×1.3 → 360/6。
    let (spawn_rate, max_spawns) = if day {
        (600, 5)
    } else {
        ((600.0f32 * 0.6) as i32, (5.0f32 * 1.3) as i32)
    };
    if enemies.len() >= max_spawns as usize {
        return;
    }
    if rng.next_range(0, spawn_rate) != 0 {
        return;
    }
    let ptx = (player.x / TILE).floor() as i32;
    let pty = (player.y / TILE).floor() as i32;
    // 只承诺地表实现：玩家在地表以下时拒绝刷地表怪（原版此处走地下池）。
    let surface = pty <= world.surface_at(world.wrap_tx(ptx)) + 2;
    if !surface {
        return;
    }

    let width = world.width();
    let height = world.height();
    let area_left = (ptx - 84).max(0);
    let area_right = (ptx + 84).min(width);
    let area_top = (pty - 52).max(0);
    let area_bottom = (pty + 52).min(height);
    if area_left >= area_right || area_top >= area_bottom {
        return;
    }
    let screen_w = 1920.0f32;
    let screen_h = 1200.0f32;
    let safe_range_x = ((screen_w / 16.0) * 0.52) as i32; // 62
    let safe_range_y = ((screen_h / 16.0) * 0.52) as i32; // 39
    let (px, py, pw, ph) = player.hitbox();
    let pcx = px + pw * 0.5;
    let pcy = py + ph * 0.5;

    let mut chosen = None;
    for _ in 0..50 {
        let mut tx = rng.next_range(area_left, area_right);
        let mut ty = rng.next_range(area_top, area_bottom);
        if solid(world, tx, ty) {
            continue;
        }
        // 天空怪：未实现哈比等天空池，直接放弃本次尝试。
        let world_surface_tiles = world.surface_at(world.wrap_tx(world.width() / 2)) as f32;
        if (ty as f32) < world_surface_tiles * 0.35
            && ((tx as f32) < width as f32 * 0.45 || (tx as f32) > width as f32 * 0.55)
        {
            continue;
        }
        while ty < area_bottom && !solid(world, tx, ty) {
            ty += 1;
        }
        if ty >= area_bottom {
            continue;
        }
        // safeArea.Contains
        if tx >= ptx - safe_range_x
            && tx < ptx + safe_range_x
            && ty >= pty - safe_range_y
            && ty < pty + safe_range_y
        {
            continue;
        }
        // HasTileSpawnSpace：x∈[tx-1,tx+1) 两列、y∈[ty-3,ty) 三格均不可实心。
        if tx - 1 < 0 || tx + 1 > width || ty - 3 < 0 || ty > height {
            continue;
        }
        let mut clear = true;
        'space: for sy in (ty - 3)..ty {
            for sx in (tx - 1)..(tx + 1) {
                if solid(world, sx, sy) {
                    clear = false;
                    break 'space;
                }
            }
        }
        if !clear {
            continue;
        }
        // CheckNotSpawningOnScreen：屏幕矩形按 sWidth/sHeight + safeRange 像素外扩。
        let sx = tx as f32 * TILE;
        let sy = ty as f32 * TILE;
        let view_x = pcx - screen_w * 0.5 - safe_range_x as f32;
        let view_y = pcy - screen_h * 0.5 - safe_range_y as f32;
        let view_w = screen_w + safe_range_x as f32 * 2.0;
        let view_h = screen_h + safe_range_y as f32 * 2.0;
        if aabb(sx, sy, TILE, TILE, view_x, view_y, view_w, view_h) {
            continue;
        }
        chosen = Some((tx, ty));
        break;
    }
    let Some((tx, ty)) = chosen else {
        return;
    };
    let Some(enemy) = roll_surface_npc(world, tx, ty, day, rng) else {
        return;
    };
    enemies.push(enemy);
}

/// 原版 `SpawnAnNPC` 普通森林地表分支的裁剪实现（Classic 难度、无事件）：
/// - 白天：`GetBasicSlimeToSpawn`；当前仅支持蓝史莱姆（id 1），绿/紫变体跳过。
/// - 夜晚：`Next(6)==0` 时 1/2 恶魔眼、1/2 僵尸；否则兜底僵尸（僵尸风格 0 → type 3）。
fn roll_surface_npc(world: &World, tx: i32, ty: i32, day: bool, rng: &mut LootRng) -> Option<Enemy> {
    let kind = if day {
        let spawn_dist = (tx - world.wrap_tx(world.spawn_tx)).abs();
        // GetBasicSlimeToSpawn（NPC.cs:5637）：Next(3)==0 || (spawnDist<200 && !expert) → -3 绿；
        // 否则 Next(10)==0 && spawnDist>400 → -7 紫；否则 1 蓝。
        if rng.next_range(0, 3) == 0 || spawn_dist < 200 {
            EnemyKind::GreenSlime
        } else if rng.next_range(0, 10) == 0 && spawn_dist > 400 {
            EnemyKind::PurpleSlime
        } else {
            EnemyKind::BlueSlime
        }
    } else {
        let special = rng.next_range(0, 6) == 0;
        if special && rng.next_range(0, 2) == 0 {
            EnemyKind::DemonEye
        } else {
            EnemyKind::Zombie
        }
    };
    let cx = tx as f32 * TILE + TILE * 0.5;
    let ground_y = ty as f32 * TILE;
    let (w, h) = (kind.width(), kind.height());
    Some(match kind {
        EnemyKind::BlueSlime => Enemy::slime(cx - w * 0.5, ground_y - h),
        EnemyKind::GreenSlime => Enemy::green_slime(cx - w * 0.5, ground_y - h),
        EnemyKind::PurpleSlime => Enemy::purple_slime(cx - w * 0.5, ground_y - h),
        EnemyKind::DemonEye => Enemy::demon_eye(cx - w * 0.5, ground_y - h),
        EnemyKind::Zombie => Enemy::zombie(cx - w * 0.5, ground_y - h),
    })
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
    let target = PlayerTarget {
        x: px,
        y: py,
        w: pw,
        h: ph,
    };
    enemies.retain_mut(|e| {
        if e.hurt_cd > 0.0 {
            e.hurt_cd -= dt;
        }
        if e.touch_cd > 0.0 {
            e.touch_cd -= dt;
        }
        e.bob += dt * (6.0 + night * 2.0);

        // 固定 60 Hz 逻辑 tick：速度、加速度与重力均为原版 px/tick 量纲。
        e.tick_acc = (e.tick_acc + dt).min(0.1);
        while e.tick_acc >= TICK_SEC {
            e.tick_acc -= TICK_SEC;
            tick_enemy(world, e, &target, night);
        }

        let (ex, ey, ew, eh) = e.hitbox();
        let touching = aabb(px, py, pw, ph, ex, ey, ew, eh);
        // 原版接触伤害立即结算，由玩家无敌帧约束频率。
        if touching && e.touch_cd <= 0.0 && player.iframes <= 0.0 {
            player.hurt_hit(DamageHit::kinetic(e.kind.touch_damage()));
            crate::sfx::player_hurt(sfx, audio);
            e.touch_cd = TOUCH_CD;
            player.vx = -e.facing * TILE * 8.0;
        }

        // 白天地表恶魔眼会向上飞离；飞离画面上方足够远后由原版 despawn 逻辑回收。
        e.hp > 0.0 && !(e.kind.flies() && is_day(night) && e.y < -TILE * 16.0)
    });
}

#[derive(Debug, Clone, Copy)]
struct PlayerTarget {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl PlayerTarget {
    fn cx(&self) -> f32 {
        self.x + self.w * 0.5
    }
    fn cy(&self) -> f32 {
        self.y + self.h * 0.5
    }
    fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

/// `Main.dayTime` 对应的深夜指数：0 为白昼正午，1 为午夜。
fn is_day(night: f32) -> bool {
    night < 0.28
}

fn solid(world: &World, tx: i32, ty: i32) -> bool {
    if ty < 0 || ty >= world.height() {
        return false;
    }
    world.get(tx, ty).blocks_motion()
}

fn enemy_center(e: &Enemy) -> (f32, f32) {
    let (_, _, w, h) = e.hitbox();
    (e.x + w * 0.5, e.y + h * 0.5)
}

/// 一个 60 Hz 逻辑 tick：AI 读取 `velocity` 与地面状态 → 修正速度 → 统一加重力 → 碰撞移动。
fn tick_enemy(world: &World, e: &mut Enemy, player: &PlayerTarget, night: f32) {
    match e.kind {
        k if k.is_slime() => tick_slime(world, e, player, night),
        EnemyKind::DemonEye => tick_demon_eye(world, e, player, night),
        EnemyKind::Zombie => tick_zombie(world, e, player, night),
        _ => {}
    }
}

/// 原版 `AI_001_Slimes`（type 1）/ 第三方 `slimeAI`。
fn tick_slime(world: &World, e: &mut Enemy, player: &PlayerTarget, night: f32) {
    let (_, _, ew, _) = e.hitbox();
    let (ecx, _) = enemy_center(e);
    let pcx = enemy_cx_wrapped(e, player);
    let aggrieved = !is_day(night) || e.hp < e.max_hp;

    // ai[2] 首帧初始化：立即索敌并进入跳频计时。
    if e.ai2 > 1.0 {
        e.ai2 -= 1.0;
    } else if e.ai2 == 0.0 {
        e.ai0 = -100.0;
        e.ai2 = 1.0;
        if (pcx - ecx).abs() > 0.5 {
            e.facing = (pcx - ecx).signum();
        }
    }

    let dir = e.facing;
    if e.vy == 0.0 {
        e.vx *= 0.8;
        if e.vx.abs() < 0.1 {
            e.vx = 0.0;
        }
        // 原版 ai[0] 每 tick +1；受激（夜间 / 受伤）时 +2，跳频加倍。
        e.ai0 += if aggrieved { 2.0 } else { 1.0 };
        let num54 = -1000.0f32;
        let stage = if e.ai0 >= 0.0 {
            1
        } else if (num54..=num54 * 0.5).contains(&e.ai0) {
            2
        } else if (num54 * 2.0..=num54 * 1.5).contains(&e.ai0) {
            3
        } else {
            0
        };
        if stage > 0 {
            if aggrieved && e.ai2 == 1.0 && (pcx - ecx).abs() > 0.5 {
                e.facing = (pcx - ecx).signum();
            }
            match stage {
                3 => {
                    e.vy = -8.0;
                    e.vx += 3.0 * dir;
                    e.ai0 = -200.0;
                    e.jump_start_x = ecx;
                }
                2 => {
                    e.vy = -6.0;
                    e.vx += 2.0 * dir;
                    e.ai0 = -120.0 + num54 * 2.0;
                }
                _ => {
                    e.vy = -6.0;
                    e.vx += 2.0 * dir;
                    e.ai0 = -120.0 + num54;
                }
            }
        }
    } else if (dir == 1.0 && e.vx < 3.0) || (dir == -1.0 && e.vx > -3.0) {
        // 空中朝向加速：正向推进到 3 px/tick，反向则轻微刹车。
        if (dir < 0.0 && e.vx < 0.01) || (dir > 0.0 && e.vx > -0.01) {
            e.vx += 0.2 * dir;
        } else {
            e.vx *= 0.93;
        }
    }

    // 卡墙：大跳起点与落地时中心相同，则反向并进入 ai[2]=200 冷却。
    // 落地由上一 tick 的碰撞结果体现（本 tick 开始时 vy==0 且刚发生过下落）。
    if e.on_ground && e.jump_start_x != 0.0 && ecx == e.jump_start_x {
        e.facing = -e.facing;
        e.ai2 = 200.0;
        e.jump_start_x = 0.0;
    }

    e.vy += NPC_GRAVITY;
    let dx = e.vx;
    let dy = e.vy;
    move_enemy_tick(world, e, dx, dy);
    // 落地后清空大跳标记（只有未移动视为撞墙，需在碰撞前判断）。
    if e.on_ground && e.jump_start_x != 0.0 {
        let landed_cx = e.x + ew * 0.5;
        if landed_cx != e.jump_start_x {
            e.jump_start_x = 0.0;
        }
    }
}

fn enemy_cx_wrapped(e: &Enemy, player: &PlayerTarget) -> f32 {
    let (ecx, _) = enemy_center(e);
    ecx + wrap_delta_x(ecx, player.cx())
}

/// 原版 `AI_002_FloatingEye` / 第三方 `floatEyeAI` 默认分支。
fn tick_demon_eye(world: &World, e: &mut Enemy, player: &PlayerTarget, night: f32) {
    let (ecx, ecy) = enemy_center(e);
    let old_vx = e.vx;
    let old_vy = e.vy;
    let tx = world.wrap_tx((ecx / TILE).floor() as i32);
    let surface_y = world.surface_at(tx) as f32 * TILE;
    let discouraged = is_day(night) && e.y <= surface_y;

    let dir_x = if discouraged {
        if old_vx > 0.0 {
            1.0
        } else {
            -1.0
        }
    } else {
        let dx = wrap_delta_x(ecx, player.cx());
        if dx > 0.0 {
            1.0
        } else {
            -1.0
        }
    };
    let dir_y = if discouraged {
        -1.0
    } else if player.cy() > ecy {
        1.0
    } else {
        -1.0
    };
    e.facing = dir_x;

    let cx = 4.0f32;
    let cy = 1.5f32;
    if dir_x == -1.0 && e.vx > -cx {
        e.vx -= 0.1;
        if e.vx > cx {
            e.vx -= 0.1;
        } else if e.vx > 0.0 {
            e.vx += 0.05;
        }
        if e.vx < -cx {
            e.vx = -cx;
        }
    } else if dir_x == 1.0 && e.vx < cx {
        e.vx += 0.1;
        if e.vx < -cx {
            e.vx += 0.1;
        } else if e.vx < 0.0 {
            e.vx -= 0.05;
        }
        if e.vx > cx {
            e.vx = cx;
        }
    }

    if dir_y == -1.0 && e.vy > -cy {
        e.vy -= 0.04;
        if e.vy > cy {
            e.vy -= 0.05;
        } else if e.vy > 0.0 {
            e.vy += 0.03;
        }
        if e.vy < -cy {
            e.vy = -cy;
        }
    } else if dir_y == 1.0 && e.vy < cy {
        e.vy += 0.04;
        if e.vy < -cy {
            e.vy += 0.05;
        } else if e.vy < 0.0 {
            e.vy -= 0.03;
        }
        if e.vy > cy {
            e.vy = cy;
        }
    }

    let dx = e.vx;
    let dy = e.vy;
    move_enemy_tick(world, e, dx, dy);

    // 撞墙/撞顶与落地反弹（原版 floatEyeAI 的 half-reverse + 最小速度钳制）。
    if e.hit_wall {
        e.vx = -old_vx * 0.5;
        if e.facing == -1.0 && e.vx > 0.0 && e.vx < 2.0 {
            e.vx = 2.0;
        } else if e.facing == 1.0 && e.vx < 0.0 && e.vx > -2.0 {
            e.vx = -2.0;
        }
    }
    if e.hit_head || e.on_ground {
        e.vy = -old_vy * 0.5;
        if e.vy > 0.0 && e.vy < 1.0 {
            e.vy = 1.0;
        } else if e.vy < 0.0 && e.vy > -1.0 {
            e.vy = -1.0;
        }
    }
}

/// 原版 `AI_003_Fighters`（僵尸 type 3）+ `fighterMoveStep`。
fn tick_zombie(world: &World, e: &mut Enemy, player: &PlayerTarget, night: f32) {
    let (_, _, ew, eh) = e.hitbox();
    let (ecx, ecy) = enemy_center(e);

    // 卡死计数 ai[3]：X 未移动 / 反向 / 计数满则累加，高速且未满则递减，>600 归零。
    let opposite = e.vy == 0.0
        && ((e.vx > 0.0 && e.facing < 0.0) || (e.vx < 0.0 && e.facing > 0.0));
    if e.x == e.prev_x || e.ai3 >= 60.0 || opposite {
        e.ai3 += 1.0;
    } else if e.vx.abs() > 0.9 && e.ai3 > 0.0 {
        e.ai3 -= 1.0;
    }
    if e.ai3 > 600.0 {
        e.ai3 = 0.0;
    }
    e.prev_x = e.x;
    if aabb(player.x, player.y, player.w, player.h, e.x, e.y, ew, eh) {
        e.ai3 = 0.0;
    }

    let flag6_stuck = e.vx == 0.0;
    // 白天地表：不再索敌，改为原地游荡并等待原版 despawn，而不是灼烧扣血。
    let surface_y = world.surface_at(world.wrap_tx((ecx / TILE).floor() as i32)) as f32 * TILE;
    let day_surface = is_day(night) && ecy < surface_y;
    let targeting = e.ai3 < 60.0 && !day_surface;

    if targeting {
        let dx = wrap_delta_x(ecx, player.cx());
        if dx.abs() > 0.5 {
            e.facing = dx.signum();
        } else if e.facing == 0.0 {
            e.facing = 1.0;
        }
        e.dir_y = if player.bottom() <= e.y + eh { -1.0 } else { 1.0 };
    } else {
        if e.vx == 0.0 {
            if e.vy == 0.0 || e.on_ground {
                e.wander_state += 1;
                if e.wander_state >= 2 {
                    e.facing = -e.facing;
                    e.wander_state = 0;
                }
            }
        } else {
            e.wander_state = 0;
        }
        if e.facing == 0.0 {
            e.facing = 1.0;
        }
    }

    // 僵尸 type 3：max=1.0, accel=0.07, damp=0.8（px/tick）。
    let dir = e.facing;
    let max = 1.0f32;
    let accel = 0.07f32;
    if e.vx < -max || e.vx > max {
        if e.vy == 0.0 {
            e.vx *= 0.8;
        }
    } else if e.vx < max && dir == 1.0 {
        e.vx += accel;
        if e.vx > max {
            e.vx = max;
        }
    } else if e.vx > -max && dir == -1.0 {
        e.vx -= accel;
        if e.vx < -max {
            e.vx = -max;
        }
    }

    // 跳跃探测前先按当前速度取方向符号。
    let vx_sign = if e.vx > 0.0 {
        1.0
    } else if e.vx < 0.0 {
        -1.0
    } else {
        0.0
    };

    if e.vy == 0.0 {
        // flag5：脚下一行有实心、头顶行无实心（不把天花板当落脚面）。
        let head_ty = ((e.y - 9.0) / TILE).floor() as i32;
        let feet_ty = ((e.y + eh + 7.0) / TILE).floor() as i32;
        let col_l = ((e.x + 8.0) / TILE).floor() as i32;
        let col_r = ((e.x + ew - 8.0) / TILE).floor() as i32;
        let mut flag5 = false;
        let mut ceiling = false;
        for tx in col_l..=col_r {
            if solid(world, tx, feet_ty) {
                flag5 = true;
            }
            if solid(world, tx, head_ty) {
                ceiling = true;
            }
        }
        if ceiling {
            flag5 = false;
        }

        if flag5 && vx_sign == dir && vx_sign != 0.0 {
            let probe_dist = 15.0f32;
            let fx = ((ecx + probe_dist * dir) / TILE).floor() as i32;
            let fy = ((e.y + eh - 15.0) / TILE).floor() as i32;
            let foot_y = e.y + eh;
            if eh >= 32.0 && solid(world, fx, fy - 2) {
                e.vy = if solid(world, fx, fy - 3) { -8.0 } else { -7.0 };
            } else if solid(world, fx, fy - 1) {
                e.vy = -6.0;
            } else if foot_y - fy as f32 * TILE > 20.0 && solid(world, fx, fy) {
                e.vy = -5.0;
            } else if e.dir_y < 0.0
                && !solid(world, fx, fy + 1)
                && !solid(world, fx + dir as i32, fy + 1)
            {
                e.vy = -8.0;
                e.vx *= 1.5;
            }
        }
        if flag5 && e.vy == 0.0 && flag6_stuck && e.ai3 == 1.0 {
            e.vy = -5.0;
        }
    }

    e.vy += NPC_GRAVITY;
    let dx = e.vx;
    let dy = e.vy;
    move_enemy_tick(world, e, dx, dy);
}

/// 单个 tick 的碰撞移动：先水平后垂直，移动前清零命中标记。
fn move_enemy_tick(world: &World, e: &mut Enemy, dx: f32, dy: f32) {
    let ew = e.kind.width();
    let eh = e.kind.height();
    e.on_ground = false;
    e.hit_wall = false;
    e.hit_head = false;

    if dx != 0.0 {
        e.x = (e.x + dx).clamp(0.0, world.pixel_w() - ew);
        let min_tx = (e.x / TILE).floor() as i32 - 1;
        let max_tx = ((e.x + ew) / TILE).floor() as i32 + 1;
        let min_ty = (e.y / TILE).floor() as i32;
        let max_ty = ((e.y + eh) / TILE).floor() as i32;
        'x: for ty in min_ty..=max_ty {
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
                } else {
                    e.x = (bx + TILE).clamp(0.0, world.pixel_w() - ew);
                }
                e.vx = 0.0;
                e.hit_wall = true;
                break 'x;
            }
        }
    }

    if dy != 0.0 {
        e.y += dy;
        let min_tx = (e.x / TILE).floor() as i32;
        let max_tx = ((e.x + ew) / TILE).floor() as i32;
        let min_ty = (e.y / TILE).floor() as i32 - 1;
        let max_ty = ((e.y + eh) / TILE).floor() as i32 + 1;
        'y: for ty in min_ty..=max_ty {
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
                if dy > 0.0 {
                    e.y = by - eh;
                    e.vy = 0.0;
                    e.on_ground = true;
                } else {
                    e.y = by + TILE;
                    e.vy = 0.0;
                    e.hit_head = true;
                }
                break 'y;
            }
        }
    }
    e.y = e.y.clamp(-TILE * 64.0, world.height() as f32 * TILE - eh);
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
            killed = Some(crate::text::fmt(
                player.lang,
                "enemy_killed",
                &[
                    e.kind.label_lang(player.lang),
                    crate::text::damage_name(player.lang, wpn.dtype),
                    &format!("{actual:.0}"),
                ],
            ));
        }
        break;
    }
    if killed.is_some() {
        enemies.retain(|e| e.hp > 0.0);
        killed
    } else if hit_any {
        Some(crate::text::fmt(
            player.lang,
            "enemy_hit",
            &[
                crate::text::damage_name(player.lang, wpn.dtype),
                &format!("{last_actual:.0}"),
            ],
        ))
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
    fn slime_variants_match_vanilla_netid_defaults() {
        let green = Enemy::green_slime(0.0, 0.0);
        assert_eq!((green.kind.width(), green.kind.height()), (21.0, 17.0));
        assert_eq!(green.max_hp, 14.0);
        assert_eq!(green.kind.touch_damage(), 6.0);
        assert_eq!(green.kind.defense(), 0.0);
        assert_eq!(green.kind.knock_back_resist(), 1.2);
        assert_eq!(green.kind.value(), 3.0);
        assert_eq!(green.kind.tint(), Some([0.0, 220.0 / 255.0, 40.0 / 255.0]));

        let purple = Enemy::purple_slime(0.0, 0.0);
        assert_eq!((purple.kind.width(), purple.kind.height()), (28.0, 21.0));
        assert_eq!(purple.max_hp, 40.0);
        assert_eq!(purple.kind.touch_damage(), 12.0);
        assert_eq!(purple.kind.defense(), 6.0);
        assert_eq!(purple.kind.knock_back_resist(), 0.9);
        assert_eq!(purple.kind.value(), 10.0);
        assert_eq!(purple.kind.tint(), Some([200.0 / 255.0, 0.0, 1.0]));
        assert!(green.kind.is_slime() && purple.kind.is_slime());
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
    fn knockback_uses_vanilla_resistance_and_tick_units() {
        let mut slime = Enemy::slime(0.0, 0.0);
        slime.apply_hit(DamageHit::kinetic(5.0), 5.0);
        assert!((slime.vx - 5.0).abs() < 0.01, "蓝史莱姆击退 {}", slime.vx);
        let mut zombie = Enemy::zombie(0.0, 0.0);
        zombie.apply_hit(DamageHit::kinetic(5.0), 5.0);
        // 5 * 0.5 = 2.5 px/tick，第二次乘 0.5 → 1.25 px/tick
        assert!((zombie.vx - 1.25).abs() < 0.01, "僵尸击退 {}", zombie.vx);
    }

    fn surface_enemy(world: &World, build: impl FnOnce(f32, f32) -> Enemy) -> Enemy {
        let tx = world.wrap_tx(world.spawn_tx);
        let sh = world.surface_at(tx);
        let cx = tx as f32 * TILE + TILE * 0.5;
        // 用目标类型宽度修正左边界：先以中心构造再按真实宽度对齐。
        let mut probe = build(0.0, 0.0);
        let (w, h) = (probe.kind.width(), probe.kind.height());
        probe.x = cx - w * 0.5;
        probe.y = sh as f32 * TILE - h;
        probe.prev_x = probe.x;
        probe
    }

    #[test]
    fn slime_waits_full_idle_cycle_then_hops_tick_physics() {
        let world = World::generate(1);
        let mut slime = surface_enemy(&world, Enemy::slime);
        let (px, py) = world.spawn_pos();
        let target = PlayerTarget { x: px, y: py, w: 20.0, h: 42.0 };
        let y0 = slime.y;
        // 白天未受伤：ai[0] 每 tick +1；前 99 tick 落地静止（碰撞后 vy 归零）。
        for _ in 0..99 {
            tick_enemy(&world, &mut slime, &target, 0.0);
            assert_eq!(slime.vy, 0.0, "落地 tick 后 vy 应为 0");
            assert_eq!(slime.y, y0);
        }
        assert!((slime.ai0 + 1.0).abs() < 0.001, "ai0={}", slime.ai0);
        // 第 100 tick：小跳 vy=-6，随后统一重力 +0.1 → -5.9 px/tick。
        tick_enemy(&world, &mut slime, &target, 0.0);
        assert!((slime.vy + 5.9).abs() < 0.01, "跳起 vy={}", slime.vy);
        assert!((slime.vx - 2.0).abs() < 0.01, "跳起 vx={}", slime.vx);
        assert!(slime.y < y0);
    }

    #[test]
    fn demon_eye_accelerates_to_vanilla_tick_caps() {
        let world = World::generate(1);
        let (px, py) = world.spawn_pos();
        let mut eye = Enemy::demon_eye(px + 200.0, 40.0);
        let target = PlayerTarget { x: px + 800.0, y: py + 600.0, w: 20.0, h: 42.0 };
        for _ in 0..80 {
            tick_enemy(&world, &mut eye, &target, 0.9);
        }
        assert!((eye.vx - 4.0).abs() < 0.001, "vx={}", eye.vx);
        assert!((eye.vy - 1.5).abs() < 0.001, "vy={}", eye.vy);
        assert_eq!(eye.facing, 1.0);
    }

    #[test]
    fn zombie_daytime_does_not_burn_and_walks_at_one_px_per_tick() {
        let world = World::generate(1);
        let mut zombie = surface_enemy(&world, Enemy::zombie);
        let (px, py) = world.spawn_pos();
        let target = PlayerTarget { x: px + 600.0, y: py, w: 20.0, h: 42.0 };
        let hp0 = zombie.hp;
        let mut peak = 0.0f32;
        for _ in 0..120 {
            tick_enemy(&world, &mut zombie, &target, 0.0);
            peak = peak.max(zombie.vx.abs());
            assert!(zombie.vx.abs() <= 1.0 + 1e-4, "vx={}", zombie.vx);
        }
        assert_eq!(zombie.hp, hp0, "白天地表不应灼烧扣血");
        assert!((peak - 1.0).abs() < 0.001, "应加速到 1 px/tick 上限，peak={peak}");
    }

    #[test]
    fn natural_spawner_emits_vanilla_night_pool_only() {
        let world = World::generate(1);
        let (px, py) = world.spawn_pos();
        let player = Player::new(px, py);
        let mut rng = LootRng::new(7);
        let mut enemies = Vec::new();
        let mut acc = 0.0;
        for _ in 0..60 * 180 {
            tick_natural_spawns(&world, &mut enemies, &mut rng, &player, 0.9, TICK_SEC, &mut acc);
        }
        assert!(!enemies.is_empty(), "180 秒夜间应至少刷出一只敌怪");
        assert!(enemies.len() <= 6, "nights cap 6, got {}", enemies.len());
        assert!(enemies
            .iter()
            .all(|e| matches!(e.kind, EnemyKind::DemonEye | EnemyKind::Zombie)));
    }

    #[test]
    fn natural_spawner_daytime_near_spawn_rolls_green_slimes() {
        let world = World::generate(1);
        let (px, py) = world.spawn_pos();
        let player = Player::new(px, py);
        let mut rng = LootRng::new(11);
        let mut enemies = Vec::new();
        let mut acc = 0.0;
        for _ in 0..60 * 180 {
            tick_natural_spawns(&world, &mut enemies, &mut rng, &player, 0.0, TICK_SEC, &mut acc);
        }
        assert!(!enemies.is_empty(), "白天出生点附近应刷出绿史莱姆");
        assert!(enemies.len() <= 5, "day cap 5, got {}", enemies.len());
        assert!(
            enemies.iter().all(|e| e.kind == EnemyKind::GreenSlime),
            "出生点 200 格内白天仅绿史莱姆: {:?}",
            enemies.iter().map(|e| e.kind).collect::<Vec<_>>()
        );
    }
}
