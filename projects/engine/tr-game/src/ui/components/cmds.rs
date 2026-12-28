//! 菜单 `UiCommand`：稳定 Action 名 + 兼容数值 Custom。

/// 标题：单人模式。
pub const ACT_TITLE_SINGLE: &str = "title.single";
/// 标题：退出。
pub const ACT_TITLE_EXIT: &str = "title.exit";
/// 标题 stub 动作（与 [`ROOT_STUB_KEYS`] 一一对应）。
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
pub const CMD_CHAR_FAV: u64 = 40;
pub const CMD_CHAR_CLOUD: u64 = 41;
pub const CMD_CHAR_DELETE: u64 = 42;
pub const CMD_CHAR_PLAY_BASE: u64 = 1_000;
pub const CMD_WORLD_PLAY_BASE: u64 = 5_000;

/// 与根菜单 stub 项一一对应（跳过「单人」「退出」）。
/// 这里只存 `text.rs` 键；实际显示按当前语言查表。
pub const ROOT_STUB_KEYS: &[&str] = &[
    "stub_multiplayer",
    "stub_achievements",
    "stub_workshop",
    "stub_settings",
    "stub_credits",
];

/// 角色创建：循环选项（payload: 0 难度 / 1 发型 / 2 肤色 / 3 配色）。
pub const ACT_CHAR_OPT: &str = "char.opt";
/// 世界创建：循环选项（payload: 0 尺寸 / 1 难度 / 2 腐化猩红 / 3 切名字与种子）。
pub const ACT_WORLD_OPT: &str = "world.opt";
/// 重命名：确认。
pub const ACT_RENAME_CONFIRM: &str = "rename.confirm";
/// 重命名：取消。
pub const ACT_RENAME_CANCEL: &str = "rename.cancel";
/// 创建表单：确认。
pub const ACT_CREATE_CONFIRM: &str = "create.confirm";
/// 游玩内：保存并退出到标题。
pub const ACT_SAVE_EXIT: &str = "play.save_exit";

