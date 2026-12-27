//! 世界与角色绘制（含遮挡光照）。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use spark_types::{Color, Rect};
use spark_renderer::DrawList;
use tr_types::{BlockId, ItemId};

use crate::resources::TerrariaState;
use crate::tiles::{liquid_dest_row_offset, liquid_source_rows};
use tr_world::{LightMap, LightSample};
use tr_world::{
    TILE, World, screen_len, screen_of, view_extent, wrap_delta_x,
};

/// 原版 `Lighting.GetColor` 只把材质颜色按通道乘光照，不另加自造色偏。
fn shade(c: Color, light: LightSample) -> Color {
    Color::rgba(
        (c.r * light.r).clamp(0.0, 1.0),
        (c.g * light.g).clamp(0.0, 1.0),
        (c.b * light.b).clamp(0.0, 1.0),
        c.a,
    )
}

fn entity_light(lmap: &LightMap, x: f32, y: f32) -> LightSample {
    lmap.sample((x / TILE).floor() as i32, (y / TILE).floor() as i32)
}


/// 天空环境光（地表开敞处）。保留足够夜暗，让局部光源能塑形。
fn sky_ambient(dayness: f32) -> f32 {
    (0.30 + 0.70 * dayness).clamp(0.30, 1.0)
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
            world.surface_at(ptx),
            world.height(),
            dayness,
            biome,
            phase,
            // 原版 `Main.UpdateWeather`：任一活动玩家 `statLifeMax >= 120` 才解除 0.35 低风上限。
            self.play.player.as_ref().is_some_and(|p| p.max_hp >= 120.0),
        );

        let view_w = view_extent(sw);
        let view_h = view_extent(sh);
        let tile_px = screen_len(TILE);
        let x0 = (self.camera.x / TILE).floor() as i32 - 1;
        let y0 = (self.camera.y / TILE).floor() as i32 - 1;
        let x1 = ((self.camera.x + view_w) / TILE).ceil() as i32 + 1;
        let y1 = ((self.camera.y + view_h) / TILE).ceil() as i32 + 1;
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
            self.play.tree_wind_counter,
            self.render.sky_atlas.wind_current(),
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


        // 原版 `Main.DrawItem`：按物品真实贴图尺寸、底部对齐碰撞盒、按所在格光照着色。
        for d in &world.drops {
            if let Some(icon) = self.render.icon_atlas.view(d.item) {
                let foot_x = d.x + 4.0;
                let foot_y = d.y + 10.0;
                let w = screen_len(icon.w);
                let h = screen_len(icon.h);
                let sx = screen_of(foot_x, self.camera.x) - w * 0.5;
                let sy = screen_of(foot_y, self.camera.y) - h;
                let tx = (foot_x / TILE).floor() as i32;
                let ty = ((foot_y - 1.0) / TILE).floor() as i32;
                let light = lmap.sample(tx, ty);
                draw.tex_rect(
                    icon.tex,
                    Rect::new(sx, sy, w, h),
                    icon.uv,
                    shade(Color::rgb(1.0, 1.0, 1.0), light),
                );
            }
        }

        let player_light = entity_light(
            &lmap,
            player.x + crate::player::HIT_W * 0.5,
            player.y + crate::player::HIT_H * 0.5,
        );
        player.draw(
            draw,
            self.camera.x,
            self.camera.y,
            &self.render.player_atlas,
            player_light,
        );
        crate::grapple::draw(
            player,
            draw,
            self.camera.x,
            self.camera.y,
            &self.render.grapple_atlas,
            &self.render.projectile_atlas,
            &lmap,
        );
        for npc in &self.play.town_npcs {
            let light = entity_light(&lmap, npc.x, npc.y + 21.0);
            npc.draw(
                draw,
                self.camera.x,
                self.camera.y,
                &self.render.npc_atlas,
                light,
            );
        }
        for e in &self.play.enemies {
            let light = entity_light(&lmap, e.x + e.kind.width() * 0.5, e.y + e.kind.height() * 0.5);
            e.draw(
                draw,
                self.camera.x,
                self.camera.y,
                self.render.npc_atlas.slime(),
                self.render.npc_atlas.zombie(),
                self.render.npc_atlas.demon_eye(),
                light,
            );
        }
        crate::weapon::draw_projectiles(
            &self.play.projectiles,
            draw,
            self.camera.x,
            self.camera.y,
            &self.render.projectile_atlas,
            &lmap,
        );
        crate::fx::draw_floaters(&self.play.damage_fx, draw, self.camera.x, self.camera.y);
        self.render.dust_atlas.draw_dust(
            draw,
            &self.play.dust_fx,
            self.camera.x,
            self.camera.y,
            &lmap,
        );
    }

    /// 标题屏前景世界：按原版 `Main.DrawMenu` 的 `screenPosition.X += MenuXMovement` 横向滚动，
    /// 地表对齐屏幕底部并绘制真实瓦片与前景树（不使用任何程序化色块或假树）。
    pub(crate) fn draw_title_world(&self, draw: &mut DrawList) {
        let Some(world) = self.title_world.as_ref() else {
            return;
        };
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        let tile_px = screen_len(TILE);
        let world_px = world.width() as f32 * TILE;
        let span = (world_px - sw).max(TILE);
        // 世界较窄时在 [0, span] 内往返，避免长时间停在屏幕外；等价于原版无限右移的稳态。
        let step = (self.ui.title_t * 240.0).rem_euclid(span * 2.0);
        let cam_x = if step <= span { step } else { span * 2.0 - step };
        let ground_y = world.surface_at(world.width() / 2) as f32 * TILE;
        // 地表顶边抬到屏幕底部上方 2 格，露出草皮与树根。
        let cam_y = ground_y - sh + 2.0 * TILE;
        let view_w = view_extent(sw);
        let view_h = view_extent(sh);
        let x0 = (cam_x / TILE).floor() as i32 - 1;
        let y0 = (cam_y / TILE).floor() as i32 - 1;
        let x1 = ((cam_x + view_w) / TILE).ceil() as i32 + 1;
        let y1 = ((cam_y + view_h) / TILE).ceil() as i32 + 1;
        // 白天满天空光，等价原版标题世界 dayTime=true、dayLight=1。
        let sky_amb = sky_ambient(1.0);
        let lmap = LightMap::build(world, x0, y0, x1, y1, sky_amb, 1.0);

        self.render.tree_atlas.paint_behind_solids(
            draw,
            world,
            cam_x,
            cam_y,
            x0,
            y0,
            x1,
            y1,
            self.ui.title_t * 0.25,
            self.render.sky_atlas.wind_current(),
            |tx, ty| shade(Color::rgb(1.0, 1.0, 1.0), lmap.sample(tx, ty)),
        );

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
                let sx = screen_of(tx as f32 * TILE, cam_x);
                let sy = screen_of(ty as f32 * TILE, cam_y);
                if let Some(view) = self.render.tile_atlas.block_framed(world, tx, ty) {
                    let tint = shade(Color::rgb(1.0, 1.0, 1.0), light);
                    let (_slope, half) = world.shape(tx, ty);
                    if half {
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
            }
        }
    }

    /// 液体帧推进：对应原版 `LiquidRenderer.Update`，16 帧循环。
    fn liquid_anim_frame(&self) -> u32 {
        ((self.play.day_t * 6.0).floor() as i64).rem_euclid(16) as u32
    }

    /// 液体后层：原版 `Misc/water_0.xnb` / `water_1.xnb` 16×16 真贴图格。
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
        let fill = lv.fill_ratio().clamp(0.0, 1.0);
        if fill <= 0.0 {
            return;
        }
        let tile_px = screen_len(TILE);
        let px = tile_px / 16.0;
        let (src_row, src_h) = liquid_source_rows(fill);
        let offset = liquid_dest_row_offset(fill);
        let top = sy + offset as f32 * px;
        let surface = fill < 0.999 || world.get(tx, ty - 1) != BlockId::WATER;
        let Some(view) = self.render.tile_atlas.liquid_frame(
            false,
            surface,
            self.liquid_anim_frame(),
            src_row,
            src_h,
        ) else {
            return;
        };
        // 原版 LiquidRenderer.DEFAULT_OPACITY[0] = 0.6f
        let body = shade(Color::rgba(1.0, 1.0, 1.0, 0.6), light);
        draw.tex_rect(
            view.tex,
            Rect::new(sx, top, tile_px, src_h as f32 * px),
            view.uv,
            body,
        );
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
        // 原版 LiquidRenderer.DEFAULT_OPACITY[1] = 0.95f，岩浆自发光不乘环境暗光。
        let lv = world.fluid_level(tx, ty);
        let fill = lv.fill_ratio().clamp(0.0, 1.0);
        if fill <= 0.0 {
            return;
        }
        let tile_px = screen_len(TILE);
        let px = tile_px / 16.0;
        let (src_row, src_h) = liquid_source_rows(fill);
        let offset = liquid_dest_row_offset(fill);
        let top = sy + offset as f32 * px;
        let surface = fill < 0.999 || world.get(tx, ty - 1) != BlockId::LAVA;
        let Some(view) = self.render.tile_atlas.liquid_frame(
            true,
            surface,
            self.liquid_anim_frame(),
            src_row,
            src_h,
        ) else {
            return;
        };
        draw.tex_rect(
            view.tex,
            Rect::new(sx, top, tile_px, src_h as f32 * px),
            view.uv,
            Color::rgba(1.0, 1.0, 1.0, 0.95),
        );
    }

}

