#!/usr/bin/env node
"use strict";

// 已提交的稳定 bin 入口：安装时即存在，缺构建产物时给出可读提示而不是
// 让包管理器创建 bin 失败。真正 CLI 在 dist/cli.js 中。
const fs = require("node:fs");
const path = require("node:path");

const cli = path.join(__dirname, "..", "dist", "cli.js");
if (!fs.existsSync(cli)) {
    console.error(
        `Terraria CLI 尚未构建：缺少 ${cli}\n请在仓库根执行 pnpm build 后重试。`,
    );
    process.exit(2);
}
require(cli);