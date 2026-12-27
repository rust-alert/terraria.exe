/**
 * Build `tr-napi` and install the `.node` into `projects/platforms/native/terraria-<short>/`.
 *
 * Usage: node scripts/build/napi.mjs [--release]
 *
 * 按 Cargo JSON 制品消息定位本次真正生成的动态库，不扫描旧候选文件。
 */
import { spawnSync } from "node:child_process";
import {
    copyFileSync,
    existsSync,
    mkdirSync,
    readFileSync,
    writeFileSync,
} from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(
    path.dirname(fileURLToPath(import.meta.url)),
    "../..",
);
const release = process.argv.includes("--release");

/** @returns {{ triple: string, short: string, os: string[], cpu: string[] }} */
function platformInfo() {
    const { platform, arch } = process;
    if (platform === "win32" && arch === "x64") {
        return {
            triple: "win32-x64-msvc",
            short: "win32-x64",
            os: ["win32"],
            cpu: ["x64"],
        };
    }
    if (platform === "win32" && arch === "arm64") {
        return {
            triple: "win32-arm64-msvc",
            short: "win32-arm64",
            os: ["win32"],
            cpu: ["arm64"],
        };
    }
    if (platform === "darwin" && arch === "arm64") {
        return {
            triple: "darwin-arm64",
            short: "darwin-arm64",
            os: ["darwin"],
            cpu: ["arm64"],
        };
    }
    if (platform === "darwin" && arch === "x64") {
        return {
            triple: "darwin-x64",
            short: "darwin-x64",
            os: ["darwin"],
            cpu: ["x64"],
        };
    }
    if (platform === "linux" && arch === "x64") {
        return {
            triple: "linux-x64-gnu",
            short: "linux-x64",
            os: ["linux"],
            cpu: ["x64"],
        };
    }
    if (platform === "linux" && arch === "arm64") {
        return {
            triple: "linux-arm64-gnu",
            short: "linux-arm64",
            os: ["linux"],
            cpu: ["arm64"],
        };
    }
    const triple = `${platform}-${arch}`;
    return { triple, short: triple, os: [platform], cpu: [arch] };
}

const cargoArgs = [
    "build",
    "--manifest-path",
    path.join(root, "Cargo.toml"),
    "-p",
    "tr-napi",
    "--features",
    "node",
    "--locked",
    "--message-format=json-render-diagnostics",
];
if (release) cargoArgs.push("--release");

console.log(`cargo ${cargoArgs.join(" ")}`);
const build = spawnSync("cargo", cargoArgs, {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 128 * 1024 * 1024,
    shell: false,
    windowsHide: true,
});
if (build.stdout && process.env.TR_CARGO_DEBUG === "1") {
    process.stdout.write(build.stdout);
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

const wantedExt =
    process.platform === "win32"
        ? ".dll"
        : process.platform === "darwin"
          ? ".dylib"
          : ".so";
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
    if (msg.target?.name !== "tr_napi") continue;
    if (!Array.isArray(msg.filenames)) continue;
    const found = msg.filenames.find(
        (f) =>
            String(f).endsWith(wantedExt) && !String(f).endsWith(".d.lib"),
    );
    if (found) {
        artifact = found;
    }
}

if (!artifact || !existsSync(artifact)) {
    console.error(
        `Cargo 未报告 tr_napi 的 ${wantedExt} 制品（artifact=${artifact ?? "null"}）。`,
    );
    process.exit(1);
}
if (readFileSync(artifact).length === 0) {
    console.error(`tr_napi 制品为空：${artifact}`);
    process.exit(1);
}

const plat = platformInfo();
const outDir = path.join(
    root,
    "projects",
    "platforms",
    "native",
    `terraria-${plat.short}`,
);
mkdirSync(outDir, { recursive: true });

const binaryName = `tr.${plat.triple}.node`;
const pkgJsonPath = path.join(outDir, "package.json");
writeFileSync(
    pkgJsonPath,
    `${JSON.stringify(
        {
            name: `@game-gpt/terraria-${plat.short}`,
            version: "0.0.0",
            private: true,
            description: `Terraria native N-API addon (${plat.short})`,
            license: "Apache-2.0",
            os: plat.os,
            cpu: plat.cpu,
            main: binaryName,
            files: [binaryName, "README.md"],
            preferUnplugged: true,
        },
        null,
        4,
    )}\n`,
);

const readmePath = path.join(outDir, "README.md");
if (!existsSync(readmePath)) {
    writeFileSync(
        readmePath,
        `# \`@game-gpt/terraria-${plat.short}\`\n\n` +
            `原生 N-API 平台包。\`main\` 为 \`${binaryName}\`（由 \`node scripts/build/napi.mjs\` 写入）。\n` +
            `元包 \`@game-gpt/terraria\` 经 optionalDependencies 加载。\n`,
    );
}

const dest = path.join(outDir, binaryName);
copyFileSync(artifact, dest);
console.log(`napi: ${artifact} → ${dest}`);