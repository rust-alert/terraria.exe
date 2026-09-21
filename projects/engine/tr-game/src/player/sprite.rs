//! 像素精灵绘制（与碰撞盒分离）。
//!
//! 正版路径：各部位图层合成横条后封装为 [`CharacterSheet`]。
//! 缺任一契约图层则整套回退程序化条带，禁止半真半假混合。

use spark_core::{Color, Rect};
use spark_renderer::DrawList;

use crate::player::{HIT_H, HIT_W, Player};
use crate::sprite_sheet::{CharacterSheet, SpriteAnchor};
use tr_world::{TILE, screen_len, screen_of, wrap_delta_x};

const SPRITE_W: usize = 11;
const SPRITE_H: usize = 24;
/// idle / walk×3 / jump / fall
const SPRITE_FRAMES: usize = 6;

/// 玩家动画态（四态 + 步行子帧）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerAnim {
    Idle,
    Walk(u8),
    Jump,
    Fall,
}

impl Player {
    /// 由落地 / 速度推导当前动画态。
    pub fn anim_state(&self) -> PlayerAnim {
        if !self.on_ground {
            if self.vy < -12.0 {
                PlayerAnim::Jump
            } else {
                PlayerAnim::Fall
            }
        } else if self.vx.abs() > 1.0 {
            let frame = ((self.walk_phase * 3.0).floor() as i32).rem_euclid(3) as u8;
            PlayerAnim::Walk(frame)
        } else {
            PlayerAnim::Idle
        }
    }

    /// 合成横条上的帧列（与 `SPRITE_FRAMES` 对齐）。
    pub fn sheet_frame(&self) -> u32 {
        match self.anim_state() {
            PlayerAnim::Idle => 0,
            PlayerAnim::Walk(f) => 1 + f as u32,
            PlayerAnim::Jump => 4,
            PlayerAnim::Fall => 5,
        }
    }
}

/// 正版竖条单帧尺寸。
const VANILLA_CELL_W: u32 = 40;
const VANILLA_CELL_H: u32 = 56;

/// 合成契约所需的全部图层。缺一则整套回退，不混用程序化补层。
const REQUIRED_LAYERS: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 100];

/// 玩家图集：已合成的 [`CharacterSheet`]，或回退像素条。
pub struct PlayerAtlas {
    sheet: Option<CharacterSheet>,
    ready: bool,
}

impl PlayerAtlas {
    pub fn new() -> Self {
        Self {
            sheet: None,
            ready: false,
        }
    }

    pub fn ensure(&mut self, draw: &mut DrawList, assets: &tr_assets::content_boot::ContentAssets) {
        if self.ready {
            return;
        }
        self.ready = true;
        if self.try_upload_vanilla(draw, assets) {
            return;
        }
        self.upload_fallback(draw);
    }

    /// 按正版无甲复合叠序合成（对照 `PlayerTextureID` / 复合胸肩格）。
    fn try_upload_vanilla(
        &mut self,
        draw: &mut DrawList,
        assets: &tr_assets::content_boot::ContentAssets,
    ) -> bool {
        let mut by_id: [Option<tr_assets::xnb::RgbaTexture>; 101] = std::array::from_fn(|_| None);
        for &id in REQUIRED_LAYERS {
            if id == 100 {
                if let Some(path) = find_hair_layer(assets) {
                    if let Ok(tex) = tr_assets::xnb::decode_texture_file(path) {
                        if layer_layout_ok(&tex) {
                            by_id[100] = Some(tex);
                        }
                    }
                }
                continue;
            }
            let Some(path) = find_player_layer(assets, id) else {
                continue;
            };
            let Ok(tex) = tr_assets::xnb::decode_texture_file(path) else {
                tracing::warn!(id, path = %path.display(), "玩家图层解码失败");
                continue;
            };
            if !layer_layout_ok(&tex) {
                tracing::warn!(id, w = tex.width, h = tex.height, "玩家图层布局未支持");
                continue;
            }
            by_id[id as usize] = Some(tex);
        }
        let missing: Vec<u8> = REQUIRED_LAYERS
            .iter()
            .copied()
            .filter(|&id| by_id[id as usize].is_none())
            .collect();
        if !missing.is_empty() {
            tracing::warn!(
                ?missing,
                "玩家图层不齐，整套回退像素精灵（禁止半真半假合成）"
            );
            return false;
        }

        let out_w = VANILLA_CELL_W * SPRITE_FRAMES as u32;
        let out_h = VANILLA_CELL_H;
        let mut rgba = vec![0u8; (out_w * out_h * 4) as usize];
        // 1.4.5 男站立：胸 (0,0)，肩 (1,0)。肩行 1 在这版图集里是空的。
        let shoulder = composite_cell(CompositePart::BackShoulder);
        let torso = composite_cell(CompositePart::Torso);

        for anim in 0..SPRITE_FRAMES as u32 {
            let dst_x0 = anim * VANILLA_CELL_W;
            let body = body_frame(anim as i32);
            let leg = leg_frame(anim as i32);
            // 前后臂同一列。第 4 列是静立：后臂横跨身体，前手在右侧。
            let arm = arm_cell(&by_id[7]);
            let mut blit = |id: u8, cell: Option<(u32, u32)>| {
                let Some(tex) = by_id[id as usize].as_ref() else {
                    return;
                };
                if tex.rgba.chunks_exact(4).all(|p| p[3] == 0) {
                    return;
                }
                let (sx, sy) = match cell {
                    Some(c) => c,
                    None => layer_src_origin(id, tex, body, leg),
                };
                blit_layer_cell(&mut rgba, out_w, dst_x0, tex, sx, sy, layer_tint(id));
            };

            // 后臂皮肤、内衣袖、衬衫袖。袖图若整张透明则跳过。
            blit(7, Some(grid_or_strip(&by_id[7], arm, body)));
            blit(8, Some(grid_or_strip(&by_id[8], arm, body)));
            blit(13, Some(grid_or_strip(&by_id[13], arm, body)));
            // 腿：皮肤 → 鞋 → 裤（裤盖住鞋）。
            blit(10, None);
            blit(12, None);
            blit(11, None);
            // 胸皮肤，再内衣/衬衫各画肩格和胸格，最后手。
            blit(3, Some(torso_or_strip(&by_id[3], torso, body)));
            blit(4, Some(shoulder_or_strip(&by_id[4], shoulder, body)));
            blit(6, Some(shoulder_or_strip(&by_id[6], shoulder, body)));
            blit(4, Some(torso_or_strip(&by_id[4], torso, body)));
            blit(6, Some(torso_or_strip(&by_id[6], torso, body)));
            blit(5, Some(torso_or_strip(&by_id[5], torso, body)));
            // 头、眼白、瞳、发。眼皮只在眨眼时画，静立不盖住眼睛。
            blit(0, None);
            blit(1, None);
            blit(2, None);
            blit(100, None);
            // 前臂皮肤（与后臂同一姿态列）。
            blit(9, Some(grid_or_strip(&by_id[9], arm, body)));
        }

        let n = REQUIRED_LAYERS.len();
        match draw.create_texture(out_w, out_h, rgba.clone()) {
            Ok(id) => {
                self.sheet = Some(CharacterSheet::horizontal(
                    id,
                    VANILLA_CELL_W,
                    VANILLA_CELL_H,
                    SPRITE_FRAMES as u32,
                    SpriteAnchor::Feet,
                    &rgba,
                    out_w,
                ));
                tracing::info!(n, "玩家合成图集已上传（完整图层契约）");
                true
            }
            Err(e) => {
                tracing::warn!(?e, "玩家合成图集上传失败");
                false
            }
        }
    }

    fn upload_fallback(&mut self, draw: &mut DrawList) {
        let w = (SPRITE_W * SPRITE_FRAMES) as u32;
        let h = SPRITE_H as u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for frame in 0..SPRITE_FRAMES {
            let art = sprite_frame(frame as i32);
            let x0 = (frame * SPRITE_W) as u32;
            for gy in 0..SPRITE_H {
                for gx in 0..SPRITE_W {
                    let idx = art[gy][gx];
                    if idx == 0 {
                        continue;
                    }
                    let c = palette(idx);
                    let i = ((gy as u32 * w + x0 + gx as u32) * 4) as usize;
                    rgba[i] = (c.r * 255.0) as u8;
                    rgba[i + 1] = (c.g * 255.0) as u8;
                    rgba[i + 2] = (c.b * 255.0) as u8;
                    rgba[i + 3] = 255;
                }
            }
        }
        if let Ok(id) = draw.create_texture(w, h, rgba.clone()) {
            self.sheet = Some(CharacterSheet::horizontal(
                id,
                SPRITE_W as u32,
                SPRITE_H as u32,
                SPRITE_FRAMES as u32,
                SpriteAnchor::Feet,
                &rgba,
                w,
            ));
        }
    }

    pub(crate) fn paint_icon(&self, draw: &mut DrawList, dest: Rect) -> bool {
        let Some(sheet) = self.sheet else {
            return false;
        };
        draw.tex_rect(
            sheet.tex,
            dest,
            sheet.frame_uv(0),
            Color::rgb(1.0, 1.0, 1.0),
        );
        true
    }
}

impl Player {
    pub fn draw(&self, draw: &mut DrawList, cam_x: f32, cam_y: f32, atlas: &PlayerAtlas) {
        let facing_right = self.facing >= 0.0;
        let px = cam_x + wrap_delta_x(cam_x, self.x);
        let hit_sx = screen_of(px, cam_x);
        let hit_sy = screen_of(self.y, cam_y);
        let hit_sw = screen_len(HIT_W);
        let hit_sh = screen_len(HIT_H);

        let Some(sheet) = atlas.sheet else {
            return;
        };

        let dest = sheet.dest_rect(hit_sx, hit_sy, hit_sw, hit_sh);
        paint_ground_shadow(draw, self, cam_x, cam_y, dest.w);

        // 无敌帧闪烁：跳过若干帧制造受击反馈，不改图集。
        if self.iframes > 0.0 {
            let blink = ((self.iframes * 18.0) as i32) & 1 == 0;
            if blink {
                return;
            }
        }
        let hurt_tint = if self.iframes > 0.35 {
            Color::rgb(1.0, 0.55, 0.55)
        } else {
            Color::rgb(1.0, 1.0, 1.0)
        };

        let mut uv = sheet.frame_uv(self.sheet_frame());
        if !facing_right {
            uv = CharacterSheet::flip_uv_x(uv);
        }
        draw.tex_rect(sheet.tex, dest, uv, hurt_tint);
    }
}

/// 触地椭圆阴影：落地时更实，腾空随高度衰减。
fn paint_ground_shadow(
    draw: &mut DrawList,
    player: &Player,
    cam_x: f32,
    cam_y: f32,
    sprite_w: f32,
) {
    let px = cam_x + wrap_delta_x(cam_x, player.x);
    let foot_x = screen_of(px + HIT_W * 0.5, cam_x);
    let foot_y = screen_of(player.y + HIT_H, cam_y);

    let height = if player.on_ground {
        0.0
    } else {
        // 近似离地：用竖直速度与未着地状态压暗
        (player.vy.abs() * 0.04 + 4.0).min(28.0)
    };
    let fade = (1.0 - height / 28.0).clamp(0.15, 1.0);
    let strength = if player.on_ground { 0.55 } else { 0.22 * fade };
    let rx = sprite_w * (0.44 + 0.06 * fade);
    let ry = if player.on_ground {
        3.6
    } else {
        2.4 + 1.6 * fade
    };

    // 三层软椭圆（逐行填充）。
    for layer in 0..3 {
        let t = layer as f32 / 2.0;
        let a = strength * (1.0 - t * 0.45);
        let w = rx * (1.0 + t * 0.35);
        let h = ry * (1.0 + t * 0.55);
        let color = Color::rgba(0.02, 0.02, 0.05, a);
        let y0 = (foot_y - h).floor() as i32;
        let y1 = (foot_y + h * 0.35).ceil() as i32;
        for y in y0..=y1 {
            let dy = (y as f32 + 0.5 - foot_y) / h.max(0.5);
            let inner = 1.0 - dy * dy;
            if inner <= 0.0 {
                continue;
            }
            let half = w * inner.sqrt();
            draw.fill_rect(Rect::new(foot_x - half, y as f32, half * 2.0, 1.0), color);
        }
    }
}

fn palette(i: u8) -> Color {
    match i {
        1 => Color::rgb(0.12, 0.10, 0.14), // 描边 / 鞋
        2 => Color::rgb(0.35, 0.22, 0.12), // 头发
        3 => Color::rgb(0.93, 0.78, 0.62), // 肤色
        4 => Color::rgb(0.22, 0.45, 0.72), // 上衣
        5 => Color::rgb(0.28, 0.32, 0.42), // 裤
        6 => Color::rgb(0.95, 0.95, 0.98), // 眼白
        7 => Color::rgb(0.10, 0.12, 0.18), // 瞳孔
        8 => Color::rgb(0.55, 0.18, 0.18), // 袖口 / 点缀
        _ => Color::rgb(1.0, 0.0, 1.0),
    }
}

/// 站立 / 走 / 跳 的像素模板（朝右）。行优先，上→下。
fn sprite_frame(frame: i32) -> [[u8; SPRITE_W]; SPRITE_H] {
    // 公共上身
    let mut m = [[0u8; SPRITE_W]; SPRITE_H];
    // 头发
    put(
        &mut m,
        &[
            (3, 0, 2),
            (4, 0, 2),
            (5, 0, 2),
            (6, 0, 2),
            (7, 0, 2),
            (2, 1, 2),
            (3, 1, 2),
            (4, 1, 2),
            (5, 1, 2),
            (6, 1, 2),
            (7, 1, 2),
            (8, 1, 2),
        ],
    );
    // 头 + 描边
    put(
        &mut m,
        &[
            (2, 2, 1),
            (3, 2, 3),
            (4, 2, 3),
            (5, 2, 3),
            (6, 2, 3),
            (7, 2, 3),
            (8, 2, 1),
            (2, 3, 1),
            (3, 3, 3),
            (4, 3, 3),
            (5, 3, 3),
            (6, 3, 3),
            (7, 3, 3),
            (8, 3, 1),
            (2, 4, 1),
            (3, 4, 3),
            (4, 4, 3),
            (5, 4, 3),
            (6, 4, 3),
            (7, 4, 3),
            (8, 4, 1),
            (3, 5, 1),
            (4, 5, 3),
            (5, 5, 3),
            (6, 5, 3),
            (7, 5, 1),
        ],
    );
    // 眼睛（朝右）
    put(&mut m, &[(6, 3, 6), (7, 3, 7)]);
    // 身子
    put(
        &mut m,
        &[
            (3, 6, 1),
            (4, 6, 4),
            (5, 6, 4),
            (6, 6, 4),
            (7, 6, 1),
            (2, 7, 1),
            (3, 7, 4),
            (4, 7, 4),
            (5, 7, 4),
            (6, 7, 4),
            (7, 7, 4),
            (8, 7, 1),
            (2, 8, 1),
            (3, 8, 4),
            (4, 8, 4),
            (5, 8, 4),
            (6, 8, 4),
            (7, 8, 4),
            (8, 8, 8),
            (3, 9, 1),
            (4, 9, 4),
            (5, 9, 4),
            (6, 9, 4),
            (7, 9, 1),
            (3, 10, 1),
            (4, 10, 4),
            (5, 10, 4),
            (6, 10, 4),
            (7, 10, 1),
            (3, 11, 1),
            (4, 11, 4),
            (5, 11, 4),
            (6, 11, 4),
            (7, 11, 1),
        ],
    );
    // 手臂（静止贴身；走/跳/落略摆）
    let arm = match frame {
        1 | 4 => vec![(8, 7, 3), (9, 8, 3), (9, 9, 3)],
        3 | 5 => vec![(8, 7, 3), (8, 8, 3), (7, 9, 3)],
        2 => vec![(8, 7, 3), (9, 7, 3), (9, 8, 3)],
        _ => vec![(8, 7, 3), (8, 8, 3), (8, 9, 3)],
    };
    put(&mut m, &arm);

    // 腿 + 鞋
    let legs: &[(usize, usize, u8)] = match frame {
        1 => &[
            (3, 12, 5),
            (4, 12, 5),
            (6, 12, 5),
            (7, 12, 5),
            (3, 13, 5),
            (4, 13, 5),
            (6, 13, 5),
            (7, 13, 5),
            (2, 14, 5),
            (3, 14, 5),
            (7, 14, 5),
            (8, 14, 5),
            (2, 15, 5),
            (3, 15, 5),
            (7, 15, 5),
            (8, 15, 5),
            (2, 16, 1),
            (3, 16, 1),
            (7, 16, 1),
            (8, 16, 1),
            (2, 17, 1),
            (3, 17, 1),
            (7, 17, 1),
            (8, 17, 1),
        ],
        2 => &[
            (4, 12, 5),
            (5, 12, 5),
            (6, 12, 5),
            (3, 13, 5),
            (4, 13, 5),
            (6, 13, 5),
            (7, 13, 5),
            (3, 14, 5),
            (4, 14, 5),
            (6, 14, 5),
            (7, 14, 5),
            (3, 15, 5),
            (7, 15, 5),
            (2, 16, 1),
            (3, 16, 1),
            (7, 16, 1),
            (8, 16, 1),
            (2, 17, 1),
            (3, 17, 1),
            (7, 17, 1),
            (8, 17, 1),
        ],
        3 => &[
            (3, 12, 5),
            (4, 12, 5),
            (6, 12, 5),
            (7, 12, 5),
            (3, 13, 5),
            (4, 13, 5),
            (6, 13, 5),
            (7, 13, 5),
            (3, 14, 5),
            (4, 14, 5),
            (6, 14, 5),
            (7, 14, 5),
            (4, 15, 5),
            (5, 15, 5),
            (6, 15, 5),
            (4, 16, 1),
            (5, 16, 1),
            (6, 16, 1),
            (4, 17, 1),
            (5, 17, 1),
            (6, 17, 1),
        ],
        4 => &[
            // 跳：腿收起、略前倾
            (4, 12, 5),
            (5, 12, 5),
            (6, 12, 5),
            (3, 13, 5),
            (4, 13, 5),
            (6, 13, 5),
            (7, 13, 5),
            (3, 14, 5),
            (7, 14, 5),
            (2, 15, 1),
            (3, 15, 1),
            (7, 15, 1),
            (8, 15, 1),
        ],
        5 => &[
            // 落：腿伸展、略后仰
            (4, 12, 5),
            (5, 12, 5),
            (6, 12, 5),
            (3, 13, 5),
            (4, 13, 5),
            (6, 13, 5),
            (7, 13, 5),
            (2, 14, 5),
            (3, 14, 5),
            (7, 14, 5),
            (8, 14, 5),
            (2, 15, 5),
            (3, 15, 5),
            (7, 15, 5),
            (8, 15, 5),
            (1, 16, 1),
            (2, 16, 1),
            (8, 16, 1),
            (9, 16, 1),
            (1, 17, 1),
            (2, 17, 1),
            (8, 17, 1),
            (9, 17, 1),
        ],
        _ => &[
            // 站立
            (4, 12, 5),
            (5, 12, 5),
            (6, 12, 5),
            (4, 13, 5),
            (5, 13, 5),
            (6, 13, 5),
            (4, 14, 5),
            (6, 14, 5),
            (4, 15, 5),
            (6, 15, 5),
            (4, 16, 1),
            (6, 16, 1),
            (3, 17, 1),
            (4, 17, 1),
            (6, 17, 1),
            (7, 17, 1),
            (3, 18, 1),
            (4, 18, 1),
            (6, 18, 1),
            (7, 18, 1),
        ],
    };
    put(&mut m, legs);
    m
}

fn put(m: &mut [[u8; SPRITE_W]; SPRITE_H], cells: &[(usize, usize, u8)]) {
    for &(x, y, c) in cells {
        if x < SPRITE_W && y < SPRITE_H {
            m[y][x] = c;
        }
    }
}

fn find_player_layer(
    assets: &tr_assets::content_boot::ContentAssets,
    id: u8,
) -> Option<&std::path::Path> {
    let needle = format!("Player_0_{id}.xnb");
    assets
        .player_sheets
        .iter()
        .find(|p| p.file_name().and_then(|s| s.to_str()) == Some(needle.as_str()))
        .map(std::path::PathBuf::as_path)
}

fn find_hair_layer(assets: &tr_assets::content_boot::ContentAssets) -> Option<&std::path::Path> {
    assets
        .player_sheets
        .iter()
        .find(|p| p.file_name().and_then(|s| s.to_str()) == Some("Player_Hair_1.xnb"))
        .map(std::path::PathBuf::as_path)
}

/// 竖条 `40×N`，或 1.4.5 躯干/臂网格 `360×224`（9×4 的 `40×56`）。
fn layer_layout_ok(tex: &tr_assets::xnb::RgbaTexture) -> bool {
    if tex.width == VANILLA_CELL_W && tex.height >= VANILLA_CELL_H {
        return true;
    }
    tex.width == GRID_SHEET_W && tex.height == GRID_SHEET_H
}

const GRID_SHEET_W: u32 = 360;
const GRID_SHEET_H: u32 = 224;

#[derive(Clone, Copy)]
enum CompositePart {
    Torso,
    BackShoulder,
}

/// 无甲男站立复合格。胸 (0,0)，肩 (1,0)。
/// 这版躯干网格第 1 行没有像素，肩不在 (1,1)。
fn composite_cell(part: CompositePart) -> (u32, u32) {
    let (col, row) = match part {
        CompositePart::Torso => (0u32, 0u32),
        CompositePart::BackShoulder => (1, 0),
    };
    (col * VANILLA_CELL_W, row * VANILLA_CELL_H)
}

fn is_grid(tex: &tr_assets::xnb::RgbaTexture) -> bool {
    tex.width == GRID_SHEET_W && tex.height == GRID_SHEET_H
}

/// 头/身/臂用的 `bodyFrame` 行号。
fn body_frame(anim: i32) -> u32 {
    match anim {
        0 => 0,
        1 => 6,
        2 => 7,
        3 => 8,
        4 | 5 => 5,
        _ => 0,
    }
}

/// 腿用的 `legFrame` 行号（走时与身可不同步）。
fn leg_frame(anim: i32) -> u32 {
    match anim {
        0 => 0,
        1 => 6,
        2 => 7,
        3 => 8,
        4 | 5 => 5,
        _ => 0,
    }
}

fn vanilla_body_row(anim: i32, rows: u32) -> u32 {
    body_frame(anim).min(rows.saturating_sub(1))
}

fn layer_src_origin(
    id: u8,
    tex: &tr_assets::xnb::RgbaTexture,
    body: u32,
    leg: u32,
) -> (u32, u32) {
    if is_grid(tex) {
        // 回退：网格层默认胸格（复合叠序里会显式传入肩/胸）。
        return composite_cell(CompositePart::Torso);
    }
    let rows = (tex.height / VANILLA_CELL_H).max(1);
    let row = if matches!(id, 10 | 11 | 12) {
        leg.min(rows.saturating_sub(1))
    } else {
        body.min(rows.saturating_sub(1))
    };
    (0, row * VANILLA_CELL_H)
}

/// 静立臂格。网格第 0、1 列是空的，臂从第 2 列起。
/// 第 4 列后臂横跨身体、前手在右侧，前后必须用同一列。
fn arm_cell(tex: &Option<tr_assets::xnb::RgbaTexture>) -> (u32, u32) {
    const STANDING_COL: u32 = 4;
    let Some(tex) = tex.as_ref() else {
        return (STANDING_COL * VANILLA_CELL_W, 0);
    };
    if is_grid(tex) {
        (STANDING_COL * VANILLA_CELL_W, 0)
    } else {
        (0, 0)
    }
}

fn grid_or_strip(
    tex: &Option<tr_assets::xnb::RgbaTexture>,
    grid_cell: (u32, u32),
    body: u32,
) -> (u32, u32) {
    let Some(tex) = tex.as_ref() else {
        return grid_cell;
    };
    if is_grid(tex) {
        grid_cell
    } else {
        let rows = (tex.height / VANILLA_CELL_H).max(1);
        (0, body.min(rows.saturating_sub(1)) * VANILLA_CELL_H)
    }
}

fn torso_or_strip(
    tex: &Option<tr_assets::xnb::RgbaTexture>,
    torso: (u32, u32),
    body: u32,
) -> (u32, u32) {
    let Some(tex) = tex.as_ref() else {
        return torso;
    };
    if is_grid(tex) {
        torso
    } else {
        let rows = (tex.height / VANILLA_CELL_H).max(1);
        (0, body.min(rows.saturating_sub(1)) * VANILLA_CELL_H)
    }
}

fn shoulder_or_strip(
    tex: &Option<tr_assets::xnb::RgbaTexture>,
    shoulder: (u32, u32),
    body: u32,
) -> (u32, u32) {
    let Some(tex) = tex.as_ref() else {
        return shoulder;
    };
    if is_grid(tex) {
        shoulder
    } else {
        let rows = (tex.height / VANILLA_CELL_H).max(1);
        (0, body.min(rows.saturating_sub(1)) * VANILLA_CELL_H)
    }
}

/// 默认新建角色染色（与参考外观一致）。一律通道相乘，不做近黑替换。
fn layer_tint(id: u8) -> Color {
    match id {
        // 皮肤：Head / Torso / Hands / ArmSkin / ArmHand / LegSkin
        0 | 3 | 5 | 7 | 9 | 10 => Color::rgb(255.0 / 255.0, 125.0 / 255.0, 90.0 / 255.0),
        // EyeWhites
        1 => Color::rgb(1.0, 1.0, 1.0),
        // Eyes
        2 => Color::rgb(105.0 / 255.0, 90.0 / 255.0, 75.0 / 255.0),
        // Undershirt / ArmUndershirt
        4 | 8 => Color::rgb(160.0 / 255.0, 180.0 / 255.0, 215.0 / 255.0),
        // Shirt / ArmShirt
        6 | 13 => Color::rgb(175.0 / 255.0, 165.0 / 255.0, 140.0 / 255.0),
        // Pants
        11 => Color::rgb(255.0 / 255.0, 230.0 / 255.0, 175.0 / 255.0),
        // Shoes
        12 => Color::rgb(160.0 / 255.0, 105.0 / 255.0, 60.0 / 255.0),
        // Hair
        100 => Color::rgb(151.0 / 255.0, 100.0 / 255.0, 69.0 / 255.0),
        _ => Color::rgb(1.0, 1.0, 1.0),
    }
}

/// 把源 `40×56` 单元格 tint 后 alpha-over 到合成横条。
fn blit_layer_cell(
    dst: &mut [u8],
    dst_w: u32,
    dst_x0: u32,
    src: &tr_assets::xnb::RgbaTexture,
    src_x0: u32,
    src_y0: u32,
    tint: Color,
) {
    if src_x0 + VANILLA_CELL_W > src.width || src_y0 + VANILLA_CELL_H > src.height {
        return;
    }
    for ly in 0..VANILLA_CELL_H {
        for lx in 0..VANILLA_CELL_W {
            let si = (((src_y0 + ly) * src.width + src_x0 + lx) * 4) as usize;
            if si + 3 >= src.rgba.len() {
                continue;
            }
            let sa = src.rgba[si + 3] as f32 / 255.0;
            if sa < 1.0 / 255.0 {
                continue;
            }
            let sr = (src.rgba[si] as f32 / 255.0) * tint.r;
            let sg = (src.rgba[si + 1] as f32 / 255.0) * tint.g;
            let sb = (src.rgba[si + 2] as f32 / 255.0) * tint.b;
            let di = ((ly * dst_w + dst_x0 + lx) * 4) as usize;
            if di + 3 >= dst.len() {
                continue;
            }
            let da = dst[di + 3] as f32 / 255.0;
            let out_a = sa + da * (1.0 - sa);
            if out_a < 1.0 / 255.0 {
                dst[di] = 0;
                dst[di + 1] = 0;
                dst[di + 2] = 0;
                dst[di + 3] = 0;
                continue;
            }
            let dr = dst[di] as f32 / 255.0;
            let dg = dst[di + 1] as f32 / 255.0;
            let db = dst[di + 2] as f32 / 255.0;
            let or = (sr * sa + dr * da * (1.0 - sa)) / out_a;
            let og = (sg * sa + dg * da * (1.0 - sa)) / out_a;
            let ob = (sb * sa + db * da * (1.0 - sa)) / out_a;
            dst[di] = (or * 255.0).round().clamp(0.0, 255.0) as u8;
            dst[di + 1] = (og * 255.0).round().clamp(0.0, 255.0) as u8;
            dst[di + 2] = (ob * 255.0).round().clamp(0.0, 255.0) as u8;
            dst[di + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// 测试用：整帧竖条 blit（等价于 `src_x=0`）。
fn blit_layer_frame(
    dst: &mut [u8],
    dst_w: u32,
    dst_x0: u32,
    src: &tr_assets::xnb::RgbaTexture,
    src_row: u32,
    tint: Color,
) {
    blit_layer_cell(
        dst,
        dst_w,
        dst_x0,
        src,
        0,
        src_row * VANILLA_CELL_H,
        tint,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vanilla_row_mapping_stays_in_sheet() {
        assert_eq!(vanilla_body_row(0, 20), 0);
        assert_eq!(vanilla_body_row(1, 20), 6);
        assert_eq!(vanilla_body_row(5, 20), 5);
        assert_eq!(vanilla_body_row(3, 4), 3);
    }

    #[test]
    fn alpha_over_keeps_lower_layer_body() {
        let mut dst = vec![0u8; (VANILLA_CELL_W * VANILLA_CELL_H * 4) as usize];
        // 下层：整帧不透明红
        for i in 0..(VANILLA_CELL_W * VANILLA_CELL_H) as usize {
            let o = i * 4;
            dst[o] = 200;
            dst[o + 1] = 40;
            dst[o + 2] = 40;
            dst[o + 3] = 255;
        }
        // 上层：仅顶部一行不透明白（模拟头），其余透明
        let mut src_rgba = vec![0u8; (VANILLA_CELL_W * VANILLA_CELL_H * 4) as usize];
        for x in 0..VANILLA_CELL_W {
            let o = (x * 4) as usize;
            src_rgba[o] = 255;
            src_rgba[o + 1] = 255;
            src_rgba[o + 2] = 255;
            src_rgba[o + 3] = 255;
        }
        let src = tr_assets::xnb::RgbaTexture {
            name: "t".into(),
            width: VANILLA_CELL_W,
            height: VANILLA_CELL_H,
            rgba: src_rgba,
        };
        blit_layer_frame(
            &mut dst,
            VANILLA_CELL_W,
            0,
            &src,
            0,
            Color::rgb(1.0, 1.0, 1.0),
        );
        // 头顶被盖成白
        assert_eq!(dst[0], 255);
        assert_eq!(dst[3], 255);
        // 中部躯干仍是红
        let mid = ((VANILLA_CELL_H / 2) * VANILLA_CELL_W * 4) as usize;
        assert_eq!(dst[mid], 200);
        assert_eq!(dst[mid + 3], 255);
    }
}
