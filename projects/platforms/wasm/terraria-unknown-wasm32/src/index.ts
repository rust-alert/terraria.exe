/**
 * `@game-gpt/terraria-unknown-wasm32`：Wasm 目标的 TypeScript 加载器。
 * 桌面游玩仍须使用 `@game-gpt/terraria` 的 `terraria emulate --path`。
 *
 * 默认只加载真实 `tr_bg.wasm`。缺失、损坏、缺少导出都会抛出
 * `TerrariaWasmLoadError`，绝不静默回退到 JS。确有需要时必须显式指定
 * `{ backend: "js" }`，且返回的后端身份为 `js`。
 */

export const rustTarget = "wasm32-unknown-unknown" as const;
export const platformPackage = "@game-gpt/terraria-unknown-wasm32" as const;

export type WasmBackend = "wasm" | "js";

export type TerrariaWasmErrorKind =
    | "missing"
    | "http"
    | "corrupt"
    | "missing_export";

export class TerrariaWasmLoadError extends Error {
    readonly kind: TerrariaWasmErrorKind;

    constructor(
        kind: TerrariaWasmErrorKind,
        message: string,
        options?: ErrorOptions,
    ) {
        super(message, options);
        this.name = "TerrariaWasmLoadError";
        this.kind = kind;
    }
}

export interface WasmInfo {
    name: string;
    version: string;
    npm_package: string;
    versionCode: number;
    /** 实际执行本次调用的后端，不是宣称值。 */
    backend: WasmBackend;
}

export interface TerrariaWasmBindings {
    readonly backend: WasmBackend;
    info(): WasmInfo;
    vec2Length(x: number, y: number): number;
}

export interface LoadTerrariaWasmOptions {
    /** 默认 `"wasm"`；只有显式传 `"js"` 才使用 JS 后备实现。 */
    backend?: WasmBackend;
    /** 覆盖 Wasm 文件位置（测试或自定义部署使用）。 */
    wasmUrl?: URL | string;
}

type WasmExports = {
    tr_vec2_length: (x: number, y: number) => number;
    tr_version_code: () => number;
};

const DEFAULT_WASM_URL = new URL("../tr_bg.wasm", import.meta.url);

function decodeVersion(code: number): string {
    const major = Math.floor(code / 1_000_000);
    const minor = Math.floor((code % 1_000_000) / 1_000);
    const patch = code % 1_000;
    return `${major}.${minor}.${patch}`;
}

async function readWasmBytes(url: URL): Promise<ArrayBuffer> {
    if (url.protocol === "file:") {
        try {
            // 动态导入：浏览器构建只走 fetch 分支，不打包 Node 模块。
            const fs = await import("node:fs/promises");
            const data = await fs.readFile(url);
            return new Uint8Array(data).buffer;
        } catch (cause) {
            throw new TerrariaWasmLoadError(
                "missing",
                `未找到 Wasm 产物：${url}`,
                { cause },
            );
        }
    }

    let resp: Response;
    try {
        if (typeof fetch !== "function") {
            throw new Error("当前运行时没有 fetch，无法读取 Wasm 产物");
        }
        resp = await fetch(url);
    } catch (cause) {
        throw new TerrariaWasmLoadError(
            "http",
            `读取 Wasm 产物失败：${url}`,
            { cause },
        );
    }
    if (resp.status === 404 || resp.status === 410) {
        throw new TerrariaWasmLoadError(
            "missing",
            `未找到 Wasm 产物（HTTP ${resp.status}）：${url}`,
        );
    }
    if (!resp.ok) {
        throw new TerrariaWasmLoadError(
            "http",
            `读取 Wasm 产物失败（HTTP ${resp.status}）：${url}`,
        );
    }
    return await resp.arrayBuffer();
}

function jsFallback(): TerrariaWasmBindings {
    const info: WasmInfo = {
        name: "Terraria",
        version: "0.0.0",
        npm_package: platformPackage,
        versionCode: 0,
        backend: "js",
    };
    return {
        backend: "js",
        info: () => ({ ...info }),
        vec2Length: (x, y) => Math.hypot(x, y),
    };
}

export async function loadTerrariaWasm(
    options: LoadTerrariaWasmOptions = {},
): Promise<TerrariaWasmBindings> {
    const backend = options.backend ?? "wasm";
    if (backend === "js") {
        return jsFallback();
    }
    if (backend !== "wasm") {
        throw new TypeError(
            `未知 Wasm 后端：${String(backend)}（仅支持 "wasm" 或显式 "js"）`,
        );
    }

    const url =
        options.wasmUrl === undefined
            ? DEFAULT_WASM_URL
            : options.wasmUrl instanceof URL
              ? options.wasmUrl
              : new URL(options.wasmUrl, import.meta.url);
    const bytes = await readWasmBytes(url);

    let module: WebAssembly.Module;
    try {
        module = await WebAssembly.compile(bytes);
    } catch (cause) {
        throw new TerrariaWasmLoadError(
            "corrupt",
            `Wasm 产物损坏或无法编译：${url}`,
            { cause },
        );
    }

    let instance: WebAssembly.Instance;
    try {
        instance = await WebAssembly.instantiate(module, {});
    } catch (cause) {
        throw new TerrariaWasmLoadError(
            "corrupt",
            `Wasm 产物无法实例化：${url}`,
            { cause },
        );
    }

    const raw = instance.exports as Record<string, unknown>;
    const missing: string[] = [];
    if (typeof raw.tr_version_code !== "function") {
        missing.push("tr_version_code");
    }
    if (typeof raw.tr_vec2_length !== "function") {
        missing.push("tr_vec2_length");
    }
    if (missing.length > 0) {
        throw new TerrariaWasmLoadError(
            "missing_export",
            `Wasm 产物缺少导出：${missing.join(", ")}（${url}）`,
        );
    }

    const exports = raw as unknown as WasmExports;
    const code = exports.tr_version_code();
    const info: WasmInfo = {
        name: "Terraria",
        version: decodeVersion(code),
        npm_package: platformPackage,
        versionCode: code,
        backend: "wasm",
    };
    return {
        backend: "wasm",
        info: () => ({ ...info }),
        vec2Length: (x, y) => exports.tr_vec2_length(x, y),
    };
}