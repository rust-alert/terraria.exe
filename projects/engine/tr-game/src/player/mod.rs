//! 玩家：碰撞、采集、放置、制作与传送。
//!
//! 精灵绘制见 `sprite`；背包见 `inv`；移动见 `movement`。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

mod inv;
mod movement;
mod replay;
pub mod sprite;

pub use inv::{
    AMMO_SLOTS, BAG_POCKET_SLOTS, COIN_SLOTS, EquipResult, HOTBAR_LEN, Inventory, ItemStack,
    MAIN_INV_SLOTS, TOTAL_INV_SLOTS, UnequipResult,
};
pub use sprite::PlayerAtlas;

use spark_input::Input;
use tr_types::{BlockId, DamageHit, ItemId, ResistProfile, WallId, resolve_damage};

use crate::craft::{CraftStation, recipes};
use crate::grapple::Grapple;
use crate::text::{self, GameLang};
use tr_world::{TILE, World, wrap_delta_x};

pub const HIT_W: f32 = TILE * (20.0 / 16.0);
pub const HIT_H: f32 = TILE * (42.0 / 16.0);
/// 徒手每击伤害。泥土 50→5 击，石头 100→10 击。
const HAND_DAMAGE: u16 = 10;
/// 挥击间隔（秒），按住左键连续挖。
const SWING_INTERVAL: f32 = 0.22;
pub const PLAYER_MAX_HP: f32 = 100.0;
pub const PLAYER_MAX_MP: f32 = 100.0;
const MANA_REGEN: f32 = 16.0;

#[derive(Debug, Clone)]
pub struct Player {
    /// 碰撞盒左上角（世界坐标，亚像素浮点）。
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub on_ground: bool,
    pub inv: Inventory,
    pub appearance: sprite::PlayerAppearance,
    pub hp: f32,
    pub max_hp: f32,
    pub mp: f32,
    pub max_mp: f32,
    /// 受伤无敌剩余时间。
    pub iframes: f32,
    pub pending_respawn: bool,
    /// `facing >= 0` 朝右，否则朝左。
    pub facing: f32,
    /// 累积步行距离，驱动腿部帧。
    pub(crate) walk_phase: f32,
    /// 下次可挥击的倒计时。
    swing_cd: f32,
    /// 离地时脚底世界 Y；落地按下落高度结算伤害。
    pub(crate) fall_start_y: Option<f32>,
    /// 耗魔后短暂停回蓝。
    mana_regen_cd: f32,
    /// 原版药水疾病冷却（60 秒，治疗与魔力药水共用）。
    potion_cd: f32,
    /// 家园床重生点（世界像素）；`None` 则回出生点。
    pub home_spawn: Option<(f32, f32)>,
    /// 活动中的钩爪（飞行或已挂点）。
    pub grapple: Option<Grapple>,
    /// 空中尚可使用的额外跳跃次数（饰品刷新）。
    pub extra_jumps: u8,
    /// 本帧是否刚落地（供尘土特效消费后清零）。
    pub just_landed: bool,
    /// 单向平台下穿忽略碰撞的剩余时间。
    pub(crate) drop_through_t: f32,
    /// 本段跳跃是否仍等待「松键削峰」。
    pub jump_cut_armed: bool,
    /// 当前界面语言。
    pub lang: GameLang,
}

/// 制作尝试的结构化结果：HUD 据此播放音效，不依赖文案前缀。
pub enum CraftAttempt {
    /// 制作成功，携带提示文案。
    Crafted(String),
    /// 制作失败，携带原因文案。
    Failed(String),
    /// 没有该配方。
    Missing,
}

impl CraftAttempt {
    /// 转成 toast 文本。
    pub fn message(self) -> Option<String> {
        match self {
            Self::Crafted(message) | Self::Failed(message) => Some(message),
            Self::Missing => None,
        }
    }
}

/// 挖掘目标：前景方块或背景墙。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigTarget {
    Block(BlockId),
    Wall(WallId),
}

impl DigTarget {
    pub fn name(self, lang: GameLang) -> String {
        match self {
            Self::Block(block) => text::block_name(lang, block),
            Self::Wall(wall) => text::wall_name(lang, wall),
        }
    }
}

/// 挖掘/砍树的结构化结果：音效与粒子按枚举决定，不比较本地化文案。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigOutcome {
    TooFar,
    NeedPick {
        block: BlockId,
        need: u16,
        power: u16,
    },
    Dropped {
        target: DigTarget,
    },
    Broke {
        target: DigTarget,
    },
    Progress {
        target: DigTarget,
        left: u16,
        max: u16,
    },
    TreeFelled {
        wood: u32,
    },
    BranchDropped,
}

impl DigOutcome {
    pub fn message(self, lang: GameLang) -> String {
        match self {
            Self::TooFar => text::text(lang, "too_far").into(),
            Self::NeedPick { block, need, power } => {
                let need = need.to_string();
                let power = power.to_string();
                text::fmt(
                    lang,
                    "need_pick",
                    &[&text::block_name(lang, block), &need, &power],
                )
            }
            Self::Dropped { target } => {
                text::fmt(lang, "dropped", &[&target.name(lang)])
            }
            Self::Broke { target } => text::fmt(lang, "broke", &[&target.name(lang)]),
            Self::Progress { target, left, max } => {
                format!("{} {}/{}", target.name(lang), left, max)
            }
            Self::TreeFelled { wood } => text::fmt(
                lang,
                "tree_felled",
                &[&text::item_name(lang, ItemId::WOOD), &wood.to_string()],
            ),
            Self::BranchDropped => text::text(lang, "branch_dropped").into(),
        }
    }
}

/// 放置方块/墙的结构化结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceOutcome {
    TooFar,
    StumpSelf,
    SaplingMissing,
    SaplingGround,
    CannotPlace,
    NoBlock,
    Placed { block: BlockId },
    SaplingPlanted,
    BedPlaced,
    WallHelp,
    NoWallMaterial,
    WallExists,
    WallPlaced { wall: WallId },
}

impl PlaceOutcome {
    pub fn is_success(self) -> bool {
        matches!(
            self,
            Self::Placed { .. } | Self::SaplingPlanted | Self::BedPlaced | Self::WallPlaced { .. }
        )
    }

    pub fn message(self, lang: GameLang) -> String {
        match self {
            Self::TooFar => text::text(lang, "too_far").into(),
            Self::StumpSelf => text::text(lang, "stump_self").into(),
            Self::SaplingMissing => text::text(lang, "sapling_missing").into(),
            Self::SaplingGround => text::text(lang, "sapling_ground").into(),
            Self::CannotPlace => text::text(lang, "cannot_place").into(),
            Self::NoBlock => text::text(lang, "no_block").into(),
            Self::Placed { block } => {
                text::fmt(lang, "place_item", &[&text::block_name(lang, block)])
            }
            Self::SaplingPlanted => text::text(lang, "place_sapling").into(),
            Self::BedPlaced => text::text(lang, "bed_home").into(),
            Self::WallHelp => text::text(lang, "wall_help").into(),
            Self::NoWallMaterial => text::text(lang, "no_wall_material").into(),
            Self::WallExists => text::text(lang, "wall_exists").into(),
            Self::WallPlaced { wall } => {
                text::fmt(lang, "wall_bg", &[&text::wall_name(lang, wall)])
            }
        }
    }
}

/// 拾取结算：供宿主按物品身份播放音效并生成本地化提示。
#[derive(Debug, Clone, PartialEq)]
pub struct PickupResult {
    pub items: Vec<(ItemId, u32)>,
    pub heart_heal: Option<f32>,
    pub star_mana: Option<f32>,
}

impl PickupResult {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.heart_heal.is_none() && self.star_mana.is_none()
    }

    pub fn picked_up(&self, id: ItemId) -> bool {
        self.items.iter().any(|(got, n)| *got == id && *n > 0)
    }

    pub fn message(&self, lang: GameLang) -> String {
        if self.is_empty() {
            return text::text(lang, "bag_full").into();
        }
        let mut parts = Vec::new();
        if let Some(heal) = self.heart_heal {
            parts.push(text::fmt(lang, "pickup_heart", &[&format!("{heal:.0}")]));
        }
        if let Some(mana) = self.star_mana {
            parts.push(text::fmt(lang, "pickup_star", &[&format!("{mana:.0}")]));
        }
        for (item, count) in &self.items {
            parts.push(format!("{}×{}", text::item_name(lang, *item), count));
        }
        text::fmt(lang, "pickup", &[&parts.join(" ")])
    }
}

/// 饮用/食用结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EatOutcome {
    NotEdible,
    NotManaPotion,
    MissingItem(ItemId),
    HpFull,
    MpFull,
    PotionCd(u32),
    DrankHp { item: ItemId, heal: u16 },
    DrankMp { item: ItemId, mana: u16 },
}

impl EatOutcome {
    pub fn consumed(self) -> bool {
        matches!(self, Self::DrankHp { .. } | Self::DrankMp { .. })
    }

    pub fn message(self, lang: GameLang) -> String {
        match self {
            Self::NotEdible => text::text(lang, "not_edible").into(),
            Self::NotManaPotion => text::text(lang, "not_mana_potion").into(),
            Self::MissingItem(id) => {
                text::fmt(lang, "missing_item", &[&text::item_name(lang, id)])
            }
            Self::HpFull => text::text(lang, "hp_full").into(),
            Self::MpFull => text::text(lang, "mp_full").into(),
            Self::PotionCd(secs) => text::fmt(lang, "potion_cd", &[&secs.to_string()]),
            Self::DrankHp { item, heal } => text::fmt(
                lang,
                "drink_hp",
                &[&text::item_name(lang, item), &heal.to_string()],
            ),
            Self::DrankMp { item, mana } => text::fmt(
                lang,
                "drink_mp",
                &[&text::item_name(lang, item), &mana.to_string()],
            ),
        }
    }
}

impl Player {
    pub fn new(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            on_ground: false,
            inv: Inventory::default(),
            appearance: sprite::PlayerAppearance::default(),
            hp: PLAYER_MAX_HP,
            max_hp: PLAYER_MAX_HP,
            mp: PLAYER_MAX_MP,
            max_mp: PLAYER_MAX_MP,
            iframes: 0.0,
            pending_respawn: false,
            facing: 1.0,
            walk_phase: 0.0,
            swing_cd: 0.0,
            fall_start_y: None,
            mana_regen_cd: 0.0,
            potion_cd: 0.0,
            home_spawn: None,
            grapple: None,
            extra_jumps: 0,
            just_landed: false,
            drop_through_t: 0.0,
            jump_cut_armed: false,
            lang: GameLang::default(),
        }
    }

    /// 同步当前界面语言到玩家与背包提示。
    pub fn set_language(&mut self, lang: GameLang) {
        self.lang = lang;
        self.inv.set_language(lang);
    }

    pub fn hurt(&mut self, dmg: f32) {
        self.hurt_hit(DamageHit::environmental(dmg));
    }

    pub fn hurt_hit(&mut self, hit: DamageHit) {
        if self.iframes > 0.0 || hit.amount <= 0.0 {
            return;
        }
        let treated = resolve_damage(hit, self.resist());
        if treated <= 0.0 {
            return;
        }
        // 原版 `Main.CalculateDamagePlayersTake` Classic：`Damage - Defense * 0.5`，最低 1。
        let mitigated = (treated - self.defense() * 0.5).max(1.0);
        self.hp = (self.hp - mitigated).max(0.0);
        self.iframes = 0.7;
        if self.hp <= 0.0 {
            // 原版垃圾槽在角色死亡时清空。
            self.inv.trash = None;
            self.pending_respawn = true;
        }
    }

    pub fn resist(&self) -> ResistProfile {
        ResistProfile::neutral()
    }

    /// 已穿戴护甲的防御合计（原版 `Player.statDefense` 装备部分）。
    pub fn defense(&self) -> f32 {
        self.inv.armor_defense()
    }

    pub fn try_spend_mana(&mut self, cost: f32) -> bool {
        if cost <= 0.0 {
            return true;
        }
        if self.mp + 0.01 < cost {
            return false;
        }
        self.mp = (self.mp - cost).max(0.0);
        self.mana_regen_cd = 0.55;
        true
    }

    pub fn refill_vitals(&mut self) {
        self.hp = self.max_hp;
        self.mp = self.max_mp;
    }

    pub fn on_ladder(&self, world: &World) -> bool {
        let (px, py, pw, ph) = self.hitbox();
        let cx = px + pw * 0.5;
        let cy = py + ph * 0.5;
        let tx = world.wrap_tx((cx / TILE).floor() as i32);
        let ty = (cy / TILE).floor() as i32;
        for dy in -1..=1 {
            for dx in -1..=1 {
                if world.get(tx + dx, ty + dy).is_ladder() {
                    return true;
                }
            }
        }
        false
    }

    pub fn respawn_at(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y;
        self.vx = 0.0;
        self.vy = 0.0;
        self.fall_start_y = None;
        self.grapple = None;
        self.inv.trash = None;
        self.refill_vitals();
        self.iframes = 1.5;
        self.pending_respawn = false;
    }

    pub fn mine_damage(&self) -> u16 {
        let item = self.selected_item();
        item.mine_power()
            .or_else(|| item.hammer_power())
            .unwrap_or(HAND_DAMAGE)
    }

    pub fn can_swing(&self) -> bool {
        self.swing_cd <= 0.0
    }

    pub fn mark_swing(&mut self) {
        self.swing_cd = SWING_INTERVAL;
    }

    pub fn mark_swing_for(&mut self, interval: f32) {
        self.swing_cd = interval.max(0.08);
    }

    /// 挥击余辉强度：刚挥击时 ≈1，冷却结束 →0。
    pub fn swing_flash(&self) -> f32 {
        (self.swing_cd / SWING_INTERVAL).clamp(0.0, 1.0)
    }

    /// 当前手持物；空快捷栏格视为空手（`ItemId(0)`）。
    pub fn selected_item(&self) -> ItemId {
        self.inv.selected_item().unwrap_or(ItemId(0))
    }

    pub fn select_hotbar(&mut self, i: usize) {
        self.inv.select_hotbar(i);
    }

    pub fn select_item(&mut self, id: ItemId) {
        let _ = self.inv.select_first(id);
    }

    pub fn hitbox(&self) -> (f32, f32, f32, f32) {
        (self.x, self.y, HIT_W, HIT_H)
    }

    pub fn update(&mut self, world: &World, input: &Input, dt: f32) {
        movement::tick(self, world, input, dt);

        if self.on_ground && self.vx.abs() > 1.0 {
            self.walk_phase += self.vx.abs() * dt * 0.12;
        } else if !self.on_ground {
            self.walk_phase = 0.0;
        }
        if self.swing_cd > 0.0 {
            self.swing_cd -= dt;
        }
        if self.iframes > 0.0 {
            self.iframes -= dt;
        }
        if self.mana_regen_cd > 0.0 {
            self.mana_regen_cd -= dt;
        }
        if self.potion_cd > 0.0 {
            self.potion_cd -= dt;
        } else if self.mp < self.max_mp {
            self.mp = (self.mp + MANA_REGEN * dt).min(self.max_mp);
        }
    }

    pub(crate) fn move_axis(&mut self, world: &World, dx: f32, dy: f32) {
        let prev_x = self.x;
        let prev_y = self.y;
        self.x += dx;
        self.y += dy;
        if dx != 0.0 {
            // 有限边界：钳在地图内，不再回环。
            self.x = self.x.clamp(0.0, world.pixel_w() - HIT_W);
        }
        if dy != 0.0 {
            // 水平步进不清落地标志；竖直步进时重算
            self.on_ground = false;
        }

        let min_tx = (self.x / TILE).floor() as i32;
        let max_tx = ((self.x + HIT_W) / TILE).floor() as i32;
        let min_ty = (self.y / TILE).floor() as i32;
        let max_ty = ((self.y + HIT_H) / TILE).floor() as i32;

        for ty in min_ty..=max_ty {
            if ty < 0 || ty >= world.height() {
                continue;
            }
            for tx in min_tx..=max_tx {
                let block = world.get(tx, ty);
                if !Self::collides_motion(block, dx, dy, self.drop_through_t > 0.0) {
                    continue;
                }
                let bx = world.wrap_tx(tx) as f32 * TILE;
                let by = ty as f32 * TILE;
                let (slope, half) = world.shape(tx, ty);
                let shaped = half || slope != tr_types::SlopeKind::None;

                if dx != 0.0 {
                    if block.is_platform() {
                        continue;
                    }
                    // 斜坡 / 半砖：水平用采样点判断，避免整格 AABB 卡住。
                    if shaped {
                        let samples = [
                            (self.x + 1.0, self.y + HIT_H * 0.35),
                            (self.x + HIT_W - 1.0, self.y + HIT_H * 0.35),
                            (self.x + HIT_W * 0.5, self.y + HIT_H * 0.7),
                        ];
                        let hit = samples
                            .iter()
                            .any(|&(px, py)| world.tile_solid_at(tx, ty, px, py));
                        if !hit {
                            continue;
                        }
                    } else if !aabb_overlap(self.x, self.y, HIT_W, HIT_H, bx, by, TILE, TILE) {
                        continue;
                    }
                    let step_y = by - HIT_H;
                    let lift = self.y - step_y;
                    if !shaped && lift > 0.0 && lift <= TILE + 0.05 {
                        let old_y = self.y;
                        self.y = step_y;
                        if !Self::hitbox_blocked(world, self.x, self.y) {
                            self.on_ground = true;
                            continue;
                        }
                        self.y = old_y;
                    }
                    if dx > 0.0 {
                        self.x = (bx - HIT_W).clamp(0.0, world.pixel_w() - HIT_W);
                        self.vx = 0.0;
                    } else {
                        self.x = (bx + TILE).clamp(0.0, world.pixel_w() - HIT_W);
                        self.vx = 0.0;
                    }
                }

                if dy > 0.0 {
                    let prev_foot = prev_y + HIT_H;
                    let foot_x = self.x + HIT_W * 0.5;
                    let floor = if block.is_platform() {
                        Some(by)
                    } else {
                        world.tile_floor_y(tx, ty, foot_x)
                    };
                    let Some(floor_y) = floor else {
                        continue;
                    };
                    if block.is_platform() {
                        if self.drop_through_t > 0.0 || prev_foot > floor_y + 0.05 {
                            continue;
                        }
                    } else if prev_foot > floor_y + 0.05 {
                        continue;
                    }
                    // 脚须大致落在该格水平范围内。
                    if foot_x < bx - 1.0 || foot_x > bx + TILE + 1.0 {
                        continue;
                    }
                    self.y = floor_y - HIT_H;
                    self.vy = 0.0;
                    self.on_ground = true;
                } else if dy < 0.0 {
                    if block.is_platform() {
                        continue;
                    }
                    if shaped {
                        let head = (self.x + HIT_W * 0.5, self.y + 1.0);
                        if !world.tile_solid_at(tx, ty, head.0, head.1) {
                            continue;
                        }
                    } else if !aabb_overlap(self.x, self.y, HIT_W, HIT_H, bx, by, TILE, TILE) {
                        continue;
                    }
                    let prev_head = prev_y;
                    let block_bottom = by + TILE;
                    if prev_head < block_bottom - 0.05 {
                        continue;
                    }
                    self.y = by + TILE;
                    self.vy = 0.0;
                }
            }
        }

        // 水平步进后若仍嵌在实心里，推回（竖直步已处理落地）。
        if dx != 0.0 && Self::hitbox_blocked(world, self.x, self.y) {
            self.x = prev_x;
            self.vx = 0.0;
        }

        self.y = self.y.clamp(0.0, world.height() as f32 * TILE - HIT_H);
    }

    /// 身体重叠检测：平台不挡身体（只挡自上而下的脚，见 `move_axis`）。
    fn hitbox_blocked(world: &World, x: f32, y: f32) -> bool {
        let min_tx = (x / TILE).floor() as i32;
        let max_tx = ((x + HIT_W) / TILE).floor() as i32;
        let min_ty = (y / TILE).floor() as i32;
        let max_ty = ((y + HIT_H) / TILE).floor() as i32;
        let samples = [
            (x + 2.0, y + HIT_H * 0.25),
            (x + HIT_W - 2.0, y + HIT_H * 0.25),
            (x + HIT_W * 0.5, y + HIT_H * 0.55),
            (x + HIT_W * 0.5, y + HIT_H * 0.85),
        ];
        for ty in min_ty..=max_ty {
            if ty < 0 || ty >= world.height() {
                continue;
            }
            for tx in min_tx..=max_tx {
                let block = world.get(tx, ty);
                if !block.blocks_motion() || block.is_platform() {
                    continue;
                }
                let (slope, half) = world.shape(tx, ty);
                if half || slope != tr_types::SlopeKind::None {
                    if samples
                        .iter()
                        .any(|&(px, py)| world.tile_solid_at(tx, ty, px, py))
                    {
                        return true;
                    }
                    continue;
                }
                let bx = world.wrap_tx(tx) as f32 * TILE;
                let by = ty as f32 * TILE;
                if aabb_overlap(x, y, HIT_W, HIT_H, bx, by, TILE, TILE) {
                    return true;
                }
            }
        }
        false
    }

    /// 本步是否与该方块发生运动阻挡（平台仅下落且非下穿时）。
    fn collides_motion(block: BlockId, dx: f32, dy: f32, dropping: bool) -> bool {
        if !block.blocks_motion() {
            return false;
        }
        if block.is_platform() {
            return !dropping && dx == 0.0 && dy > 0.0;
        }
        true
    }

    /// 按住挖掘：返回结构化结果，宿主据此播音效与粒子。
    pub fn dig_hold_result(&mut self, world: &mut World, tx: i32, ty: i32) -> Option<DigOutcome> {
        if self.swing_cd > 0.0 {
            return None;
        }
        if !world.in_bounds(tx, ty) {
            return None;
        }
        let id = world.get(tx, ty);
        if !id.mineable() {
            // 前景可透视且有墙 → 挖墙
            if Self::can_mine_wall_through(id) && world.get_wall(tx, ty).mineable() {
                return self.dig_wall_result(world, tx, ty);
            }
            return None;
        }
        let cx = self.x + HIT_W * 0.5;
        let cy = self.y + HIT_H * 0.5;
        let bx = world.wrap_tx(tx) as f32 * TILE + TILE * 0.5;
        let by = ty as f32 * TILE + TILE * 0.5;
        let dist = (wrap_delta_x(cx, bx).hypot(by - cy)) / TILE;
        if dist > 4.5 {
            return Some(DigOutcome::TooFar);
        }

        self.swing_cd = SWING_INTERVAL;
        if let Some(need) = id.mine_power_need() {
            let power = self.selected_item().mine_power().unwrap_or(0);
            if power < need {
                return Some(DigOutcome::NeedPick { block: id, need, power });
            }
        }
        let dmg = self.mine_damage();
        if let Some(broken) = world.apply_damage(tx, ty, dmg) {
            Self::spawn_break_drops(world, tx, ty, broken);
            // 挖掉床则清除家园点（若指向此格）
            if broken == BlockId::BED {
                if let Some((hx, hy)) = self.home_spawn {
                    let bx = world.wrap_tx(tx) as f32 * TILE + TILE * 0.5;
                    let by = ty as f32 * TILE + TILE * 0.5;
                    if (hx - bx).abs() < TILE && (hy - by).abs() < TILE {
                        self.home_spawn = None;
                    }
                }
            }
            let target = DigTarget::Block(broken);
            if broken.drop_item().is_some() {
                Some(DigOutcome::Dropped { target })
            } else {
                Some(DigOutcome::Broke { target })
            }
        } else {
            Some(DigOutcome::Progress {
                target: DigTarget::Block(id),
                left: world.hp_left(tx, ty),
                max: id.max_hp(),
            })
        }
    }

    /// 旧文本接口：保留给既有调用方。
    pub fn dig_hold(&mut self, world: &mut World, tx: i32, ty: i32) -> Option<String> {
        let lang = self.lang;
        self.dig_hold_result(world, tx, ty).map(|out| out.message(lang))
    }

    fn can_mine_wall_through(id: BlockId) -> bool {
        id == BlockId::AIR || id.is_fluid() || id.replaceable() || id.is_platform()
    }

    /// 斧类专用：砍倒目标所在的整棵树，返回结构化结果。
    pub fn chop_tree_result(&mut self, world: &mut World, tx: i32, ty: i32) -> Option<DigOutcome> {
        if self.swing_cd > 0.0 {
            return None;
        }
        if !world.in_bounds(tx, ty) {
            return None;
        }
        let wx = world.wrap_tx(tx);
        if !world.get(wx, ty).is_tree() {
            return None;
        }
        let cx = self.x + HIT_W * 0.5;
        let cy = self.y + HIT_H * 0.5;
        let bx = wx as f32 * TILE + TILE * 0.5;
        let by = ty as f32 * TILE + TILE * 0.5;
        let dist = (wrap_delta_x(cx, bx).hypot(by - cy)) / TILE;
        if dist > 4.5 {
            return Some(DigOutcome::TooFar);
        }
        self.swing_cd = SWING_INTERVAL;
        let tool = self.selected_item();
        if tool.axe_power().is_none() {
            return None;
        }

        // 命中侧枝时，把砍伐目标归到相邻的连续树干列。
        let width = world.width() as i32;
        let mut trunk_x = None;
        for cand in [wx - 1, wx, wx + 1] {
            if cand < 0 || cand >= width {
                continue;
            }
            let mut run = 0;
            let mut y = ty;
            while world.get(cand, y).is_tree() {
                run += 1;
                y -= 1;
            }
            y = ty + 1;
            while world.get(cand, y).is_tree() {
                run += 1;
                y += 1;
            }
            if run >= 2 {
                trunk_x = Some(cand);
                break;
            }
        }
        let Some(cx) = trunk_x else {
            // 孤立侧枝：只清掉这一格。
            world.set(wx, ty, BlockId::AIR);
            world.spawn_drop_at_tile(wx, ty, ItemId::WOOD, 1);
            return Some(DigOutcome::BranchDropped);
        };

        let mut top = ty;
        while top > 0 && world.get(cx, top - 1).is_tree() {
            top -= 1;
        }
        let height = world.height() as i32;
        let mut bottom = ty;
        while bottom + 1 < height && world.get(cx, bottom + 1).is_tree() {
            bottom += 1;
        }
        let mut trunk_cells = 0u16;
        for y in top..=bottom {
            if world.get(cx, y).is_tree() {
                world.set(cx, y, BlockId::AIR);
                trunk_cells += 1;
            }
        }
        for side in [cx - 1, cx + 1] {
            if side < 0 || side >= width {
                continue;
            }
            for y in top..=bottom {
                if world.get(side, y).is_tree() {
                    world.set(side, y, BlockId::AIR);
                }
            }
            tr_world::stamp_column(world, side);
        }
        tr_world::stamp_column(world, cx);
        world.spawn_drop_at_tile(cx, bottom, ItemId::WOOD, trunk_cells.max(1) as u32);
        let roll = ((cx.wrapping_mul(31) ^ bottom.wrapping_mul(17)) as u32) % 100;
        if roll < 35 {
            world.spawn_drop_at_tile(cx, bottom, ItemId::SAPLING, 1);
        }
        Some(DigOutcome::TreeFelled {
            wood: trunk_cells.max(1) as u32,
        })
    }

    /// 旧文本接口：保留给既有调用方。
    pub fn chop_tree(&mut self, world: &mut World, tx: i32, ty: i32) -> Option<String> {
        let lang = self.lang;
        self.chop_tree_result(world, tx, ty).map(|out| out.message(lang))
    }

    /// 锤类专用：拆背景墙，返回结构化结果。
    pub fn dig_wall_at_result(&mut self, world: &mut World, tx: i32, ty: i32) -> Option<DigOutcome> {
        if self.swing_cd > 0.0 {
            return None;
        }
        if !world.in_bounds(tx, ty) {
            return None;
        }
        self.dig_wall_result(world, tx, ty)
    }

    pub fn dig_wall_at(&mut self, world: &mut World, tx: i32, ty: i32) -> Option<String> {
        let lang = self.lang;
        self.dig_wall_at_result(world, tx, ty).map(|out| out.message(lang))
    }

    fn dig_wall_result(&mut self, world: &mut World, tx: i32, ty: i32) -> Option<DigOutcome> {
        let wall = world.get_wall(tx, ty);
        if !wall.mineable() {
            return None;
        }
        let cx = self.x + HIT_W * 0.5;
        let cy = self.y + HIT_H * 0.5;
        let bx = world.wrap_tx(tx) as f32 * TILE + TILE * 0.5;
        let by = ty as f32 * TILE + TILE * 0.5;
        let dist = (wrap_delta_x(cx, bx).hypot(by - cy)) / TILE;
        if dist > 4.5 {
            return Some(DigOutcome::TooFar);
        }
        self.swing_cd = SWING_INTERVAL;
        // 墙伤害略低于前景，便于徒手清洞
        let dmg = (self.mine_damage() as f32 * 1.25).ceil() as u16;
        if let Some(broken) = world.apply_wall_damage(tx, ty, dmg) {
            if let Some(item) = broken.drop_item() {
                world.spawn_drop_at_tile(tx, ty, item, 1);
            }
            Some(DigOutcome::Dropped {
                target: DigTarget::Wall(broken),
            })
        } else {
            Some(DigOutcome::Progress {
                target: DigTarget::Wall(wall),
                left: world.wall_hp_left(tx, ty),
                max: wall.max_hp(),
            })
        }
    }

    fn spawn_break_drops(world: &mut World, tx: i32, ty: i32, broken: BlockId) {
        if let Some(item) = broken.drop_item() {
            world.spawn_drop_at_tile(tx, ty, item, 1);
        }
        // 砍木有概率掉树苗
        if broken == BlockId::WOOD || broken.is_tree() {
            let roll = ((tx.wrapping_mul(31) ^ ty.wrapping_mul(17)) as u32) % 100;
            if roll < 35 {
                world.spawn_drop_at_tile(tx, ty, ItemId::SAPLING, 1);
            }
        }
    }

    /// 调试/demo：一次打满血打碎并生成掉落。
    pub fn dig_break(&mut self, world: &mut World, tx: i32, ty: i32) -> Option<String> {
        if !world.in_bounds(tx, ty) {
            return None;
        }
        let id = world.get(tx, ty);
        if !id.mineable() {
            return None;
        }
        let dmg = id.max_hp();
        if let Some(broken) = world.apply_damage(tx, ty, dmg) {
            Self::spawn_break_drops(world, tx, ty, broken);
            Some(text::block_name(self.lang, broken))
        } else {
            None
        }
    }

    /// 走近地面掉落物拾取进背包；返回结构化结算结果。
    pub fn pickup_nearby_result(&mut self, world: &mut World) -> Option<PickupResult> {
        let (px, py, pw, ph) = self.hitbox();
        let got = world.try_pickup(px, py, pw, ph);
        if got.is_empty() {
            return None;
        }
        let mut result = PickupResult {
            items: Vec::new(),
            heart_heal: None,
            star_mana: None,
        };
        for (item, n) in got {
            // 原版 `Player.PickupItem`：心/星不进背包，直接结算回复。
            // 心（type 58）`Heal(20)`；星（type 184）`statMana += 100` 后封顶。
            match item {
                ItemId::HEART => {
                    let before = self.hp;
                    self.hp = (self.hp + 20.0 * n as f32).min(self.max_hp);
                    result.heart_heal = Some(self.hp - before);
                    continue;
                }
                ItemId::STAR => {
                    let before = self.mp;
                    self.mp = (self.mp + 100.0 * n as f32).min(self.max_mp);
                    result.star_mana = Some(self.mp - before);
                    continue;
                }
                _ => {}
            }
            let left = self.inv.add(item, n);
            let took = n.saturating_sub(left);
            if took > 0 {
                result.items.push((item, took));
            }
            if left > 0 {
                world.spawn_drop_at_tile(
                    world.wrap_tx(((self.x + HIT_W * 0.5) / TILE).floor() as i32),
                    ((self.y + HIT_H * 0.5) / TILE).floor() as i32,
                    item,
                    left,
                );
            }
        }
        Some(result)
    }

    pub fn pickup_nearby(&mut self, world: &mut World) -> Option<String> {
        let lang = self.lang;
        self.pickup_nearby_result(world).map(|r| r.message(lang))
    }

    pub fn try_place_result(&mut self, world: &mut World, tx: i32, ty: i32) -> Option<PlaceOutcome> {
        if !world.in_bounds(tx, ty) || world.get(tx, ty).solid() {
            return None;
        }
        let target = world.get(tx, ty);
        if !(target == BlockId::AIR || target.is_fluid() || target.replaceable()) {
            return None;
        }
        let cx = self.x + HIT_W * 0.5;
        let cy = self.y + HIT_H * 0.5;
        let bx = world.wrap_tx(tx) as f32 * TILE;
        let by = ty as f32 * TILE;
        if (wrap_delta_x(cx, bx + TILE * 0.5).hypot(by + TILE * 0.5 - cy)) / TILE > 4.5 {
            return Some(PlaceOutcome::TooFar);
        }
        if aabb_overlap(self.x, self.y, HIT_W, HIT_H, bx, by, TILE, TILE) {
            // 树苗不挡人，仍可种脚下旁格；仅实心放置挡自己
            let item = self.selected_item();
            if item.as_block().map(|b| b.blocks_motion()).unwrap_or(true) {
                return Some(PlaceOutcome::StumpSelf);
            }
        }

        let item = self.selected_item();
        if item.as_block() == Some(BlockId::SAPLING) {
            if self.inv.get(ItemId::SAPLING) == 0 {
                return Some(PlaceOutcome::SaplingMissing);
            }
            if !world.can_plant_sapling(tx, ty) {
                return Some(PlaceOutcome::SaplingGround);
            }
            let _ = self.inv.try_take(ItemId::SAPLING, 1);
            world.plant_sapling(tx, ty);
            return Some(PlaceOutcome::SaplingPlanted);
        }

        let Some(block) = item.as_block() else {
            return Some(PlaceOutcome::CannotPlace);
        };
        if self.inv.get(item) == 0 {
            return Some(PlaceOutcome::NoBlock);
        }
        let _ = self.inv.try_take(item, 1);
        world.set(tx, ty, block);
        if block == BlockId::BED {
            let bx = world.wrap_tx(tx) as f32 * TILE + TILE * 0.5;
            let by = ty as f32 * TILE;
            self.home_spawn = Some((bx, by - HIT_H));
            return Some(PlaceOutcome::BedPlaced);
        }
        Some(PlaceOutcome::Placed { block })
    }

    pub fn try_place(&mut self, world: &mut World, tx: i32, ty: i32) -> Option<String> {
        let lang = self.lang;
        self.try_place_result(world, tx, ty).map(|out| out.message(lang))
    }

    /// 右键铺背景墙（泥土/石头/木材，或专用墙物品）。
    pub fn try_place_wall_result(
        &mut self,
        world: &mut World,
        tx: i32,
        ty: i32,
    ) -> Option<PlaceOutcome> {
        if !world.in_bounds(tx, ty) {
            return None;
        }
        let item = self.selected_item();
        let Some(wall) = item.as_wall() else {
            return Some(PlaceOutcome::WallHelp);
        };
        if self.inv.get(item) == 0 {
            return Some(PlaceOutcome::NoWallMaterial);
        }
        let cx = self.x + HIT_W * 0.5;
        let cy = self.y + HIT_H * 0.5;
        let bx = world.wrap_tx(tx) as f32 * TILE + TILE * 0.5;
        let by = ty as f32 * TILE + TILE * 0.5;
        if (wrap_delta_x(cx, bx).hypot(by - cy)) / TILE > 4.5 {
            return Some(PlaceOutcome::TooFar);
        }
        if world.get_wall(tx, ty) == wall {
            return Some(PlaceOutcome::WallExists);
        }
        let _ = self.inv.try_take(item, 1);
        world.set_wall(tx, ty, wall);
        Some(PlaceOutcome::WallPlaced { wall })
    }

    pub fn try_place_wall(&mut self, world: &mut World, tx: i32, ty: i32) -> Option<String> {
        let lang = self.lang;
        self.try_place_wall_result(world, tx, ty).map(|out| out.message(lang))
    }

    /// F：食用当前选中食物。
    pub fn try_eat_result(&mut self) -> Option<EatOutcome> {
        let item = self.selected_item();
        let Some(heal) = item.heal_amount() else {
            return Some(EatOutcome::NotEdible);
        };
        if self.inv.get(item) == 0 {
            return Some(EatOutcome::MissingItem(item));
        }
        if self.hp >= self.max_hp - 0.5 {
            return Some(EatOutcome::HpFull);
        }
        if self.potion_cd > 0.0 {
            return Some(EatOutcome::PotionCd(self.potion_cd.ceil() as u32));
        }
        let _ = self.inv.try_take(item, 1);
        self.hp = (self.hp + heal).min(self.max_hp);
        self.potion_cd = 60.0;
        Some(EatOutcome::DrankHp {
            item,
            heal: heal.round() as u16,
        })
    }

    pub fn try_eat(&mut self) -> Option<String> {
        let lang = self.lang;
        self.try_eat_result().map(|out| out.message(lang))
    }

    /// 饮用当前选中的魔力药水。
    pub fn try_drink_mana_result(&mut self) -> Option<EatOutcome> {
        let item = self.selected_item();
        let Some(mana) = item.mana_amount() else {
            return Some(EatOutcome::NotManaPotion);
        };
        if self.inv.get(item) == 0 {
            return Some(EatOutcome::MissingItem(item));
        }
        if self.mp >= self.max_mp - 0.5 {
            return Some(EatOutcome::MpFull);
        }
        if self.potion_cd > 0.0 {
            return Some(EatOutcome::PotionCd(self.potion_cd.ceil() as u32));
        }
        let _ = self.inv.try_take(item, 1);
        self.mp = (self.mp + mana).min(self.max_mp);
        self.potion_cd = 60.0;
        Some(EatOutcome::DrankMp {
            item,
            mana: mana.round() as u16,
        })
    }

    pub fn try_drink_mana(&mut self) -> Option<String> {
        let lang = self.lang;
        self.try_drink_mana_result().map(|out| out.message(lang))
    }

    /// 快速治疗：扫描热键栏与背包中带回复量的物品。
    pub fn quick_heal(&mut self) -> String {
        let lang = self.lang;
        if self.hp >= self.max_hp - 0.5 {
            return text::text(lang, "hp_full").into();
        }
        if self.potion_cd > 0.0 {
            let secs = format!("{:.0}", self.potion_cd.ceil());
            return text::fmt(lang, "potion_cd", &[&secs]);
        }
        let Some(item) = self.inv.first_heal_item() else {
            return text::text(lang, "no_heal_item").into();
        };
        let heal = item.heal_amount().unwrap_or(0.0);
        if !self.inv.try_take(item, 1) {
            return text::text(lang, "no_heal_item").into();
        }
        self.hp = (self.hp + heal).min(self.max_hp);
        self.potion_cd = 60.0;
        let heal = format!("{heal:.0}");
        text::fmt(lang, "quick_heal", &[&text::item_name(lang, item), &heal])
    }

    /// 快速魔力：扫描热键栏与背包中的魔力药水。
    pub fn quick_mana(&mut self) -> String {
        let lang = self.lang;
        if self.mp >= self.max_mp - 0.5 {
            return text::text(lang, "mp_full").into();
        }
        if self.potion_cd > 0.0 {
            let secs = format!("{:.0}", self.potion_cd.ceil());
            return text::fmt(lang, "potion_cd", &[&secs]);
        }
        let Some(item) = self.inv.first_mana_item() else {
            return text::text(lang, "no_mana_potion").into();
        };
        let mana = item.mana_amount().unwrap_or(0.0);
        if !self.inv.try_take(item, 1) {
            return text::text(lang, "no_mana_potion").into();
        }
        self.mp = (self.mp + mana).min(self.max_mp);
        self.potion_cd = 60.0;
        let mana = format!("{mana:.0}");
        text::fmt(lang, "quick_mana", &[&text::item_name(lang, item), &mana])
    }

    /// 快速增益：当前内容无增益瓶时提示。
    pub fn quick_buff(&mut self) -> String {
        text::text(self.lang, "no_buff_item").into()
    }

    /// 尝试制作：`recipe_idx` 为配方表下标，保留旧文本返回。
    pub fn try_craft(&mut self, world: &World, recipe_idx: usize) -> Option<String> {
        self.try_craft_attempt(world, recipe_idx).message()
    }

    /// 尝试制作：返回结构化结果，调用方不依赖文案前缀判断成败。
    pub fn try_craft_attempt(&mut self, world: &World, recipe_idx: usize) -> CraftAttempt {
        let lang = self.lang;
        let Some(recipe) = recipes().get(recipe_idx) else {
            return CraftAttempt::Missing;
        };
        let recipe_name = if lang == GameLang::ZhHans {
            recipe.label.clone()
        } else {
            text::item_name(lang, recipe.output)
        };
        let (px, py, pw, ph) = self.hitbox();
        let at_wb = world.near_workbench(px, py, pw, ph);
        match recipe.station {
            CraftStation::Hand => {}
            CraftStation::Workbench if !at_wb => {
                return CraftAttempt::Failed(text::text(lang, "need_workbench").into());
            }
            CraftStation::Workbench => {}
            CraftStation::Furnace if !world.near_furnace(px, py, pw, ph) => {
                return CraftAttempt::Failed(text::text(lang, "need_furnace").into());
            }
            CraftStation::Furnace => {}
            CraftStation::Anvil if !world.near_anvil(px, py, pw, ph) => {
                return CraftAttempt::Failed(text::text(lang, "need_anvil").into());
            }
            CraftStation::Anvil => {}
        }
        if !self.inv.can_pay(&recipe.inputs) {
            return CraftAttempt::Failed(text::fmt(lang, "missing_materials_item", &[&recipe_name]));
        }
        if !self.inv.pay(&recipe.inputs) {
            return CraftAttempt::Failed(text::text(lang, "missing_materials").into());
        }
        self.inv.add(recipe.output, recipe.output_count);
        CraftAttempt::Crafted(text::fmt(lang, "crafted", &[&recipe_name]))
    }

    pub fn craft_station_now(&self, world: &World) -> CraftStation {
        let stations = self.craft_stations_now(world);
        // 保留旧单站 API 的优先级：熔炉 > 铁砧 > 工作台 > 徒手。
        for want in [CraftStation::Furnace, CraftStation::Anvil, CraftStation::Workbench] {
            if stations.contains(&want) {
                return want;
            }
        }
        CraftStation::Hand
    }

    /// 当前位置可用的全部制作站（含徒手），对应原版多站配方合并显示。
    pub fn craft_stations_now(&self, world: &World) -> Vec<CraftStation> {
        let (px, py, pw, ph) = self.hitbox();
        let mut stations = vec![CraftStation::Hand];
        if world.near_furnace(px, py, pw, ph) {
            stations.push(CraftStation::Furnace);
        }
        if world.near_anvil(px, py, pw, ph) {
            stations.push(CraftStation::Anvil);
        }
        if world.near_workbench(px, py, pw, ph) {
            stations.push(CraftStation::Workbench);
        }
        stations
    }
}

fn aabb_overlap(ax: f32, ay: f32, aw: f32, ah: f32, bx: f32, by: f32, bw: f32, bh: f32) -> bool {
    ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn potions_restore_vanilla_amounts_and_share_sickness_cooldown() {
        tr_content::register_play_content();
        let mut p = Player::new(0.0, 0.0);
        p.inv.add(ItemId::LESSER_HEALING_POTION, 2);
        p.inv.add(ItemId::LESSER_MANA_POTION, 1);
        p.hp = 10.0;
        p.select_item(ItemId::LESSER_HEALING_POTION);
        let msg = p.try_eat().unwrap();
        assert!(msg.contains("+50 HP"), "{msg}");
        assert_eq!(p.hp, 60.0);
        assert_eq!(p.inv.get(ItemId::LESSER_HEALING_POTION), 1);
        assert_eq!(p.potion_cd, 60.0);

        // 药水疾病期间不能连续饮用，也不扣物品。
        p.hp = 10.0;
        assert!(p.try_eat().unwrap().contains("药水冷却中"));
        assert_eq!(p.hp, 10.0);
        assert_eq!(p.inv.get(ItemId::LESSER_HEALING_POTION), 1);

        // 冷却结束后可喝魔力药水，回复 50 MP。
        p.potion_cd = 0.0;
        p.mp = 10.0;
        p.select_item(ItemId::LESSER_MANA_POTION);
        assert!(p.try_drink_mana().unwrap().contains("+50 MP"));
        assert_eq!(p.mp, 60.0);
        assert_eq!(p.inv.get(ItemId::LESSER_MANA_POTION), 0);
        assert_eq!(p.potion_cd, 60.0);
    }

    #[test]
    fn copper_armor_uses_three_slots_and_vanilla_defense_formula() {
        tr_content::register_play_content();
        let mut p = Player::new(0.0, 0.0);
        p.inv.add(ItemId::COPPER_HELMET, 1);
        p.inv.add(ItemId::COPPER_CHAINMAIL, 1);
        p.inv.add(ItemId::COPPER_GREAVES, 1);
        assert!(p.inv.equip_armor(ItemId::COPPER_HELMET).unwrap().contains("铜头盔"));
        assert!(p.inv.equip_armor(ItemId::COPPER_CHAINMAIL).unwrap().contains("铜链甲"));
        assert!(p.inv.equip_armor(ItemId::COPPER_GREAVES).unwrap().contains("铜护胫"));
        assert_eq!(p.inv.armor[0].as_ref().map(|s| s.id), Some(ItemId::COPPER_HELMET));
        assert_eq!(p.inv.armor[1].as_ref().map(|s| s.id), Some(ItemId::COPPER_CHAINMAIL));
        assert_eq!(p.inv.armor[2].as_ref().map(|s| s.id), Some(ItemId::COPPER_GREAVES));
        assert_eq!(p.defense(), 4.0);

        // 原版 Classic：10 - 4*0.5 = 8。
        p.hp = 100.0;
        p.iframes = 0.0;
        p.hurt(10.0);
        assert_eq!(p.hp, 92.0);
        // 最低伤害 1：2 - 4*0.5 截到 1。
        p.hp = 100.0;
        p.iframes = 0.0;
        p.hurt(2.0);
        assert_eq!(p.hp, 99.0);

        // 存档往返：三槽独立保存；旧单件格式按部位落槽。
        let saved = p.inv.encode_armor();
        let mut inv = crate::player::Inventory::default();
        inv.load_armor(&saved);
        assert_eq!(inv.armor[0].as_ref().map(|s| s.id), Some(ItemId::COPPER_HELMET));
        assert_eq!(inv.armor[1].as_ref().map(|s| s.id), Some(ItemId::COPPER_CHAINMAIL));
        assert_eq!(inv.armor[2].as_ref().map(|s| s.id), Some(ItemId::COPPER_GREAVES));
        let mut legacy = crate::player::Inventory::default();
        legacy.load_armor("80:1");
        assert_eq!(legacy.armor[0], None);
        assert_eq!(legacy.armor[1].as_ref().map(|s| s.id), Some(ItemId::COPPER_CHAINMAIL));
        assert_eq!(legacy.armor[2], None);
    }

    #[test]
    fn hearts_and_stars_heal_on_pickup_instead_of_entering_inventory() {
        tr_content::register_play_content();
        let mut world = World::generate(7);
        let (sx, sy) = world.spawn_pos();
        let mut p = Player::new(sx, sy);
        let tx = world.wrap_tx(((sx + HIT_W * 0.5) / TILE).floor() as i32);
        let ty = ((sy + HIT_H * 0.5) / TILE).floor() as i32;
        p.hp = 50.0;
        p.mp = 20.0;
        world.spawn_drop_at_tile(tx, ty, ItemId::HEART, 2);
        world.spawn_drop_at_tile(tx, ty, ItemId::STAR, 1);
        world.spawn_drop_at_tile(tx, ty, ItemId::GEL, 3);
        let msg = p.pickup_nearby(&mut world).expect("附近掉落应被拾取");
        assert_eq!(p.hp, 90.0, "2 颗心各回复 20：{msg}");
        assert_eq!(p.mp, 100.0, "星星 +100 后封顶 100：{msg}");
        assert_eq!(p.inv.get(ItemId::HEART), 0, "心不得进入背包");
        assert_eq!(p.inv.get(ItemId::STAR), 0, "星不得进入背包");
        assert_eq!(p.inv.get(ItemId::GEL), 3, "普通物品仍进背包");
        assert!(world.drops.is_empty());
        assert!(msg.contains("心 +40 生命") && msg.contains("星星 +80 魔力"), "{msg}");

        // 满血满魔仍可拾取但不溢出上限。
        world.spawn_drop_at_tile(tx, ty, ItemId::HEART, 1);
        world.spawn_drop_at_tile(tx, ty, ItemId::STAR, 1);
        let _ = p.pickup_nearby(&mut world);
        assert_eq!(p.hp, 100.0);
        assert_eq!(p.mp, 100.0);
        assert_eq!(p.inv.get(ItemId::HEART), 0);
        assert_eq!(p.inv.get(ItemId::STAR), 0);
    }

    #[test]
    fn picked_up_copper_auto_carries_into_silver_per_do_coins() {
        tr_content::register_play_content();
        let mut world = World::generate(7);
        let (sx, sy) = world.spawn_pos();
        let mut p = Player::new(sx, sy);
        let tx = world.wrap_tx(((sx + HIT_W * 0.5) / TILE).floor() as i32);
        let ty = ((sy + HIT_H * 0.5) / TILE).floor() as i32;
        world.spawn_drop_at_tile(tx, ty, ItemId::COPPER_COIN, 150);
        let msg = p.pickup_nearby(&mut world).expect("附近硬币应被拾取");
        assert!(msg.contains("铜币×150"), "{msg}");
        assert_eq!(p.inv.get(ItemId::SILVER_COIN), 1);
        assert_eq!(p.inv.get(ItemId::COPPER_COIN), 50);
        assert_eq!(crate::shop::coins_total(&p.inv), 150);
        assert!(world.drops.is_empty());
    }

    #[test]
    fn equip_and_unequip_results_do_not_depend_on_toast_language() {
        tr_content::register_play_content();
        let mut inv = Inventory::default();
        // 失败原因由枚举决定，文案只是结果的本地化投影。
        assert_eq!(
            inv.equip_armor_result(ItemId::TORCH),
            EquipResult::NotArmor
        );
        assert_eq!(
            inv.equip_armor_result(ItemId::COPPER_HELMET),
            EquipResult::MissingItem(ItemId::COPPER_HELMET)
        );
        assert_eq!(
            inv.equip_accessory_result(ItemId::TORCH),
            EquipResult::NotAccessory
        );
        inv.add(ItemId::COPPER_HELMET, 1);
        assert_eq!(
            inv.equip_armor_result(ItemId::COPPER_HELMET),
            EquipResult::Equipped(ItemId::COPPER_HELMET)
        );
        assert_eq!(inv.armor[0].as_ref().map(|s| s.id), Some(ItemId::COPPER_HELMET));
        assert!(inv.hotbar.iter().chain(inv.bag.iter()).flatten().all(|s| s.id != ItemId::COPPER_HELMET));
        assert_eq!(
            inv.equip_armor_result(ItemId::COPPER_HELMET),
            EquipResult::MissingItem(ItemId::COPPER_HELMET)
        );
        for lang in [GameLang::ZhHans, GameLang::EnUs, GameLang::DeDe] {
            inv.set_language(lang);
            let msg = EquipResult::MissingItem(ItemId::COPPER_HELMET).message(lang);
            assert!(msg.contains(&text::item_name(lang, ItemId::COPPER_HELMET)), "{msg}");
            assert!(!msg.contains("没有") || lang == GameLang::ZhHans, "{msg}");
        }
        inv.set_language(GameLang::EnUs);
        let result = inv.unequip_armor_result(0).unwrap();
        assert_eq!(result, UnequipResult::ArmorUnequipped(ItemId::COPPER_HELMET));
        assert_eq!(inv.get(ItemId::COPPER_HELMET), 1);
        assert_eq!(inv.unequip_armor_result(0), None);
        assert_eq!(
            result.message(GameLang::EnUs),
            text::text(GameLang::EnUs, "unequip_armor")
        );
    }

    #[test]
    fn structured_place_eat_and_dig_outcomes_message_in_all_languages() {
        tr_content::register_play_content();
        assert!(PlaceOutcome::Placed { block: BlockId::WORKBENCH }.is_success());
        assert!(PlaceOutcome::WallPlaced { wall: WallId::WOOD }.is_success());
        assert!(!PlaceOutcome::TooFar.is_success());
        assert!(!PlaceOutcome::WallHelp.is_success());
        for lang in [GameLang::ZhHans, GameLang::EnUs, GameLang::DeDe] {
            let placed = PlaceOutcome::Placed { block: BlockId::WORKBENCH }.message(lang);
            assert!(
                placed.contains(&text::block_name(lang, BlockId::WORKBENCH)),
                "{placed}"
            );
            let eq = EatOutcome::DrankHp { item: ItemId::LESSER_HEALING_POTION, heal: 50 };
            assert!(eq.consumed());
            assert!(eq.message(lang).contains("50"), "{}", eq.message(lang));
            assert!(!EatOutcome::HpFull.consumed());
            let dig = DigOutcome::Dropped { target: DigTarget::Block(BlockId::DIRT) };
            assert!(dig.message(lang).contains(&text::block_name(lang, BlockId::DIRT)));
            assert_eq!(
                DigOutcome::TooFar.message(lang),
                text::text(lang, "too_far")
            );
        }
        // 语言不影响枚举判定：英文环境下把药水喝满仍是同一结果类型。
        let mut p = Player::new(0.0, 0.0);
        p.inv.set_language(GameLang::EnUs);
        p.inv.add(ItemId::LESSER_HEALING_POTION, 2);
        p.select_item(ItemId::LESSER_HEALING_POTION);
        p.hp = 10.0;
        let outcome = p.try_eat_result().unwrap();
        assert!(matches!(outcome, EatOutcome::DrankHp { .. }));
        assert!(outcome.consumed());
        assert_eq!(p.hp, 60.0);
        p.hp = p.max_hp;
        assert_eq!(p.try_eat_result(), Some(EatOutcome::HpFull));
    }

    #[test]
    fn trash_slot_is_cleared_on_death_and_respawn() {
        let mut p = Player::new(0.0, 0.0);
        p.inv.trash = Some(ItemStack::new(ItemId::COPPER_PICK, 1));
        p.hurt(10_000.0);
        assert!(p.inv.trash.is_none(), "死亡时应清空原版运行期丢弃槽");
        p.respawn_at(1.0, 2.0);
        assert!(p.inv.trash.is_none());
    }
}
