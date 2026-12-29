//! 独立读回探针：比较两个 `.wld` 的尺寸与方块差异，用于复验游玩改动是否落盘。
//! 用法：cargo run --example wld_diff -- <before.wld> <after.wld>

use tr_world::load_world_from_wld;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: wld_diff <before.wld> <after.wld>");
        std::process::exit(64);
    }
    let a = load_world_from_wld(std::path::Path::new(&args[1])).expect("read before .wld");
    let b = load_world_from_wld(std::path::Path::new(&args[2])).expect("read after .wld");
    let (aw, ah) = (a.world.width(), a.world.height());
    let (bw, bh) = (b.world.width(), b.world.height());
    println!("before {}x{} tiles={}", aw, ah, aw * ah);
    println!("after {}x{} tiles={}", bw, bh, bw * bh);
    if (aw, ah) != (bw, bh) {
        eprintln!("world dimensions differ");
        std::process::exit(1);
    }
    let mut total = 0usize;
    let mut diffs = Vec::new();
    for y in 0..ah {
        for x in 0..aw {
            let ca = a.world.get(x, y);
            let cb = b.world.get(x, y);
            if ca != cb {
                total += 1;
                if diffs.len() < 20 {
                    diffs.push((x, y, ca.0, cb.0));
                }
            }
        }
    }
    println!("tile_diffs={total}");
    for (x, y, l, r) in diffs {
        println!("diff ({x},{y}): block {} -> {}", l, r);
    }
    if total == 0 {
        std::process::exit(2);
    }
}