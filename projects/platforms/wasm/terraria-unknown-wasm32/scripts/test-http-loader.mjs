#!/usr/bin/env node
// TR-9G：经真实 HTTP 验证 WASM 安装加载器的正常、404、坏字节、缺导出、HTTP 错误与显式 JS 身份。
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const mod = await import("../dist/index.js");
const { loadTerrariaWasm, TerrariaWasmLoadError } = mod;
const real = readFileSync(new URL("../tr_bg.wasm", import.meta.url));
const empty = Buffer.from([0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00]);
const corrupt = Buffer.from("not a wasm module", "utf8");

const server = createServer((req, res) => {
    if (req.url === "/real.wasm") {
        res.writeHead(200, { "content-type": "application/wasm" });
        res.end(real);
    } else if (req.url === "/missing.wasm") {
        res.writeHead(404);
        res.end("missing");
    } else if (req.url === "/corrupt.wasm") {
        res.writeHead(200, { "content-type": "application/wasm" });
        res.end(corrupt);
    } else if (req.url === "/empty.wasm") {
        res.writeHead(200, { "content-type": "application/wasm" });
        res.end(empty);
    } else if (req.url === "/error.wasm") {
        res.writeHead(500);
        res.end("boom");
    } else {
        res.writeHead(400);
        res.end("bad");
    }
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const base = `http://127.0.0.1:${server.address().port}`;

async function expectKind(fn, kind) {
    try {
        await fn();
    } catch (err) {
        assert.ok(err instanceof TerrariaWasmLoadError, `应抛 TerrariaWasmLoadError: ${err}`);
        assert.equal(err.kind, kind, `期望 ${kind}，实际 ${err.kind}: ${err.message}`);
        return err;
    }
    assert.fail(`应抛出 ${kind}`);
}

try {
    const ok = await loadTerrariaWasm({ wasmUrl: `${base}/real.wasm` });
    assert.equal(ok.backend, "wasm");
    assert.equal(ok.info().backend, "wasm");
    assert.ok(Math.abs(ok.vec2Length(3, 4) - 5) < 1e-9);
    console.log("PASS http wasm real", JSON.stringify(ok.info()));
    assert.equal((await expectKind(() => loadTerrariaWasm({ wasmUrl: `${base}/missing.wasm` }), "missing")).kind, "missing");
    console.log("PASS http 404 -> missing");
    await expectKind(() => loadTerrariaWasm({ wasmUrl: `${base}/corrupt.wasm` }), "corrupt");
    console.log("PASS http bad bytes -> corrupt");
    await expectKind(() => loadTerrariaWasm({ wasmUrl: `${base}/empty.wasm` }), "missing_export");
    console.log("PASS http no exports -> missing_export");
    await expectKind(() => loadTerrariaWasm({ wasmUrl: `${base}/error.wasm` }), "http");
    console.log("PASS http 500 -> http");
    const js = await loadTerrariaWasm({ backend: "js" });
    assert.equal(js.backend, "js");
    assert.equal(js.info().backend, "js");
    assert.equal(js.info().versionCode, 0);
    assert.equal(js.vec2Length(3, 4), 5);
    console.log("PASS explicit js identity");
} finally {
    await new Promise((resolve) => server.close(resolve));
}
