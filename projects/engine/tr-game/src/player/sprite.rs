//! 玩家角色图层合成：按安装 `Player_{skinVar}_{id}.xnb` 与 `Player_Hair_{n}.xnb` 合成动画帧条。
//! 无合成贴图时不画角色，不回退像素假精灵。

use spark_types::{Color, Rect};
use spark_renderer::{DrawList, TextureId};

use crate::player::{HIT_H, HIT_W, Player};
use crate::sprite_sheet::{CharacterSheet, SpriteAnchor};
use tr_world::{LightSample, TILE, screen_len, screen_of, wrap_delta_x};

/// 选角列表每张 `.plr` 的真实角色立绘纹理缓存（按角色索引一一对应）。
///
/// 原版 `UICharacter` 每行用该角色自己的外观调用 `PlayerRenderer.DrawPlayer`；
/// 这里同样按每个角色存档的外观独立合成，文件修改时间变化时重建。
#[derive(Default)]
pub struct AvatarCache {
    paths: Vec<std::path::PathBuf>,
    entries: Vec<Option<AvatarEntry>>,
}

struct AvatarEntry {
    modified: Option<std::time::SystemTime>,
    tex: TextureId,
    w: u32,
    h: u32,
}

impl AvatarCache {
    /// 交还存档头像纹理并清空条目。
    pub fn release(&mut self, draw: &mut DrawList) {
        for entry in self.entries.drain(..).flatten() {
            draw.release_texture(entry.tex);
        }
        self.paths.clear();
    }

    pub fn sync(
        &mut self,
        draw: &mut DrawList,
        assets: &tr_assets::content_boot::ContentAssets,
        characters: &[crate::session::SessionCharacter],
    ) {
        let paths_changed = self.paths.len() != characters.len()
            || self
                .paths
                .iter()
                .zip(characters.iter())
                .any(|(cached, current)| cached != &current.path);
        if paths_changed {
            self.paths = characters.iter().map(|c| c.path.clone()).collect();
            for entry in self.entries.drain(..).flatten() {
                draw.release_texture(entry.tex);
            }
            self.entries.resize_with(characters.len(), || None);
        }
        for (i, ch) in characters.iter().enumerate() {
            let modified = std::fs::metadata(&ch.path)
                .and_then(|m| m.modified())
                .ok();
            if let Some(Some(e)) = self.entries.get(i) {
                if e.modified == modified {
                    continue;
                }
            }
            let Some(load) = tr_world::load_plr_loadout(&ch.path).ok() else {
                if let Some(slot) = self.entries.get_mut(i) {
                    if let Some(old) = slot.take() { draw.release_texture(old.tex); }
                }
                continue;
            };
            let appearance = PlayerAppearance::from_loadout(&load);
            let Some((rgba, w, h)) = PlayerAtlas::compose_vanilla(assets, &appearance) else {
                if let Some(slot) = self.entries.get_mut(i) {
                    if let Some(old) = slot.take() { draw.release_texture(old.tex); }
                }
                continue;
            };
            if let Ok(tex) = draw.create_texture(w, h, rgba) {
                if let Some(slot) = self.entries.get_mut(i) {
                    if let Some(old) = slot.take() { draw.release_texture(old.tex); }
                    *slot = Some(AvatarEntry { modified, tex, w, h });
                }
            }
        }
    }

    /// `(角色索引, 纹理, 像素宽, 像素高)`。
    pub fn iter(&self) -> impl Iterator<Item = (usize, TextureId, f32, f32)> + '_ {
        self.entries.iter().enumerate().filter_map(|(i, e)| {
            e.as_ref().map(|e| (i, e.tex, e.w as f32, e.h as f32))
        })
    }

    pub fn get(&self, index: usize) -> Option<(TextureId, f32, f32)> {
        self.entries.get(index).and_then(|e| e.as_ref()).map(|e| {
            (e.tex, e.w as f32, e.h as f32)
        })
    }
}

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

const VANILLA_CELL_W: u32 = 40;
const VANILLA_CELL_H: u32 = 56;
/// 合成帧数：idle / walk×3 / jump / fall。
const SPRITE_FRAMES: u32 = 6;

/// 来自 `.plr` 的角色外观事实（发色/肤色/眼珠/衣装色、发型、肤色变体）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerAppearance {
    pub hair_style: i32,
    pub skin_variant: u8,
    pub hair: [u8; 3],
    pub skin: [u8; 3],
    pub eye: [u8; 3],
    pub shirt: [u8; 3],
    pub undershirt: [u8; 3],
    pub pants: [u8; 3],
    pub shoe: [u8; 3],
}

impl Default for PlayerAppearance {
    fn default() -> Self {
        Self {
            hair_style: 0,
            skin_variant: 0,
            hair: [215, 90, 55],
            skin: [255, 125, 90],
            eye: [105, 90, 75],
            shirt: [175, 165, 140],
            undershirt: [160, 180, 215],
            pants: [255, 230, 175],
            shoe: [160, 105, 60],
        }
    }
}

impl PlayerAppearance {
    pub fn from_loadout(load: &tr_world::PlrLoadout) -> Self {
        let c = &load.colors;
        Self {
            hair_style: load.hair_style,
            skin_variant: load.skin_variant,
            hair: c.hair,
            skin: c.skin,
            eye: c.eye,
            shirt: c.shirt,
            undershirt: c.undershirt,
            pants: c.pants,
            shoe: c.shoe,
        }
    }
}

#[derive(Default)]
pub struct PlayerAtlas {
    sheet: Option<CharacterSheet>,
    built_for: Option<PlayerAppearance>,
    /// 小地图玩家头像（原版 PlayerHeadDrawRenderTargetContent 84×84 透明底 RGBA）。
    head_icon: Option<(Vec<u8>, u32, u32)>,
}

impl PlayerAtlas {
    pub fn new() -> Self {
        Self::default()
    }

    /// 交还玩家图集 GPU 纹理并清空外观缓存与头像像素。
    pub fn release(&mut self, draw: &mut DrawList) {
        if let Some(sheet) = self.sheet.take() {
            draw.release_texture(sheet.tex);
        }
        *self = Self::default();
    }

    pub fn ensure(&mut self, draw: &mut DrawList, assets: &tr_assets::content_boot::ContentAssets) {
        if self.sheet.is_none() {
            self.ensure_for(draw, assets, &PlayerAppearance::default());
        }
    }

    /// 按 `.plr` 外观合成；外观未变且图集已在则复用 GPU 纹理。
    pub fn ensure_for(
        &mut self,
        draw: &mut DrawList,
        assets: &tr_assets::content_boot::ContentAssets,
        appearance: &PlayerAppearance,
    ) {
        if self.sheet.is_some() && self.built_for.as_ref() == Some(appearance) {
            return;
        }
        if self.try_upload_vanilla(draw, assets, appearance) {
            self.built_for = Some(appearance.clone());
            self.head_icon = Self::compose_head_icon(assets, appearance);
        }
    }

    fn try_upload_vanilla(
        &mut self,
        draw: &mut DrawList,
        assets: &tr_assets::content_boot::ContentAssets,
        appearance: &PlayerAppearance,
    ) -> bool {
        let Some((rgba, out_w, out_h)) = Self::compose_vanilla(assets, appearance) else {
            return false;
        };
        match draw.create_texture(out_w, out_h, rgba.clone()) {
            Ok(id) => {
                self.sheet = Some(CharacterSheet::horizontal(
                    id,
                    VANILLA_CELL_W,
                    VANILLA_CELL_H,
                    SPRITE_FRAMES,
                    SpriteAnchor::Feet,
                    &rgba,
                    out_w,
                ));
                tracing::info!(hair_style = appearance.hair_style, skin_variant = appearance.skin_variant, "玩家真实图层合成图集已上传");
                true
            }
            Err(e) => {
                tracing::warn!(?e, "玩家合成图集上传失败");
                false
            }
        }
    }

    /// 原版 `MapHeadRenderer` 的 84×84 玩家头像：只画头部皮肤/眼白/瞳/头发，
    /// 以原版 `BoringSetup` 的中心原点 `(42,42)` 与 40×56 格偏移 `(22,14)` 对齐。
    pub(crate) fn compose_head_icon(
        assets: &tr_assets::content_boot::ContentAssets,
        appearance: &PlayerAppearance,
    ) -> Option<(Vec<u8>, u32, u32)> {
        let load = |id: u8| {
            find_player_layer(assets, appearance.skin_variant, id)
                .or_else(|| find_player_layer(assets, 0, id))
                .and_then(|p| assets.decode_xnb(p).ok())
        };
        let head = load(0)?;
        let eye_white = load(1);
        let eye = load(2);
        let hair = find_hair_layer(assets, appearance.hair_style)
            .and_then(|p| assets.decode_xnb(p).ok());
        let (w, h) = (84u32, 84u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        // 原版：position = (42,42)，origin = 40×56 格中心 (20,28) → 左上角 (22,14)。
        let (ox, oy) = (22i32, 14i32);
        let skin = rgb_tint(appearance.skin);
        blit_cell_into(&mut rgba, w, h, ox, oy, &head, 0, 0, skin);
        if let Some(t) = eye_white.as_ref() {
            blit_cell_into(&mut rgba, w, h, ox, oy, t, 0, 0, Color::rgb(1.0, 1.0, 1.0));
        }
        if let Some(t) = eye.as_ref() {
            blit_cell_into(&mut rgba, w, h, ox, oy, t, 0, 0, rgb_tint(appearance.eye));
        }
        if let Some(t) = hair.as_ref() {
            blit_cell_into(&mut rgba, w, h, ox, oy, t, 0, 0, rgb_tint(appearance.hair));
        }
        Some((rgba, w, h))
    }

    pub(crate) fn head_icon(&self) -> Option<(&[u8], u32, u32)> {
        self.head_icon
            .as_ref()
            .map(|(rgba, w, h)| (rgba.as_slice(), *w, *h))
    }
    /// 按原版 `Player_{variant}_{layer}` 与发型图层合成 6 帧横条 RGBA。
    fn compose_vanilla(
        assets: &tr_assets::content_boot::ContentAssets,
        appearance: &PlayerAppearance,
    ) -> Option<(Vec<u8>, u32, u32)> {
        // 加载 skinVariant 对应的 Player_{skinVar}_{id}.xnb，缺失时回退 0 号变体同名文件。
        let mut by_id: Vec<Option<tr_assets::xnb::RgbaTexture>> = vec![None; 14];
        for id in 0..14u8 {
            let path = find_player_layer(assets, appearance.skin_variant, id)
                .or_else(|| find_player_layer(assets, 0, id));
            let Some(path) = path else { continue };
            match assets.decode_xnb(path) {
                Ok(tex) if layer_layout_ok(&tex) => by_id[id as usize] = Some(tex),
                Ok(tex) => tracing::warn!(id, w = tex.width, h = tex.height, "玩家图层尺寸未识别"),
                Err(e) => tracing::warn!(id, error = %e, "玩家图层解码失败"),
            }
        }
        let hair_tex = find_hair_layer(assets, appearance.hair_style)
            .and_then(|p| assets.decode_xnb(p).ok());

        if by_id[0].is_none() && by_id[3].is_none() && by_id[7].is_none() {
            tracing::warn!("玩家基础图层全部缺失，跳过角色绘制");
            return None;
        }

        let out_w = VANILLA_CELL_W * SPRITE_FRAMES;
        let out_h = VANILLA_CELL_H;
        let mut rgba = vec![0u8; (out_w * out_h * 4) as usize];

        for anim in 0..SPRITE_FRAMES as i32 {
            let dst_x0 = (anim as u32) * VANILLA_CELL_W;
            let (body_row, leg_row) = anim_rows(anim);
            // CreateCompositeData：num = bodyRow（无甲男 usesCompositeTorso = true，pt=(1,1) pt2=(0,1) pt3=(0,0)）。
            let fi2: (u32, u32) = match body_row {
                0 => (2, 0),
                1 => (3, 0),
                2 => (4, 0),
                3 => (5, 0),
                4 => (6, 0),
                5 => (2, 1),
                6 => (3, 1),
                7..=10 => (4, 1),
                11..=13 => (3, 1),
                14 => (5, 1),
                15 | 16 => (6, 1),
                17 => (5, 1),
                _ => (3, 1),
            };
            let front_arm = (fi2.0 * 40, fi2.1 * 56);
            let back_arm = (fi2.0 * 40, (fi2.1 + 2) * 56);
            let torso = (0, 0);
            let back_shoulder = (40, 56);
            let front_shoulder = (0, 56);

            let skin_t = rgb_tint(appearance.skin);
            let hair_t = rgb_tint(appearance.hair);
            let under_t = rgb_tint(appearance.undershirt);
            let shirt_t = rgb_tint(appearance.shirt);

            macro_rules! strip {
                ($id:expr, $row:expr, $tint:expr, $dx:expr, $dy:expr) => {{
                    if let Some(tex) = by_id[$id as usize].as_ref() {
                        let max_row = (tex.height / VANILLA_CELL_H).max(1) - 1;
                        let r = ($row).min(max_row);
                        blit_at(&mut rgba, out_w, dst_x0, $dx, $dy, tex, 0, r * VANILLA_CELL_H, $tint);
                    }
                }};
            }
            macro_rules! grid {
                ($id:expr, $cell:expr, $tint:expr, $dx:expr, $dy:expr) => {{
                    if let Some(tex) = by_id[$id as usize].as_ref() {
                        let cell: (u32, u32) = $cell;
                        if is_grid(tex) {
                            if cell.0 + VANILLA_CELL_W <= tex.width && cell.1 + VANILLA_CELL_H <= tex.height {
                                blit_at(&mut rgba, out_w, dst_x0, $dx, $dy, tex, cell.0, cell.1, $tint);
                            }
                        } else {
                            let rows = (tex.height / VANILLA_CELL_H).max(1);
                            let r = (cell.1 / VANILLA_CELL_H).min(rows - 1);
                            blit_at(&mut rgba, out_w, dst_x0, $dx, $dy, tex, 0, r * VANILLA_CELL_H, $tint);
                        }
                    }
                }};
            }
            macro_rules! hair_blit {
                ($tint:expr) => {{
                    if let Some(tex) = hair_tex.as_ref() {
                        let rows = (tex.height / VANILLA_CELL_H).max(1);
                        let r = body_row.min(rows - 1);
                        if r * VANILLA_CELL_H + VANILLA_CELL_H <= tex.height {
                            blit_at(&mut rgba, out_w, dst_x0, 0, 0, tex, 0, r * VANILLA_CELL_H, $tint);
                        }
                    }
                }};
            }

            // 1) 后层头发（同 `DrawPlayer_01_BackHair` 在躯干后）。
            hair_blit!(hair_t);
            // 2) 后臂：stretch=None 垂臂格 (8,3)，枢轴偏移在 position 与 origin 间抵消，左上角 (0,0)。
            let back_cell: (u32, u32) = (8 * VANILLA_CELL_W, 3 * VANILLA_CELL_H);
            let front_cell: (u32, u32) = (7 * VANILLA_CELL_W, 3 * VANILLA_CELL_H);
            let _ = (back_arm, front_arm, back_shoulder);
            grid!(7, back_cell, skin_t, 0, 0);
            grid!(5, back_cell, skin_t, 0, 0);
            grid!(8, back_cell, under_t, 0, 0);
            // 3) 腿皮(10) → 躯干皮(3) → 裤(11) → 鞋(12)（`DrawSittingLegs` Y-2）。
            strip!(10, leg_row, skin_t, 0, -2);
            grid!(3, torso, skin_t, 0, 0);
            strip!(11, leg_row, rgb_tint(appearance.pants), 0, -2);
            strip!(12, leg_row, rgb_tint(appearance.shoe), 0, -2);
            // 4) 肩与胸内衣/衬衫（`DrawPlayer_17_TorsoComposite`）。
            grid!(4, back_shoulder, under_t, 0, 0);
            grid!(6, back_shoulder, shirt_t, 0, 0);
            grid!(4, torso, under_t, 0, 0);
            grid!(6, torso, shirt_t, 0, 0);
            // 5) 头(0) → 眼白(1) → 瞳(2)。
            strip!(0, body_row, skin_t, 0, 0);
            strip!(1, body_row, Color::rgb(1.0, 1.0, 1.0), 0, 0);
            strip!(2, body_row, rgb_tint(appearance.eye), 0, 0);
            // 6) 前臂：stretch=None 垂臂格 (7,3)（x 8..17），无额外枢轴平移。
            grid!(7, front_cell, skin_t, 0, 0);
            grid!(9, front_cell, skin_t, 0, 0);
            grid!(8, front_cell, under_t, 0, 0);
            // 8) 前层头发。
            hair_blit!(hair_t);
        }

        Some((rgba, out_w, out_h))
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
    pub fn draw(
        &self,
        draw: &mut DrawList,
        cam_x: f32,
        cam_y: f32,
        atlas: &PlayerAtlas,
        light: LightSample,
    ) {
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
        // 原版 `PlayerDrawSet` 用角色所在格 `Lighting.GetColorClamped` 乘角色颜色。
        // 不画程序化地面投影：原版玩家精灵没有该层。
        if self.iframes > 0.0 {
            let blink = ((self.iframes * 18.0) as i32) & 1 == 0;
            if blink {
                return;
            }
        }
        let mut uv = sheet.frame_uv(self.sheet_frame());
        if !facing_right {
            uv = CharacterSheet::flip_uv_x(uv);
        }
        let tint = Color::rgba(
            light.r.clamp(0.0, 1.0),
            light.g.clamp(0.0, 1.0),
            light.b.clamp(0.0, 1.0),
            1.0,
        );
        draw.tex_rect(sheet.tex, dest, uv, tint);
    }
}

fn rgb_tint(c: [u8; 3]) -> Color {
    Color::rgb(c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0)
}

/// 返回 `(bodyRow, legRow)`：静立 0/0，行走 body=leg 循环步幅，跳 6/5，落 5/5。
fn anim_rows(anim: i32) -> (u32, u32) {
    match anim {
        0 => (0, 0),
        1 => (8, 8),
        2 => (10, 10),
        3 => (12, 12),
        4 => (6, 5),
        _ => (5, 5),
    }
}

fn find_player_layer(
    assets: &tr_assets::content_boot::ContentAssets,
    skin_var: u8,
    id: u8,
) -> Option<&std::path::Path> {
    let needle = format!("Player_{skin_var}_{id}.xnb");
    assets
        .player_sheets
        .iter()
        .find(|p| p.file_name().and_then(|s| s.to_str()) == Some(needle.as_str()))
        .map(std::path::PathBuf::as_path)
}

fn find_hair_layer(
    assets: &tr_assets::content_boot::ContentAssets,
    hair_style: i32,
) -> Option<&std::path::Path> {
    // 文件从 Player_Hair_1.xnb 起编号：hairStyle 0 对应 Player_Hair_1.xnb。
    let idx = hair_style.max(0) as u32 + 1;
    let needle = format!("Player_Hair_{idx}.xnb");
    assets
        .player_sheets
        .iter()
        .find(|p| p.file_name().and_then(|s| s.to_str()) == Some(needle.as_str()))
        .or_else(|| {
            assets.player_sheets.iter().find(|p| {
                p.file_name().and_then(|s| s.to_str()) == Some("Player_Hair_1.xnb")
            })
        })
        .map(std::path::PathBuf::as_path)
}

fn is_grid(tex: &tr_assets::xnb::RgbaTexture) -> bool {
    tex.width >= 360 && tex.height >= 224
}

fn layer_layout_ok(tex: &tr_assets::xnb::RgbaTexture) -> bool {
    (tex.width == VANILLA_CELL_W && tex.height >= VANILLA_CELL_H) || is_grid(tex)
}

/// 把源 `40×56` 格带偏移 `(dx, dy)` tint 后 alpha-over 到合成横条的 `dst_x0` 帧。
#[allow(clippy::too_many_arguments)]
fn blit_at(
    dst: &mut [u8],
    dst_w: u32,
    dst_x0: u32,
    dx: i32,
    dy: i32,
    src: &tr_assets::xnb::RgbaTexture,
    src_x0: u32,
    src_y0: u32,
    tint: Color,
) {
    if src_x0 + VANILLA_CELL_W > src.width || src_y0 + VANILLA_CELL_H > src.height {
        return;
    }
    for ly in 0..VANILLA_CELL_H as i32 {
        let oy = dy + ly;
        if oy < 0 || oy >= VANILLA_CELL_H as i32 {
            continue;
        }
        for lx in 0..VANILLA_CELL_W as i32 {
            let ox = dx + lx;
            if ox < 0 || ox >= VANILLA_CELL_W as i32 {
                continue;
            }
            let si = (((src_y0 + ly as u32) * src.width + src_x0 + lx as u32) * 4) as usize;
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
            let di = (((oy as u32) * dst_w + dst_x0 + ox as u32) * 4) as usize;
            let da = dst[di + 3] as f32 / 255.0;
            let out_a = sa + da * (1.0 - sa);
            if out_a < 1.0 / 255.0 {
                continue;
            }
            let dr = dst[di] as f32 / 255.0;
            let dg = dst[di + 1] as f32 / 255.0;
            let db = dst[di + 2] as f32 / 255.0;
            dst[di] = (((sr * sa + dr * da * (1.0 - sa)) / out_a) * 255.0).round() as u8;
            dst[di + 1] = (((sg * sa + dg * da * (1.0 - sa)) / out_a) * 255.0).round() as u8;
            dst[di + 2] = (((sb * sa + db * da * (1.0 - sa)) / out_a) * 255.0).round() as u8;
            dst[di + 3] = (out_a * 255.0).round() as u8;
        }
    }
}


/// 把源 `40×56` 格 alpha-over 到任意尺寸 RGBA 画布（小地图头像用）。
#[allow(clippy::too_many_arguments)]
fn blit_cell_into(
    dst: &mut [u8],
    dst_w: u32,
    dst_h: u32,
    dx: i32,
    dy: i32,
    src: &tr_assets::xnb::RgbaTexture,
    src_x0: u32,
    src_y0: u32,
    tint: Color,
) {
    if src_x0 + VANILLA_CELL_W > src.width || src_y0 + VANILLA_CELL_H > src.height {
        return;
    }
    for ly in 0..VANILLA_CELL_H as i32 {
        let oy = dy + ly;
        if oy < 0 || oy >= dst_h as i32 {
            continue;
        }
        for lx in 0..VANILLA_CELL_W as i32 {
            let ox = dx + lx;
            if ox < 0 || ox >= dst_w as i32 {
                continue;
            }
            let si = (((src_y0 + ly as u32) * src.width + src_x0 + lx as u32) * 4) as usize;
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
            let di = (((oy as u32) * dst_w + ox as u32) * 4) as usize;
            let da = dst[di + 3] as f32 / 255.0;
            let out_a = sa + da * (1.0 - sa);
            if out_a < 1.0 / 255.0 {
                continue;
            }
            let dr = dst[di] as f32 / 255.0;
            let dg = dst[di + 1] as f32 / 255.0;
            let db = dst[di + 2] as f32 / 255.0;
            dst[di] = (((sr * sa + dr * da * (1.0 - sa)) / out_a) * 255.0).round() as u8;
            dst[di + 1] = (((sg * sa + dg * da * (1.0 - sa)) / out_a) * 255.0).round() as u8;
            dst[di + 2] = (((sb * sa + db * da * (1.0 - sa)) / out_a) * 255.0).round() as u8;
            dst[di + 3] = (out_a * 255.0).round() as u8;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vanilla_anim_rows_match_reference() {
        assert_eq!(anim_rows(0), (0, 0));
        assert_eq!(anim_rows(4), (6, 5));
        assert_eq!(anim_rows(5), (5, 5));
    }

    #[test]
    fn alpha_over_keeps_lower_layer() {
        let mut dst = vec![0u8; (VANILLA_CELL_W * VANILLA_CELL_H * 4) as usize];
        for i in 0..(VANILLA_CELL_W * VANILLA_CELL_H) as usize {
            let o = i * 4;
            dst[o] = 200;
            dst[o + 1] = 40;
            dst[o + 2] = 40;
            dst[o + 3] = 255;
        }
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
        blit_at(&mut dst, VANILLA_CELL_W, 0, 0, 0, &src, 0, 0, Color::rgb(1.0, 1.0, 1.0));
        assert_eq!(dst[0], 255);
        let mid = ((VANILLA_CELL_H / 2) * VANILLA_CELL_W * 4) as usize;
        assert_eq!(dst[mid], 200);
    }
}
