//! 视口光照图：天空柱 + 人造光源 BFS，RGB 通道各自传播（彩色光照）。

use std::collections::VecDeque;
use tr_content::queries::BlockQueries;
use tr_types::BlockId;

use crate::world::World;

/// 单格光照采样：乘到材质色上（`shade`）。
#[derive(Debug, Clone, Copy)]
pub struct LightSample {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl LightSample {
    pub fn intensity(self) -> f32 {
        self.r.max(self.g).max(self.b)
    }

    /// 各通道不低于 `floor`（接触阴影等需要保底）。
    pub fn max_with(self, floor: f32) -> Self {
        Self {
            r: self.r.max(floor),
            g: self.g.max(floor),
            b: self.b.max(floor),
        }
    }
}

/// 视口局部彩色光照缓冲（含边距）。
pub struct LightMap {
    pub x0: i32,
    pub y0: i32,
    pub w: i32,
    pub h: i32,
    r: Vec<f32>,
    g: Vec<f32>,
    b: Vec<f32>,
}

impl LightMap {
    /// 原版 `Lighting.GetColor` 返回 `_activeEngine.GetColor(...) * GlobalBrightness`，
    /// 白昼 `GlobalBrightness = 1.2`。这里在采样出口统一乘上，角点平均也自然一致。
    pub const GLOBAL_BRIGHTNESS: f32 = 1.2;

    pub fn sample(&self, tx: i32, ty: i32) -> LightSample {
        if ty < self.y0 || ty >= self.y0 + self.h {
            return LightSample {
                r: 0.0,
                g: 0.0,
                b: 0.0,
            };
        }
        let x = tx.clamp(self.x0, self.x0 + self.w - 1);
        let lx = x - self.x0;
        if lx < 0 || lx >= self.w {
            return LightSample {
                r: 0.0,
                g: 0.0,
                b: 0.0,
            };
        }
        let i = self.idx(lx, ty - self.y0);
        let k = Self::GLOBAL_BRIGHTNESS;
        LightSample {
            r: (self.r[i] * k).clamp(0.0, 1.35),
            g: (self.g[i] * k).clamp(0.0, 1.35),
            b: (self.b[i] * k).clamp(0.0, 1.35),
        }
    }

    /// 原版 `LightingEngine.ExportToMiniMap` 写入 `Main.Map` 的 0..=255 亮度：
    /// 取该格 RGB 三通道最大值（未乘 `GLOBAL_BRIGHTNESS`），不在视口内返回 0。
    pub fn light_byte(&self, tx: i32, ty: i32) -> u8 {
        if tx < self.x0 || tx >= self.x0 + self.w || ty < self.y0 || ty >= self.y0 + self.h {
            return 0;
        }
        let i = self.idx(tx - self.x0, ty - self.y0);
        let m = self.r[i].max(self.g[i]).max(self.b[i]);
        (m * 255.0).round().clamp(0.0, 255.0) as u8
    }

    /// 原版 `Lighting.GetCornerColors` 的四角光照：每个角取周围 2×2 四格光照的平均。
    /// 返回顺序为 `[左上, 右上, 左下, 右下]`，与 `LightingEngine.GetColor` 四采样一致。
    pub fn corners(&self, tx: i32, ty: i32) -> [LightSample; 4] {
        let sample = |x: i32, y: i32| self.sample(x, y);
        let avg4 = |a: LightSample, b: LightSample, c: LightSample, d: LightSample| LightSample {
            r: (a.r + b.r + c.r + d.r) * 0.25,
            g: (a.g + b.g + c.g + d.g) * 0.25,
            b: (a.b + b.b + c.b + d.b) * 0.25,
        };
        [
            avg4(
                sample(tx - 1, ty - 1),
                sample(tx, ty - 1),
                sample(tx - 1, ty),
                sample(tx, ty),
            ),
            avg4(
                sample(tx, ty - 1),
                sample(tx + 1, ty - 1),
                sample(tx, ty),
                sample(tx + 1, ty),
            ),
            avg4(
                sample(tx - 1, ty),
                sample(tx, ty),
                sample(tx - 1, ty + 1),
                sample(tx, ty + 1),
            ),
            avg4(
                sample(tx, ty),
                sample(tx + 1, ty),
                sample(tx, ty + 1),
                sample(tx + 1, ty + 1),
            ),
        ]
    }

    fn idx(&self, lx: i32, ly: i32) -> usize {
        (ly * self.w + lx) as usize
    }

    fn bump_rgb(&mut self, i: usize, nr: f32, ng: f32, nb: f32) -> bool {
        let mut changed = false;
        if nr > self.r[i] + 0.008 {
            self.r[i] = nr;
            changed = true;
        }
        if ng > self.g[i] + 0.008 {
            self.g[i] = ng;
            changed = true;
        }
        if nb > self.b[i] + 0.008 {
            self.b[i] = nb;
            changed = true;
        }
        changed
    }

    /// 在 `[x0,x1]×[y0,y1]` 外包一圈 `pad` 后重建。
    /// `dayness` 影响天光色温（昼偏暖白，夜偏冷蓝）。
    pub fn build(
        world: &World,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        sky_amb: f32,
        dayness: f32,
    ) -> Self {
        // 天光柱必须从 y=0 开始，否则同一格的水下读数会随视口上沿改变；水平/下沿
        // 各留足最大传播半径（空气衰减 0.91^33 < 0.045 停止阈值），使重叠视区
        // 与全图求解一致，同时避免中/大世界每帧为整张图分配 RGB 缓冲。
        const LIGHT_VIEW_PAD: i32 = 36;
        let bx0 = (x0.min(x1) - LIGHT_VIEW_PAD).max(0);
        let bx1 = (x0.max(x1) + LIGHT_VIEW_PAD).min(world.width() - 1);
        let by0 = 0;
        let by1 = (y1.max(y0) + LIGHT_VIEW_PAD).min(world.height() - 1);
        let w = bx1 - bx0 + 1;
        let h = by1 - by0 + 1;
        let n = (w * h) as usize;
        let mut map = Self {
            x0: bx0,
            y0: by0,
            w,
            h,
            r: vec![0.0f32; n],
            g: vec![0.0f32; n],
            b: vec![0.0f32; n],
        };

        let (sky_r, sky_g, sky_b) = sky_tint(dayness);
        let mut queue: VecDeque<(i32, i32)> = VecDeque::with_capacity(n / 2);

        // 1) 天空柱：从世界 y=0 逐列向下。
        // - 空气满亮度注入；
        // - 液体按各自衰减逐档减弱后再注入，不能跳过注光让下方实心块拿到未经水衰减的直射天光；
        // - 实心块拿到的是已经过上方水柱衰减的天光，且只点亮自己，不再反向把水柱照得更亮；
        // - 遮顶/天光=0 时无源，整列为零。
        let _ = (x0, y0, x1, y1);
        for lx in 0..w {
            let tx = world.wrap_tx(bx0 + lx);
            let mut sr = sky_r * sky_amb;
            let mut sg = sky_g * sky_amb;
            let mut sb = sky_b * sky_amb;
            for ly in 0..h {
                let ty = by0 + ly;
                let id = world.get(tx, ty);
                let i = map.idx(lx, ly);
                if id.blocks_light() {
                    let s = 0.95;
                    let _ = map.bump_rgb(i, sr * s, sg * s, sb * s);
                    queue.push_back((lx, ly));
                    break;
                }
                if id == BlockId::WATER {
                    let (dr, dg, db) = decay_through(id);
                    sr *= dr;
                    sg *= dg;
                    sb *= db;
                } else if id == BlockId::LAVA {
                    sr *= LIGHT_DECAY_THROUGH_SOLID;
                    sg *= LIGHT_DECAY_THROUGH_SOLID;
                    sb *= LIGHT_DECAY_THROUGH_SOLID;
                }
                if map.bump_rgb(i, sr, sg, sb) {
                    queue.push_back((lx, ly));
                }
            }
        }

        // 2) 人造光源注入（彩色）。
        for ly in 0..h {
            for lx in 0..w {
                let tx = world.wrap_tx(bx0 + lx);
                let ty = by0 + ly;
                let id = world.get(tx, ty);
                if !id.emits_light() {
                    continue;
                }
                let (strength, er, eg, eb) = emitter_rgb(id);
                let i = map.idx(lx, ly);
                if map.bump_rgb(i, er * strength, eg * strength, eb * strength) {
                    queue.push_back((lx, ly));
                }
            }
        }

        // 3) BFS：按原版 `LightingEngine.UpdateLightDecay` 与 `LightMap.ApplyDecay` 逐通道衰减。
        while let Some((lx, ly)) = queue.pop_front() {
            let i = map.idx(lx, ly);
            let cr = map.r[i];
            let cg = map.g[i];
            let cb = map.b[i];
            if cr.max(cg).max(cb) <= 0.045 {
                continue;
            }
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nlx = lx + dx;
                let nly = ly + dy;
                if nlx < 0 || nlx >= w || nly < 0 || nly >= h {
                    continue;
                }
                let ntx = world.wrap_tx(bx0 + nlx);
                let nty = by0 + nly;
                let nid = world.get(ntx, nty);
                let (mr, mg, mb) = decay_through(nid);
                let ni = map.idx(nlx, nly);
                if map.bump_rgb(ni, cr * mr, cg * mg, cb * mb) {
                    queue.push_back((nlx, nly));
                }
            }
        }

        map
    }
}

fn sky_tint(dayness: f32) -> (f32, f32, f32) {
    let t = dayness.clamp(0.0, 1.0);
    // 昼：略暖白；夜：冷蓝紫。
    let day = (1.0, 0.97, 0.92);
    let night = (0.48, 0.58, 0.95);
    (
        night.0 + (day.0 - night.0) * t,
        night.1 + (day.1 - night.1) * t,
        night.2 + (day.2 - night.2) * t,
    )
}

/// 原版衰减系数：空气 0.91，实心 0.56，水默认样式 0 `(0.88,0.96,1.015)*0.91`。
pub const LIGHT_DECAY_THROUGH_AIR: f32 = 0.91;
pub const LIGHT_DECAY_THROUGH_SOLID: f32 = 0.56;
pub const LIGHT_DECAY_THROUGH_WATER: (f32, f32, f32) = (0.88 * 0.91, 0.96 * 0.91, 1.015 * 0.91);

fn decay_through(id: BlockId) -> (f32, f32, f32) {
    if id == BlockId::WATER {
        LIGHT_DECAY_THROUGH_WATER
    } else if id.blocks_light() {
        (
            LIGHT_DECAY_THROUGH_SOLID,
            LIGHT_DECAY_THROUGH_SOLID,
            LIGHT_DECAY_THROUGH_SOLID,
        )
    } else {
        (
            LIGHT_DECAY_THROUGH_AIR,
            LIGHT_DECAY_THROUGH_AIR,
            LIGHT_DECAY_THROUGH_AIR,
        )
    }
}

fn emitter_rgb(id: BlockId) -> (f32, f32, f32, f32) {
        match id {
        BlockId::TORCH => (1.0, 1.0, 0.72, 0.32),
        BlockId::FURNACE => (0.92, 1.0, 0.45, 0.18),
        _ => (0.75, 1.0, 0.85, 0.55),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decay_matches_vanilla_lighting_engine() {
        assert_eq!(decay_through(BlockId::AIR), (0.91, 0.91, 0.91));
        let solid = decay_through(BlockId::STONE);
        assert_eq!(solid, (0.56, 0.56, 0.56));
        let water = decay_through(BlockId::WATER);
        assert!((water.0 - 0.8008).abs() < 1e-5);
        assert!((water.1 - 0.8736).abs() < 1e-5);
        assert!((water.2 - 0.92365).abs() < 1e-5);
    }

    #[test]
    fn solid_strata_attenuate_much_harder_than_air() {
        let through_solid = 0.56f32.powi(4);
        let through_air = 0.91f32.powi(4);
        assert!(through_solid < 0.10);
        assert!(through_air > 0.65);
    }
}