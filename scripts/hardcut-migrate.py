#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""硬切迁移：拆掉 tr-core，无兼容 re-export。"""

from __future__ import annotations

import re
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ENGINE = ROOT / "projects" / "engine"
CORE = ENGINE / "tr-core" / "src"
TYPES = ENGINE / "tr-types" / "src"
CONTENT = ENGINE / "tr-content" / "src"
ASSETS = ENGINE / "tr-assets" / "src"
WORLD = ENGINE / "tr-world" / "src"
GAME = ENGINE / "tr-game" / "src"


def write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text.replace("\r\n", "\n"), encoding="utf-8")
    print(f"write {path.relative_to(ROOT)}")


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def move(src: Path, dst: Path) -> None:
    if not src.exists():
        if dst.exists():
            print(f"skip  {src.relative_to(ROOT)}")
            return
        raise SystemExit(f"missing {src}")
    if dst.exists():
        raise SystemExit(f"exists {dst}")
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.move(str(src), str(dst))
    print(f"move  {src.relative_to(ROOT)} -> {dst.relative_to(ROOT)}")


def strip_query_impls(ids_src: str) -> str:
    """保留 newtype + 常量 + from_*，去掉 try_content 查询方法。"""
    # BlockId: 保留第一个 impl（常量），删第二个
    ids_src = re.sub(
        r"\nimpl BlockId \{\n    /// 是否已在内容表登记.*?\n\}\n\n/// 背景墙标识",
        "\n\n/// 背景墙标识",
        ids_src,
        count=1,
        flags=re.S,
    )
    # WallId: 去掉 texture_file 起的方法，保留常量 + from_fixture_id
    ids_src = re.sub(
        r"(impl WallId \{\n.*?pub fn from_fixture_id\(v: u8\) -> Self \{.*?\n    \}\n)\n    /// `Wall_N`.*?\n\}\n\n/// NPC 类型身份",
        r"\1}\n\n/// NPC 类型身份",
        ids_src,
        count=1,
        flags=re.S,
    )
    # NpcId: 只留常量
    ids_src = re.sub(
        r"(impl NpcId \{\n.*?pub const GUIDE: Self = Self\(22\);\n)\n    /// `NPC_N`.*?\n\}\n\n/// 物品标识",
        r"\1}\n\n/// 物品标识",
        ids_src,
        count=1,
        flags=re.S,
    )
    # ItemId: 保留到 from_fixture_id，删 texture_file 起的方法
    ids_src = re.sub(
        r"(    pub fn from_fixture_id\(id: u32\) -> Self \{.*?\n    \}\n)\n    /// `Item_N`.*?\n\}\n\Z",
        r"\1}\n",
        ids_src,
        count=1,
        flags=re.S,
    )
    # from_net_id 里还有 try_content：改成只认 ALL
    ids_src = ids_src.replace(
        """    pub fn from_net_id(net_id: i32) -> Option<Self> {
        if net_id <= 0 {
            return None;
        }
        let id = Self(net_id as u32);
        if Self::ALL.iter().any(|x| *x == id) {
            return Some(id);
        }
        if try_content().and_then(|c| c.item(id)).is_some() {
            return Some(id);
        }
        None
    }""",
        """    pub fn from_net_id(net_id: i32) -> Option<Self> {
        if net_id <= 0 {
            return None;
        }
        let id = Self(net_id as u32);
        if Self::ALL.iter().any(|x| *x == id) {
            return Some(id);
        }
        None
    }""",
    )
    # 修正文档里指向 TileSets / ContentModule 的句子
    ids_src = ids_src.replace(
        "下面的常量只覆盖当前玩法还在按名字引用的类型。属性查 [`crate::TileSets`]，\n/// 玩法行由 [`crate::ContentModule`] 登记。禁止再维护仓库内表文件。",
        "下面的常量只覆盖当前玩法还在按名字引用的类型。属性由 `tr-content` 查询。",
    )
    ids_src = ids_src.replace(
        "/// 液体占格。不是物块类型。液量以后写在 `Tile` 上。",
        "/// 液体占格。不是物块类型。液量以后写在 `TileCell` 上。",
    )
    return ids_src


def build_ids_rs() -> None:
    lib = read(CORE / "lib.rs")
    start = lib.index("/// 方块标识")
    end = lib.index("#[derive(Debug)]\npub enum TerrariaError")
    body = strip_query_impls(lib[start:end])
    err = lib[end:]
    # TerrariaError 里用 spark_core — 保留
    write(
        TYPES / "ids.rs",
        "//! Terraria 领域身份：方块 / 墙 / NPC / 物品编号。\n"
        "//!\n"
        "//! 这里只有身份与常量。属性查询在 `tr-content`。\n\n"
        + body
        + err,
    )


def build_queries_rs() -> None:
    """从旧 lib.rs / weapon.rs 抽出查询方法，写成 extension trait。"""
    lib = read(CORE / "lib.rs")
    # 取第二个 BlockId impl
    m_block = re.search(
        r"impl BlockId \{\n    /// 是否已在内容表登记.*?\n\}\n\n/// 背景墙标识",
        lib,
        flags=re.S,
    )
    m_wall = re.search(
        r"/// `Wall_N` 文件编号.*?(?=/// NPC 类型身份)",
        lib,
        flags=re.S,
    )
    m_npc = re.search(
        r"/// `NPC_N` 文件编号.*?(?=/// 物品标识)",
        lib,
        flags=re.S,
    )
    m_item = re.search(
        r"/// `Item_N` 文件编号.*?(?=\#\[derive\(Debug\)\]\npub enum TerrariaError)",
        lib,
        flags=re.S,
    )
    if not all([m_block, m_wall, m_npc, m_item]):
        raise SystemExit("failed to extract query impls")

    def to_trait(name: str, ty: str, methods: str) -> str:
        # methods is body without outer impl braces content - need method sigs
        body = methods.strip()
        if body.startswith("impl"):
            body = re.sub(r"^impl \w+ \{", "", body).rstrip().rstrip("}")
        # weapon methods reference weapon::WeaponKind - fix
        body = body.replace("weapon::WeaponKind", "WeaponKind")
        body = body.replace("crate::try_content()", "try_content()")
        return (
            f"/// `{ty}` 的内容表查询。\n"
            f"pub trait {name}: Copy {{\n{body}\n}}\n\n"
            f"impl {name} for {ty} {{}}\n"
        )

    block_body = m_block.group(0)
    block_body = re.sub(r"^impl BlockId \{", "", block_body)
    block_body = re.sub(r"\}\n\n/// 背景墙标识\Z", "", block_body)

    wall_body = m_wall.group(0)
    # wrap as methods only - strip the doc that was outside? it's already methods
    wall_methods = wall_body  # starts with /// `Wall_N`
    # Need to reconstruct as trait methods - they're already method defs with docs

    npc_body = m_npc.group(0)
    item_body = m_item.group(0)

    weapon_extra = """
    /// 若该物品是武器则返回战斗参数。
    fn weapon(self) -> Option<WeaponStats> {
        try_content()
            .and_then(|c| c.item(self))
            .and_then(|d| d.weapon)
    }

    fn is_weapon(self) -> bool {
        self.weapon().is_some()
    }

    /// 显示名：只读内容表。
    fn label(self) -> String {
        if let Some(c) = try_content() {
            if let Some(d) = c.item(self) {
                return d.name.clone();
            }
        }
        \"未知\".to_string()
    }
"""

    # from_net_id with content lookup as separate free fn
    text = f'''//! 身份类型在内容表上的查询。
//!
//! `BlockId` / `ItemId` 本身不带玩法方法。调用方 `use tr_content::queries::*`。

use tr_types::{{BlockId, ItemId, NpcId, WallId, WeaponKind, WeaponStats}};

use crate::registry::{{DoorRole, InteractKind, try_content}};

/// `BlockId` 内容查询。
pub trait BlockQueries: Copy {{
{block_body}
}}

impl BlockQueries for BlockId {{}}

/// `WallId` 内容查询。
pub trait WallQueries: Copy {{
{wall_methods}
}}

impl WallQueries for WallId {{}}

/// `NpcId` 内容查询。
pub trait NpcQueries: Copy {{
{npc_body}
}}

impl NpcQueries for NpcId {{}}

/// `ItemId` 内容查询。
pub trait ItemQueries: Copy {{
{item_body}
{weapon_extra}
}}

impl ItemQueries for ItemId {{}}

/// 正版 `Item.netID` → 已认识或已登记的物品。
pub fn item_from_net_id(net_id: i32) -> Option<ItemId> {{
    if net_id <= 0 {{
        return None;
    }}
    let id = ItemId(net_id as u32);
    if ItemId::ALL.iter().any(|x| *x == id) {{
        return Some(id);
    }}
    if try_content().and_then(|c| c.item(id)).is_some() {{
        return Some(id);
    }}
    None
}}
'''
    # Fix trait method bodies: they use `self` and were inherent methods - OK for traits
    # Wall/Npc/Item extracted chunks include leading docs that aren't inside trait - OK
    # But WallQueries body starts with `/// \`Wall_N\`` then `pub fn` - need `fn` not `pub fn` in trait? pub fn in trait is fine in Rust.

    # Block methods reference InteractKind DoorRole ItemId - imported
    # Item melee_damage calls self.weapon() - OK

    # Remove `pub` from trait methods? In Rust trait, `fn` and `pub fn` - actually trait items are public to trait consumers; `pub` on trait methods is invalid in older rustc... In Rust 2018+ trait methods can't be `pub`. Need to strip `pub ` from trait method defs.

    def strip_pub_fn(s: str) -> str:
        return re.sub(r"(?m)^(\s*)pub fn ", r"\1fn ", s)

    text = strip_pub_fn(text)
    write(CONTENT / "queries.rs", text)


def patch_tile_for_types() -> None:
    src = read(CORE / "tile.rs")
    src = src.replace("use crate::{BlockId, WallId};", "use crate::{BlockId, WallId};")
    src = src.replace("pub struct Tile {", "pub struct TileCell {")
    src = src.replace("impl Default for Tile {", "impl Default for TileCell {")
    src = src.replace("impl Tile {", "impl TileCell {")
    src = src.replace("Tile::", "TileCell::")
    src = src.replace("`Tile`", "`TileCell`")
    src = src.replace("权威 Tile 状态", "权威 TileCell 状态")
    # tests module uses Tile - already replaced Tile::
    src = re.sub(r"\bTile\b", "TileCell", src)
    # oops may have doubled TileCellCell - fix
    src = src.replace("TileCellCell", "TileCell")
    write(TYPES / "tile_cell.rs", src)


def copy_simple_to_types() -> None:
    write(TYPES / "damage.rs", read(CORE / "damage.rs"))
    weapon = read(CORE / "weapon.rs")
    # strip ItemId impl
    weapon = re.sub(r"\nimpl ItemId \{.*\}\n?\Z", "\n", weapon, flags=re.S)
    weapon = weapon.replace("use crate::ItemId;\nuse crate::damage::DamageType;\n", "use crate::{DamageType, ItemId};\n")
    write(TYPES / "weapon.rs", weapon)


def update_types_lib() -> None:
    write(
        TYPES / "lib.rs",
        """#![warn(missing_docs)]
//! Terraria 稳定身份与协议类型。
//!
//! 不放玩法方法、内容表、渲染逻辑。属性查询见 `tr-content`。

mod block;
mod content_path;
mod damage;
mod ids;
mod item;
mod locale_text;
mod overlay;
mod tile_cell;
mod weapon;

pub use block::{BlockTexture, TerrariaBlock};
pub use content_path::{ContentPath, ContentPathError};
pub use damage::{DamageHit, DamageType, ResistProfile, resolve_damage};
pub use ids::{BlockId, ItemId, NpcId, TerrariaError, WallId};
pub use item::{
    TerrariaConsumableItem, TerrariaItem, TerrariaPlaceableItem, TerrariaToolItem, ToolKind,
};
pub use locale_text::{LocaleSymbol, LocaleText};
pub use overlay::{BlockFieldOverride, ItemFieldOverride, merge_block, merge_placeable_item};
pub use tile_cell::{LiquidKind, SlopeKind, TileCell};
pub use weapon::{WeaponKind, WeaponStats};
""",
    )


def move_world_modules() -> None:
    for name in ("biome.rs", "fluid.rs", "wld.rs", "plr.rs"):
        move(CORE / name, WORLD / name)
    # save → game
    move(WORLD / "save.rs", GAME / "save.rs")


def extract_tree_frame() -> None:
    trees = read(GAME / "render" / "trees.rs")
    # Extract stamp-related pure world logic into tr-world
    # Keep rendering in trees.rs; stamp functions move.
    # Find trunk_at through branch_at and stamp_* 
    # Simpler: copy stamp_frames, stamp_column, trunk_at, tree_style, branch_at, BRANCH_BIT into tree_frame.rs
    # and make trees.rs call tr_world::tree_frame::

    tree_frame = '''//! 自然树帧写入（世界规则，不是绘制）。

use tr_content::queries::BlockQueries;
use tr_types::BlockId;

use crate::world::World;

struct Trunk {
    top: i32,
    soil: i32,
}

fn trunk_at(world: &World, tx: i32) -> Option<Trunk> {
    let h = world.height();
    let mut soil = None;
    for y in 1..h {
        let b = world.get(tx, y);
        if b.solid() && !b.is_tree() {
            soil = Some(y);
            break;
        }
    }
    let soil = soil?;
    if !world.get(tx, soil - 1).is_tree() {
        return None;
    }
    let mut top = soil - 1;
    while top > 1 && world.get(tx, top - 1).is_tree() {
        top -= 1;
    }
    Some(Trunk { top, soil })
}

/// 给世界上每一列自然树写入帧。
pub fn stamp_frames(world: &mut World) {
    for x in 0..world.width() {
        stamp_column(world, x);
    }
}

/// 给一列树写入 `frame_x` / `frame_y`。
pub fn stamp_column(world: &mut World, tx: i32) {
    let Some(trunk) = trunk_at(world, tx) else {
        return;
    };
    if world.type_frame_important(BlockId::TREES) {
        if world.frame(tx, trunk.top).is_some() {
            return;
        }
    }
    let style = tree_style(world.seed, tx) as i16 * TREE_STRIDE as i16;
    for y in trunk.top..trunk.soil {
        let row = if y + 1 == trunk.soil {
            2
        } else if y == trunk.top {
            0
        } else {
            1
        };
        let mut fy = row * TREE_STRIDE as i16;
        if y > trunk.top && y + 1 < trunk.soil && branch_at(world.seed, tx, y) {
            let side: i16 = if (world.seed ^ tx as u64).wrapping_mul(0x9e37) & 1 == 0 {
                0
            } else {
                1
            };
            let brow = ((world.seed as i32)
                .wrapping_add(tx.wrapping_mul(3))
                .wrapping_add(y)
                .rem_euclid(3)) as i16;
            fy |= BRANCH_BIT;
            fy |= side << 9;
            fy |= brow << 10;
        }
        world.set_frame(tx, y, style, fy);
    }
}

fn tree_style(seed: u64, tx: i32) -> u32 {
    let h = seed
        .wrapping_mul(0x9e3779b97f4a7c15)
        .wrapping_add(tx as u64)
        .wrapping_mul(0xc2b2ae3d27d4eb4f);
    (h % 3) as u32
}

fn branch_at(seed: u64, tx: i32, y: i32) -> bool {
    let h = seed
        .wrapping_add((tx as u64).wrapping_mul(131))
        .wrapping_add((y as u64).wrapping_mul(17));
    h % 5 == 0
}

const BRANCH_BIT: i16 = 256;
/// 与绘制侧 `TREE_STRIDE` 一致。
pub const TREE_STRIDE: u32 = 22;
'''
    # Check TREE_STRIDE in trees.rs
    m = re.search(r"const TREE_STRIDE[^\n]+", trees)
    if m:
        # use actual value from trees
        pass
    stride_m = re.search(r"(?:const|pub const) TREE_STRIDE:\s*u32\s*=\s*(\d+)", trees)
    if stride_m:
        tree_frame = tree_frame.replace("pub const TREE_STRIDE: u32 = 22;", f"pub const TREE_STRIDE: u32 = {stride_m.group(1)};")

    write(WORLD / "tree_frame.rs", tree_frame)

    # Remove stamp functions from trees.rs and re-export from tr_world for paint helpers that need trunk
    # Keep trunk_at private in trees for rendering - trees still has its own trunk_at
    # Replace stamp_frames/stamp_column bodies with re-export wrappers? Better: delete pub fn stamp_* from trees and update call sites to tr_world::tree_frame

    trees2 = re.sub(
        r"\n/// 给世界上每一列自然树写入帧。绘制只读这些值。\npub fn stamp_frames\(world: &mut World\) \{.*?\n\}\n",
        "\n",
        trees,
        count=1,
        flags=re.S,
    )
    trees2 = re.sub(
        r"\n/// 给一列树写入 `frame_x` / `frame_y`。没有树则跳过。\npub fn stamp_column\(world: &mut World, tx: i32\) \{.*?\n\}\n",
        "\n",
        trees2,
        count=1,
        flags=re.S,
    )
    # remove now-unused tree_style/branch_at/BRANCH_BIT if only used by stamp - BRANCH_BIT still used by unpack_frame
    trees2 = re.sub(
        r"\nfn tree_style\(seed: u64, tx: i32\) -> u32 \{.*?\n\}\n",
        "\n",
        trees2,
        count=1,
        flags=re.S,
    )
    trees2 = re.sub(
        r"\nfn branch_at\(seed: u64, tx: i32, y: i32\) -> bool \{.*?\n\}\n",
        "\n",
        trees2,
        count=1,
        flags=re.S,
    )
    write(GAME / "render" / "trees.rs", trees2)


def update_content_crate() -> None:
    # Cargo.toml
    write(
        ENGINE / "tr-content" / "Cargo.toml",
        """[package]
name = "tr-content"
version.workspace = true
edition.workspace = true
authors.workspace = true
license.workspace = true
readme.workspace = true
description = "Terraria 内容注册表：方块、物品、墙、NPC 与配方"
keywords = ["terraria", "sandbox"]
categories = ["game-development"]
publish = false

[dependencies]
tr-types = { workspace = true }
spark-core = { workspace = true }
""",
    )

    # Fix registry/module/recipes/schema imports
    for name in ("registry.rs", "module.rs", "recipes.rs", "schema.rs", "content_items.rs", "content_tiles.rs", "content_npcs.rs", "content_recipes.rs", "compiled.rs"):
        p = CONTENT / name
        if not p.exists():
            continue
        t = read(p)
        t = t.replace("use crate::weapon::WeaponStats;\n", "use tr_types::WeaponStats;\n")
        t = t.replace(
            "use crate::{BlockId, ItemId, NpcId, WallId};",
            "use tr_types::{BlockId, ItemId, NpcId, WallId};",
        )
        t = t.replace("use crate::ItemId;", "use tr_types::ItemId;")
        t = t.replace("use crate::BlockId;", "use tr_types::BlockId;")
        t = t.replace("use crate::BlockId;\nuse crate::content::{BlockDef, ItemDef};", 
                      "use tr_types::BlockId;\nuse crate::registry::{BlockDef, ItemDef};")
        # content_* files
        t = re.sub(
            r"use tr_core::\{([^}]+)\};",
            lambda m: "use tr_types::{"
            + ", ".join(
                x.strip()
                for x in m.group(1).split(",")
                if x.strip()
                in {
                    "BlockId",
                    "ItemId",
                    "WallId",
                    "NpcId",
                    "DamageType",
                    "WeaponKind",
                    "WeaponStats",
                }
            )
            + "};\nuse crate::module::ContentModule;\nuse crate::registry::ContentRegistry;\nuse crate::recipes::RecipeStation;\nuse crate::registry::{DoorRole, InteractKind};"
            if "ContentModule" in m.group(1) or "ContentRegistry" in m.group(1)
            else f"use tr_types::{{{m.group(1)}}};",
            t,
            count=1,
        )
        write(p, t)

    # More careful fix for content_* - re-read and fix properly
    for name, extra in [
        (
            "content_items.rs",
            "use tr_types::{BlockId, DamageType, ItemId, WallId, WeaponKind, WeaponStats};\n"
            "use crate::module::ContentModule;\n"
            "use crate::registry::ContentRegistry;\n",
        ),
        (
            "content_tiles.rs",
            "use tr_types::{BlockId, ItemId};\n"
            "use crate::module::ContentModule;\n"
            "use crate::recipes::RecipeStation;\n"
            "use crate::registry::{ContentRegistry, DoorRole, InteractKind};\n",
        ),
        (
            "content_npcs.rs",
            "use tr_types::NpcId;\n"
            "use crate::module::ContentModule;\n"
            "use crate::registry::ContentRegistry;\n",
        ),
        (
            "content_recipes.rs",
            "use tr_types::ItemId;\n"
            "use crate::module::ContentModule;\n"
            "use crate::recipes::RecipeStation;\n"
            "use crate::registry::ContentRegistry;\n",
        ),
    ]:
        p = CONTENT / name
        t = read(p)
        # drop old use blocks at top
        t = re.sub(r"^use tr_core::\{[^}]+\};\n", "", t)
        t = re.sub(r"^use tr_types::\{[^}]+\};\n", "", t)
        t = re.sub(r"^use crate::module::ContentModule;\n", "", t)
        t = re.sub(r"^use crate::registry::[^\n]+\n", "", t)
        t = re.sub(r"^use crate::recipes::[^\n]+\n", "", t)
        # find first non-comment/blank after module docs
        lines = t.split("\n")
        insert_at = 0
        for i, line in enumerate(lines):
            if line.startswith("//!") or line.startswith("//") or line.strip() == "":
                insert_at = i + 1
                continue
            break
        lines.insert(insert_at, extra.rstrip("\n"))
        write(p, "\n".join(lines))

    # schema
    sch = read(CONTENT / "schema.rs")
    sch = sch.replace(
        "use crate::BlockId;\nuse crate::content::{BlockDef, ItemDef};",
        "use tr_types::BlockId;\nuse crate::registry::{BlockDef, ItemDef};",
    )
    sch = sch.replace("use crate::BlockId;\nuse crate::registry::{BlockDef, ItemDef};", 
                      "use tr_types::BlockId;\nuse crate::registry::{BlockDef, ItemDef};")
    write(CONTENT / "schema.rs", sch)

    # recipes
    rec = read(CONTENT / "recipes.rs")
    rec = rec.replace("use crate::ItemId;", "use tr_types::ItemId;")
    write(CONTENT / "recipes.rs", rec)

    # registry CraftStation path
    reg = read(CONTENT / "registry.rs")
    reg = reg.replace("crate::RecipeStation", "crate::recipes::RecipeStation")
    reg = reg.replace("use crate::weapon::WeaponStats;\n", "use tr_types::WeaponStats;\n")
    reg = reg.replace(
        "use crate::{BlockId, ItemId, NpcId, WallId};",
        "use tr_types::{BlockId, ItemId, NpcId, WallId};",
    )
    write(CONTENT / "registry.rs", reg)

    mod = read(CONTENT / "module.rs")
    mod = mod.replace("use crate::weapon::WeaponStats;\n", "use tr_types::WeaponStats;\n")
    mod = mod.replace(
        "use crate::{BlockId, ItemId, NpcId, WallId};",
        "use tr_types::{BlockId, ItemId, NpcId, WallId};",
    )
    write(CONTENT / "module.rs", mod)

    # register_play_content lives in content
    write(
        CONTENT / "boot.rs",
        """//! 启动时登记 vanilla 内容模块。

use crate::content_items::{BootstrapItems, VanillaWalls};
use crate::content_npcs::VanillaNpcs;
use crate::content_recipes::BootstrapRecipes;
use crate::content_tiles::VanillaTiles;
use crate::module::boot_content_modules;

/// 只登记玩法模块，不读安装目录。
pub fn register_play_content() {
    boot_content_modules(&[
        &BootstrapRecipes,
        &VanillaNpcs,
        &BootstrapItems,
        &VanillaTiles,
        &VanillaWalls,
    ])
    .expect("内容图启动");
}
""",
    )

    write(
        CONTENT / "lib.rs",
        """#![warn(missing_docs)]
//! Terraria 内容注册表。
//!
//! 世界存储、物理、绘制和主循环不在本 crate。

/// 启动登记。
pub mod boot;
/// 从内容表编译出的查询缓存。
pub mod compiled;
/// 物品内容登记。
pub mod content_items;
/// NPC 内容登记。
pub mod content_npcs;
/// 配方内容登记。
pub mod content_recipes;
/// 物块内容登记。
pub mod content_tiles;
/// 内容模块装载。
pub mod module;
/// 身份查询扩展。
pub mod queries;
/// 配方定义。
pub mod recipes;
/// 内容注册表。
pub mod registry;
/// 内容 schema 到定义的转换。
pub mod schema;

pub use boot::register_play_content;
pub use compiled::{TileSets, install_tile_sets, try_tile_sets};
pub use module::{
    ContentModule, ItemRegistration, NpcRegistration, TileRegistration, WallRegistration,
    boot_content_modules, tile_sets_from_registry,
};
pub use queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries, item_from_net_id};
pub use recipes::{RecipeDef, RecipeRegistration, RecipeStation};
pub use registry::{
    BlockDef, BlockFaceKind, ContentRegistry, DoorRole, InteractKind, ItemDef, ItemOverlay, NpcDef,
    TileOverlay, WallDef, block_def, content, install, install_builtin_fixture, is_installed,
    item_def, try_content,
};
pub use schema::{
    SchemaToolKind, block_def_from_schema, consumable_item_from_schema, example_dirt_block,
    placeable_item_from_schema, tool_item_from_schema,
};
""",
    )


def update_assets_crate() -> None:
    write(
        ENGINE / "tr-assets" / "Cargo.toml",
        """[package]
name = "tr-assets"
version.workspace = true
edition.workspace = true
authors.workspace = true
license.workspace = true
readme.workspace = true
description = "Terraria 资源格式解释：XNB、图集帧与安装目录。不含 GPU 上传"
keywords = ["terraria", "sandbox"]
categories = ["game-development"]
publish = false

[dependencies]
tr-content = { workspace = true }
tr-types = { workspace = true }
spark-image = { workspace = true }
tracing = { workspace = true }
lzxd = "0.2.7"
""",
    )
    boot = read(ASSETS / "content_boot.rs")
    boot = boot.replace(
        "use tr_core::{BlockId, ItemId, WallId};",
        "use tr_types::{BlockId, ItemId, WallId};",
    )
    boot = re.sub(
        r"/// 只登记玩法模块，不读安装目录。查询物块属性前必须先走到这里。\npub fn register_play_content\(\) \{.*?\n\}\n\n",
        "",
        boot,
        count=1,
        flags=re.S,
    )
    boot = boot.replace(
        "tr_core::boot_content_modules(&[&crate::content_recipes::BootstrapRecipes,\n        &crate::content_npcs::VanillaNpcs,\n        &crate::content_items::BootstrapItems,\n        &crate::content_tiles::VanillaTiles,\n        &crate::content_items::VanillaWalls,\n    ])",
        "unreachable!()",
    )
    # replace remaining try_content / register calls
    boot = boot.replace("tr_core::try_content()", "tr_content::try_content()")
    boot = boot.replace(
        "register_play_content();",
        "tr_content::register_play_content();",
    )
    # if boot_content still calls register_play_content locally
    if "fn register_play_content" in boot:
        raise SystemExit("register_play_content still in assets")
    write(ASSETS / "content_boot.rs", boot)

    # re-add call in boot_content path
    boot = read(ASSETS / "content_boot.rs")
    if "tr_content::register_play_content()" not in boot:
        boot = boot.replace(
            "pub fn boot_content(install: &Path) -> Result<ContentAssets, String> {",
            "pub fn boot_content(install: &Path) -> Result<ContentAssets, String> {\n    tr_content::register_play_content();",
        )
        write(ASSETS / "content_boot.rs", boot)

    sheets = read(ASSETS / "sheets.rs")
    sheets = sheets.replace(
        "use tr_core::{ItemId, NpcId, WallId};",
        "use tr_content::queries::{ItemQueries, NpcQueries, WallQueries};\nuse tr_types::{ItemId, NpcId, WallId};",
    )
    write(ASSETS / "sheets.rs", sheets)

    write(
        ASSETS / "lib.rs",
        """#![warn(missing_docs)]
//! Terraria 专有资源解释。
//!
//! 资源句柄、缓存、异步加载和 GPU 上传属于 Spark。

/// 从正版安装目录装载内容索引。
pub mod content_boot;
/// 把正版内容解包到调用方指定目录。
pub mod content_export;
/// 正版安装根目录检查。
pub mod install;
/// 图集名称与编号映射。
pub mod sheets;
/// XNB 解码。
pub mod xnb;

pub use content_boot::{
    MOD_LOAD_STATUS, ContentAssets, ImageIndex, ModLoad, boot_content, index_images,
    load_original_mods,
};
pub use content_export::{ExportReport, extract_content, unpack_content};
""",
    )


def update_world_crate() -> None:
    write(
        ENGINE / "tr-world" / "Cargo.toml",
        """[package]
name = "tr-world"
version.workspace = true
edition.workspace = true
authors.workspace = true
license.workspace = true
readme.workspace = true
description = "Terraria 世界数据与世界规则。不含绘制、输入与窗口"
keywords = ["terraria", "sandbox"]
categories = ["game-development"]
publish = false

[dependencies]
tr-assets = { workspace = true }
tr-content = { workspace = true }
tr-types = { workspace = true }
spark-core = { workspace = true }
spark-ecs = { workspace = true }
aes = "0.8"
cbc = "0.1"
""",
    )

    write(
        WORLD / "lib.rs",
        """#![warn(missing_docs)]
//! Terraria 世界数据与世界规则。
//!
//! 实体调度使用 Spark ECS。本 crate 不实现绘制列表、窗口、输入或 UI。

/// 地表群系。
pub mod biome;
/// 过渡期水位。
pub mod fluid;
/// 房屋判定。
pub mod housing;
/// 光照数据。
pub mod lightmap;
/// 正版 `.plr` 读取。
pub mod plr;
/// 物块帧选择。
pub mod tile_frame;
/// 自然树帧写入。
pub mod tree_frame;
/// 正版 `.wld` 解析。
pub mod wld;
/// `.wld` 领域转换。
pub mod wld_load;
/// 世界格子存储与查询。
pub mod world;
/// 世界生成。
pub mod worldgen;

pub use biome::{BiomeId, biome_at, biome_at_depth, biome_tile_vote};
pub use fluid::FluidLevel;
pub use housing::{HouseReport, HouseSlot, evaluate_house, house_at_player, query_house_at};
pub use lightmap::{LightMap, LightSample};
pub use plr::{
    PlrError, PlrItemSlot, PlrLoadout, PlrSummary, decrypt_plr, load_plr_loadout, load_plr_summary,
    read_plr_loadout, read_plr_summary,
};
pub use tile_frame::{
    CELL, STRIDE, WALL_CELL, WALL_STRIDE, stamp_region, stamp_terrain_all, stamp_terrain_around,
    stamp_terrain_cell, stamp_wall_cell, stamp_walls_all, stamp_walls_around,
};
pub use tree_frame::{TREE_STRIDE, stamp_column, stamp_frames};
pub use wld::{
    WORLD_VERSION_1_4_5, WORLD_VERSION_1_4_5_8, WldCell, WldChest, WldChestItem, WldError,
    WldFileHeader, WldProperties, WldSeedFlags, WldSign, WldTownNpc, day_t_from_wld, read_chests,
    read_file_header, read_signs, read_tiles, read_town_npcs, read_world_properties,
};
pub use wld_load::load_world_from_wld;
pub use world::{
    SPAWN_TX, TILE, WORLD_H, WORLD_W, World, screen_len, screen_of, tile_x_near, view_extent,
    wrap_delta_x, wrap_tx,
};
pub use worldgen::generate_into;
""",
    )

    # Fix housing occupied
    h = read(WORLD / "housing.rs")
    h = h.replace(
        "use tr_core::{BlockId, WallId};",
        "use tr_content::queries::{BlockQueries, WallQueries};\nuse tr_types::{BlockId, NpcId, WallId};",
    )
    h = h.replace("pub occupied: Option<crate::npc::TownKind>,", "pub occupied: Option<NpcId>,")
    write(WORLD / "housing.rs", h)

    # lightmap glow inline
    lm = read(WORLD / "lightmap.rs")
    lm = lm.replace(
        "use tr_core::BlockId;",
        "use tr_content::queries::BlockQueries;\nuse tr_types::BlockId;",
    )
    lm = lm.replace(
        """    use crate::palette::{GLOW_DEFAULT, GLOW_FURNACE, GLOW_TORCH};

        BlockId::TORCH => (1.0, GLOW_TORCH.r, GLOW_TORCH.g, GLOW_TORCH.b),
        BlockId::FURNACE => (0.92, GLOW_FURNACE.r, GLOW_FURNACE.g, GLOW_FURNACE.b),
        _ => (0.75, GLOW_DEFAULT.r, GLOW_DEFAULT.g, GLOW_DEFAULT.b),""",
        """        BlockId::TORCH => (1.0, 1.0, 0.72, 0.32),
        BlockId::FURNACE => (0.92, 1.0, 0.45, 0.18),
        _ => (0.75, 1.0, 0.85, 0.55),""",
    )
    write(WORLD / "lightmap.rs", lm)

    # Fix all tr_core in world sources
    for name in (
        "world.rs",
        "worldgen.rs",
        "wld_load.rs",
        "tile_frame.rs",
        "wld.rs",
        "plr.rs",
        "biome.rs",
        "fluid.rs",
    ):
        p = WORLD / name
        if not p.exists():
            continue
        t = read(p)
        t = t.replace("tr_core::", "tr_types::")
        # content-ish symbols wrongly as tr_types
        for sym in (
            "try_content",
            "try_tile_sets",
            "InteractKind",
            "DoorRole",
            "RecipeStation",
            "boot_content_modules",
            "ContentRegistry",
            "BlockDef",
            "ItemDef",
        ):
            t = t.replace(f"tr_types::{sym}", f"tr_content::{sym}")
        # biome/fluid stay local
        t = t.replace("tr_types::BiomeId", "crate::biome::BiomeId")
        t = t.replace("tr_types::biome_at", "crate::biome::biome_at")
        t = t.replace("tr_types::FluidLevel", "crate::fluid::FluidLevel")
        t = t.replace("tr_types::LiquidKind", "tr_types::LiquidKind")
        t = t.replace("tr_types::SlopeKind", "tr_types::SlopeKind")
        # wld symbols
        for sym in (
            "WldCell",
            "WldProperties",
            "WldError",
            "WldFileHeader",
            "WldChest",
            "WldChestItem",
            "WldSign",
            "WldTownNpc",
            "WldSeedFlags",
            "read_chests",
            "read_file_header",
            "read_signs",
            "read_tiles",
            "read_town_npcs",
            "read_world_properties",
            "day_t_from_wld",
            "WORLD_VERSION_1_4_5",
            "WORLD_VERSION_1_4_5_8",
        ):
            t = t.replace(f"tr_types::{sym}", f"crate::wld::{sym}")
        t = t.replace("crate::content_boot::register_play_content()", "tr_content::register_play_content()")
        t = t.replace("crate::trees::stamp_column", "crate::tree_frame::stamp_column")
        t = t.replace("crate::trees::stamp_frames", "crate::tree_frame::stamp_frames")
        t = t.replace("crate::session::GameSession", "/* session moved to tr-game */ GameSession")
        # add query imports if methods used
        if re.search(r"\.(solid|is_tree|interact|door_role|frame_important|blocks_motion|is_platform|is_fluid|mineable|house_)\(", t):
            if "use tr_content::queries" not in t:
                t = "use tr_content::queries::{BlockQueries, ItemQueries, WallQueries};\n" + t
        write(p, t)

    # Fix wld_load test GameSession - read and fix properly
    wl = read(WORLD / "wld_load.rs")
    if "GameSession" in wl:
        # remove or cfg-out the test that needs GameSession
        wl = re.sub(
            r"#\[cfg\(test\)\]\nmod tests \{.*\}\n?\Z",
            "",
            wl,
            count=1,
            flags=re.S,
        )
        write(WORLD / "wld_load.rs", wl)

    # Fix wld.rs / plr.rs crate paths for ids
    for name in ("wld.rs", "plr.rs", "biome.rs", "fluid.rs"):
        p = WORLD / name
        t = read(p)
        t = t.replace("use crate::{BlockId, WallId};", "use tr_types::{BlockId, WallId};")
        t = t.replace("crate::BlockId", "tr_types::BlockId")
        t = t.replace("crate::WallId", "tr_types::WallId")
        t = t.replace("crate::ItemId", "tr_types::ItemId")
        t = t.replace("crate::LiquidKind", "tr_types::LiquidKind")
        t = t.replace("crate::SlopeKind", "tr_types::SlopeKind")
        t = t.replace("use crate::ItemId;", "use tr_types::ItemId;")
        write(p, t)


def update_game_crate() -> None:
    cargo = read(ENGINE / "tr-game" / "Cargo.toml")
    cargo = cargo.replace("tr-core = { workspace = true }\n", "")
    if "tr-types" not in cargo:
        cargo = cargo.replace(
            "[dependencies]\n",
            "[dependencies]\ntr-types = { workspace = true }\n",
        )
    write(ENGINE / "tr-game" / "Cargo.toml", cargo)

    # lib.rs
    lib = read(GAME / "lib.rs")
    if "mod save;" not in lib:
        lib = lib.replace("mod proof;\n", "mod proof;\nmod save;\n")
    lib = lib.replace(
        "crate::content_boot::boot_content",
        "tr_assets::content_boot::boot_content",
    )
    write(GAME / "lib.rs", lib)

    # Bulk replace across game src
    for p in list(GAME.rglob("*.rs")):
        t = read(p)
        orig = t
        t = t.replace("tr_core::", "TRCORE::")
        # map known symbols
        mapping = {
            "TRCORE::BlockId": "tr_types::BlockId",
            "TRCORE::ItemId": "tr_types::ItemId",
            "TRCORE::WallId": "tr_types::WallId",
            "TRCORE::NpcId": "tr_types::NpcId",
            "TRCORE::DamageHit": "tr_types::DamageHit",
            "TRCORE::DamageType": "tr_types::DamageType",
            "TRCORE::ResistProfile": "tr_types::ResistProfile",
            "TRCORE::resolve_damage": "tr_types::resolve_damage",
            "TRCORE::WeaponKind": "tr_types::WeaponKind",
            "TRCORE::WeaponStats": "tr_types::WeaponStats",
            "TRCORE::SlopeKind": "tr_types::SlopeKind",
            "TRCORE::LiquidKind": "tr_types::LiquidKind",
            "TRCORE::Tile": "tr_types::TileCell",
            "TRCORE::BiomeId": "tr_world::BiomeId",
            "TRCORE::biome_at": "tr_world::biome_at",
            "TRCORE::FluidLevel": "tr_world::FluidLevel",
            "TRCORE::try_content": "tr_content::try_content",
            "TRCORE::try_tile_sets": "tr_content::try_tile_sets",
            "TRCORE::InteractKind": "tr_content::InteractKind",
            "TRCORE::DoorRole": "tr_content::DoorRole",
            "TRCORE::RecipeDef": "tr_content::RecipeDef",
            "TRCORE::RecipeStation": "tr_content::RecipeStation",
            "TRCORE::RecipeRegistration": "tr_content::RecipeRegistration",
            "TRCORE::ContentModule": "tr_content::ContentModule",
            "TRCORE::ContentRegistry": "tr_content::ContentRegistry",
            "TRCORE::PlrSummary": "tr_world::PlrSummary",
            "TRCORE::load_plr_summary": "tr_world::load_plr_summary",
            "TRCORE::load_plr_loadout": "tr_world::load_plr_loadout",
            "TRCORE::decrypt_plr": "tr_world::decrypt_plr",
            "TRCORE::WldTownNpc": "tr_world::WldTownNpc",
            "TRCORE::day_t_from_wld": "tr_world::day_t_from_wld",
            "TRCORE::boot_content_modules": "tr_content::boot_content_modules",
        }
        for a, b in mapping.items():
            t = t.replace(a, b)
        if "TRCORE::" in t:
            # leftover
            print(f"WARN leftover TRCORE in {p}:")
            for line in t.splitlines():
                if "TRCORE::" in line:
                    print(" ", line.strip())
            t = t.replace("TRCORE::", "tr_types::")

        # crate path remaps
        repls = [
            ("crate::world::", "tr_world::"),
            ("crate::worldgen::", "tr_world::"),
            ("crate::tile_frame::", "tr_world::"),
            ("crate::lightmap::", "tr_world::"),
            ("crate::housing::", "tr_world::"),
            ("crate::wld_load::", "tr_world::"),
            ("crate::content_boot::", "tr_assets::content_boot::"),
            ("crate::xnb::", "tr_assets::xnb::"),
            ("crate::sheets::", "tr_assets::sheets::"),
            ("crate::install::", "tr_assets::install::"),
            ("crate::trees::stamp_column", "tr_world::stamp_column"),
            ("crate::trees::stamp_frames", "tr_world::stamp_frames"),
            ("use crate::trees::TreeAtlas", "use crate::render::trees::TreeAtlas"),
            ("crate::trees::", "crate::render::trees::"),
            ("crate::sky::", "crate::render::sky::"),
            ("crate::hud::", "crate::render::hud::"),
            ("crate::screens::", "crate::render::screens::"),
            ("crate::terrain_edges::", "crate::render::terrain_edges::"),
            ("crate::world_view::", "crate::render::world_view::"),
        ]
        for a, b in repls:
            t = t.replace(a, b)

        # add query trait imports when method calls likely
        if re.search(
            r"\.(solid|blocks_motion|is_fluid|is_tree|is_ladder|is_platform|replaceable|mineable|mine_power_need|light_radius|frame_important|texture_file|max_hp|interact|door_role|drop_item|house_space|house_furniture|blocks_light|emits_light|is_registered|as_block|as_wall|heal_amount|mine_power|melee_damage|is_tool|max_durability|is_grapple|is_hammer|is_accessory|bag_bonus_slots|weapon\(|is_weapon|label)\(",
            t,
        ):
            if "use tr_content::queries" not in t and "BlockQueries" not in t:
                t = (
                    "use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};\n"
                    + t
                )

        if t != orig:
            write(p, t)

    # Fix save.rs imports
    if (GAME / "save.rs").exists():
        s = read(GAME / "save.rs")
        s = s.replace("use tr_types::ItemId;", "use tr_types::ItemId;")
        s = s.replace("use crate::enemy::Enemy;", "use crate::enemy::Enemy;")
        s = s.replace("use crate::player::Player;", "use crate::player::Player;")
        s = s.replace("use tr_world::World;", "use tr_world::World;")
        s = s.replace("use crate::world::World;", "use tr_world::World;")
        write(GAME / "save.rs", s)

    # npc TownKind / HouseSlot occupied NpcId
    npc = read(GAME / "npc.rs")
    npc = npc.replace(
        "houses[house_i].occupied = Some(kind);",
        "houses[house_i].occupied = Some(kind.npc_id());",
    )
    npc = npc.replace(
        "houses[house_i].occupied = Some(TownKind::Merchant);",
        "houses[house_i].occupied = Some(TownKind::Merchant.npc_id());",
    )
    # ensure TownKind has npc_id
    if "fn npc_id" not in npc:
        npc = npc.replace(
            "impl TownKind {",
            "impl TownKind {\n    pub fn npc_id(self) -> tr_types::NpcId {\n        match self {\n            Self::Guide => tr_types::NpcId::GUIDE,\n            Self::Merchant => tr_types::NpcId::MERCHANT,\n        }\n    }\n",
        )
    write(GAME / "npc.rs", npc)


def update_workspace_and_bindings() -> None:
    root = read(ROOT / "Cargo.toml")
    root = root.replace('tr-core = { path = "projects/engine/tr-core" }\n', "")
    write(ROOT / "Cargo.toml", root)

    for rel in (
        "projects/bindings/tr-napi/Cargo.toml",
        "projects/bindings/tr-wasm/Cargo.toml",
    ):
        p = ROOT / rel
        t = read(p)
        t = t.replace("tr-core = { workspace = true }\n", "tr-content = { workspace = true }\n")
        write(p, t)

    host = read(ROOT / "projects/bindings/tr-napi/src/host.rs")
    host = host.replace("tr_core::try_content()", "tr_content::try_content()")
    write(ROOT / "projects/bindings/tr-napi/src/host.rs", host)


def delete_tr_core() -> None:
    core_dir = ENGINE / "tr-core"
    if core_dir.exists():
        shutil.rmtree(core_dir)
        print("deleted projects/engine/tr-core")


def main() -> None:
    build_ids_rs()
    build_queries_rs()
    patch_tile_for_types()
    copy_simple_to_types()
    update_types_lib()
    move_world_modules()
    extract_tree_frame()
    update_content_crate()
    update_assets_crate()
    update_world_crate()
    update_game_crate()
    update_workspace_and_bindings()
    delete_tr_core()
    print("hard-cut migrate done")


if __name__ == "__main__":
    main()
