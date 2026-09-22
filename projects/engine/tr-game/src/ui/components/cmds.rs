//! 菜单 `UiCommand` 编号。

pub const CMD_TITLE_SINGLE: u64 = 1;
pub const CMD_TITLE_EXIT: u64 = 2;
pub const CMD_TITLE_STUB_BASE: u64 = 10;
pub const CMD_BACK: u64 = 20;
pub const CMD_NEW_CHARACTER: u64 = 21;
pub const CMD_NEW_WORLD: u64 = 22;
pub const CMD_PAUSE_RESUME: u64 = 30;
pub const CMD_PAUSE_QUIT: u64 = 31;
pub const CMD_CHAR_FAV: u64 = 40;
pub const CMD_CHAR_CLOUD: u64 = 41;
pub const CMD_CHAR_DELETE: u64 = 42;
pub const CMD_CHAR_PLAY_BASE: u64 = 1_000;
pub const CMD_WORLD_PLAY_BASE: u64 = 5_000;

/// 与根菜单 stub 项一一对应（跳过「单人」「退出」）。
pub const ROOT_STUBS: &[&str] = &[
    "多人模式尚未实装",
    "成就尚未实装",
    "创意工坊尚未实装",
    "设置尚未实装",
    "制作人员尚未实装",
];
