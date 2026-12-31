//! TR-9G 隔离用户档案夹具：在调用方指定的 USERPROFILE 下创建自有角色与世界。
//!
//! 仅用于验收，不是正式安装包内容；绝不指向真实用户目录。

use std::path::PathBuf;

use tr_world::{
    PlrColors, PlrItemSlot, PlrLoadout, PlrSummary, WldProperties, World, create_plr_file,
    create_world_file,
};

fn main() -> Result<(), String> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .ok_or("missing USERPROFILE")?;
    let root = home.join("Documents").join("My Games").join("Terraria");
    let players = root.join("Players");
    let worlds = root.join("Worlds");
    std::fs::create_dir_all(&players).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&worlds).map_err(|e| e.to_string())?;

    let empty = PlrItemSlot { net_id: 0, stack: 0, prefix: 0, favorite: false };
    let mut inv = vec![empty; 58];
    inv[0] = PlrItemSlot { net_id: 3507, stack: 1, prefix: 0, favorite: false };
    inv[1] = PlrItemSlot { net_id: 3509, stack: 1, prefix: 0, favorite: false };
    inv[2] = PlrItemSlot { net_id: 3506, stack: 1, prefix: 0, favorite: false };
    let loadout = PlrLoadout {
        summary: PlrSummary {
            name: "TR9G".into(),
            difficulty: 0,
            playtime_ticks: 0,
            life: 100,
            max_life: 100,
            mana: 20,
            max_mana: 20,
            favorite: false,
        },
        inventory: inv,
        armor_slots: vec![empty; 20],
        dye_slots: vec![empty; 10],
        hair_style: 0,
        skin_variant: 0,
        colors: PlrColors::default(),
    };
    let plr = players.join("TR9G.plr");
    create_plr_file(&plr, &loadout, false).map_err(|e| format!("plr: {e}"))?;

    let seed = 7u64;
    let name = "TR9G".to_string();
    let (w, h) = (4200i32, 1200i32);
    let world = World::generate_sized(seed, name.clone(), w, h);
    let props = WldProperties {
        title: name.clone(),
        seed: seed.to_string(),
        world_gen_version: 0,
        world_id: (seed & 0x7fff_ffff) as i32,
        left_world: 0,
        right_world: w * 16,
        top_world: 0,
        bottom_world: h * 16,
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
    };
    let wld = worlds.join("TR9G.wld");
    create_world_file(&wld, &world, &props).map_err(|e| format!("wld: {e}"))?;
    println!("SEEDED {} {}", plr.display(), wld.display());
    Ok(())
}
