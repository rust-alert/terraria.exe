// Permanent regression: no game host, install, saves, or renderer.
// Verifies underwater light attenuation, no reverse brightening from submerged solids,
// sky/dark controls, and viewport independence of the solver.
use tr_types::BlockId;
use tr_world::{FluidLevel, LightMap, World};

fn pump(w: &mut World, floor: i32, cap: bool) {
    let x = 200;
    for tx in 160..=240 {
        for y in 0..=105 {
            if cap && y == 7 || y >= floor {
                w.set(tx, y, BlockId::STONE);
            } else if y < 12 {
                w.set(tx, y, BlockId::AIR);
            } else {
                w.set_water(tx, y, FluidLevel::SOURCE);
            }
        }
    }
    let _ = x;
}

#[test]
fn light_audit() {
    let x = 200;
    let mut rows: Vec<String> = Vec::new();
    let mut memo = std::collections::HashMap::new();
    for (case, floor, cap, sky, view_top, view_bottom) in [
        ("deep", 100, false, 1.0, 8, 48),
        ("deep_shift", 100, false, 1.0, 32, 48),
        ("stone", 36, false, 1.0, 8, 48),
        ("roof", 36, true, 1.0, 8, 48),
        ("night_control", 36, false, 0.0, 8, 48),
        ("shifted", 36, false, 1.0, 32, 48),
        ("low_floor", 36, false, 1.0, 8, 20),
    ] {
        let mut w = World::generate(7);
        pump(&mut w, floor, cap);
        let m = LightMap::build(&w, x - 4, view_top, x + 4, view_bottom, sky, 1.0);
        let at = |y: i32| m.sample(x, y).b;
        rows.push(format!(
            "{case},{view_top},{floor},{sky},{:.5},{:.5}",
            at(32),
            at(35)
        ));
        memo.insert(case, (at(10), at(15), at(35)));
    }
    if let Ok(path) = std::env::var("TR_QA_CSV") {
        use std::io::Write;
        let mut f = std::fs::File::create(path).unwrap();
        writeln!(f, "case,view_top,floor,sky,blue_y32,blue_y35").unwrap();
        for r in rows {
            writeln!(f, "{r}").unwrap();
        }
    }

    let deep = memo["deep"];
    let deep_shift = memo["deep_shift"];
    let stone = memo["stone"];
    let roof = memo["roof"];
    let night = memo["night_control"];
    let shifted = memo["shifted"];
    let low = memo["low_floor"];

    // 深水按深度衰减，读数不因求解视区 y0 改变。
    assert!((deep.2 - 0.16411).abs() < 1e-3, "deep y35 = {}", deep.2);
    assert!((deep.2 - deep_shift.2).abs() < 1e-5, "viewport shifted saw deep y35 {} vs {}", deep_shift.2, deep.2);
    assert!((shifted.2 - stone.2).abs() < 1e-5);
    // 把不发光石底移近后不得把上方水柱反向照亮。
    assert!(stone.2 <= deep.2 + 1e-4, "stone y35 {} > deep {}", stone.2, deep.2);
    // 顶部遮挡明显变暗；完全关天光时为 0。
    assert!(roof.2 < deep.2 * 0.8, "roof y35 {} not darker than {}", roof.2, deep.2);
    assert!(night.2.abs() < 1e-6, "night y35 {}", night.2);
    // 收窄求解底边（更小视区）不改变重叠区域。
    assert!((low.0 - stone.0).abs() < 1e-5);
    assert!((low.1 - stone.1).abs() < 1e-5);
}