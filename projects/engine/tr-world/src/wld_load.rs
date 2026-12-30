//! 从安装 `.wld` 读入玩法世界（不做程序化生成）。
//!
//! 按文件原始尺寸分配 [`World`] 网格。邻接帧只在出生点附近与镜头视口惰性
//! `stamp_region`，禁止进档时全图扫帧（大世界会卡死主线程）。


use tr_content::queries::{BlockQueries, ItemQueries, WallQueries};

use std::path::Path;

use tr_types::{BlockId, ItemId, LiquidKind, SlopeKind, WallId};
use crate::fluid::FluidLevel;
use crate::wld::{
    WldCell, WldProperties, WldTownNpc, day_t_from_wld, read_chests, read_file_header, read_signs,
    read_tiles, read_town_npcs, read_world_properties,
};

use crate::world::{CHEST_SLOTS, ChestContents, ChestItem, World};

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
    /// 解析失败而未能完整载入的数据段名称；非空时产品必须禁止写回该世界。
    pub degraded_sections: Vec<String>,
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

    // 早期写出的世界树帧全为 (0,0)；原版存档的有效树列保持原帧。
    crate::tree_frame::repair_invalid_tree_frames(&mut world);
    // 只精修出生点附近地表，并预分帧镜头起步区域。
    let sx = world.spawn_tx;
    let sy = world.spawn_ty;
    world.rebuild_surface_columns(sx - LOAD_STAMP_PAD, sx + LOAD_STAMP_PAD);

    let mut degraded_sections = Vec::new();
    let mut chest_n = 0usize;
    match header.chest_section_offset() {
        Ok(chest_off) if chest_off < bytes.len() => match read_chests(&bytes[chest_off..], header.version) {
            Ok(chests) => {
                chest_n = chests.len();
                for chest in chests {
                    let cx = chest.x as i32;
                    let cy = chest.y as i32;
                    if !world.in_bounds(cx, cy) {
                        continue;
                    }
                    let mut contents = ChestContents::empty();
                    for it in chest.items {
                        let count = it.stack.max(0) as u32;
                        if count == 0 || it.slot >= CHEST_SLOTS {
                            continue;
                        }
                        contents.slots[it.slot] = Some(ChestItem {
                            net_id: it.net_id,
                            id: ItemId::from_net_id(it.net_id),
                            count,
                            prefix: it.prefix,
                        });
                    }
                    contents.name = chest.name;
                    let key = if world.get(cx, cy) == BlockId::CHEST {
                        (cx, cy)
                    } else {
                        [(0, 0), (0, 1), (1, 0), (1, 1), (-1, 0), (0, -1)]
                            .into_iter()
                            .map(|(dx, dy)| (cx + dx, cy + dy))
                            .find(|&(nx, ny)| world.get(nx, ny) == BlockId::CHEST)
                            .unwrap_or((cx, cy))
                    };
                    world.chests.insert(key, contents);
                }
            }
            Err(e) => {
                degraded_sections.push("chests".to_string());
                tracing::warn!(error = %e, "箱子段解析失败，进档不带箱内物品且禁止写回");
            }
        },
        Ok(_) => {
            degraded_sections.push("chests".to_string());
            tracing::warn!("箱子段偏移越界，进档不带箱内物品且禁止写回");
        }
        Err(e) => {
            degraded_sections.push("chests".to_string());
            tracing::warn!(error = %e, "箱子段偏移无效，进档不带箱内物品且禁止写回");
        }
    }

    let mut sign_n = 0usize;
    match header.sign_section_offset() {
        Ok(sign_off) if sign_off < bytes.len() => match read_signs(&bytes[sign_off..], header.version) {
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
                degraded_sections.push("signs".to_string());
                tracing::warn!(error = %e, "告示牌段解析失败，进档不带牌文且禁止写回");
            }
        },
        Ok(_) => {
            degraded_sections.push("signs".to_string());
            tracing::warn!("告示牌段偏移越界，进档不带牌文且禁止写回");
        }
        Err(e) => {
            degraded_sections.push("signs".to_string());
            tracing::warn!(error = %e, "告示牌段偏移无效，进档不带牌文且禁止写回");
        }
    }

    let mut town_npcs = Vec::new();
    match header.npc_section_offset() {
        Ok(npc_off) if npc_off < bytes.len() => match read_town_npcs(&bytes[npc_off..], header.version) {
            Ok(list) => {
                town_npcs = list;
            }
            Err(e) => {
                degraded_sections.push("town_npcs".to_string());
                tracing::warn!(error = %e, "NPC 段解析失败，进档不带城镇 NPC 且禁止写回");
            }
        },
        Ok(_) => {
            degraded_sections.push("town_npcs".to_string());
            tracing::warn!("NPC 段偏移越界，进档不带城镇 NPC 且禁止写回");
        }
        Err(e) => {
            degraded_sections.push("town_npcs".to_string());
            tracing::warn!(error = %e, "NPC 段偏移无效，进档不带城镇 NPC 且禁止写回");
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
        "已从安装 .wld 载入全图（视口惰性分帧）"
    );
    Ok(LoadedWld {
        world,
        props,
        town_npcs,
        degraded_sections,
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

