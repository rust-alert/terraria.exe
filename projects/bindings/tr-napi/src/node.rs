//! WAE N-API 导出（feature = `node`）。

use wae_napi::{Error, Result, class, object, register_module};

use crate::host::TerrariaJsHost;

/// JS 侧宿主信息。
#[object]
pub struct JsHostInfo {
    /// 显示名。
    pub name: String,
    /// crate 版本。
    pub version: String,
    /// npm 包名。
    pub npm_package: String,
}

/// JS 侧 Terraria 宿主类。
pub struct JsTerrariaHost {
    inner: TerrariaJsHost,
}

#[class]
impl JsTerrariaHost {
    /// 创建宿主实例。
    #[constructor]
    fn new() -> Result<Self> {
        Ok(Self { inner: TerrariaJsHost::new() })
    }

    /// 返回宿主元信息。
    #[method]
    fn info(&self) -> Result<JsHostInfo> {
        let i = self.inner.info();
        Ok(JsHostInfo {
            name: i.name.to_owned(),
            version: i.version.to_owned(),
            npm_package: i.npm_package.to_owned(),
        })
    }

    /// 向量长度。
    #[method]
    fn vec2_length(&self, x: f64, y: f64) -> Result<f64> {
        Ok(self.inner.vec2_length(x, y))
    }

    /// 方块数量。
    #[method]
    fn block_count(&self) -> Result<u32> {
        Ok(self.inner.block_count())
    }

    /// 校验 `--path` 是否为安装根（不启动窗口）。
    #[method]
    fn validate_path(&self, path: String) -> Result<()> {
        self.inner.validate_path(&path).map_err(Error::new)
    }

    /// `emulate`：阻塞运行至窗口关闭。
    #[method]
    fn emulate(&self, path: String) -> Result<()> {
        self.inner.emulate(&path).map_err(Error::new)
    }

    /// 写出未压缩 XNB。
    #[method]
    fn unpack(&self, path: String, out: String, only: Vec<String>) -> Result<String> {
        self.inner.unpack(&path, &out, &only).map_err(Error::new)
    }

    /// 把贴图写成 PNG。
    #[method]
    fn extract(&self, path: String, out: String, only: Vec<String>) -> Result<String> {
        self.inner.extract(&path, &out, &only).map_err(Error::new)
    }
}

register_module![; JsTerrariaHost];
