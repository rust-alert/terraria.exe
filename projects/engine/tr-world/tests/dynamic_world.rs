//! 非默认（420×180）世界的边界、光照与 RLE 写回回归。

use tr_types::{BlockId, WallId};
use tr_world::{LightMap, TILE, WldProperties, World, create_world_file, load_world_from_wld};

fn props(width: i32, height: i32) -> WldProperties {
    WldProperties {
        title: "Wide".into(),
        seed: "1".into(),
        world_gen_version: 0,
        world_id: 1,
        left_world: 0,
        right_world: (width as f32 * TILE) as i32,
        top_world: 0,
        bottom_world: (height as f32 * TILE) as i32,
        tiles_high: height,
        tiles_wide: width,
        game_mode: 0,
        seeds: Default::default(),
        creation_ticks: 0,
        spawn_x: width / 2,
        spawn_y: height / 3,
        ground_level: (height / 3) as f64,
        rock_level: (height / 2) as f64,
        time: 0.0,
        day_time: true,
        crimson: false,
    }
}

#[test]
fn wide_world_keeps_bounds_collision_and_light_beyond_420() {
    let mut w = World::blank_sized(1, "Wide", 900, 300);
    w.set(850, 250, BlockId::DIRT);
    w.set_wall(850, 250, WallId(1));
    assert_eq!(w.get(850, 250), BlockId::DIRT);
    assert_eq!(w.get_wall(850, 250), WallId(1));
    assert!(w.x_in_bounds(850));
    assert!(!w.x_in_bounds(900));
    assert_eq!(w.wrap_tx(1200), 899);
    assert_eq!(w.wrap_xf(1.0e9), 900.0 * TILE as f32 - 1.0);
    assert!(w.tile_solid_at(850, 250, 850.0 * TILE as f32 + 1.0, 250.0 * TILE as f32 + 1.0));

    let a = LightMap::build(&w, 840, 10, 860, 40, 1.0, 1.0);
    let b = LightMap::build(&w, 840, 22, 860, 40, 1.0, 1.0);
    let sa = a.sample(850, 30);
    let sb = b.sample(850, 30);
    assert!(sa.intensity() > 0.1, "宽世界 x>420 应有天光: {sa:?}");
    assert!((sa.r - sb.r).abs() < 1e-6 && (sa.b - sb.b).abs() < 1e-6, "视口上沿移动不得改变重叠区光照");
}

#[test]
fn wide_world_rle_save_roundtrip_and_shrink() {
    let mut w = World::blank_sized(2, "WideRle", 900, 300);
    for x in 0..900 {
        w.set(x, 200, BlockId::DIRT);
    }
    w.set(850, 250, BlockId::STONE);
    let path = std::env::temp_dir().join(format!("tr-wide-rle-{}.wld", std::process::id()));
    let _ = std::fs::remove_file(&path);
    create_world_file(&path, &w, &props(900, 300)).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    // 900×300 大部分为空气，RLE 后必须远小于逐格 1 字节。
    assert!(bytes.len() < 20_000, "宽世界 RLE 体积异常: {}", bytes.len());
    let loaded = load_world_from_wld(&path).unwrap();
    assert_eq!((loaded.world.width(), loaded.world.height()), (900, 300));
    assert_eq!(loaded.world.get(850, 250), BlockId::STONE);
    assert_eq!(loaded.world.get(899, 200), BlockId::DIRT);
    assert_eq!(loaded.world.get(420, 250), BlockId::AIR);
    let _ = std::fs::remove_file(&path);
}