#!/usr/bin/env node
// TR-9B 负向门：正式（normal）依赖闭包不得包含 sparkle-harness。
// 若任何人把 spark-harness 从 dev-dependencies 恢复为普通依赖，本门以非零退出使 CI 失败。
import { spawnSync } from 'node:child_process';

const checks = [
  ['tr-napi', ['-p', 'tr-napi', '--features', 'node']],
  ['tr-wasm', ['-p', 'tr-wasm']],
  ['tr-game', ['-p', 'tr-game']],
];

let failed = false;
for (const [label, args] of checks) {
  // 不在脚本里硬编码 --offline：全新 CI checkout 需先获取锁定的 git 依赖；
  // 离线环境可通过 CARGO_NET_OFFLINE=true 让 cargo 自动保持离线。
  const result = spawnSync('cargo', ['tree', '--locked', ...args, '-e', 'normal'], {
    encoding: 'utf8',
    shell: process.platform === 'win32',
  });
  if (result.status !== 0) {
    console.error(`[production-deps] ${label}: cargo tree exited ${result.status}\n${result.stderr}`);
    failed = true;
    continue;
  }
  const hits = result.stdout
    .split(/\r?\n/)
    .filter((line) => line.includes('sparkle-harness'));
  if (hits.length > 0) {
    console.error(`[production-deps] ${label}: sparkle-harness leaked into normal dependency graph:`);
    for (const hit of hits) console.error(`  ${hit.trim()}`);
    failed = true;
  } else {
    console.log(`[production-deps] ${label}: normal dependency graph has no sparkle-harness`);
  }
}

if (failed) process.exit(1);
