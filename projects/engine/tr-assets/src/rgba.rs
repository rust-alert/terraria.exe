//! CPU 侧 RGBA8 缓冲。解码/编码走 `spark-png`，精灵 UV 走 `spark-texture`。

use std::path::Path;

use spark_types::{Color, ErrorArg, Rect, SparkError, codes};

/// 行主序 RGBA8 像素图。
#[derive(Debug, Clone)]
pub struct RgbaImage {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl RgbaImage {
    /// 从原始 RGBA8 构造；长度须为 `width * height * 4`。
    pub fn from_rgba8(width: u32, height: u32, rgba: Vec<u8>) -> Result<Self, SparkError> {
        let need = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| {
                SparkError::new(codes::image_dimension_overflow())
                    .arg("width", ErrorArg::Unsigned(width as u64))
                    .arg("height", ErrorArg::Unsigned(height as u64))
            })?;
        if rgba.len() != need {
            return Err(SparkError::new(codes::image_rgba_length_mismatch())
                .arg("expected", ErrorArg::Unsigned(need as u64))
                .arg("got", ErrorArg::Unsigned(rgba.len() as u64)));
        }
        Ok(Self { width, height, rgba })
    }

    /// 纯色图。
    pub fn solid(width: u32, height: u32, color: Color) -> Result<Self, SparkError> {
        let n = (width as usize).checked_mul(height as usize).ok_or_else(|| {
            SparkError::new(codes::image_dimension_overflow())
                .arg("width", ErrorArg::Unsigned(width as u64))
                .arg("height", ErrorArg::Unsigned(height as u64))
        })?;
        let r = (color.r.clamp(0.0, 1.0) * 255.0) as u8;
        let g = (color.g.clamp(0.0, 1.0) * 255.0) as u8;
        let b = (color.b.clamp(0.0, 1.0) * 255.0) as u8;
        let a = (color.a.clamp(0.0, 1.0) * 255.0) as u8;
        let mut rgba = Vec::with_capacity(n * 4);
        for _ in 0..n {
            rgba.extend_from_slice(&[r, g, b, a]);
        }
        Self::from_rgba8(width, height, rgba)
    }

    /// 读 PNG（Boost `media-image`）。
    pub fn load_png(path: impl AsRef<Path>) -> Result<Self, SparkError> {
        let bytes = std::fs::read(path).map_err(|e| {
            SparkError::new(codes::image_decode()).arg("message", ErrorArg::String(e.to_string().into()))
        })?;
        Self::load_png_bytes(&bytes)
    }

    /// 内存 PNG。
    pub fn load_png_bytes(bytes: &[u8]) -> Result<Self, SparkError> {
        let decoded = media_image::decode_png(bytes, media_image::DecodeLimits::unbounded()).map_err(|e| {
            SparkError::new(codes::image_decode()).arg("message", ErrorArg::String(format!("{e:?}").into()))
        })?;
        let bitmap = decoded.bitmap;
        Self::from_rgba8(bitmap.width, bitmap.height, bitmap.rgba)
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    pub fn into_rgba(self) -> Vec<u8> {
        self.rgba
    }

    /// 写出 PNG。
    pub fn save_png(&self, path: impl AsRef<Path>) -> Result<(), SparkError> {
        data_binary_png::write_png(path.as_ref(), self.width, self.height, &self.rgba).map_err(|e| {
            SparkError::new(codes::image_encode()).arg("message", ErrorArg::String(format!("{e:?}").into()))
        })
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0.0, 0.0, self.width as f32, self.height as f32)
    }

    /// 像素矩形 → 归一化 UV。
    pub fn uv_rect(&self, region: Rect) -> Result<Rect, SparkError> {
        spark_texture::Sprite::new(region).uv(self.width, self.height)
    }

    /// 采样单像素。
    pub fn pixel(&self, x: u32, y: u32) -> Result<[u8; 4], SparkError> {
        if x >= self.width || y >= self.height {
            return Err(SparkError::new(codes::image_pixel_out_of_bounds())
                .arg("x", ErrorArg::Unsigned(x as u64))
                .arg("y", ErrorArg::Unsigned(y as u64))
                .arg("width", ErrorArg::Unsigned(self.width as u64))
                .arg("height", ErrorArg::Unsigned(self.height as u64)));
        }
        let i = ((y * self.width + x) * 4) as usize;
        Ok([self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]])
    }
}
