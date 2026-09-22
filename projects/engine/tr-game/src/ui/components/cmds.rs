//! 菜单 `UiCommand`：稳定 Action 名 + 兼容数值 Custom。

/// 标题：单人模式。
pub const ACT_TITLE_SINGLE: &str = "title.single";
/// 标题：退出。
pub const ACT_TITLE_EXIT: &str = "title.exit";
/// 标题 stub 动作（与 [`ROOT_STUBS`] 一一对应）。
pub const ACT_TITLE_STUBS: &[&str] = &[
    "title.stub.0",
    "title.stub.1",
    "title.stub.2",
    "title.stub.3",
    "title.stub.4",
];
/// 返回上一级。
pub const ACT_BACK: &str = "menu.back";
/// 新建角色。
pub const ACT_NEW_CHARACTER: &str = "menu.new_character";
/// 新建世界。
pub const ACT_NEW_WORLD: &str = "menu.new_world";
/// 暂停：继续。
pub const ACT_PAUSE_RESUME: &str = "pause.resume";
/// 暂停：退出到标题。
pub const ACT_PAUSE_QUIT: &str = "pause.quit";
/// 角色：收藏（未实装）。
pub const ACT_CHAR_FAV: &str = "char.fav";
/// 角色：云存档（未实装）。
pub const ACT_CHAR_CLOUD: &str = "char.cloud";
/// 角色：删除提示。
pub const ACT_CHAR_DELETE: &str = "char.delete";
/// 角色：重命名（未实装）。
pub const ACT_CHAR_RENAME: &str = "char.rename";
/// 角色：仅选中高亮（payload = 列表索引）。
pub const ACT_CHAR_SELECT: &str = "char.select";
/// 角色：开始（payload = 列表索引）。
pub const ACT_CHAR_PLAY: &str = "char.play";
/// 世界：仅选中高亮（payload = 列表索引）。
pub const ACT_WORLD_SELECT: &str = "world.select";
/// 世界：开始（payload = 列表索引）。
pub const ACT_WORLD_PLAY: &str = "world.play";
/// 世界：收藏（未实装）。
pub const ACT_WORLD_FAV: &str = "world.fav";
/// 世界：云存档（未实装）。
pub const ACT_WORLD_CLOUD: &str = "world.cloud";
/// 世界：删除提示。
pub const ACT_WORLD_DELETE: &str = "world.delete";
/// 世界：重命名（未实装）。
pub const ACT_WORLD_RENAME: &str = "world.rename";

/// 兼容旧 Custom 数值。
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
