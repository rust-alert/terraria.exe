#!/usr/bin/env node
// TR-9G：从当前候选构建产物生成隔离安装夹具，不依赖相邻引擎或仓库源码。
// 用法：node scripts/acceptance/run-install-fixture.mjs --out <仓库外目录> --report <json>
// 仅验证包装载、平台分派、参数/环境/运行错误区分与产物哈希；不自动启动真实窗口。
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
    chmodSync,
    copyFileSync,
    existsSync,
    mkdirSync,
    readdirSync,
    readFileSync,
    rmSync,
    statSync,
    writeFileSync,
} from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const args = process.argv.slice(2);
function arg(name) {
    const i = args.indexOf(name);
    return i >= 0 ? args[i + 1] : undefined;
}
const out = arg("--out");
const reportPath = arg("--report");
if (!out || !reportPath) {
    console.error("用法：node scripts/acceptance/run-install-fixture.mjs --out <dir> --report <json>");
    process.exit(2);
}

const host = path.join(root, "projects/hosts/terraria");
const native = path.join(root, "projects/platforms/native/terraria-win32-x64");
for (const required of [
    path.join(host, "dist/cli.js"),
    path.join(host, "dist/index.js"),
    path.join(native, "tr.win32-x64-msvc.node"),
]) {
    if (!existsSync(required)) {
        console.error(`缺少候选构建产物：${required}`);
        process.exit(2);
    }
}

rmSync(out, { recursive: true, force: true });
const app = path.join(out, "app");
function copyPlain(from, to) {
    const st = statSync(from);
    if (st.isDirectory()) {
        mkdirSync(to, { recursive: true });
        for (const entry of readdirSync(from)) copyPlain(path.join(from, entry), path.join(to, entry));
    } else {
        mkdirSync(path.dirname(to), { recursive: true });
        copyFileSync(from, to);
    }
}
for (const name of ["package.json", "README.md", "bin", "dist"]) {
    copyPlain(path.join(host, name), path.join(app, name));
}
for (const name of ["package.json", "tr.win32-x64-msvc.node"]) {
    copyPlain(path.join(native, name), path.join(app, "node_modules/@game-gpt/terraria-win32-x64", name));
}

function walk(dir) {
    const files = [];
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
        const full = path.join(dir, entry.name);
        if (entry.isDirectory()) files.push(...walk(full));
        else files.push(full);
    }
    return files.sort();
}
const files = walk(out).map((file) => {
    const bytes = readFileSync(file);
    return {
        path: path.relative(out, file).replaceAll("\\", "/"),
        bytes: statSync(file).size,
        sha256: createHash("sha256").update(bytes).digest("hex"),
    };
});

const checks = [];
const cwd = path.join(out, "cwd");
mkdirSync(cwd, { recursive: true });
function run(name, code, env = {}) {
    const result = spawnSync(process.execPath, ["-e", code], {
        cwd,
        encoding: "utf8",
        env: { ...process.env, ...env },
        windowsHide: true,
    });
    checks.push({
        name,
        exit_code: result.status,
        stdout: (result.stdout || "").trim().slice(0, 600),
        stderr: (result.stderr || "").trim().slice(0, 600),
    });
    return result;
}
const requireHost = JSON.stringify(path.join(app, "dist/index.js"));
run(
    "installed-load-default",
    `const {loadTerraria}=require(${requireHost});const h=loadTerraria();const i=h.info();if(i.name!=='Terraria'||h.vec2Length(3,4)!==5)process.exit(3);console.log(JSON.stringify(i));`,
);
run(
    "installed-load-explicit-platform",
    `const {loadTerraria}=require(${requireHost});const h=loadTerraria({platformPackage:'@game-gpt/terraria-win32-x64'});if(h.info().name!=='Terraria')process.exit(3);console.log(h.info().npmPackage);`,
);
run(
    "missing-native-env",
    `const {loadTerraria}=require(${requireHost});try{loadTerraria();process.exit(2)}catch(e){if(!/不存在/.test(String(e.message)))process.exit(3);console.log(String(e.message))}`,
    { TR_NATIVE_NODE: "Z:\\tr9g-no-such\\tr.node" },
);
run(
    "wrong-platform-package",
    `const {loadTerraria}=require(${requireHost});try{loadTerraria({platformPackage:'@game-gpt/terraria-linux-arm64'});process.exit(2)}catch(e){if(!/不匹配|不受支持/.test(String(e.message)))process.exit(3);console.log(String(e.message))}`,
);
run(
    "invalid-install-path",
    `const {loadTerraria}=require(${requireHost});const h=loadTerraria();try{h.validatePath('Z:\\\\tr9g-no-such');process.exit(2)}catch(e){console.log(String(e.message))}`,
);

const cli = path.join(app, "bin/terraria.cjs");
const usage = spawnSync(process.execPath, [cli, "--path"], { cwd, encoding: "utf8", windowsHide: true });
checks.push({ name: "cli-usage-error", exit_code: usage.status, stdout: (usage.stdout || "").trim(), stderr: (usage.stderr || "").trim().slice(0, 600) });
const badPath = spawnSync(process.execPath, [cli, "emulate", "--path", "Z:\\tr9g-no-such"], { cwd, encoding: "utf8", windowsHide: true });
checks.push({ name: "cli-runtime-error", exit_code: badPath.status, stdout: (badPath.stdout || "").trim(), stderr: (badPath.stderr || "").trim().slice(0, 600) });

// TR-9G 启动级诊断：这些场景都在打开窗口前失败，不会弹出交互窗口。
const fakeRoot = path.join(out, "fake-installs");
mkdirSync(fakeRoot, { recursive: true });
const missingContent = path.join(fakeRoot, "missing-content");
mkdirSync(missingContent, { recursive: true });
const missingImages = path.join(fakeRoot, "missing-images");
mkdirSync(missingImages, { recursive: true });
mkdirSync(path.join(missingImages, "Content"), { recursive: true });
const emptyImages = path.join(fakeRoot, "empty-images");
mkdirSync(path.join(emptyImages, "Content/Images"), { recursive: true });
const badImages = path.join(fakeRoot, "corrupt-images");
mkdirSync(path.join(badImages, "Content/Images"), { recursive: true });
for (const name of ["Tiles_0.xnb", "Item_0.xnb", "Player_0_0.xnb"]) {
    writeFileSync(path.join(badImages, "Content/Images", name), Buffer.from("not-xnb"));
}
const readonlyImages = path.join(fakeRoot, "readonly-empty-images");
const roDir = path.join(readonlyImages, "Content/Images");
mkdirSync(roDir, { recursive: true });
chmodSync(roDir, 0o555);
const beforeRo = walk(readonlyImages).length;
function startupCase(name, dir, pattern) {
    const r = spawnSync(process.execPath, [cli, "emulate", "--path", dir], { cwd, encoding: "utf8", windowsHide: true, timeout: 15000 });
    const stderr = (r.stderr || "").trim();
    const passed = r.status === 1 && pattern.test(stderr) && !/at main/.test(stderr);
    checks.push({ name, exit_code: r.status, stdout: (r.stdout || "").trim().slice(0, 600), stderr: stderr.slice(0, 600), passed });
}
startupCase("startup-missing-content", missingContent, /未找到 Content\//);
startupCase("startup-missing-images", missingImages, /未找到 Content\/Images\//);
startupCase("startup-empty-images", emptyImages, /缺少 Tiles_0\.xnb/);
startupCase("startup-corrupt-xnb", badImages, /XNB|贴图|解码|读取/);
startupCase("startup-readonly-empty-images", readonlyImages, /缺少 Tiles_0\.xnb/);
chmodSync(roDir, 0o755);
const readonlyNoWrites = walk(readonlyImages).length === beforeRo;

const identities = [];
for (let i = 0; i < 3; i += 1) {
    const r = spawnSync(
        process.execPath,
        ["-e", `const {loadTerraria}=require(${requireHost});console.log(JSON.stringify(loadTerraria().info()));`],
        { cwd, encoding: "utf8", windowsHide: true },
    );
    identities.push({ exit_code: r.status, stdout: (r.stdout || "").trim(), stderr: (r.stderr || "").trim() });
}
const sameIdentity = identities.every((x) => x.exit_code === 0 && x.stdout === identities[0].stdout);
const strayStatus = existsSync(path.join(cwd, "terraria_status.txt"));

const expect = {
    "installed-load-default": (c) => c.exit_code === 0,
    "installed-load-explicit-platform": (c) => c.exit_code === 0,
    "missing-native-env": (c) => c.exit_code === 0,
    "wrong-platform-package": (c) => c.exit_code === 0,
    "invalid-install-path": (c) => c.exit_code === 0,
    "cli-usage-error": (c) => c.exit_code === 2 && !/at main/.test(c.stderr),
    "cli-runtime-error": (c) => c.exit_code === 1,
};
for (const c of checks) if (expect[c.name]) c.passed = Boolean(expect[c.name](c));
const failed = checks.filter((c) => !c.passed).map((c) => c.name);
const report = {
    schema: "terraria.install-fixture/v1",
    status: failed.length === 0 && sameIdentity && !strayStatus && readonlyNoWrites ? "passed" : "failed",
    note: "隔离安装夹具：装载、平台分派、参数/环境/运行错误区分与产物哈希；未自动打开真实窗口，未执行进场/退出重开全流程。",
    fixture: out,
    file_count: files.length,
    files,
    checks,
    three_fresh_loads_same_identity: sameIdentity,
    stray_status_file: strayStatus,
    readonly_fixture_no_writes: readonlyNoWrites,
    failed,
};
mkdirSync(path.dirname(reportPath), { recursive: true });
writeFileSync(reportPath, JSON.stringify(report, null, 2));
console.log(JSON.stringify({ status: report.status, file_count: files.length, checks: checks.map((c) => [c.name, c.exit_code, c.passed]), sameIdentity, strayStatus, readonlyNoWrites }));
process.exit(report.status === "passed" ? 0 : 1);
