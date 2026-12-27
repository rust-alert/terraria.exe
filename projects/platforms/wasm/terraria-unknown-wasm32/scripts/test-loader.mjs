/**
 * WASM 加载器回归：真实模块、缺失、损坏、缺导出与显式 JS 后端。
 * 需先 `pnpm build` 与 `pnpm build:wasm`。
 */
import assert from "node:assert/strict";
import {
    mkdtempSync,
    rmdirSync,
    unlinkSync,
    writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const mod = await import("../dist/index.js");
const { loadTerrariaWasm, TerrariaWasmLoadError, platformPackage } = mod;

async function expectKind(fn, kind) {
    try {
        await fn();
    } catch (err) {
        assert.ok(
            err instanceof TerrariaWasmLoadError,
            `应抛出 TerrariaWasmLoadError，实际：${err}`,
        );
        assert.equal(err.kind, kind, `错误类型应为 ${kind}，实际 ${err.kind}`);
        return err;
    }
    assert.fail(`应抛出 ${kind}`);
}

// 1. 真实 Wasm。
const real = await loadTerrariaWasm();
assert.equal(real.backend, "wasm");
assert.equal(real.info().backend, "wasm");
assert.equal(real.info().npm_package, platformPackage);
assert.equal(real.info().npm_package, "@game-gpt/terraria-unknown-wasm32");
assert.equal(real.info().version, "0.0.0");
assert.ok(Math.abs(real.vec2Length(3, 4) - 5) < 1e-9);
console.log("PASS wasm real module", real.info());

const dir = mkdtempSync(join(tmpdir(), "tr-wasm-loader-"));
const corruptPath = join(dir, "corrupt.wasm");
const emptyModulePath = join(dir, "empty.wasm");
try {
    // 2. 缺失：绝不回退 JS。
    await expectKind(
        () =>
            loadTerrariaWasm({
                wasmUrl: pathToFileURL(join(dir, "missing.wasm")),
            }),
        "missing",
    );
    console.log("PASS wasm missing -> missing");

    // 3. 损坏文件。
    writeFileSync(corruptPath, "not a wasm module");
    await expectKind(
        () => loadTerrariaWasm({ wasmUrl: pathToFileURL(corruptPath) }),
        "corrupt",
    );
    console.log("PASS wasm corrupt -> corrupt");

    // 4. 合法但没有任何导出的 Wasm。
    writeFileSync(
        emptyModulePath,
        Buffer.from([0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00]),
    );
    const missingExportErr = await expectKind(
        () =>
            loadTerrariaWasm({ wasmUrl: pathToFileURL(emptyModulePath) }),
        "missing_export",
    );
    assert.match(missingExportErr.message, /tr_version_code/);
    console.log("PASS wasm missing export -> missing_export");

    // 5. 只有显式选择才允许 JS 后端，且身份如实返回。
    const js = await loadTerrariaWasm({ backend: "js" });
    assert.equal(js.backend, "js");
    assert.equal(js.info().backend, "js");
    assert.equal(js.info().versionCode, 0);
    assert.equal(js.vec2Length(3, 4), 5);
    console.log("PASS explicit js backend identity");
} finally {
    for (const p of [corruptPath, emptyModulePath]) {
        try {
            unlinkSync(p);
        } catch {
            /* 已清理 */
        }
    }
    try {
        rmdirSync(dir);
    } catch {
        /* 已清理 */
    }
}