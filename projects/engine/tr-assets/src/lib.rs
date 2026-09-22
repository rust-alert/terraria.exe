#![warn(missing_docs)]
//! Terraria 专有资源解释。
//!
//! 资源句柄、缓存、异步加载和 GPU 上传属于 Spark。

/// 从用户安装目录装载内容索引。
pub mod content_boot;
/// 把安装内容解包到调用方指定目录。
pub mod content_export;
/// 安装根目录检查。
pub mod install;
/// CPU RGBA 像素缓冲。
pub mod rgba;
/// 图集名称与编号映射。
pub mod sheets;
/// XNB 解码。
pub mod xnb;
/// 安装可执行文件内嵌本地化。
pub mod locale;

pub use content_boot::{
    MOD_LOAD_STATUS, ContentAssets, ImageIndex, ModLoad, boot_content, index_images,
    load_original_mods,
};
pub use content_export::{ExportReport, extract_content, unpack_content};
pub use locale::{InstallLocale, detect_ui_language, load_install_locale};
pub use rgba::RgbaImage;
pub use xnb::{
    PcmSound, RgbaTexture, TextureFailKind, classify_texture_error, decode_sound_file,
    decode_texture_file, decode_texture_xnb, unpack_xnb,
};
