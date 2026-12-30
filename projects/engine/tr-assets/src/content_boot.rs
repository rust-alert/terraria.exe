//! 内容索引与启动。
//!
//! 用户安装只提供 XNB。夹具方块表不是公开编号，禁止用夹具 ID 去打开 `Tiles_N.xnb`。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tr_types::{BlockId, ItemId, WallId};

use crate::resource_cache::{ResourceCache, ResourceStats};
use crate::rgba::RgbaImage;
use crate::xnb::{RgbaTexture, decode_texture_file};

/// 模组加载状态字面量。当前实现只允许这个值。
pub const MOD_LOAD_STATUS: &str = "unsupported";

/// 模组加载。现在没有实现，禁止用脚本或自建内容包代替。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModLoad {
    Unsupported,
}

impl ModLoad {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unsupported => MOD_LOAD_STATUS,
        }
    }
}

/// 模组加载入口。直接返回 [`ModLoad::Unsupported`]。
pub fn load_original_mods(_install: &Path) -> ModLoad {
    ModLoad::Unsupported
}

/// `Content/Images` 顶层按文件名索引。不解码，也不按夹具 ID 对齐。
#[derive(Debug, Clone, Default)]
pub struct ImageIndex {
    pub items: HashMap<u32, PathBuf>,
    pub tiles: HashMap<u32, PathBuf>,
    pub walls: HashMap<u32, PathBuf>,
    pub npcs: HashMap<u32, PathBuf>,
    pub players: Vec<PathBuf>,
}

/// 扫描 `Images` 目录。缺目录即失败。
pub fn index_images(images: &Path) -> Result<ImageIndex, String> {
    if !images.is_dir() {
        return Err(format!(
            "未找到贴图目录：{}。必须是用户安装里的 Content/Images。",
            images.display()
        ));
    }
    let mut index = ImageIndex::default();
    let rd = std::fs::read_dir(images).map_err(|e| format!("无法列出贴图目录：{e}"))?;
    for ent in rd {
        let ent = ent.map_err(|e| format!("读取贴图目录项失败：{e}"))?;
        let path = ent.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if let Some(id) = numbered_id(name, "Item_") {
            index.items.insert(id, path);
        } else if let Some(id) = numbered_id(name, "Tiles_") {
            index.tiles.insert(id, path);
        } else if let Some(id) = numbered_id(name, "Wall_") {
            index.walls.insert(id, path);
        } else if let Some(id) = numbered_id(name, "NPC_") {
            index.npcs.insert(id, path);
        } else if name.starts_with("Player_") && name.ends_with(".xnb") {
            index.players.push(path);
        }
    }
    index.players.sort_by(|a, b| {
        a.file_name()
            .unwrap_or_default()
            .cmp(b.file_name().unwrap_or_default())
    });
    Ok(index)
}

fn numbered_id(file_name: &str, prefix: &str) -> Option<u32> {
    let rest = file_name.strip_prefix(prefix)?.strip_suffix(".xnb")?;
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    rest.parse().ok()
}

fn decode_proof(index: &ImageIndex) -> Result<Vec<RgbaTexture>, String> {
    let tiles = index
        .tiles
        .get(&0)
        .ok_or("缺少 Tiles_0.xnb。无法证明安装贴图可读。")?;
    let item_id = index
        .items
        .keys()
        .copied()
        .min()
        .ok_or("缺少 Item_N.xnb。无法证明安装物品贴图可读。")?;
    let item = &index.items[&item_id];
    let player = index
        .players
        .iter()
        .find(|p| p.file_name().and_then(|s| s.to_str()) == Some("Player_0_0.xnb"))
        .or_else(|| index.players.first())
        .ok_or("缺少 Player_*.xnb。无法证明安装玩家条带可读。")?;

    let mut out = Vec::with_capacity(3);
    for path in [tiles, item, player] {
        out.push(decode_texture_file(path)?);
    }
    Ok(out)
}

fn log_pixel_grid(tex: &RgbaTexture) {
    let opaque = tex.rgba.chunks_exact(4).filter(|px| px[3] > 0).count();
    let stride = if tex.width >= 18 && tex.height >= 18 {
        18u32
    } else if tex.width >= 16 && tex.height >= 16 {
        16
    } else {
        0
    };
    if stride == 0 {
        tracing::info!(
            target: "tr.content",
            name = %tex.name,
            w = tex.width,
            h = tex.height,
            opaque,
            "图集小于一格 16×16 画面"
        );
        return;
    }
    let cols = (tex.width - 16) / stride + 1;
    let rows = (tex.height - 16) / stride + 1;
    tracing::info!(
        target: "tr.content",
        name = %tex.name,
        w = tex.width,
        h = tex.height,
        stride,
        cols,
        rows,
        opaque,
        "图集按画面 16、步长可切。边长不必整除步长"
    );
}

/// 启动内容。解码证明贴图失败则返回错误，不退回程序化色块冒充安装贴图。
pub fn boot_content(install: &Path) -> Result<ContentAssets, String> {
    let images = install.join("Content").join("Images");
    let index = index_images(&images)?;
    let proof = decode_proof(&index)?;
    for tex in &proof {
        log_pixel_grid(tex);
    }
    tracing::info!(
        target: "tr.content",
        items = index.items.len(),
        tiles = index.tiles.len(),
        walls = index.walls.len(),
        npcs = index.npcs.len(),
        players = index.players.len(),
        "已索引安装 XNB"
    );
    let status = load_original_mods(install);
    tracing::info!(
        target: "tr.content",
        path = %install.display(),
        status = status.as_str(),
        "mod 包未提供。贴图索引与模组状态无关"
    );
    tracing::info!(
        target: "tr.content",
        "内容图由 ContentModule 注册。物块使用公开类型 id，配方走同一注册表"
    );
    tr_content::register_play_content();
    if let Some(c) = tr_content::try_content() {
        tracing::info!(
            target: "tr.content",
            hash = format!("{:016x}", c.content_hash()),
            modules = ?c.modules(),
            "内容图已冻结"
        );
    }
    let mut assets = ContentAssets::empty();
    assets.install_root = Some(install.to_path_buf());
    assets.install_version = crate::install::read_product_version(install);
    if let Some(v) = assets.install_version.as_deref() {
        tracing::info!(version = v, "已读取安装产品版本");
    } else {
        tracing::warn!("未能从 changelog / 可执行文件读取产品版本");
    }
    assets.boot_frames = proof;
    assets.tile_sheets = index.tiles;
    assets.item_sheets = index.items;
    assets.wall_sheets = index.walls;
    assets.npc_sheets = index.npcs;
    assets.player_sheets = index.players;
    // Background_0 是竖向天空色带（约 48×1400），不是远景层。
    let sky_strip = images.join("Background_0.xnb");
    if sky_strip.is_file() {
        assets.forest_background = Some(sky_strip);
    }
    // 标题菜单分层远景：远山 / 中景丘 / 近景林带。
    for (field, name) in [
        (&mut assets.title_bg_far, "Background_7.xnb"),
        (&mut assets.title_bg_mid, "Background_26.xnb"),
        (&mut assets.title_bg_near, "Background_10.xnb"),
        (&mut assets.title_bg_ground, "Background_20.xnb"),
        (&mut assets.hud_heart, "Heart.xnb"),
        (&mut assets.hud_mana, "Mana.xnb"),
        (&mut assets.hud_inv_back, "Inventory_Back.xnb"),
        (&mut assets.title_logo, "Logo.xnb"),
        (&mut assets.title_sun, "Sun.xnb"),
        (&mut assets.title_moon, "Moon_0.xnb"),
        (&mut assets.title_tree_tops, "Tree_Tops_0.xnb"),
    ] {
        let p = images.join(name);
        if p.is_file() {
            *field = Some(p);
        } else {
            tracing::warn!(name, "缺少 HUD/标题铬件贴图");
        }
    }
    for i in 1..=8u32 {
        let p = images.join(format!("Cloud_{i}.xnb"));
        if p.is_file() {
            assets.title_clouds.push(p);
        }
    }
    let cursor = images.join("UI").join("Cursor_0.xnb");
    if cursor.is_file() {
        assets.title_cursor = Some(cursor);
    } else {
        tracing::warn!("缺少 UI/Cursor_0.xnb");
    }
    let ui_dir = images.join("UI");
    for (field, name) in [
        (&mut assets.ui_btn_play, "ButtonPlay.xnb"),
        (&mut assets.ui_btn_delete, "ButtonDelete.xnb"),
        (&mut assets.ui_btn_fav_active, "ButtonFavoriteActive.xnb"),
        (&mut assets.ui_btn_fav_inactive, "ButtonFavoriteInactive.xnb"),
        (&mut assets.ui_btn_cloud_active, "ButtonCloudActive.xnb"),
        (&mut assets.ui_btn_cloud_inactive, "ButtonCloudInactive.xnb"),
        (&mut assets.ui_btn_rename, "ButtonRename.xnb"),
    ] {
        let p = ui_dir.join(name);
        if p.is_file() {
            *field = Some(p);
        } else {
            tracing::warn!(name, "缺少选单 UI 按钮贴图");
        }
    }
    let lang = crate::locale::detect_ui_language();
    assets.locale = crate::locale::load_install_locale(install, &lang);
    Ok(assets)
}

/// 已解析的贴图。PNG 字段留给夹具，对照在 [`ContentAssets::boot_frames`]。
#[derive(Debug, Default, Clone)]
pub struct ContentAssets {
    pub block_side: HashMap<BlockId, PathBuf>,
    pub block_top: HashMap<BlockId, PathBuf>,
    pub item_icon: HashMap<ItemId, PathBuf>,
    pub wall_tex: HashMap<WallId, PathBuf>,
    pub sky_backdrop: Option<PathBuf>,
    pub sky_stars: Option<PathBuf>,
    pub sky_body: Option<PathBuf>,
    pub sky_clouds: Option<PathBuf>,
    pub sky_hills_meadow: Option<PathBuf>,
    pub sky_hills_forest: Option<PathBuf>,
    pub sky_hills_desert: Option<PathBuf>,
    pub sky_hills_tundra: Option<PathBuf>,
    /// 启动时解码的少数安装贴图。不按夹具 ID 绑定。
    pub boot_frames: Vec<RgbaTexture>,
    /// `Tiles_{id}.xnb` 路径。键是文件名编号，不是夹具方块 ID。
    pub tile_sheets: HashMap<u32, PathBuf>,
    /// `Item_{id}.xnb` 路径。键是文件名编号，不是夹具物品 ID。
    pub item_sheets: HashMap<u32, PathBuf>,
    /// `Wall_{id}.xnb` 路径。键是文件名编号，不是夹具墙 ID。
    pub wall_sheets: HashMap<u32, PathBuf>,
    /// `NPC_{id}.xnb` 路径。键是文件名编号。
    pub npc_sheets: HashMap<u32, PathBuf>,
    /// `Player_*.xnb` 路径。
    pub player_sheets: Vec<PathBuf>,
    /// 天空色带。`Background_0.xnb`（竖条，非远景层）。
    pub forest_background: Option<PathBuf>,
    /// 标题远山。`Background_7.xnb`。
    pub title_bg_far: Option<PathBuf>,
    /// 标题中景丘。`Background_26.xnb`。
    pub title_bg_mid: Option<PathBuf>,
    /// 标题近景林带。`Background_10.xnb`。
    pub title_bg_near: Option<PathBuf>,
    /// 标题地表丘。`Background_20.xnb`。
    pub title_bg_ground: Option<PathBuf>,
    /// 标题云朵。`Cloud_N.xnb`。
    pub title_clouds: Vec<PathBuf>,
    /// 标题前景树冠条带。`Tree_Tops_0.xnb`。
    pub title_tree_tops: Option<PathBuf>,
    /// 生命心。`Heart.xnb`。
    pub hud_heart: Option<PathBuf>,
    /// 魔力星。`Mana.xnb`。
    pub hud_mana: Option<PathBuf>,
    /// 快捷栏 / 背包槽底。`Inventory_Back.xnb`。
    pub hud_inv_back: Option<PathBuf>,
    /// 标题 Logo。`Logo.xnb`。
    pub title_logo: Option<PathBuf>,
    /// 标题天体。`Sun.xnb`。
    pub title_sun: Option<PathBuf>,
    /// 月相条带。`Moon_0.xnb`（竖排多帧，绘制时只取一帧）。
    pub title_moon: Option<PathBuf>,
    /// 菜单指针。`UI/Cursor_0.xnb`。
    pub title_cursor: Option<PathBuf>,
    /// 选单播放。`UI/ButtonPlay.xnb`。
    pub ui_btn_play: Option<PathBuf>,
    /// 选单删除。`UI/ButtonDelete.xnb`。
    pub ui_btn_delete: Option<PathBuf>,
    /// 选单收藏（开）。`UI/ButtonFavoriteActive.xnb`。
    pub ui_btn_fav_active: Option<PathBuf>,
    /// 选单收藏（关）。`UI/ButtonFavoriteInactive.xnb`。
    pub ui_btn_fav_inactive: Option<PathBuf>,
    /// 选单云存档（开）。`UI/ButtonCloudActive.xnb`。
    pub ui_btn_cloud_active: Option<PathBuf>,
    /// 选单云存档（关）。`UI/ButtonCloudInactive.xnb`。
    pub ui_btn_cloud_inactive: Option<PathBuf>,
    /// 选单重命名。`UI/ButtonRename.xnb`。
    pub ui_btn_rename: Option<PathBuf>,
    /// 安装根（音效等相对路径）。
    pub install_root: Option<PathBuf>,
    /// 安装产品版本（如 `1.4.5.8`），来自 changelog / 可执行文件。
    pub install_version: Option<String>,
    /// 从 `Terraria.exe` 提取的菜单等本地化字符串。
    pub locale: crate::locale::InstallLocale,
    /// 贴图解码缓存与热更世代（克隆共享同一状态）。
    resource_cache: ResourceCache,
}

impl ContentAssets {
    pub fn empty() -> Self {
        Self::default()
    }

    /// 读取 PNG。用户安装没有 PNG。安装贴图走 XNB，不经过这里。
    pub fn load_rgba(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
        let img = RgbaImage::load_png(path).ok()?;
        Some((img.width(), img.height(), img.into_rgba()))
    }

    /// 从安装贴图路径读取 XNB，走共享解码缓存。
    pub fn decode_xnb(&self, path: &Path) -> Result<RgbaTexture, String> {
        self.resource_cache.load_xnb(path)
    }

    /// 读取 PNG 夹具图，走同一缓存。
    pub fn decode_png(&self, path: &Path) -> Option<(u32, u32, Vec<u8>)> {
        self.resource_cache.load_png(path).ok()
    }

    /// 立即轮询已解码贴图是否变化；有变化时返回 `true`。
    pub fn poll_resource_changes(&self) -> bool {
        !self.resource_cache.poll_changes().is_empty()
    }

    /// 运行时轮询（节流）；有变化时返回 `true`，调用方应丢弃并重新上传 GPU 纹理。
    pub fn poll_resource_changes_throttled(&self) -> bool {
        self.resource_cache.poll_changes_throttled()
    }

    /// 当前资源缓存世代号。
    pub fn resource_generation(&self) -> u64 {
        self.resource_cache.generation()
    }

    /// 资源缓存统计快照。
    pub fn resource_stats(&self) -> ResourceStats {
        self.resource_cache.stats()
    }

    /// 释放全部已解码 CPU 像素缓存，返回释放字节数。
    pub fn release_decoded_resources(&self) -> usize {
        self.resource_cache.release_all()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexes_numbered_names_only() {
        let dir = std::env::temp_dir().join(format!("tr-index-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Item_3.xnb"), b"x").unwrap();
        std::fs::write(dir.join("Item_12.xnb"), b"x").unwrap();
        std::fs::write(dir.join("Tiles_0.xnb"), b"x").unwrap();
        std::fs::write(dir.join("Wall_2.xnb"), b"x").unwrap();
        std::fs::write(dir.join("WallOfFlesh.xnb"), b"x").unwrap();
        std::fs::write(dir.join("NPC_9.xnb"), b"x").unwrap();
        std::fs::write(dir.join("Player_0_0.xnb"), b"x").unwrap();
        std::fs::write(dir.join("Player_1_2.xnb"), b"x").unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();

        let index = index_images(&dir).unwrap();
        assert_eq!(index.items.len(), 2);
        assert!(index.tiles.contains_key(&0));
        assert_eq!(index.walls.len(), 1);
        assert!(index.npcs.contains_key(&9));
        assert_eq!(index.players.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn boots_install_when_env_set() {
        let Ok(root) = std::env::var("TR_ORIGINAL") else {
            return;
        };
        let assets = boot_content(std::path::Path::new(&root)).expect("boot");
        assert_eq!(assets.boot_frames.len(), 3);
        for tex in &assets.boot_frames {
            assert!(tex.width > 0 && tex.height > 0);
            eprintln!("{} {}x{}", tex.name, tex.width, tex.height);
        }
    }
}
