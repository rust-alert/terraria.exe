//! 从正版 `.wld` 读入玩法世界（不做程序化生成）。
//!
//! 按文件原始尺寸分配 [`World`] 网格。邻接帧只在出生点附近与镜头视口惰性
//! `stamp_region`，禁止进档时全图扫帧（大世界会卡死主线程）。

use std::path::Path;

use tr_core::{
    BlockId, FluidLevel, ItemId, LiquidKind, SlopeKind, WallId, WldCell, WldProperties,
    WldTownNpc, day_t_from_wld, read_chests, read_file_header, read_signs, read_tiles,
    read_town_npcs, read_world_properties,
};

use crate::world::World;

/// 进档时只预分帧出生点附近，其余等镜头扫到再补。
const LOAD_STAMP_PAD: i32 = 96;

/// `.wld` 载入结果。
pub struct LoadedWld {
    /// 玩法世界网格。
    pub world: World,
    /// 文件属性前缀。
    pub props: WldProperties,
    /// 城镇 NPC（已过滤为当前已实现种类）。
    pub town_npcs: Vec<WldTownNpc>,
}

/// 读入 `.wld` 并填入全尺寸玩法网格。
pub fn load_world_from_wld(path: &Path) -> Result<LoadedWld, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读取世界失败 {}: {e}", path.display()))?;
    load_world_from_wld_bytes(&bytes, path)
}

fn load_world_from_wld_bytes(
    bytes: &[u8],
    path: &Path,
) -> Result<LoadedWld, String> {
    let (header, header_len) =
        read_file_header(bytes).map_err(|e| format!("解析世界文件头失败：{e}"))?;
    let (props, _) = read_world_properties(&bytes[header_len..], header.version)
        .map_err(|e| format!("解析世界属性失败：{e}"))?;
    if props.tiles_wide <= 0 || props.tiles_high <= 0 {
        return Err(format!(
            "世界尺寸非法：{}×{}",
            props.tiles_wide, props.tiles_high
        ));
    }
    let tile_off = header
        .tile_section_offset()
        .map_err(|e| format!("世界分区表无效：{e}"))?;
    if tile_off >= bytes.len() {
        return Err("tile 段偏移越界".into());
    }
    let cells = read_tiles(
        &bytes[tile_off..],
        header.version,
        props.tiles_wide,
        props.tiles_high,
        &header.frame_important,
    )
    .map_err(|e| format!("解析 tile 段失败：{e}"))?;

    let seed = props
        .seed
        .parse::<u64>()
        .unwrap_or(props.world_id as u64);
    let mut world = World::blank_sized(
        seed,
        props.title.clone(),
        props.tiles_wide,
        props.tiles_high,
    );
    world.set_frame_important_table(header.frame_important.clone());
    world.surface_level = props.ground_level.round() as i32;
    world.rock_level = props.rock_level.round() as i32;
    // 地狱带：岩层以下靠近底部（约下 1/6 高度，且不低于岩层+40）。
    let hell_band = (props.tiles_high / 6).max(160);
    world.lava_line = (props.tiles_high - hell_band)
        .max(world.rock_level + 40)
        .min(props.tiles_high - 8);
    world.spawn_tx = props.spawn_x.clamp(1, props.tiles_wide - 2);
    world.spawn_ty = props.spawn_y.clamp(1, props.tiles_high - 2);
    // 剖面用文件属性填平，禁止全列扫描（与 stamp 一样会卡死大世界）。
    world.fill_surface_profile_from_levels();

    let wide = props.tiles_wide as usize;
    let high = props.tiles_high as usize;
    let fi = &header.frame_important;
    for x in 0..wide {
        for y in 0..high {
            let cell = cells[x * high + y];
            apply_cell(&mut world, x as i32, y as i32, cell, fi);
        }
    }

    // 只精修出生点附近地表，并预分帧镜头起步区域。
    let sx = world.spawn_tx;
    let sy = world.spawn_ty;
    world.rebuild_surface_columns(sx - LOAD_STAMP_PAD, sx + LOAD_STAMP_PAD);
    crate::tile_frame::stamp_region(
        &mut world,
        sx - LOAD_STAMP_PAD,
        sy - LOAD_STAMP_PAD,
        sx + LOAD_STAMP_PAD,
        sy + LOAD_STAMP_PAD,
    );
    for tx in (sx - LOAD_STAMP_PAD).max(0)..=(sx + LOAD_STAMP_PAD).min(world.width() - 1) {
        crate::trees::stamp_column(&mut world, tx);
    }

    let mut chest_n = 0usize;
    if let Ok(chest_off) = header.chest_section_offset() {
        if chest_off < bytes.len() {
            match read_chests(&bytes[chest_off..], header.version) {
                Ok(chests) => {
                    chest_n = chests.len();
                    for chest in chests {
                        let cx = chest.x as i32;
                        let cy = chest.y as i32;
                        if !world.in_bounds(cx, cy) {
                            continue;
                        }
                        let mut map = std::collections::HashMap::new();
                        for it in chest.items {
                            if let Some(id) = ItemId::from_net_id(it.net_id) {
                                let n = it.stack.max(0) as u32;
                                if n > 0 {
                                    *map.entry(id).or_insert(0) += n;
                                }
                            }
                        }
                        let key = if world.get(cx, cy) == BlockId::CHEST {
                            (cx, cy)
                        } else {
                            [(0, 0), (0, 1), (1, 0), (1, 1), (-1, 0), (0, -1)]
                                .into_iter()
                                .map(|(dx, dy)| (cx + dx, cy + dy))
                                .find(|&(nx, ny)| world.get(nx, ny) == BlockId::CHEST)
                                .unwrap_or((cx, cy))
                        };
                        world.chests.insert(key, map);
                    }
                }
                Err(e) => {
                    tracing::warn!(error = %e, "箱子段解析失败，进档不带箱内物品");
                }
            }
        }
    }

    let mut sign_n = 0usize;
    if let Ok(sign_off) = header.sign_section_offset() {
        if sign_off < bytes.len() {
            match read_signs(&bytes[sign_off..], header.version) {
                Ok(signs) => {
                    sign_n = signs.len();
                    for sign in signs {
                        let sx = sign.x;
                        let sy = sign.y;
                        if !world.in_bounds(sx, sy) {
                            continue;
                        }
                        let key = if world.get(sx, sy) == BlockId::SIGN
                            || world.signs.contains_key(&(sx, sy))
                        {
                            (sx, sy)
                        } else {
                            [(0, 0), (0, 1), (1, 0), (1, 1), (-1, 0), (0, -1)]
                                .into_iter()
                                .map(|(dx, dy)| (sx + dx, sy + dy))
                                .find(|&(nx, ny)| {
                                    world.in_bounds(nx, ny) && world.get(nx, ny) == BlockId::SIGN
                                })
                                .unwrap_or((sx, sy))
                        };
                        world.signs.insert(key, sign.text);
                    }
                }
                Err(e) => {
                    tracing::warn!(error = %e, "告示牌段解析失败，进档不带牌文");
                }
            }
        }
    }

    let mut town_npcs = Vec::new();
    if let Ok(npc_off) = header.npc_section_offset() {
        if npc_off < bytes.len() {
            match read_town_npcs(&bytes[npc_off..], header.version) {
                Ok(list) => {
                    town_npcs = list
                        .into_iter()
                        .filter(|n| n.net_id == 22 || n.net_id == 17)
                        .collect();
                }
                Err(e) => {
                    tracing::warn!(error = %e, "NPC 段解析失败，进档不带城镇 NPC");
                }
            }
        }
    }

    if !world.get(world.spawn_tx, world.spawn_ty).blocks_motion() {
        world.spawn_ty = world.surface_at(world.spawn_tx);
    }

    tracing::info!(
        path = %path.display(),
        title = %props.title,
        width = world.width(),
        height = world.height(),
        spawn_x = world.spawn_tx,
        spawn_y = world.spawn_ty,
        day_t = day_t_from_wld(props.time, props.day_time),
        chests = chest_n,
        signs = sign_n,
        town_npcs = town_npcs.len(),
        "已从正版 .wld 载入全图（视口惰性分帧）"
    );
    Ok(LoadedWld {
        world,
        props,
        town_npcs,
    })
}

fn apply_cell(world: &mut World, x: i32, y: i32, cell: WldCell, frame_important: &[bool]) {
    if cell.wall > 0 {
        let wid = if cell.wall > u8::MAX as u16 {
            WallId((cell.wall & 0xff) as u8)
        } else {
            WallId(cell.wall as u8)
        };
        world.set_wall_raw(x, y, wid);
    }

    if cell.inactive {
        // 执行器关闭：当空气，仍可保留墙。
    } else if let Some(ty) = cell.tile_type {
        let id = BlockId(u32::from(ty));
        world.set_raw(x, y, id);
        // 仅 frameImportant 类型在文件里带帧；其它留给 stamp_terrain 邻接补帧。
        if frame_important
            .get(ty as usize)
            .copied()
            .unwrap_or(false)
        {
            world.set_frame(x, y, cell.frame_x, cell.frame_y);
        }
        if cell.half_block || cell.slope != SlopeKind::None {
            world.set_shape(x, y, cell.slope, cell.half_block);
        }
    } else if cell.liquid_amount > 0 && matches!(cell.liquid_kind, LiquidKind::Water) {
        world.set_raw(x, y, BlockId::WATER);
        // 过渡水位：满液量近似源水。
        let lv = if cell.liquid_amount >= 255 {
            FluidLevel::SOURCE
        } else {
            FluidLevel((8 - (cell.liquid_amount as u16 * 8 / 255).max(1) as u8).min(7))
        };
        world.set_fluid(x, y, lv);
    } else if cell.liquid_amount > 0 && matches!(cell.liquid_kind, LiquidKind::Lava) {
        world.set_raw(x, y, BlockId::LAVA);
        let lv = if cell.liquid_amount >= 255 {
            FluidLevel::SOURCE
        } else {
            FluidLevel((8 - (cell.liquid_amount as u16 * 8 / 255).max(1) as u8).min(7))
        };
        world.set_fluid(x, y, lv);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::GameSession;

    #[test]
    fn loads_selected_user_wld_when_present() {
        let mut session = GameSession::default();
        if session.refresh_worlds().is_err() || session.worlds.is_empty() {
            return;
        }
        session.selected_world = Some(0);
        let path = &session.worlds[0].path;
        let loaded = load_world_from_wld(path).expect("应能读入正版 .wld");
        let world = &loaded.world;
        let props = &loaded.props;
        assert!(world.height() >= 1000, "全图高度应含地狱层，得到 {}", world.height());
        assert_eq!(world.width(), props.tiles_wide);
        assert_eq!(world.height(), props.tiles_high);
        assert!(world.spawn_tx >= 0 && world.spawn_tx < world.width());
        let mut solid = 0;
        let mut deep_solid = 0;
        let hell_y = (world.height() as f32 * 0.9) as i32;
        for y in 0..world.height() {
            for x in 0..world.width() {
                let id = world.get(x, y);
                if id != BlockId::AIR && !id.is_fluid() {
                    solid += 1;
                    if y >= hell_y {
                        deep_solid += 1;
                    }
                }
            }
        }
        assert!(solid > 100, "全图应有实心物块，得到 {solid}");
        assert!(
            deep_solid > 0,
            "近底部应有物块（地狱可达），hell_y={hell_y} deep={deep_solid}"
        );
        // 箱子 / NPC 段：有则应能解析（空世界可无）。
        let _ = world.chests.len();
        let _ = loaded.town_npcs.len();
    }
}
