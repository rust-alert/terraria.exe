//! 解码后的安装贴图缓存与生命周期管理。
//!
//! 只缓存 CPU 像素缓冲：按最近使用淘汰，限制总字节预算；文件时间戳或大小变化时
//! 使对应项失效并推进世代号，供渲染层丢弃/重建 GPU 纹理缓存。GPU 句柄由 Spark
//! 持有，游戏侧通过 `DrawList::release_texture` 显式交还。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use crate::rgba::RgbaImage;
use crate::xnb::{RgbaTexture, decode_texture_file};

const DEFAULT_BUDGET_BYTES: usize = 128 * 1024 * 1024;
const POLL_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileStamp {
    len: u64,
    modified: Option<SystemTime>,
}

#[derive(Debug, Clone)]
enum Payload {
    Xnb,
    Png(Vec<u8>),
}

#[derive(Debug)]
struct Entry {
    width: u32,
    height: u32,
    rgba: Arc<Vec<u8>>,
    stamp: FileStamp,
    payload: Payload,
    last_used: u64,
}

#[derive(Debug)]
struct Inner {
    entries: HashMap<PathBuf, Entry>,
    bytes: usize,
    budget_bytes: usize,
    clock: u64,
    generation: u64,
    hits: u64,
    misses: u64,
    evictions: u64,
    reloads: u64,
    last_poll: Option<Instant>,
}

/// 资源缓存计数快照。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResourceStats {
    /// 当前缓存的贴图数量。
    pub entries: usize,
    /// 当前缓存的 RGBA 字节数。
    pub bytes: usize,
    /// 缓存预算字节数。
    pub budget_bytes: usize,
    /// 资源失效/热更世代号；变化表示渲染缓存需要重建。
    pub generation: u64,
    /// 缓存命中次数。
    pub hits: u64,
    /// 缓存未命中并解码次数。
    pub misses: u64,
    /// 因预算被淘汰的次数。
    pub evictions: u64,
    /// 检测到文件变化并失效的次数。
    pub reloads: u64,
}

/// 可克隆句柄共享同一份缓存状态。
#[derive(Debug, Clone)]
pub struct ResourceCache {
    inner: Arc<Mutex<Inner>>,
}

impl Default for ResourceCache {
    fn default() -> Self {
        let budget = std::env::var("TR_ASSET_CACHE_BYTES")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(DEFAULT_BUDGET_BYTES);
        Self::with_budget(budget)
    }
}

impl ResourceCache {
    /// 使用指定字节预算创建空缓存。
    pub fn with_budget(budget_bytes: usize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                entries: HashMap::new(),
                bytes: 0,
                budget_bytes: budget_bytes.max(1),
                clock: 0,
                generation: 0,
                hits: 0,
                misses: 0,
                evictions: 0,
                reloads: 0,
                last_poll: None,
            })),
        }
    }

    fn stamp_of(path: &Path) -> Result<FileStamp, String> {
        let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(FileStamp {
            len: meta.len(),
            modified: meta.modified().ok(),
        })
    }

    fn key(path: &Path) -> PathBuf {
        std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    }

    fn touch(inner: &mut Inner) -> u64 {
        inner.clock = inner.clock.wrapping_add(1);
        inner.clock
    }

    fn remove_entry(inner: &mut Inner, key: &Path) -> Option<Entry> {
        let entry = inner.entries.remove(key)?;
        inner.bytes = inner.bytes.saturating_sub(entry.rgba.len());
        Some(entry)
    }

    fn evict_to_budget(inner: &mut Inner, keep: &Path) {
        while inner.bytes > inner.budget_bytes {
            let victim = inner
                .entries
                .iter()
                .filter(|(k, _)| k.as_path() != keep)
                .min_by_key(|(_, e)| e.last_used)
                .map(|(k, _)| k.clone());
            let Some(victim) = victim else {
                break;
            };
            if Self::remove_entry(inner, &victim).is_some() {
                inner.evictions += 1;
            }
        }
    }

    fn load(
        &self,
        path: &Path,
        payload: Payload,
        decode: impl FnOnce(&Path) -> Result<(u32, u32, Vec<u8>), String>,
    ) -> Result<(u32, u32, Vec<u8>), String> {
        let key = Self::key(path);
        let stamp = Self::stamp_of(path)?;
        let mut inner = self.inner.lock().map_err(|_| "资源缓存锁已损坏".to_string())?;
        if let Some(entry) = inner.entries.get(&key) {
            if entry.stamp == stamp && entry.payload_matches(&payload) {
                inner.hits += 1;
                let tick = Self::touch(&mut inner);
                let entry = inner.entries.get_mut(&key).expect("entry checked above");
                entry.last_used = tick;
                return Ok((entry.width, entry.height, entry.rgba.as_ref().clone()));
            }
            Self::remove_entry(&mut inner, &key);
            inner.generation = inner.generation.wrapping_add(1);
            inner.reloads += 1;
        }
        inner.misses += 1;
        let (width, height, rgba) = decode(path)?;
        let bytes = rgba.len();
        let tick = Self::touch(&mut inner);
        inner.entries.insert(
            key.clone(),
            Entry {
                width,
                height,
                rgba: Arc::new(rgba.clone()),
                stamp,
                payload,
                last_used: tick,
            },
        );
        inner.bytes += bytes;
        Self::evict_to_budget(&mut inner, &key);
        Ok((width, height, rgba))
    }

    /// 读取 XNB 贴图；相同路径且文件未变时直接命中缓存。
    pub fn load_xnb(&self, path: &Path) -> Result<RgbaTexture, String> {
        let (width, height, rgba) = self.load(path, Payload::Xnb, |p| {
            let tex = decode_texture_file(p)?;
            Ok((tex.width, tex.height, tex.rgba))
        })?;
        Ok(RgbaTexture {
            name: path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string(),
            width,
            height,
            rgba,
        })
    }

    /// 读取 PNG 贴图（夹具用）；走同一预算与失效规则。
    pub fn load_png(&self, path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
        self.load(path, Payload::Png(Vec::new()), |p| {
            let image = RgbaImage::load_png(p).map_err(|e| format!("{}: {e}", p.display()))?;
            Ok((image.width(), image.height(), image.into_rgba()))
        })
    }

    /// 立即扫描已缓存文件的元数据；变化项失效并推进世代号。
    pub fn poll_changes(&self) -> Vec<PathBuf> {
        let mut changed = Vec::new();
        let Ok(mut inner) = self.inner.lock() else {
            return changed;
        };
        let keys: Vec<PathBuf> = inner.entries.keys().cloned().collect();
        for key in keys {
            let Ok(stamp) = Self::stamp_of(&key) else {
                Self::remove_entry(&mut inner, &key);
                inner.generation = inner.generation.wrapping_add(1);
                inner.reloads += 1;
                changed.push(key);
                continue;
            };
            let stale = inner
                .entries
                .get(&key)
                .is_some_and(|entry| entry.stamp != stamp);
            if stale {
                Self::remove_entry(&mut inner, &key);
                inner.generation = inner.generation.wrapping_add(1);
                inner.reloads += 1;
                changed.push(key);
            }
        }
        inner.last_poll = Some(Instant::now());
        changed
    }

    /// 运行时轮询入口：半秒内最多扫描一次；返回是否有资源变化。
    pub fn poll_changes_throttled(&self) -> bool {
        let now = Instant::now();
        {
            let Ok(inner) = self.inner.lock() else {
                return false;
            };
            if inner
                .last_poll
                .is_some_and(|last| now.duration_since(last) < POLL_INTERVAL)
            {
                return false;
            }
        }
        !self.poll_changes().is_empty()
    }

    /// 当前世代号。
    pub fn generation(&self) -> u64 {
        self.inner.lock().map(|i| i.generation).unwrap_or(0)
    }

    /// 释放全部 CPU 像素缓存；返回释放的字节数。世代号随之推进。
    pub fn release_all(&self) -> usize {
        let Ok(mut inner) = self.inner.lock() else {
            return 0;
        };
        let freed = inner.bytes;
        inner.entries.clear();
        inner.bytes = 0;
        inner.generation = inner.generation.wrapping_add(1);
        freed
    }

    /// 读取统计快照。
    pub fn stats(&self) -> ResourceStats {
        match self.inner.lock() {
            Ok(inner) => ResourceStats {
                entries: inner.entries.len(),
                bytes: inner.bytes,
                budget_bytes: inner.budget_bytes,
                generation: inner.generation,
                hits: inner.hits,
                misses: inner.misses,
                evictions: inner.evictions,
                reloads: inner.reloads,
            },
            Err(_) => ResourceStats::default(),
        }
    }
}

impl Entry {
    fn payload_matches(&self, payload: &Payload) -> bool {
        match (&self.payload, payload) {
            (Payload::Xnb, Payload::Xnb) => true,
            (Payload::Png(_), Payload::Png(_)) => true,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tr-res-cache-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_png(path: &Path, r: u8) {
        // 2x2 PNG 由 tr-assets PNG 编码器写出。
        let rgba = vec![r, 0, 0, 255, r, 0, 0, 255, r, 0, 0, 255, r, 0, 0, 255];
        let img = RgbaImage::from_rgba8(2, 2, rgba).expect("rgba image");
        img.save_png(path).expect("save png");
    }

    #[test]
    fn cache_hits_reuses_decoded_bytes_and_reports_stats() {
        let dir = temp_dir("hit");
        let path = dir.join("a.png");
        write_png(&path, 10);
        let cache = ResourceCache::with_budget(1024);
        let a = cache.load_png(&path).unwrap();
        let b = cache.load_png(&path).unwrap();
        assert_eq!(a, b);
        let stats = cache.stats();
        assert_eq!(stats.entries, 1);
        assert_eq!(stats.misses, 1);
        assert_eq!(stats.hits, 1);
        assert_eq!(stats.bytes, 16);
        assert_eq!(stats.generation, 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn changed_file_invalidates_and_bumps_generation_once() {
        let dir = temp_dir("reload");
        let path = dir.join("a.png");
        write_png(&path, 20);
        let cache = ResourceCache::with_budget(1024);
        let first = cache.load_png(&path).unwrap();
        assert_eq!(first.2[0], 20);
        std::thread::sleep(Duration::from_millis(30));
        write_png(&path, 200);
        assert!(cache.poll_changes_throttled() || cache.generation() > 0);
        let second = cache.load_png(&path).unwrap();
        assert_eq!(second.2[0], 200);
        let stats = cache.stats();
        assert_eq!(stats.reloads, 1);
        assert_eq!(stats.generation, 1);
        assert_eq!(stats.entries, 1);
        assert_eq!(stats.bytes, 16);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn budget_evicts_least_recently_used() {
        let dir = temp_dir("lru");
        let a = dir.join("a.png");
        let b = dir.join("b.png");
        write_png(&a, 1);
        write_png(&b, 2);
        let cache = ResourceCache::with_budget(16);
        cache.load_png(&a).unwrap();
        cache.load_png(&a).unwrap();
        cache.load_png(&b).unwrap();
        let stats = cache.stats();
        assert_eq!(stats.entries, 1);
        assert_eq!(stats.bytes, 16);
        assert_eq!(stats.evictions, 1);
        // b 刚写入较新，被淘汰的应是较旧的 a；重新读 a 再次未命中并淘汰 b。
        assert_eq!(cache.stats().entries, 1);
        assert_eq!(cache.load_png(&a).unwrap().2[0], 1);
        assert_eq!(cache.stats().evictions, 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn release_all_clears_cpu_bytes_and_advances_generation() {
        let dir = temp_dir("release");
        let path = dir.join("a.png");
        write_png(&path, 3);
        let cache = ResourceCache::with_budget(1024);
        let g0 = cache.generation();
        cache.load_png(&path).unwrap();
        let freed = cache.release_all();
        assert_eq!(freed, 16);
        let stats = cache.stats();
        assert_eq!(stats.entries, 0);
        assert_eq!(stats.bytes, 0);
        assert_eq!(stats.generation, g0 + 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
