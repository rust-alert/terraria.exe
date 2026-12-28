//! 把 Terraria 状态收成 Spark 绘制命令。
//!
//! Spark 负责怎么画。这里只决定画什么。

/// 尘粒贴图。
pub(crate) mod dust;
/// 投射物贴图。
pub(crate) mod projectile;
/// 抓钩链条贴图。
pub(crate) mod grapple;
/// 游戏内 HUD。
pub(crate) mod hud;
/// 原版液体帧布局。
pub(crate) mod liquid;
/// 标题与选单屏幕。
pub(crate) mod screens;
/// 天空背景。
pub(crate) mod sky;
/// 树冠与树干绘制。
pub(crate) mod trees;
/// 世界视口。
pub(crate) mod world_view;
