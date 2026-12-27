/**
 * 将 `tr-wasm` 的 release Wasm 拷到本包根目录 `tr_bg.wasm`。
 *
 * 遵循 `CARGO_TARGET_DIR`（相对路径按仓库根解析）；校验 Wasm 魔数。
 */
import {
    copyFileSync,
    existsSync,
    mkdirSync,
    readFileSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const pkgRoot = resolve(here, "..");
const repoRoot = resolve(pkgRoot, "../../../..");
const cargoTarget = (process.env.CARGO_TARGET_DIR ?? "").trim();
const targetRoot = cargoTarget ? resolve(repoRoot, cargoTarget) : join(repoRoot, "target");
const src = join(
    targetRoot,
    "wasm32-unknown-unknown/release/tr_wasm.wasm",
);
const dest = join(pkgRoot, "tr_bg.wasm");

if (!existsSync(src)) {
    console.error(
        `未找到 ${src}\n请先：rustup target add wasm32-unknown-unknown\n然后：pnpm --filter @game-gpt/terraria-unknown-wasm32 build:wasm`,
    );
    process.exit(1);
}

const bytes = readFileSync(src);
const magic = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
if (bytes.length < magic.length || magic.some((b, i) => bytes[i] !== b)) {
    console.error(`不是有效的 Wasm 1.0 模块：${src}`);
    process.exit(1);
}

mkdirSync(pkgRoot, { recursive: true });
copyFileSync(src, dest);
console.log(`已拷贝 → ${dest}（${bytes.length} bytes）`);