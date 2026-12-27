//! 世界与角色绘制（含遮挡光照）。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use spark_types::{Color, Rect};
use spark_renderer::DrawList;
use tr_types::{BlockId, ItemId};
use tr_world::BiomeId;

use crate::resources::TerrariaState;
use tr_world::{LightMap, LightSample};
use tr_world::{
    TILE, World, screen_len, screen_of, view_extent, wrap_delta_x,
};

/// 材质色 × 彩色光照（通道可 >1 做局部过曝暖感）。
fn shade(c: Color, light: LightSample) -> Color {
    // 彩色光材质响应：主导通道略抬、非主导略压，避免只做均匀变暗。
    let mean = (light.r + light.g + light.b) * (1.0 / 3.0);
    let lift = 0.18;
    let r = c.r * light.r * (1.0 + (light.r - mean).max(0.0) * lift);
    let g = c.g * light.g * (1.0 + (light.g - mean).max(0.0) * lift);
    let b = c.b * light.b * (1.0 + (light.b - mean).max(0.0) * lift);
    Color::rgba(r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), c.a)
}

#[allow(dead_code)]
fn tile_hash(tx: i32, ty: i32) -> u32 {
    let mut n = (tx as u32)
        .wrapping_mul(374761393)
        .wrapping_add((ty as u32).wrapping_mul(668265263));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    n ^ (n >> 16)
}

#[derive(Clone, Copy)]
struct LightSrc {
    x: i32,
    y: i32,
    radius: i32,
    kind: BlockId,
}

fn collect_lights(world: &World, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<LightSrc> {
    let mut out = Vec::new();
    let pad = 12;
    for ty in (y0 - pad).max(0)..=(y1 + pad).min(world.height() - 1) {
        for tx in (x0 - pad)..=(x1 + pad) {
            let id = world.get(tx, ty);
            if id.emits_light() {
                out.push(LightSrc {
                    x: world.wrap_tx(tx),
                    y: ty,
                    radius: id.light_radius(),
                    kind: id,
                });
            }
        }
    }
    out
}

/// 天空环境光（地表开敞处）。保留足够夜暗，让局部光源能塑形。
fn sky_ambient(dayness: f32) -> f32 {
    (0.30 + 0.70 * dayness).clamp(0.30, 1.0)
}

fn light_tint(kind: BlockId) -> Color {
    match kind {
        BlockId::TORCH => crate::palette::GLOW_TORCH,
        BlockId::FURNACE => crate::palette::GLOW_FURNACE,
        _ => crate::palette::GLOW_DEFAULT,
    }
}

pub(crate) fn dayness_for_phase(phase: f32) -> f32 {
    let phase = phase.rem_euclid(1.0);
    // 04:30..06:00 日出 (0.1875..0.25)，06:00..18:00 白昼，18:00..19:30 日落 (0.75..0.8125)。
    if phase < 0.1875 {
        0.0
    } else if phase < 0.25 {
        (phase - 0.1875) / 0.0625
    } else if phase < 0.75 {
        1.0
    } else if phase < 0.8125 {
        1.0 - (phase - 0.75) / 0.0625
    } else {
        0.0
    }
}

fn dayness_from_phase(phase: f32) -> f32 {
    dayness_for_phase(phase)
}

/// 近似实心圆（逐行扫描，层数少时开销可接受）。
#[allow(dead_code)]
fn fill_disc(draw: &mut DrawList, cx: f32, cy: f32, radius: f32, color: Color) {
    let r = radius.max(1.0);
    let y0 = (cy - r).floor() as i32;
    let y1 = (cy + r).ceil() as i32;
    for y in y0..=y1 {
        let dy = y as f32 + 0.5 - cy;
        let inner = r * r - dy * dy;
        if inner <= 0.0 {
            continue;
        }
        let half = inner.sqrt();
        draw.fill_rect(Rect::new(cx - half, y as f32, half * 2.0, 1.0), color);
    }
}

/// 交互物本体染色：火把 / 熔炉 / 箱子等。

#[allow(dead_code)]
fn paint_surface_fog(
    draw: &mut DrawList,
    world: &World,
    sw: f32,
    sh: f32,
    cam_x: f32,
    cam_y: f32,
    dayness: f32,
    player: &crate::player::Player,
) {
    let ptx = world.wrap_tx(((player.x + crate::player::HIT_W * 0.5) / TILE).floor() as i32);
    let pty = (player.y / TILE).floor() as i32;
    let depth = (world.surface_at(ptx) - pty).max(0) as f32;
    // 深入地下时雾变薄，突出洞穴 vignette。
    let surface_weight = (1.0 - (depth / 14.0).clamp(0.0, 1.0)).clamp(0.0, 1.0);
    if surface_weight < 0.05 {
        return;
    }

    // 黄昏/黎明略加重，正午稍淡。
    let dusk = (1.0 - (dayness - 0.5).abs() * 2.0).clamp(0.0, 1.0);
    let base_a = (0.06 + 0.10 * dusk + 0.04 * (1.0 - dayness)) * surface_weight;

    let biome = world.biome_at_x(ptx);
    let (fog, fog_warm) = match biome {
        BiomeId::Meadow => (
            Color::rgba(0.55, 0.68, 0.82, base_a),
            Color::rgba(0.72, 0.58, 0.62, base_a * 0.55),
        ),
        BiomeId::Forest | BiomeId::Jungle => (
            Color::rgba(0.42, 0.58, 0.48, base_a * 1.05),
            Color::rgba(0.35, 0.48, 0.38, base_a * 0.5),
        ),
        BiomeId::Desert => (
            Color::rgba(0.78, 0.62, 0.38, base_a * 0.95),
            Color::rgba(0.85, 0.48, 0.28, base_a * 0.45),
        ),
        BiomeId::Tundra => (
            Color::rgba(0.62, 0.74, 0.92, base_a * 1.1),
            Color::rgba(0.55, 0.62, 0.78, base_a * 0.4),
        ),
        BiomeId::Underworld => (
            Color::rgba(0.45, 0.12, 0.08, base_a * 1.2),
            Color::rgba(0.70, 0.25, 0.08, base_a * 0.6),
        ),
    };

    // 按列采样地表，画窄带雾，避免整屏糊死。
    let step = 8.0;
    let mut x = 0.0;
    while x < sw {
        let wx = world.wrap_tx(((cam_x + x + step * 0.5) / TILE).floor() as i32);
        let sy = world.surface_at(wx) as f32 * TILE - cam_y;
        // 雾带：地表上方一小段 + 贴地薄层。
        let band_top = sy - 28.0;
        let band_h = 36.0;
        if band_top < sh && band_top + band_h > 0.0 {
            let y0 = band_top.max(-4.0);
            let y1 = (band_top + band_h).min(sh + 4.0);
            let h = (y1 - y0).max(0.0);
            if h > 1.0 {
                draw.fill_rect(Rect::new(x, y0, step + 1.0, h * 0.55), fog);
                draw.fill_rect(Rect::new(x, y0 + h * 0.45, step + 1.0, h * 0.55), fog_warm);
            }
        }
        x += step;
    }

    // 近地全宽轻雾，把远景与地形接缝抹软。
    let horizon = world.surface_at(ptx) as f32 * TILE - cam_y;
    if horizon > -40.0 && horizon < sh + 40.0 {
        let soft = Color::rgba(fog.r, fog.g, fog.b, base_a * 0.45);
        draw.fill_rect(Rect::new(0.0, (horizon - 18.0).max(0.0), sw, 24.0), soft);
    }
}

/// 洞穴深处冷雾：玩家在地表以下时铺黑蓝半透明层，与地表雾互斥加重。
#[allow(dead_code)]
fn paint_cave_fog(
    draw: &mut DrawList,
    world: &World,
    sw: f32,
    sh: f32,
    player: &crate::player::Player,
) {
    let ptx = world.wrap_tx(((player.x + crate::player::HIT_W * 0.5) / TILE).floor() as i32);
    let pty = (player.y / TILE).floor() as i32;
    let depth = (world.surface_at(ptx) - pty).max(0) as f32;
    let cave = ((depth - 3.0) / 16.0).clamp(0.0, 1.0);
    if cave < 0.08 {
        return;
    }
    let a = 0.05 + 0.14 * cave;
    // 全屏冷雾 + 底部更重的一层，塑造纵深。
    draw.fill_rect(
        Rect::new(0.0, 0.0, sw, sh),
        Color::rgba(0.04, 0.08, 0.18, a * 0.55),
    );
    draw.fill_rect(
        Rect::new(0.0, sh * 0.55, sw, sh * 0.45),
        Color::rgba(0.02, 0.04, 0.12, a),
    );
}

/// 群系浮尘：花粉 / 沙粒 / 雪晶，仅地表附近稀疏点缀。
#[allow(dead_code)]
fn paint_biome_motes(
    draw: &mut DrawList,
    world: &World,
    sw: f32,
    sh: f32,
    cam_x: f32,
    cam_y: f32,
    day_t: f32,
    player: &crate::player::Player,
) {
    let ptx = world.wrap_tx(((player.x + crate::player::HIT_W * 0.5) / TILE).floor() as i32);
    let pty = (player.y / TILE).floor() as i32;
    let depth = (world.surface_at(ptx) - pty).max(0) as f32;
    if depth > 8.0 {
        return;
    }
    let biome = world.biome_at_x(ptx);
    let n = match biome {
        BiomeId::Meadow => 14,
        BiomeId::Forest | BiomeId::Jungle => 18,
        BiomeId::Desert => 16,
        BiomeId::Tundra => 12,
        BiomeId::Underworld => 0,
    };
    for i in 0..n {
        let seed = (i as f32 * 17.13 + ptx as f32 * 0.31).sin() * 43758.5453;
        let fx = seed.fract();
        let fy = ((i as f32 * 9.7 + day_t * 0.15).sin() * 0.5 + 0.5).fract();
        let sx = fx * sw;
        let drift = match biome {
            BiomeId::Desert => (day_t * 12.0 + i as f32).sin() * 18.0,
            BiomeId::Tundra => (day_t * 4.0 + i as f32).cos() * 6.0,
            _ => (day_t * 6.0 + i as f32 * 1.7).sin() * 10.0,
        };
        let wx = world.wrap_tx(((cam_x + sx + drift) / TILE).floor() as i32);
        let surf = world.surface_at(wx) as f32 * TILE - cam_y;
        let sy = surf - 8.0 - fy * 70.0;
        if sy < -4.0 || sy > sh {
            continue;
        }
        let (c, size) = match biome {
            BiomeId::Meadow => (Color::rgba(0.85, 0.92, 0.55, 0.28), 2.0),
            BiomeId::Forest | BiomeId::Jungle => (Color::rgba(0.55, 0.85, 0.40, 0.22), 2.2),
            BiomeId::Desert => (Color::rgba(0.92, 0.78, 0.48, 0.32), 1.8),
            BiomeId::Tundra => (Color::rgba(0.88, 0.94, 1.0, 0.35), 2.4),
            BiomeId::Underworld => (Color::rgba(1.0, 0.4, 0.1, 0.2), 2.0),
        };
        let bob = (day_t * 3.0 + i as f32).sin() * 2.0;
        draw.fill_rect(Rect::new(sx + drift * 0.15, sy + bob, size, size), c);
    }
}

/// 群系天气：密林雨丝、寒地落雪、荒原热浪。只在近地表画。
#[allow(dead_code)]
fn paint_biome_weather(
    draw: &mut DrawList,
    world: &World,
    sw: f32,
    sh: f32,
    _cam_x: f32,
    cam_y: f32,
    day_t: f32,
    dayness: f32,
    player: &crate::player::Player,
) {
    let ptx = world.wrap_tx(((player.x + crate::player::HIT_W * 0.5) / TILE).floor() as i32);
    let pty = (player.y / TILE).floor() as i32;
    let depth = (world.surface_at(ptx) - pty).max(0) as f32;
    if depth > 6.0 {
        return;
    }
    let biome = world.biome_at_x(ptx);
    match biome {
        BiomeId::Forest | BiomeId::Jungle if dayness < 0.62 => {
            let fall = (day_t * 90.0) % 18.0;
            for i in 0..28 {
                let x = ((i as f32 * 47.0 + day_t * 12.0) % sw).abs();
                let y = ((i as f32 * 31.0 + fall * (6.0 + (i % 3) as f32)) % sh).abs();
                let a = 0.10 + 0.08 * (1.0 - dayness);
                draw.fill_rect(Rect::new(x, y, 1.0, 8.0), Color::rgba(0.72, 0.82, 0.95, a));
            }
        }
        BiomeId::Tundra => {
            let fall = (day_t * 28.0) % 16.0;
            for i in 0..18 {
                let x = ((i as f32 * 71.0 + day_t * 6.0) % sw).abs();
                let y = ((i as f32 * 43.0 + fall * 4.0) % (sh * 0.72)).abs();
                let s = if i % 3 == 0 { 3.0 } else { 2.0 };
                draw.fill_rect(Rect::new(x, y, s, s), Color::rgba(0.92, 0.96, 1.0, 0.28));
            }
        }
        BiomeId::Desert if dayness > 0.5 => {
            let horizon = world.surface_at(ptx) as f32 * TILE - cam_y;
            let y0 = (horizon - 36.0).max(0.0);
            let heat = ((dayness - 0.5) / 0.5).clamp(0.0, 1.0);
            for i in 0..5 {
                let wave = (day_t * 3.0 + i as f32).sin() * 6.0;
                let y = y0 + i as f32 * 7.0 + wave;
                if y > sh {
                    continue;
                }
                draw.fill_rect(
                    Rect::new(0.0, y, sw, 1.0),
                    Color::rgba(0.95, 0.78, 0.42, 0.06 * heat),
                );
            }
        }
        _ => {}
    }
}

impl TerrariaState {
    pub(crate) fn draw_world(&self, draw: &mut DrawList) {
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        let Some(world) = self.play.world.as_ref() else {
            return;
        };
        let Some(player) = self.play.player.as_ref() else {
            return;
        };

        let phase = self.play.day_t / 180.0;
        let dayness = dayness_from_phase(phase);
        let sky_amb = sky_ambient(dayness);
        let ptx = world.wrap_tx(((player.x + crate::player::HIT_W * 0.5) / TILE).floor() as i32);
        let pty = (player.y / TILE).floor() as i32;
        let biome = world.biome_at_xy(ptx, pty);
        crate::render::sky::paint_sky_parallax(
            draw,
            &self.render.sky_atlas,
            sw,
            sh,
            self.camera.x,
            self.camera.y,
            dayness,
            biome,
            phase,
        );

        let view_w = view_extent(sw);
        let view_h = view_extent(sh);
        let tile_px = screen_len(TILE);
        let x0 = (self.camera.x / TILE).floor() as i32 - 1;
        let y0 = (self.camera.y / TILE).floor() as i32 - 1;
        let x1 = ((self.camera.x + view_w) / TILE).ceil() as i32 + 1;
        let y1 = ((self.camera.y + view_h) / TILE).ceil() as i32 + 1;
        let lights = collect_lights(world, x0, y0, x1, y1);
        let lmap = LightMap::build(world, x0, y0, x1, y1, sky_amb, dayness);

        // 背景墙整层先画。后面的实心块盖住同一格；平台、火把、家具不再挡住墙。
        // 原版墙：32×32 源格居中盖在格子上（四边各伸出半格），实心满格遮挡或黑光格不画。
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let wall = world.get_wall(tx, ty);
                if wall == tr_types::WallId::NONE || tr_world::wall_occluded(world, tx, ty) {
                    continue;
                }
                let light = lmap.sample(tx, ty);
                if light.r <= 0.02 && light.g <= 0.02 && light.b <= 0.02 {
                    continue;
                }
                if let Some(view) = self.render.tile_atlas.wall_framed(world, tx, ty) {
                    let sx = screen_of(tx as f32 * TILE, self.camera.x);
                    let sy = screen_of(ty as f32 * TILE, self.camera.y);
                    draw.tex_rect(
                        view.tex,
                        Rect::new(
                            sx - tile_px * 0.5,
                            sy - tile_px * 0.5,
                            tile_px * 2.0,
                            tile_px * 2.0,
                        ),
                        view.uv,
                        shade(Color::rgb(1.0, 1.0, 1.0), light),
                    );
                }
            }
        }

        // 自然树在实心物块之前（背景层）：人走在树前，放置的方块盖在树冠前。
        self.render.tree_atlas.paint_behind_solids(
            draw,
            world,
            self.camera.x,
            self.camera.y,
            x0,
            y0,
            x1,
            y1,
            self.play.day_t,
            |tx, ty| shade(Color::rgb(1.0, 1.0, 1.0), lmap.sample(tx, ty)),
        );

        // 液体后层：墙和树之后、实心物块之前。
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                if world.get(tx, ty) != BlockId::WATER && world.get(tx, ty) != BlockId::LAVA {
                    continue;
                }
                let light = lmap.sample(tx, ty);
                let sx = screen_of(tx as f32 * TILE, self.camera.x);
                let sy = screen_of(ty as f32 * TILE, self.camera.y);
                if world.get(tx, ty) == BlockId::LAVA {
                    self.draw_lava_body(draw, world, tx, ty, sx, sy, light);
                } else {
                    self.draw_water_body(draw, world, tx, ty, sx, sy, light);
                }
            }
        }

        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let id = world.get(tx, ty);
                if id == BlockId::AIR {
                    continue;
                }
                if id.is_tree()
                    || id == BlockId::LEAF
                    || id == BlockId::WATER
                    || id == BlockId::LAVA
                    || (self.render.tree_atlas.ready() && crate::render::trees::hides_block(world, tx, ty))
                {
                    continue;
                }
                let light = lmap.sample(tx, ty);
                let sx = screen_of(tx as f32 * TILE, self.camera.x);
                let sy = screen_of(ty as f32 * TILE, self.camera.y);

                if let Some(view) = self.render.tile_atlas.block_framed(world, tx, ty) {
                    let tint = shade(Color::rgb(1.0, 1.0, 1.0), light);
                    let (_slope, half) = world.shape(tx, ty);
                    if half {
                        // 原版半砖：取帧上半 8px 画在格子下半 8px。
                        let quv = Rect::new(view.uv.x, view.uv.y, view.uv.w, view.uv.h * 0.5);
                        draw.tex_rect(
                            view.tex,
                            Rect::new(sx, sy + tile_px * 0.5, tile_px, tile_px * 0.5),
                            quv,
                            tint,
                        );
                    } else {
                        draw.tex_rect(
                            view.tex,
                            Rect::new(sx, sy, tile_px, tile_px),
                            view.uv,
                            tint,
                        );
                    }
                }

                if let Some(view) =
                    self.render.tile_atlas.crack_frame(world.damage_ratio(tx, ty), tx, ty)
                {
                    draw.tex_rect(
                        view.tex,
                        Rect::new(sx, sy, tile_px, tile_px),
                        view.uv,
                        shade(Color::rgb(1.0, 1.0, 1.0), light),
                    );
                }
            }
        }


        let _ = &lights;
        for d in &world.drops {
            if let Some(icon) = self.render.icon_atlas.view(d.item) {
                let sx = screen_of(d.x, self.camera.x);
                let bob = screen_len((d.bob * 6.0).sin() * 2.0);
                let sy = screen_of(d.y, self.camera.y) + bob;
                let tx = (d.x / TILE).floor() as i32;
                let ty = (d.y / TILE).floor() as i32;
                let light = lmap.sample(tx, ty);
                let tsz = tile_px.max(14.0);
                draw.tex_rect(
                    icon.tex,
                    Rect::new(sx, sy, tsz, tsz),
                    icon.uv,
                    shade(Color::rgb(1.0, 1.0, 1.0), light.max_with(0.45)),
                );
            }
        }

        player.draw(draw, self.camera.x, self.camera.y, &self.render.player_atlas);
        crate::grapple::draw(player, draw, self.camera.x, self.camera.y);
        for npc in &self.play.town_npcs {
            npc.draw(draw, self.camera.x, self.camera.y, &self.render.npc_atlas);
        }
        if self.play.house_flash_t > 0.0 {
            let a = (self.play.house_flash_t / 2.5).clamp(0.0, 1.0) * 0.35;
            let c = if self.play.house_query_ok {
                Color::rgba(0.35, 0.85, 0.45, a)
            } else {
                Color::rgba(0.95, 0.45, 0.35, a)
            };
            for &(tx, ty) in &self.play.house_query_tiles {
                let sx = screen_of(tx as f32 * TILE, self.camera.x);
                let sy = screen_of(ty as f32 * TILE, self.camera.y);
                draw.fill_rect(Rect::new(sx, sy, tile_px, tile_px), c);
            }
        }
        for e in &self.play.enemies {
            e.draw(
                draw,
                self.camera.x,
                self.camera.y,
                self.render.npc_atlas.slime(),
                self.render.npc_atlas.zombie(),
                self.render.npc_atlas.demon_eye(),
            );
        }
        crate::weapon::draw_projectiles(&self.play.projectiles, draw, self.camera.x, self.camera.y);
        crate::fx::draw_floaters(&self.play.damage_fx, draw, self.camera.x, self.camera.y);
        crate::fx::draw_dust(&self.play.dust_fx, draw, self.camera.x, self.camera.y);




        // 受伤闪红保留，其余色带/暗角后处理叠层移除。
        // iframes 刚触发时接近 0.7，映射成闪屏强度。
        let hurt_t = ((player.iframes - 0.35) / 0.35).clamp(0.0, 1.0);
        crate::postprocess::paint_hurt_flash(draw, sw, sh, hurt_t);
    }

    /// 液体后层：格内水体，不含水面高光。
    fn draw_water_body(
        &self,
        draw: &mut DrawList,
        world: &World,
        tx: i32,
        ty: i32,
        sx: f32,
        sy: f32,
        light: LightSample,
    ) {
        let lv = world.fluid_level(tx, ty);
        let fill = lv.fill_ratio().clamp(0.05, 1.0);
        let tile_px = screen_len(TILE);
        let h = tile_px * fill;
        let top = sy + tile_px - h;
        let deep = lv.is_source() || lv.is_falling();
        let base_a = if deep { 0.58 } else { 0.45 };
        let body = shade(
            Color::rgba(
                crate::palette::WATER.base.r,
                crate::palette::WATER.base.g,
                crate::palette::WATER.base.b,
                base_a,
            ),
            light.max_with(0.35),
        );
        draw.fill_rect(Rect::new(sx, top, tile_px, h), body);
        if world.get(tx, ty - 1) == BlockId::WATER {
            draw.fill_rect(
                Rect::new(sx, sy, tile_px, tile_px),
                shade(crate::palette::WATER.shade, light.max_with(0.3)),
            );
        }
    }

    fn draw_lava_body(
        &self,
        draw: &mut DrawList,
        world: &World,
        tx: i32,
        ty: i32,
        sx: f32,
        sy: f32,
        _light: LightSample,
    ) {
        // 岩浆自发光：不乘环境暗光，保持熔岩亮橙色。
        let lv = world.fluid_level(tx, ty);
        let fill = lv.fill_ratio().clamp(0.12, 1.0);
        let tile_px = screen_len(TILE);
        let h = tile_px * fill;
        let top = sy + tile_px - h;
        let hot = (self.play.day_t * 3.0 + tx as f32 * 0.6 + ty as f32 * 0.4).sin() * 0.03;
        draw.fill_rect(
            Rect::new(sx, top, tile_px + 1.0, h + 1.0),
            Color::rgba(0.96 + hot, 0.38 + hot, 0.07, 0.96),
        );
    }

}

