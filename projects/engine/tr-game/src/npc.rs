//! 城镇 NPC（向导、商人等）与敌怪图集。贴图用 `NPC_N.xnb`。
//!
//! 图集上传后以 [`CharacterSheet`] 交给绘制侧，帧数 / 单元尺寸 / 锚点不再在 `draw` 里硬猜。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use spark_types::{Color, Rect};
use spark_renderer::DrawList;

use tr_world::HouseSlot;
use crate::sprite_sheet::{CharacterSheet, SpriteAnchor};
use tr_world::{LightSample, TILE, World, screen_len, screen_of};

/// 城镇 NPC 种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TownKind {
    /// 向导（`NPC_22`）。
    Guide,
    /// 商人（`NPC_17`）。
    Merchant,
    /// 染料商（`NPC_37`）。
    DyeTrader,
}

impl TownKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Guide => "向导",
            Self::Merchant => "商人",
            Self::DyeTrader => "染料商",
        }
    }

    /// 按会话语言取 NPC 名称。
    pub fn label_lang(self, lang: crate::text::GameLang) -> &'static str {
        use crate::text::GameLang;
        match (self, lang) {
            (_, GameLang::ZhHans) => self.label(),
            (Self::Guide, GameLang::EnUs) => "Guide",
            (Self::Merchant, GameLang::EnUs) => "Merchant",
            (Self::DyeTrader, GameLang::EnUs) => "Dye Trader",
            (Self::Guide, GameLang::DeDe) => "Führer",
            (Self::Merchant, GameLang::DeDe) => "Händler",
            (Self::DyeTrader, GameLang::DeDe) => "Färber",
        }
    }

    /// 按会话语言取 NPC 台词。
    pub fn lines_lang(self, lang: crate::text::GameLang) -> &'static [&'static str] {
        use crate::text::GameLang;
        match (self, lang) {
            (_, GameLang::ZhHans) => self.lines(),
            (Self::Guide, GameLang::EnUs) => &[
                "Welcome to this world. Chop trees, build a workbench, and put up shelter first.",
                "A workbench turns wood into walls. Place walls, then close the room and add a torch and bed.",
                "Stand inside a room and press H to check whether it qualifies.",
                "A second empty room will attract the Merchant.",
            ],
            (Self::Merchant, GameLang::EnUs) => &[
                "I move in when there is a free room. Press E near me to open my shop.",
                "Short on copper? Go hunt slimes.",
                "Torches, rope and wood walls are all right here.",
            ],
            (Self::DyeTrader, GameLang::EnUs) => &[
                "Dyes can tint your clothes any color you like.",
            ],
            (Self::Guide, GameLang::DeDe) => &[
                "Willkommen in dieser Welt. Fälle Bäume, baue eine Werkbank und errichte zuerst ein Obdach.",
                "Eine Werkbank macht aus Holz Wände. Platziere Wände, schließe den Raum und füge Fackel und Bett hinzu.",
                "Stelle dich in einen Raum und drücke H, um ihn zu prüfen.",
                "Ein zweiter leerer Raum lockt den Händler an.",
            ],
            (Self::Merchant, GameLang::DeDe) => &[
                "Ich ziehe ein, sobald ein Raum frei ist. Drücke E in meiner Nähe für den Laden.",
                "Zu wenig Kupfer? Jage Schleime.",
                "Fackeln, Seil und Holzwände gibt es hier.",
            ],
            (Self::DyeTrader, GameLang::DeDe) => &[
                "Farbstoffe färben deine Kleidung nach Wunsch.",
            ],
        }
    }

    /// 从安装 `NPCID` 映射当前已实现的城镇种类。
    pub fn from_npc_id(id: i32) -> Option<Self> {
        match id {
            22 => Some(Self::Guide),
            17 => Some(Self::Merchant),
            37 => Some(Self::DyeTrader),
            _ => None,
        }
    }

    pub fn npc_id(self) -> tr_types::NpcId {
        match self {
            Self::Guide => tr_types::NpcId::GUIDE,
            Self::Merchant => tr_types::NpcId::MERCHANT,
            Self::DyeTrader => tr_types::NpcId(37),
        }
    }

    pub fn npc_file(self) -> u32 {
        let id = self.npc_id();
        id.texture_file().unwrap_or(id.0)
    }

    pub fn lines(self) -> &'static [&'static str] {
        match self {
            Self::Guide => &[
                "欢迎来到这个世界。砍树、造工作台，先把住处搭起来。",
                "工作台把木材做成木墙。左键铺墙，封闭房间再放火把和床。",
                "站在房间里按 H 查询是否合格。合格后由住房分配入住。",
                "第二间空房会引来商人。",
            ],
            Self::Merchant => &[
                "有空房我就来。靠近我按 E 打开商店。",
                "铜币不够？去打史莱姆。",
                "火把、绳索、木墙这里都有。",
            ],
            Self::DyeTrader => &[
                "染料能把衣装染成想要的颜色。",
            ],
        }
    }
}

/// 一个城镇 NPC。
#[derive(Debug, Clone)]
pub struct TownNpc {
    pub kind: TownKind,
    pub x: f32,
    pub y: f32,
    pub facing: f32,
    pub line_i: usize,
    /// 已入住房屋在 `houses` 中的下标。
    pub home: Option<usize>,
    /// 闲置动画相位（秒）。
    pub anim_t: f32,
}

impl TownNpc {
    pub fn at_surface(world: &World, kind: TownKind, tx: i32) -> Self {
        let tx = world.wrap_tx(tx);
        let sh = world.surface_at(tx);
        let hit_h = TILE * (42.0 / 16.0);
        let hit_w = TILE * (20.0 / 16.0);
        let feet_y = sh as f32 * TILE;
        Self {
            kind,
            x: tx as f32 * TILE + (TILE - hit_w) * 0.5,
            y: feet_y - hit_h,
            facing: -1.0,
            line_i: 0,
            home: None,
            anim_t: 0.0,
        }
    }

    /// 用 `.wld` 像素坐标放置已实现的城镇 NPC。
    pub fn from_wld(rec: &tr_world::WldTownNpc) -> Option<Self> {
        let kind = TownKind::from_npc_id(rec.net_id)?;
        Some(Self {
            kind,
            x: rec.x,
            y: rec.y,
            facing: -1.0,
            line_i: 0,
            home: None,
            anim_t: 0.0,
        })
    }

    pub fn guide_at(world: &World, tx: i32) -> Self {
        Self::at_surface(world, TownKind::Guide, tx)
    }

    pub fn hitbox(&self) -> (f32, f32, f32, f32) {
        let w = TILE * (20.0 / 16.0);
        let h = TILE * (42.0 / 16.0);
        (self.x, self.y, w, h)
    }

    pub fn near_player(&self, px: f32, py: f32, pw: f32, ph: f32) -> bool {
        let (nx, ny, nw, nh) = self.hitbox();
        let cx = px + pw * 0.5;
        let cy = py + ph * 0.5;
        let ncx = nx + nw * 0.5;
        let ncy = ny + nh * 0.5;
        let dx = (cx - ncx).abs() / TILE;
        let dy = (cy - ncy).abs() / TILE;
        dx < 3.5 && dy < 3.5
    }

    /// 推进一句对话，返回当前台词。
    pub fn talk_next(&mut self) -> &'static str {
        let lines = self.kind.lines();
        let line = lines[self.line_i % lines.len()];
        self.line_i = (self.line_i + 1) % lines.len();
        line
    }

    /// 按语言说下一句并推进台词序号。
    pub fn talk_next_lang(&mut self, lang: crate::text::GameLang) -> &'static str {
        let lines = self.kind.lines_lang(lang);
        let line = lines[self.line_i % lines.len()];
        self.line_i = (self.line_i + 1) % lines.len();
        line
    }

    /// 搬进房屋站立点。
    pub fn move_into(&mut self, house_i: usize, stand: (i32, i32)) {
        let hit_h = TILE * (42.0 / 16.0);
        let hit_w = TILE * (20.0 / 16.0);
        let (tx, ty) = stand;
        self.x = tx as f32 * TILE + (TILE - hit_w) * 0.5;
        self.y = (ty + 1) as f32 * TILE - hit_h;
        self.home = Some(house_i);
    }

    pub fn tick(&mut self, dt: f32) {
        self.anim_t += dt;
    }

    /// 闲置帧：多帧竖条时在前两格轻切，避免永远钉死第一帧。
    fn idle_frame(&self, frames: u32) -> u32 {
        if frames <= 1 {
            return 0;
        }
        if (self.anim_t * 1.35).sin() > 0.72 {
            1.min(frames - 1)
        } else {
            0
        }
    }

    pub fn draw(
        &self,
        draw: &mut DrawList,
        cam_x: f32,
        cam_y: f32,
        atlas: &NpcAtlas,
        light: LightSample,
    ) {
        let (hw, hh) = (
            screen_len(TILE * (20.0 / 16.0)),
            screen_len(TILE * (42.0 / 16.0)),
        );
        let sx = screen_of(self.x, cam_x);
        let sy = screen_of(self.y, cam_y);
        if let Some(sheet) = atlas.town(self.kind) {
            let mut uv = sheet.frame_uv(self.idle_frame(sheet.frames));
            if self.facing < 0.0 {
                uv = CharacterSheet::flip_uv_x(uv);
            }
            let dest = sheet.dest_rect(sx, sy, hw, hh);
            draw.tex_rect(
                sheet.tex,
                dest,
                uv,
                Color::rgba(
                    light.r.clamp(0.0, 1.0),
                    light.g.clamp(0.0, 1.0),
                    light.b.clamp(0.0, 1.0),
                    1.0,
                ),
            );
        }
    }
}

/// 城镇 / 敌怪 NPC 图集：每种一张 [`CharacterSheet`]。
#[derive(Debug, Default)]
pub struct NpcAtlas {
    guide: Option<CharacterSheet>,
    merchant: Option<CharacterSheet>,
    dye_trader: Option<CharacterSheet>,
    zombie: Option<CharacterSheet>,
    demon_eye: Option<CharacterSheet>,
    slime: Option<CharacterSheet>,
    ready: bool,
}

impl NpcAtlas {
    pub fn new() -> Self {
        Self {
            guide: None,
            merchant: None,
            dye_trader: None,
            zombie: None,
            demon_eye: None,
            slime: None,
            ready: false,
        }
    }

    pub fn ensure(&mut self, draw: &mut DrawList, assets: &tr_assets::content_boot::ContentAssets) {
        if self.ready {
            return;
        }
        self.ready = true;

        for kind in [TownKind::Guide, TownKind::Merchant, TownKind::DyeTrader] {
            let sheet = upload_npc_sheet(
                draw,
                assets,
                kind.npc_id(),
                SpriteAnchor::Feet,
            );
            match kind {
                TownKind::Guide => self.guide = sheet,
                TownKind::Merchant => self.merchant = sheet,
                TownKind::DyeTrader => self.dye_trader = sheet,
            }
        }

        self.zombie = upload_npc_sheet(
            draw,
            assets,
            tr_types::NpcId::ZOMBIE,
            SpriteAnchor::Feet,
        );
        self.demon_eye = upload_npc_sheet(
            draw,
            assets,
            tr_types::NpcId::DEMON_EYE,
            SpriteAnchor::Center,
        );
        self.slime = upload_npc_sheet(
            draw,
            assets,
            tr_types::NpcId::BLUE_SLIME,
            SpriteAnchor::Feet,
        );

        tracing::info!(
            guide = self.guide.is_some(),
            merchant = self.merchant.is_some(),
            zombie = self.zombie.is_some(),
            demon_eye = self.demon_eye.is_some(),
            slime = self.slime.is_some(),
            "城镇 / 敌怪 NPC 图集已上传"
        );
    }

    pub fn town(&self, kind: TownKind) -> Option<CharacterSheet> {
        match kind {
            TownKind::Guide => self.guide,
            TownKind::Merchant => self.merchant,
            TownKind::DyeTrader => self.dye_trader,
        }
    }

    pub fn zombie(&self) -> Option<CharacterSheet> {
        self.zombie
    }

    pub fn demon_eye(&self) -> Option<CharacterSheet> {
        self.demon_eye
    }

    pub fn slime(&self) -> Option<CharacterSheet> {
        self.slime
    }
}

fn upload_npc_sheet(
    draw: &mut DrawList,
    assets: &tr_assets::content_boot::ContentAssets,
    id: tr_types::NpcId,
    anchor: SpriteAnchor,
) -> Option<CharacterSheet> {
    let file = tr_assets::sheets::npc_file(id)?;
    let path = assets.npc_sheets.get(&file)?;
    let tex = tr_assets::xnb::decode_texture_file(path).ok()?;
    if tex.width == 0 || tex.height == 0 {
        return None;
    }
    let frames = if tex.height >= 112 && tex.height % 56 == 0 {
        tex.height / 56
    } else {
        tr_assets::sheets::npc_frame_count(id).max(1)
    };
    let rgba = tex.rgba;
    let w = tex.width;
    let h = tex.height;
    let gpu = match draw.create_texture(w, h, rgba.clone()) {
        Ok(id) => id,
        Err(e) => {
            tracing::warn!(?e, file, "NPC 纹理上传失败");
            return None;
        }
    };
    Some(CharacterSheet::vertical(gpu, w, h, frames, anchor, &rgba))
}

/// 在出生点旁生成向导。
pub fn spawn_guide(world: &World) -> TownNpc {
    TownNpc::guide_at(world, world.spawn_tx + 6)
}

/// 把无家可归的 NPC 填进空房；需要时生成商人。返回提示。
pub fn assign_homes(
    lang: crate::text::GameLang,
    world: &World,
    houses: &mut [HouseSlot],
    npcs: &mut Vec<TownNpc>,
) -> Option<String> {
    for house_i in 0..houses.len() {
        if houses[house_i].occupied.is_some() {
            continue;
        }
        if let Some(npc) = npcs.iter_mut().find(|n| n.home.is_none()) {
            let stand = houses[house_i].stand;
            let kind = npc.kind;
            npc.move_into(house_i, stand);
            houses[house_i].occupied = Some(kind.npc_id());
            return Some(crate::text::fmt(
                lang,
                "npc_moved_in",
                &[&kind.label_lang(lang)],
            ));
        }
    }

    let has_merchant = npcs.iter().any(|n| n.kind == TownKind::Merchant);
    let empty = houses.iter().position(|h| h.occupied.is_none());
    if !has_merchant {
        if let Some(house_i) = empty {
            let stand = houses[house_i].stand;
            let mut m = TownNpc::at_surface(world, TownKind::Merchant, stand.0);
            m.move_into(house_i, stand);
            houses[house_i].occupied = Some(TownKind::Merchant.npc_id());
            npcs.push(m);
            return Some(crate::text::text(lang, "merchant_moved_in").into());
        }
    }
    None
}
