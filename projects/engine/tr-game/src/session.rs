//! 标题流程会话：角色 / 世界列表来自用户存档目录，不程序化生成。
//!
//! 路径：`Documents/My Games/Terraria/{Players,Worlds}`。
//! 本阶段只列文件并记录选择；不写 `.plr` / `.wld`，也不删用户存档。

use std::path::{Path, PathBuf};

use spark_input::{Input, Key};
use tr_world::{PlrSummary, WldSummary, load_plr_summary, load_wld_summary};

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

/// 标题流程用的内存会话。
#[derive(Debug, Clone)]
pub struct GameSession {
    pub characters: Vec<SessionCharacter>,
    pub worlds: Vec<SessionWorld>,
    pub selected_character: Option<usize>,
    pub selected_world: Option<usize>,
    /// 创建界面草稿名（创建存档尚未实现时仅作占位）。
    pub name_draft: String,
}

impl Default for GameSession {
    fn default() -> Self {
        Self {
            characters: Vec::new(),
            worlds: Vec::new(),
            selected_character: None,
            selected_world: None,
            name_draft: String::new(),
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
        const MAX: usize = 16;
        if input.key_pressed(Key::Backspace) {
            self.name_draft.pop();
            return;
        }
        if self.name_draft.chars().count() >= MAX {
            return;
        }
        let shift = input.key_down(Key::LShift) || input.key_down(Key::RShift);
        let letters: [(Key, char, char); 26] = [
            (Key::A, 'a', 'A'),
            (Key::B, 'b', 'B'),
            (Key::C, 'c', 'C'),
            (Key::D, 'd', 'D'),
            (Key::E, 'e', 'E'),
            (Key::F, 'f', 'F'),
            (Key::G, 'g', 'G'),
            (Key::H, 'h', 'H'),
            (Key::I, 'i', 'I'),
            (Key::J, 'j', 'J'),
            (Key::K, 'k', 'K'),
            (Key::L, 'l', 'L'),
            (Key::M, 'm', 'M'),
            (Key::N, 'n', 'N'),
            (Key::O, 'o', 'O'),
            (Key::P, 'p', 'P'),
            (Key::Q, 'q', 'Q'),
            (Key::R, 'r', 'R'),
            (Key::S, 's', 'S'),
            (Key::T, 't', 'T'),
            (Key::U, 'u', 'U'),
            (Key::V, 'v', 'V'),
            (Key::W, 'w', 'W'),
            (Key::X, 'x', 'X'),
            (Key::Y, 'y', 'Y'),
            (Key::Z, 'z', 'Z'),
        ];
        for (key, lo, hi) in letters {
            if input.key_pressed(key) {
                self.name_draft.push(if shift { hi } else { lo });
                return;
            }
        }
        let digits: [(Key, char); 10] = [
            (Key::Digit0, '0'),
            (Key::Digit1, '1'),
            (Key::Digit2, '2'),
            (Key::Digit3, '3'),
            (Key::Digit4, '4'),
            (Key::Digit5, '5'),
            (Key::Digit6, '6'),
            (Key::Digit7, '7'),
            (Key::Digit8, '8'),
            (Key::Digit9, '9'),
        ];
        for (key, ch) in digits {
            if input.key_pressed(key) {
                self.name_draft.push(ch);
                return;
            }
        }
        if input.key_pressed(Key::Space) {
            self.name_draft.push(' ');
        }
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
            "无法定位 Documents\\My Games\\Terraria\\Players".to_string()
        })?;
        let list = list_named_files(&dir, "plr")?;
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

    /// 从安装 `Worlds` 目录刷新世界列表。
    pub fn refresh_worlds(&mut self) -> Result<(), String> {
        let dir = worlds_dir().ok_or_else(|| {
            "无法定位 Documents\\My Games\\Terraria\\Worlds".to_string()
        })?;
        let list = list_named_files(&dir, "wld")?;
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

    /// 竖切 demo：若目录里已有存档则选第一项，否则报错。
    pub fn ensure_demo_defaults(&mut self) -> Result<(), String> {
        self.refresh_characters()?;
        self.refresh_worlds()?;
        if self.characters.is_empty() {
            return Err("Players 目录没有 .plr，demo 无法选角".into());
        }
        if self.worlds.is_empty() {
            return Err("Worlds 目录没有 .wld，demo 无法选世界".into());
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
        return Err(format!("存档目录不存在：{}", dir.display()));
    }
    let mut out = Vec::new();
    let rd = std::fs::read_dir(dir).map_err(|e| format!("无法列出 {}: {e}", dir.display()))?;
    for ent in rd {
        let ent = ent.map_err(|e| format!("读取存档目录项失败：{e}"))?;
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
