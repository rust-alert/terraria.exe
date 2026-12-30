//! 标题流程会话：角色 / 世界列表来自用户存档目录，不程序化生成。
//!
//! 路径：`Documents/My Games/Terraria/{Players,Worlds}`。
//! 本阶段只列文件并记录选择；不写 `.plr` / `.wld`，也不删用户存档。

use std::path::{Path, PathBuf};

use spark_input::{Input, Key};
use tr_world::{
    OptionalFavorite, PlrColors, PlrItemSlot, PlrLoadout, PlrSummary, WldProperties, WldSummary,
    create_plr_file, create_world_file, load_plr_loadout, load_plr_summary, load_wld_summary,
    load_world_from_wld, save_plr_favorite, save_plr_loadout, save_world_favorite, save_world_to_wld,
};

/// 安装玩家存档条目（`.plr`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionCharacter {
    pub name: String,
    pub path: PathBuf,
    /// 从 `.plr` 读出的选角卡片字段；解密失败时为 `None`。
    pub summary: Option<PlrSummary>,
}

/// 世界存档条目（`.wld`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionWorld {
    pub name: String,
    pub path: PathBuf,
    /// 从 `.wld` 文件头读出的选世界卡片字段；解析失败时为 `None`。
    pub summary: Option<WldSummary>,
}

/// 存档列表操作对象。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveKind {
    Character,
    World,
}

/// 标题流程用的内存会话。
#[derive(Debug, Clone)]
pub struct GameSession {
    pub characters: Vec<SessionCharacter>,
    pub worlds: Vec<SessionWorld>,
    pub selected_character: Option<usize>,
    pub selected_world: Option<usize>,
    /// 创建 / 重命名界面的草稿名。
    pub name_draft: String,
    /// 世界创建界面的种子草稿。
    pub seed_draft: String,
    /// 世界创建界面当前焦点：true 编辑种子，false 编辑世界名。
    pub edit_seed: bool,
    pub char_difficulty: u8,
    pub char_hair: i32,
    pub char_skin: u8,
    pub char_colors: u8,
    pub world_size: u8,
    pub world_mode: u8,
    pub world_crimson: bool,
    pub rename_target: Option<(SaveKind, usize)>,
    pub pending_delete: Option<(SaveKind, usize)>,
}

impl Default for GameSession {
    fn default() -> Self {
        Self {
            characters: Vec::new(),
            worlds: Vec::new(),
            selected_character: None,
            selected_world: None,
            name_draft: String::new(),
            seed_draft: String::new(),
            edit_seed: false,
            char_difficulty: 0,
            char_hair: 0,
            char_skin: 0,
            char_colors: 0,
            world_size: 0,
            world_mode: 0,
            world_crimson: false,
            rename_target: None,
            pending_delete: None,
        }
    }
}

impl GameSession {
    pub fn begin_name_draft(&mut self, preset: &str) {
        self.name_draft = preset.to_string();
    }

    pub fn clear_draft(&mut self) {
        self.name_draft.clear();
    }

    /// 字母 / 数字 / 空格 / Backspace 编辑草稿名。
    pub fn edit_name_draft(&mut self, input: &Input) {
        edit_text_input(input, &mut self.name_draft, 16);
    }

    /// 世界创建界面的种子输入（字母 / 数字 / 空格 / 下划线风格同上）。
    pub fn edit_seed_draft(&mut self, input: &Input) {
        edit_text_input(input, &mut self.seed_draft, 32);
    }

    pub fn trimmed_draft(&self) -> String {
        self.name_draft.trim().to_string()
    }

    pub fn current_character(&self) -> Option<&SessionCharacter> {
        self.selected_character
            .and_then(|i| self.characters.get(i))
    }

    pub fn current_world(&self) -> Option<&SessionWorld> {
        self.selected_world.and_then(|i| self.worlds.get(i))
    }

    /// 从安装 `Players` 目录刷新角色列表。
    pub fn refresh_characters(&mut self) -> Result<(), String> {
        let dir = players_dir().ok_or_else(|| {
            "UI.ErrPlayersDir".to_string()
        })?;
        self.recover_both_save_dirs()?;
        self.refresh_characters_in(&dir)
    }

    /// 从安装 `Worlds` 目录刷新世界列表。
    pub fn refresh_worlds(&mut self) -> Result<(), String> {
        let dir = worlds_dir().ok_or_else(|| {
            "UI.ErrWorldsDir".to_string()
        })?;
        self.recover_both_save_dirs()?;
        self.refresh_worlds_in(&dir)
    }

    /// 启动列表刷新前同时扫描角色目录与世界目录：世界侧车日志可能引用
    /// 已暂时消失的 `.plr`，因此不能只扫描当前目录。
    pub fn recover_both_save_dirs(&self) -> Result<(), String> {
        if let Some(players) = players_dir() {
            crate::state::recover_pending_bundles_in(&players)?;
        }
        if let Some(worlds) = worlds_dir() {
            crate::state::recover_pending_bundles_in(&worlds)?;
        }
        Ok(())
    }

    /// 从显式角色/世界目录刷新列表（隔离测试/安装检查用），先恢复两侧日志再枚举。
    pub fn refresh_all_in(&mut self, players: &Path, worlds: &Path) -> Result<(), String> {
        crate::state::recover_pending_bundles_in(players)?;
        crate::state::recover_pending_bundles_in(worlds)?;
        self.refresh_characters_in(players)?;
        self.refresh_worlds_in(worlds)
    }

    /// 从指定角色目录刷新列表：先恢复未完成保存事务，再枚举正式 `.plr`。
    pub fn refresh_characters_in(&mut self, dir: &Path) -> Result<(), String> {
        crate::state::recover_pending_bundles_in(dir)?;
        let list = list_named_files(dir, "plr")?;
        let prev = self
            .current_character()
            .map(|c| c.path.clone());
        self.characters = list
            .into_iter()
            .map(|(name, path)| {
                let summary = load_plr_summary(&path).ok();
                let name = summary
                    .as_ref()
                    .map(|s| s.name.clone())
                    .unwrap_or(name);
                SessionCharacter {
                    name,
                    path,
                    summary,
                }
            })
            .collect();
        self.selected_character = prev.and_then(|p| {
            self.characters
                .iter()
                .position(|c| c.path == p)
        });
        Ok(())
    }

    /// 从指定世界目录刷新列表：先恢复未完成保存事务，再枚举正式 `.wld`。
    pub fn refresh_worlds_in(&mut self, dir: &Path) -> Result<(), String> {
        crate::state::recover_pending_bundles_in(dir)?;
        let list = list_named_files(dir, "wld")?;
        let prev = self.current_world().map(|w| w.path.clone());
        self.worlds = list
            .into_iter()
            .map(|(name, path)| {
                let summary = load_wld_summary(&path).ok();
                let name = summary
                    .as_ref()
                    .map(|s| s.title.clone())
                    .unwrap_or(name);
                SessionWorld {
                    name,
                    path,
                    summary,
                }
            })
            .collect();
        self.selected_world = prev.and_then(|p| self.worlds.iter().position(|w| w.path == p));
        Ok(())
    }

    /// 进入角色创建页并重置草稿与选项。
    pub fn begin_character_create(&mut self) {
        self.name_draft.clear();
        self.char_difficulty = 0;
        self.char_hair = 0;
        self.char_skin = 0;
        self.char_colors = 0;
        self.rename_target = None;
        self.pending_delete = None;
    }

    /// 进入世界创建页并重置草稿与选项。
    pub fn begin_world_create(&mut self) {
        self.name_draft.clear();
        self.seed_draft.clear();
        self.edit_seed = false;
        self.world_size = 0;
        self.world_mode = 0;
        self.world_crimson = false;
        self.rename_target = None;
        self.pending_delete = None;
    }

    /// 按当前草稿创建角色文件并选中新角色。返回列表索引。
    pub fn create_character(&mut self) -> Result<usize, String> {
        let name = self.trimmed_draft();
        if name.is_empty() {
            return Err("UI.ErrNameEmpty".into());
        }
        let dir = players_dir().ok_or_else(|| "UI.ErrPlayersDir".to_string())?;
        let stem = safe_file_stem(&name);
        let path = dir.join(format!("{stem}.plr"));
        if path.exists() {
            return Err(format!("UI.ErrCharExists|{name}"));
        }
        let mut inv = vec![PlrItemSlot { net_id: 0, stack: 0, prefix: 0, favorite: false }; 58];
        inv[0] = PlrItemSlot { net_id: 3507, stack: 1, prefix: 0, favorite: false }; // Copper Shortsword
        inv[1] = PlrItemSlot { net_id: 3509, stack: 1, prefix: 0, favorite: false }; // Copper Pickaxe
        inv[2] = PlrItemSlot { net_id: 3506, stack: 1, prefix: 0, favorite: false }; // Copper Axe
        let colors = color_preset(self.char_colors);
        let loadout = PlrLoadout {
            summary: PlrSummary {
                name: name.clone(),
                difficulty: self.char_difficulty.min(3),
                playtime_ticks: 0,
                life: 100,
                max_life: 100,
                mana: 20,
                max_mana: 20,
                favorite: false,
            },
            inventory: inv,
            armor_slots: vec![PlrItemSlot { net_id: 0, stack: 0, prefix: 0, favorite: false }; 20],
            dye_slots: vec![PlrItemSlot { net_id: 0, stack: 0, prefix: 0, favorite: false }; 10],
            hair_style: self.char_hair.max(0),
            skin_variant: self.char_skin.min(11),
            colors,
        };
        create_plr_file(&path, &loadout, false).map_err(|e| save_failed(e))?;
        self.refresh_characters()?;
        let idx = self.characters.iter().position(|c| c.path == path).unwrap_or(0);
        self.selected_character = Some(idx);
        self.pending_delete = None;
        Ok(idx)
    }

    /// 按当前草稿生成并写出世界文件，随后选中新世界。返回列表索引。
    pub fn create_world(&mut self) -> Result<usize, String> {
        let name = self.trimmed_draft();
        if name.is_empty() {
            return Err("UI.ErrNameEmpty".into());
        }
        let dir = worlds_dir().ok_or_else(|| "UI.ErrWorldsDir".to_string())?;
        let stem = safe_file_stem(&name);
        let path = dir.join(format!("{stem}.wld"));
        if path.exists() {
            return Err(format!("UI.ErrWorldExists|{name}"));
        }
        let seed_text = if self.seed_draft.trim().is_empty() {
            format!("{}", random_seed())
        } else {
            self.seed_draft.trim().to_string()
        };
        let seed = parse_seed(&seed_text);
        let (w, h) = match self.world_size {
            1 => (6400, 1800),
            2 => (8400, 2400),
            _ => (4200, 1200),
        };
        let world = tr_world::World::generate_sized(seed, name.clone(), w, h);
        let now = unix_ticks();
        let props = WldProperties {
            title: name.clone(),
            seed: seed_text,
            world_gen_version: 0,
            world_id: (seed & 0x7fff_ffff) as i32,
            left_world: 0,
            right_world: w * 16,
            top_world: 0,
            bottom_world: h * 16,
            tiles_high: h,
            tiles_wide: w,
            game_mode: self.world_mode.min(3) as i32,
            seeds: Default::default(),
            creation_ticks: now,
            spawn_x: world.spawn_tx,
            spawn_y: world.spawn_ty,
            ground_level: world.surface_level as f64,
            rock_level: world.rock_level as f64,
            time: 0.0,
            day_time: true,
            crimson: self.world_crimson,
        };
        create_world_file(&path, &world, &props).map_err(|e| save_failed(e))?;
        self.refresh_worlds()?;
        let idx = self.worlds.iter().position(|e| e.path == path).unwrap_or(0);
        self.selected_world = Some(idx);
        self.pending_delete = None;
        Ok(idx)
    }

    /// 进入重命名态：载入当前名字到草稿。
    pub fn begin_rename(&mut self, kind: SaveKind, index: usize) {
        let name = match kind {
            SaveKind::Character => self.characters.get(index).map(|c| c.name.clone()),
            SaveKind::World => self.worlds.get(index).map(|w| w.name.clone()),
        };
        if let Some(n) = name {
            self.name_draft = n;
            self.rename_target = Some((kind, index));
            self.pending_delete = None;
        }
    }

    /// 提交重命名：同步更新文件内容标题与文件名。
    pub fn commit_rename(&mut self) -> Result<(), String> {
        let Some((kind, index)) = self.rename_target else {
            return Ok(());
        };
        let new_name = self.trimmed_draft();
        if new_name.is_empty() {
            return Err("UI.ErrNameEmpty".into());
        }
        match kind {
            SaveKind::Character => {
                let old = self.characters.get(index).ok_or("UI.ErrCharIndex")?.path.clone();
                let dir = old.parent().ok_or("UI.ErrPlayersDir")?;
                let new_path = dir.join(format!("{}.plr", safe_file_stem(&new_name)));
                if new_path != old && new_path.exists() {
                    return Err(format!("UI.ErrCharExists|{new_name}"));
                }
                if new_path != old {
                    std::fs::copy(&old, &new_path).map_err(|e| save_failed(e))?;
                }
                let mut load = load_plr_loadout(&new_path).map_err(|e| save_failed(e))?;
                load.summary.name = new_name.clone();
                save_plr_loadout(&new_path, &load, OptionalFavorite::Keep).map_err(|e| save_failed(e))?;
                if new_path != old {
                    let _ = std::fs::remove_file(&old);
                }
                self.refresh_characters()?;
                self.selected_character = self.characters.iter().position(|c| c.path == new_path);
            }
            SaveKind::World => {
                let old = self.worlds.get(index).ok_or("UI.ErrWorldIndex")?.path.clone();
                let dir = old.parent().ok_or("UI.ErrWorldsDir")?;
                let new_path = dir.join(format!("{}.wld", safe_file_stem(&new_name)));
                if new_path != old && new_path.exists() {
                    return Err(format!("UI.ErrWorldExists|{new_name}"));
                }
                let loaded = load_world_from_wld(&old).map_err(|e| save_failed(e))?;
                if new_path != old {
                    std::fs::copy(&old, &new_path).map_err(|e| save_failed(e))?;
                }
                save_world_to_wld(&new_path, &loaded.world, &loaded.props, Some(&new_name)).map_err(|e| save_failed(e))?;
                if new_path != old {
                    let _ = std::fs::remove_file(&old);
                }
                self.refresh_worlds()?;
                self.selected_world = self.worlds.iter().position(|w| w.path == new_path);
            }
        }
        self.rename_target = None;
        self.name_draft.clear();
        Ok(())
    }

    /// 取消重命名。
    pub fn cancel_rename(&mut self) {
        self.rename_target = None;
        self.name_draft.clear();
    }

    /// 切换收藏位并写回文件；角色改 `.plr` 收藏位，世界改 header 标志位。
    pub fn toggle_favorite(&mut self, kind: SaveKind, index: usize) -> Result<bool, String> {
        match kind {
            SaveKind::Character => {
                let ch = self.characters.get(index).ok_or("UI.ErrCharIndex")?;
                let next = !ch.summary.as_ref().map(|s| s.favorite).unwrap_or(false);
                save_plr_favorite(&ch.path, next).map_err(|e| save_failed(e))?;
                self.refresh_characters()?;
                Ok(next)
            }
            SaveKind::World => {
                let w = self.worlds.get(index).ok_or("UI.ErrWorldIndex")?;
                let next = !w.summary.as_ref().map(|s| s.favorite).unwrap_or(false);
                save_world_favorite(&w.path, next).map_err(|e| save_failed(e))?;
                self.refresh_worlds()?;
                Ok(next)
            }
        }
    }

    /// 二次确认删除：第二次调用同一目标时把文件移入 `Trash` 子目录。
    /// 返回 `true` 表示已移走，`false` 表示等待再次确认。
    pub fn request_delete(&mut self, kind: SaveKind, index: usize) -> Result<bool, String> {
        if self.pending_delete != Some((kind, index)) {
            self.pending_delete = Some((kind, index));
            return Ok(false);
        }
        self.pending_delete = None;
        let path = match kind {
            SaveKind::Character => self.characters.get(index).ok_or("UI.ErrCharIndex")?.path.clone(),
            SaveKind::World => self.worlds.get(index).ok_or("UI.ErrWorldIndex")?.path.clone(),
        };
        let root = terraria_saves_root().ok_or("UI.ErrSaveRoot")?;
        let trash = root.join("Trash");
        std::fs::create_dir_all(&trash).map_err(|e| save_failed(e))?;
        let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("save.dat");
        let mut dest = trash.join(fname);
        if dest.exists() {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            dest = trash.join(format!("{stamp}-{fname}"));
        }
        std::fs::rename(&path, &dest).map_err(|e| save_failed(e))?;
        match kind {
            SaveKind::Character => {
                self.refresh_characters()?;
                self.selected_character = self.characters.first().map(|_| 0);
            }
            SaveKind::World => {
                self.refresh_worlds()?;
                self.selected_world = self.worlds.first().map(|_| 0);
            }
        }
        Ok(true)
    }

    /// 竖切 demo：若目录里已有存档则选第一项，否则报错。
    pub fn ensure_demo_defaults(&mut self) -> Result<(), String> {
        self.refresh_characters()?;
        self.refresh_worlds()?;
        if self.characters.is_empty() {
            return Err("UI.ErrNoPlayers".into());
        }
        if self.worlds.is_empty() {
            return Err("UI.ErrNoWorlds".into());
        }
        self.selected_character = Some(0);
        self.selected_world = Some(0);
        Ok(())
    }
}

fn terraria_saves_root() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    Some(
        PathBuf::from(home)
            .join("Documents")
            .join("My Games")
            .join("Terraria"),
    )
}

fn players_dir() -> Option<PathBuf> {
    Some(terraria_saves_root()?.join("Players"))
}

fn worlds_dir() -> Option<PathBuf> {
    Some(terraria_saves_root()?.join("Worlds"))
}

fn list_named_files(dir: &Path, ext: &str) -> Result<Vec<(String, PathBuf)>, String> {
    if !dir.is_dir() {
        return Err("UI.ErrSavesDir".into());
    }
    let mut out = Vec::new();
    let rd = std::fs::read_dir(dir).map_err(|_| "UI.ErrListDir".to_string())?;
    for ent in rd {
        let ent = ent.map_err(|_| "UI.ErrListDir".to_string())?;
        let path = ent.path();
        if path.extension().and_then(|s| s.to_str()) != Some(ext) {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unnamed")
            .to_string();
        out.push((name, path));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

/// 把底层存档错误写入日志，界面只显示本地化的“保存失败”键。
fn save_failed(error: impl std::fmt::Display) -> String {
    tracing::warn!(error = %error, "save operation failed");
    "UI.ErrSaveFailed".to_string()
}

fn edit_text_input(input: &Input, target: &mut String, max: usize) {
    if input.key_pressed(Key::Backspace) {
        target.pop();
        return;
    }
    if target.chars().count() >= max {
        return;
    }
    let shift = input.key_down(Key::LShift) || input.key_down(Key::RShift);
    let letters: [(Key, char, char); 26] = [
        (Key::A, 'a', 'A'), (Key::B, 'b', 'B'), (Key::C, 'c', 'C'), (Key::D, 'd', 'D'),
        (Key::E, 'e', 'E'), (Key::F, 'f', 'F'), (Key::G, 'g', 'G'), (Key::H, 'h', 'H'),
        (Key::I, 'i', 'I'), (Key::J, 'j', 'J'), (Key::K, 'k', 'K'), (Key::L, 'l', 'L'),
        (Key::M, 'm', 'M'), (Key::N, 'n', 'N'), (Key::O, 'o', 'O'), (Key::P, 'p', 'P'),
        (Key::Q, 'q', 'Q'), (Key::R, 'r', 'R'), (Key::S, 's', 'S'), (Key::T, 't', 'T'),
        (Key::U, 'u', 'U'), (Key::V, 'v', 'V'), (Key::W, 'w', 'W'), (Key::X, 'x', 'X'),
        (Key::Y, 'y', 'Y'), (Key::Z, 'z', 'Z'),
    ];
    for (key, lo, hi) in letters {
        if input.key_pressed(key) {
            target.push(if shift { hi } else { lo });
            return;
        }
    }
    let digits: [(Key, char); 10] = [
        (Key::Digit0, '0'), (Key::Digit1, '1'), (Key::Digit2, '2'), (Key::Digit3, '3'),
        (Key::Digit4, '4'), (Key::Digit5, '5'), (Key::Digit6, '6'), (Key::Digit7, '7'),
        (Key::Digit8, '8'), (Key::Digit9, '9'),
    ];
    for (key, ch) in digits {
        if input.key_pressed(key) {
            target.push(ch);
            return;
        }
    }
    if input.key_pressed(Key::Space) {
        target.push(' ');
    }
}
fn safe_file_stem(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').to_string();
    if trimmed.is_empty() { "save".into() } else { trimmed }
}

fn color_preset(idx: u8) -> PlrColors {
    let mut c = PlrColors::default();
    match idx % 4 {
        1 => { c.shirt = [120, 165, 205]; c.undershirt = [210, 225, 235]; c.pants = [85, 95, 135]; }
        2 => { c.hair = [70, 45, 30]; c.shirt = [95, 140, 95]; c.pants = [120, 95, 60]; }
        3 => { c.hair = [210, 190, 120]; c.shirt = [160, 85, 125]; c.pants = [60, 70, 110]; }
        _ => {}
    }
    c
}

fn random_seed() -> u64 {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x1234_5678);
    t ^ (std::process::id() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

fn parse_seed(text: &str) -> u64 {
    if let Ok(n) = text.trim().parse::<u64>() {
        return n;
    }
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in text.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn unix_ticks() -> i64 {
    let unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as i128)
        .unwrap_or(0);
    (621_355_968_000_000_000i128 + unix / 100).min(i64::MAX as i128) as i64
}