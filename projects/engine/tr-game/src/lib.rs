#![warn(missing_docs)]
//! Terraria 游戏逻辑库。
//!
//! **禁止** `cargo run` / 独立 `main` 启动。产品入口是 npm CLI：
//!
//! ```text
//! terraria emulate --path <Terraria 安装目录>
//! terraria unpack --path <安装根> --out <目录>
//! terraria extract --path <安装根> --out <目录>
//! ```
//!
//! 窗口只由 `emulate` 打开。`unpack` / `extract` 不启动游戏。
//! 由 `@game-gpt/terraria` → `tr-napi` → 本库。

mod resources;
mod runtime;
mod state;
mod coin;
mod container;
mod craft;
mod demo;
mod entity_id;
mod enemy;
mod fx;
mod grapple;
mod hud_chrome;
mod icons;
mod loot;
mod minimap;
mod npc;
mod observe_product;
#[cfg(test)]
mod product_probes;
#[cfg(test)]
mod product_scenario;
mod palette;
mod play;
mod player;
mod proof;
mod save;
mod render;
mod session;
mod sfx;
mod shop;
mod text;
mod sprite_sheet;
mod tiles;
mod title_chrome;
mod ui;
mod use_item;
mod weapon;

use std::path::{Path, PathBuf};

use spark_engine::{FrameLoopConfig, SparkRuntime, run_runtime_with};
use spark_renderer::WindowConfig;

pub use tr_assets::content_boot::{MOD_LOAD_STATUS, ModLoad, load_original_mods};
pub use tr_assets::content_export::{extract_content, unpack_content};
pub use observe_product::{PRODUCT_OBSERVER_SCHEMA, ProductSnapshot, first_snapshot_diff, product_snapshot};
#[cfg(test)]
pub use product_probes::install_product_probes;
#[cfg(test)]
pub use product_scenario::{TerrariaHarnessResolver, TerrariaHarnessScenario, run_terraria_harness_smoke};

use crate::resources::TerrariaState;
use crate::runtime::TerrariaNativePlugin;

/// `terraria emulate --path` 的运行参数。
#[derive(Debug, Clone)]
pub struct EmulateOptions {
    /// Terraria 安装根目录（须含 `Content/`）。
    pub original_path: PathBuf,
}

impl EmulateOptions {
    pub fn new(original_path: impl Into<PathBuf>) -> Self {
        Self {
            original_path: original_path.into(),
        }
    }
}

/// 校验用户安装目录。失败时返回可读错误（供 CLI / napi）。
pub fn validate_original_install(path: &Path) -> Result<(), String> {
    if !path.is_dir() {
        return Err(format!(
            "安装路径不是目录：{}。请传入已安装的 Terraria 根目录。",
            path.display()
        ));
    }
    let content = path.join("Content");
    if !content.is_dir() {
        return Err(format!(
            "未找到 Content/：{}。必须指向 Terraria 安装根（含 Content）。",
            path.display()
        ));
    }
    let images = content.join("Images");
    if !images.is_dir() {
        return Err(format!(
            "未找到 Content/Images/：{}。请确认这是完整 Terraria 安装。",
            path.display()
        ));
    }
    Ok(())
}

/// 唯一游戏启动入口：校验安装路径后打开窗口并阻塞至退出。
pub fn run_emulate(opts: EmulateOptions) -> Result<(), String> {
    validate_original_install(&opts.original_path)?;

    // 不修改进程环境：内容根通过 `EmulateOptions`→`boot_content` 显式传入。
    // 若宿主已初始化全局 subscriber，则保留宿主的 logger，不重复 init。
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();

    tracing::info!(
        path = %opts.original_path.display(),
        "terraria emulate：安装路径已确认"
    );

    let assets = tr_assets::content_boot::boot_content(&opts.original_path)?;
    let mut state = TerrariaState::new();
    text::register_install_locale(&assets.locale);
    state.content_assets = assets;
    let mut runtime = SparkRuntime::new();
    runtime.insert_resource(state);
    runtime.register_native(&TerrariaNativePlugin);

    // 统一使用 Spark 固定 60 Hz 逻辑步；窗口帧率只决定每帧推进 0..=5 个子步。
    run_runtime_with(
        WindowConfig {
            title: "Terraria".into(),
            width: 1280,
            height: 720,
            clear_color: [0.12, 0.05, 0.18, 1.0],
        },
        runtime,
        FrameLoopConfig::fixed_hz(60, 5),
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod runtime_qa;
#[cfg(test)]
mod audio_qa;
#[cfg(test)]
mod picture_qa;
#[cfg(test)]
mod input_qa;
