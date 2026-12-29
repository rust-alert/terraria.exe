//! release 探针：生成中/大世界、RLE 写回、重新载入并记录耗时与体积。
//! 运行：cargo +nightly-2026-11-07 test --release -p tr-world --test medium_large_probe -- --ignored --nocapture
//! 设置 `TR_PROBE_OUT_DIR` 可把生成的 `medium.wld` / `large.wld` 另存到该目录，供隐藏桌面复验使用。

use std::time::Instant;
use tr_content::queries::BlockQueries;
use tr_world::{TILE, WldProperties, World, create_world_file, load_world_from_wld};

fn props(world: &World, title: &str) -> WldProperties {
    let (w, h) = (world.width(), world.height());
    WldProperties {
        title: title.into(),
        seed: "1234".into(),
        world_gen_version: 0,
        world_id: 1234,
        left_world: 0,
        right_world: (w as f32 * TILE) as i32,
        top_world: 0,
        bottom_world: (h as f32 * TILE) as i32,
        tiles_high: h,
        tiles_wide: w,
        game_mode: 0,
        seeds: Default::default(),
        creation_ticks: 0,
        spawn_x: world.spawn_tx,
        spawn_y: world.spawn_ty,
        ground_level: world.surface_level as f64,
        rock_level: world.rock_level as f64,
        time: 0.0,
        day_time: true,
        crimson: false,
    }
}

#[test]
#[ignore]
fn generate_rle_save_reload_medium_and_large() {
    for (name, w, h) in [("medium", 6400, 1800), ("large", 8400, 2400)] {
        let t = Instant::now();
        let world = World::generate_sized(1234, name, w, h);
        let gen_ms = t.elapsed().as_millis();
        assert_eq!((world.width(), world.height()), (w, h));
        let (sx, sy) = world.spawn_pos();
        assert!(sx > 0.0 && sx < world.pixel_w() && sy > 0.0 && sy < world.pixel_h());
        assert!(world.get(w / 3, h / 2).solid() || world.get(w / 3, h / 2).blocks_light());

        let path = std::env::temp_dir().join(format!("tr-{name}-probe-{}.wld", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let t = Instant::now();
        create_world_file(&path, &world, &props(&world, name)).unwrap();
        let save_ms = t.elapsed().as_millis();
        let size = std::fs::metadata(&path).unwrap().len();

        let t = Instant::now();
        let loaded = load_world_from_wld(&path).unwrap();
        let load_ms = t.elapsed().as_millis();
        assert_eq!((loaded.world.width(), loaded.world.height()), (w, h));
        assert_eq!(
            (loaded.world.spawn_tx, loaded.world.spawn_ty),
            (world.spawn_tx, world.spawn_ty),
            "{name} 落盘出生点必须与真实地表坐标一致"
        );
        for gx in 0..20 {
            for gy in 0..10 {
                let x = (gx * (w - 1) / 19).clamp(0, w - 1);
                let y = (gy * (h - 1) / 9).clamp(0, h - 1);
                assert_eq!(loaded.world.get(x, y), world.get(x, y), "{name} tile ({x},{y})");
            }
        }
        eprintln!(
            "PROBE {name} {w}x{h}: gen={gen_ms}ms save_rle={save_ms}ms load={load_ms}ms size={} bytes",
            size
        );
        if let Some(dir) = std::env::var_os("TR_PROBE_OUT_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).unwrap();
            let out = dir.join(format!("{name}.wld"));
            std::fs::copy(&path, &out).unwrap();
            eprintln!("PROBE kept {name} at {}", out.display());
        }
        let _ = std::fs::remove_file(&path);
    }
}