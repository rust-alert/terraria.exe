/**
 * 构建 `tr-wasm`（wasm32-unknown-unknown / release），按 Cargo JSON 制品消息
 * 定位实际 `.wasm` 文件，校验魔数后复制到本包根 `tr_bg.wasm`。
 *
 * 支持外部 `CARGO_TARGET_DIR` 与 Cargo 配置的 target-dir，不猜旧产物。
 */
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const pkgRoot = resolve(here, "..");
const repoRoot = resolve(pkgRoot, "../../../..");
const manifest = join(repoRoot, "Cargo.toml");

const cargoArgs = [
    "build",
    "--manifest-path",
    manifest,
    "-p",
    "tr-wasm",
    "--target",
    "wasm32-unknown-unknown",
    "--release",
    "--locked",
    "--message-format=json-render-diagnostics",
];
console.log(`cargo ${cargoArgs.join(" ")}`);
const build = spawnSync("cargo", cargoArgs, {
    cwd: repoRoot,
    encoding: "utf8",
    maxBuffer: 128 * 1024 * 1024,
    shell: false,
    windowsHide: true,
});
if (build.stdout) {
    // JSON 制品消息不直接刷屏；诊断已由 Cargo 渲染到 stderr。
    if (process.env.TR_CARGO_DEBUG === "1") {
        process.stdout.write(build.stdout);
    }
}
if (build.stderr) {
    process.stderr.write(build.stderr);
}
if (build.error) {
    console.error(build.error.message);
    process.exit(1);
}
if (build.status !== 0) {
    process.exit(build.status ?? 1);
}

let artifact = null;
for (const line of build.stdout.split(/\r?\n/)) {
    if (!line.startsWith("{")) continue;
    let msg;
    try {
        msg = JSON.parse(line);
    } catch {
        continue;
    }
    if (msg.reason !== "compiler-artifact") continue;
    const target = msg.target;
    if (target?.name !== "tr_wasm") continue;
    if (!Array.isArray(msg.filenames)) continue;
    const wasm = msg.filenames.find((f) => String(f).endsWith(".wasm"));
    if (wasm) {
        artifact = wasm;
    }
}

if (!artifact || !existsSync(artifact)) {
    console.error(
        `Cargo 未报告 tr_wasm 的 Wasm 制品（artifact=${artifact ?? "null"}）。请确认已安装 wasm32-unknown-unknown 目标。`,
    );
    process.exit(1);
}

const bytes = readFileSync(artifact);
const magic = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
if (bytes.length < magic.length || magic.some((b, i) => bytes[i] !== b)) {
    console.error(`Cargo 制品不是有效的 Wasm 1.0 模块：${artifact}`);
    process.exit(1);
}

const dest = join(pkgRoot, "tr_bg.wasm");
mkdirSync(pkgRoot, { recursive: true });
copyFileSync(artifact, dest);
const sha256 = createHash("sha256").update(bytes).digest("hex");
console.log(
    `wasm: ${artifact} (${bytes.length} bytes, sha256 ${sha256}) → ${dest}`,
);