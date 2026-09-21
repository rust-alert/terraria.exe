/**
 * 一次性粗粒度 crate 搬迁。
 *
 * 只移动整文件、写新 crate 骨架、改 workspace 依赖和因此失效的 `mod` 行。
 * 不改模块内部的 `use`。身份类型仍留在 `tr-core` 的 `lib.rs`，待手工拆。
 *
 *   node scripts/reshape-crates.mjs
 *
 * 已搬走的源文件会跳过。目标已存在且源仍在时中止，避免覆盖。
 */

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

/** @type {{ from: string, to: string }[]} */
const moves = [
    // tr-core → tr-content
    { from: "projects/engine/tr-core/src/content.rs", to: "projects/engine/tr-content/src/registry.rs" },
    { from: "projects/engine/tr-core/src/content_module.rs", to: "projects/engine/tr-content/src/module.rs" },
    { from: "projects/engine/tr-core/src/schema.rs", to: "projects/engine/tr-content/src/schema.rs" },
    { from: "projects/engine/tr-core/src/tile_sets.rs", to: "projects/engine/tr-content/src/compiled.rs" },
    { from: "projects/engine/tr-core/src/recipe.rs", to: "projects/engine/tr-content/src/recipes.rs" },
    // tr-game 内容表 → tr-content（保持原文件名）
    { from: "projects/engine/tr-game/src/content_tiles.rs", to: "projects/engine/tr-content/src/content_tiles.rs" },
    { from: "projects/engine/tr-game/src/content_items.rs", to: "projects/engine/tr-content/src/content_items.rs" },
    { from: "projects/engine/tr-game/src/content_npcs.rs", to: "projects/engine/tr-content/src/content_npcs.rs" },
    { from: "projects/engine/tr-game/src/content_recipes.rs", to: "projects/engine/tr-content/src/content_recipes.rs" },
    // tr-game → tr-world
    { from: "projects/engine/tr-game/src/world.rs", to: "projects/engine/tr-world/src/world.rs" },
    { from: "projects/engine/tr-game/src/worldgen.rs", to: "projects/engine/tr-world/src/worldgen.rs" },
    { from: "projects/engine/tr-game/src/tile_frame.rs", to: "projects/engine/tr-world/src/tile_frame.rs" },
    { from: "projects/engine/tr-game/src/lightmap.rs", to: "projects/engine/tr-world/src/lightmap.rs" },
    { from: "projects/engine/tr-game/src/housing.rs", to: "projects/engine/tr-world/src/housing.rs" },
    { from: "projects/engine/tr-game/src/save.rs", to: "projects/engine/tr-world/src/save.rs" },
    { from: "projects/engine/tr-game/src/wld_load.rs", to: "projects/engine/tr-world/src/wld_load.rs" },
    // tr-game → tr-assets
    { from: "projects/engine/tr-game/src/xnb.rs", to: "projects/engine/tr-assets/src/xnb.rs" },
    { from: "projects/engine/tr-game/src/install.rs", to: "projects/engine/tr-assets/src/install.rs" },
    { from: "projects/engine/tr-game/src/content_boot.rs", to: "projects/engine/tr-assets/src/content_boot.rs" },
    { from: "projects/engine/tr-game/src/content_export.rs", to: "projects/engine/tr-assets/src/content_export.rs" },
    { from: "projects/engine/tr-game/src/sheets.rs", to: "projects/engine/tr-assets/src/sheets.rs" },
    // 绘制决策留在 tr-game，只换目录
    { from: "projects/engine/tr-game/src/world_view.rs", to: "projects/engine/tr-game/src/render/world_view.rs" },
    { from: "projects/engine/tr-game/src/sky.rs", to: "projects/engine/tr-game/src/render/sky.rs" },
    { from: "projects/engine/tr-game/src/trees.rs", to: "projects/engine/tr-game/src/render/trees.rs" },
    { from: "projects/engine/tr-game/src/terrain_edges.rs", to: "projects/engine/tr-game/src/render/terrain_edges.rs" },
    { from: "projects/engine/tr-game/src/hud.rs", to: "projects/engine/tr-game/src/render/hud.rs" },
    { from: "projects/engine/tr-game/src/screens.rs", to: "projects/engine/tr-game/src/render/screens.rs" },
];

const dropGameMods = new Set([
    "content_boot",
    "content_export",
    "content_items",
    "content_npcs",
    "content_recipes",
    "content_tiles",
    "housing",
    "hud",
    "install",
    "lightmap",
    "save",
    "screens",
    "sheets",
    "sky",
    "terrain_edges",
    "tile_frame",
    "trees",
    "wld_load",
    "world",
    "world_view",
    "worldgen",
    "xnb",
]);

const dropCoreMods = new Set([
    "content",
    "content_module",
    "recipe",
    "schema",
    "tile_sets",
]);

/** 只改 tr-content 里因改名而断开的模块路径。 */
const contentPathRewrites = [
    ["crate::content_module::", "crate::module::"],
    ["crate::tile_sets::", "crate::compiled::"],
    ["crate::content::", "crate::registry::"],
    ["crate::recipe::", "crate::recipes::"],
];

function abs(rel) {
    return path.join(root, rel);
}

function fail(message) {
    console.error(message);
    process.exit(1);
}

function writeIfMissing(rel, contents) {
    const file = abs(rel);
    if (fs.existsSync(file)) {
        console.log(`keep  ${rel}`);
        return;
    }
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, contents, "utf8");
    console.log(`write ${rel}`);
}

function moveFile(fromRel, toRel) {
    const from = abs(fromRel);
    const to = abs(toRel);
    const fromOk = fs.existsSync(from);
    const toOk = fs.existsSync(to);
    if (!fromOk && toOk) {
        console.log(`skip  ${fromRel}`);
        return;
    }
    if (!fromOk && !toOk) {
        fail(`缺少源文件：${fromRel}`);
    }
    if (fromOk && toOk) {
        fail(`目标已存在，拒绝覆盖：${toRel}`);
    }
    fs.mkdirSync(path.dirname(to), { recursive: true });
    fs.renameSync(from, to);
    console.log(`move  ${fromRel} -> ${toRel}`);
}

function cargoToml(name, description, deps) {
    const depLines = deps.map(([key, value]) => `${key} = ${value}`).join("\n");
    return `[package]
name = "${name}"
version.workspace = true
edition.workspace = true
authors.workspace = true
license.workspace = true
readme.workspace = true
description = "${description}"
keywords = ["terraria", "sandbox"]
categories = ["game-development"]
publish = false

[dependencies]
${depLines}
`;
}

function patch(rel, edit) {
    const file = abs(rel);
    const before = fs.readFileSync(file, "utf8");
    const after = edit(before);
    if (after === before) {
        console.log(`same  ${rel}`);
        return;
    }
    fs.writeFileSync(file, after, "utf8");
    console.log(`patch ${rel}`);
}

function stripModLines(text, names) {
    return text
        .split(/\r?\n/)
        .filter((line) => {
            const matched = line.match(/^mod ([A-Za-z0-9_]+);$/);
            return !(matched && names.has(matched[1]));
        })
        .join("\n");
}

function ensureWorkspaceDeps(text) {
    const lines = [
        'tr-assets = { path = "projects/engine/tr-assets" }',
        'tr-content = { path = "projects/engine/tr-content" }',
        'tr-world = { path = "projects/engine/tr-world" }',
    ];
    let next = text;
    for (const line of lines) {
        if (!next.includes(line)) {
            const anchor = "tr-core = { path = \"projects/engine/tr-core\" }\n";
            if (!next.includes(anchor)) {
                fail("workspace Cargo.toml 找不到 tr-core 依赖行");
            }
            next = next.replace(anchor, `${line}\n${anchor}`);
        }
    }
    return next;
}

function ensureGameDeps(text) {
    let next = text.replace(/\r?\nlzxd = "0\.2\.7"\n/, "\n");
    const block = [
        "tr-assets = { workspace = true }",
        "tr-content = { workspace = true }",
        "tr-world = { workspace = true }",
    ];
    const missing = block.filter((line) => !next.includes(line));
    if (missing.length === 0) {
        return next;
    }
    const anchor = "tr-core = { workspace = true }\n";
    if (!next.includes(anchor)) {
        fail("tr-game Cargo.toml 找不到 tr-core 依赖行");
    }
    return next.replace(anchor, `${anchor}${missing.join("\n")}\n`);
}

function rewriteContentPaths(text) {
    let next = text;
    for (const [from, to] of contentPathRewrites) {
        next = next.split(from).join(to);
    }
    return next;
}

writeIfMissing(
    "projects/engine/tr-content/Cargo.toml",
    cargoToml("tr-content", "Terraria 内容注册表：方块、物品、墙、NPC 与配方", [
        ["tr-types", "{ workspace = true }"],
        ["spark-core", "{ workspace = true }"],
    ]),
);
writeIfMissing(
    "projects/engine/tr-content/src/lib.rs",
    `#![warn(missing_docs)]
//! Terraria 内容注册表。
//!
//! 世界存储、物理、绘制和主循环不在本 crate。

/// 从内容表编译出的查询缓存。不是第二份内容真相。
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
/// 配方定义。
pub mod recipes;
/// 内容注册表。
pub mod registry;
/// 内容 schema 到定义的转换。
pub mod schema;
`,
);

writeIfMissing(
    "projects/engine/tr-assets/Cargo.toml",
    cargoToml("tr-assets", "Terraria 资源格式解释：XNB、图集帧与安装目录。不含 GPU 上传", [
        ["tr-content", "{ workspace = true }"],
        ["tr-types", "{ workspace = true }"],
        ["spark-image", "{ workspace = true }"],
        ["lzxd", '"0.2.7"'],
    ]),
);
writeIfMissing(
    "projects/engine/tr-assets/src/lib.rs",
    `#![warn(missing_docs)]
//! Terraria 专有资源解释。
//!
//! 资源句柄、缓存、异步加载和 GPU 上传属于 Spark。本 crate 只解释 Terraria 格式。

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
`,
);

writeIfMissing(
    "projects/engine/tr-world/Cargo.toml",
    cargoToml("tr-world", "Terraria 世界数据与世界规则。不含绘制、输入与窗口", [
        ["tr-assets", "{ workspace = true }"],
        ["tr-content", "{ workspace = true }"],
        ["tr-types", "{ workspace = true }"],
        ["spark-core", "{ workspace = true }"],
        ["spark-ecs", "{ workspace = true }"],
    ]),
);
writeIfMissing(
    "projects/engine/tr-world/src/lib.rs",
    `#![warn(missing_docs)]
//! Terraria 世界数据与世界规则。
//!
//! 实体调度使用 Spark ECS。本 crate 不实现绘制列表、窗口、输入或 UI。

/// 房屋判定。
pub mod housing;
/// 光照数据。
pub mod lightmap;
/// 世界存档。
pub mod save;
/// 物块帧选择。
pub mod tile_frame;
/// \`.wld\` 领域转换。
pub mod wld_load;
/// 世界格子存储与查询。
pub mod world;
/// 世界生成。
pub mod worldgen;
`,
);

writeIfMissing(
    "projects/engine/tr-game/src/render/mod.rs",
    `//! 把 Terraria 状态收成 Spark 绘制命令。
//!
//! Spark 负责怎么画。这里只决定画什么。

/// 游戏内 HUD。
pub(crate) mod hud;
/// 标题与选单屏幕。
pub(crate) mod screens;
/// 天空背景。
pub(crate) mod sky;
/// 地形边缘。
pub(crate) mod terrain_edges;
/// 树冠与树干绘制。
pub(crate) mod trees;
/// 世界视口。
pub(crate) mod world_view;
`,
);

for (const entry of moves) {
    moveFile(entry.from, entry.to);
}

const contentSrc = abs("projects/engine/tr-content/src");
for (const name of fs.readdirSync(contentSrc)) {
    if (!name.endsWith(".rs") || name === "lib.rs") {
        continue;
    }
    patch(path.join("projects/engine/tr-content/src", name), rewriteContentPaths);
}

patch("Cargo.toml", ensureWorkspaceDeps);
patch("projects/engine/tr-game/Cargo.toml", ensureGameDeps);

patch("projects/engine/tr-game/src/lib.rs", (text) => {
    let next = stripModLines(text, dropGameMods);
    if (!next.includes("mod render;")) {
        next = next.replace("mod proof;\n", "mod proof;\nmod render;\n");
    }
    next = next.replaceAll(
        "pub use crate::content_boot::",
        "pub use tr_assets::content_boot::",
    );
    next = next.replaceAll(
        "pub use crate::content_export::",
        "pub use tr_assets::content_export::",
    );
    return next;
});

patch("projects/engine/tr-core/src/lib.rs", (text) => {
    const note = "//! 内容表已迁到 `tr-content`。本文件里的标识类型与再导出尚未手工拆开。\n";
    let next = stripModLines(text, dropCoreMods);
    if (!next.includes("内容表已迁到")) {
        next = next.replace(
            "//! Terraria 游戏层基类型、方块与物品表。\n",
            `//! Terraria 游戏层基类型、方块与物品表。\n${note}`,
        );
    }
    return next;
});

console.log("reshape done");
