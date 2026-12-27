# Terraria（Rust rewrite）

用 Rust + Spark 运行时重写的 **Terraria** 客户端实验仓。

**本仓库不是引擎。** Spark 是引擎，本仓是游戏。

运行前你必须拥有并安装 Terraria（Steam / GOG 等均可）。

- `--path` 必须指向 **Terraria 安装根**（该目录下要有 `Content/`、`Content/Images/`）。
- 本仓库 **不附带**、也 **不重新分发**任何商业素材或从安装中批量导出的内容数据包。
- 图片、音频、字体与着色器在运行时从用户的 Terraria 安装中只读加载。玩法内容通过跨平台注册 API 独立实现，vanilla 与 mod 使用同一套注册机制。
- 部分平台可导入由用户从自己安装生成的私有运行包。该运行包由用户自行保管和传输，本项目不上传、托管或分发。
- 没有 Terraria 安装根时，CLI 会直接失败，不会静默降级。

## 本机启动

```bash
pnpm install
pnpm launch
```

`pnpm launch` 会编译当前 Rust 与 TypeScript，再从本机 Steam 库找到 Terraria 安装根，并调用：

```text
terraria emulate --path <安装根>
```

安装不在默认库时：

```bash
pnpm launch -- --path "<Terraria 安装根>"
```

发布构建：`pnpm launch -- --release`。

环境变量：

| 变量                 | 含义                                                                 |
|----------------------|----------------------------------------------------------------------|
| `TR_NATIVE_NODE`     | 可选，强制指定 `.node` 路径                                          |
| `TR_DEV_SESSION_DIR` | 可选，覆盖开发会话快照目录（默认各平台用户状态目录下的 `TerrariaRewrite/dev-session`） |
| `TR_DEV_STATUS`      | 可选，显式设为 `1` 才写入调试状态文件；默认关闭                     |
| `TR_DEV_STATUS_PATH` | 可选，覆盖调试状态文件路径；默认按进程与会话生成独立临时文件         |

## 素材命令

窗口以外还可以：

```bash
terraria unpack --path <Terraria 安装根> --out <仓库外目录>
terraria extract --path <Terraria 安装根> --out <仓库外目录> [--only Tiles_0.xnb]
```

`extract` 的 PNG 由 Spark 像素图写出。输出目录不能在本仓库或 Terraria 安装目录内。


## 开发构建

Spark 依赖在根 `Cargo.toml` 中固定到完整 Git 修订（非浮动分支），正式构建与 CI 使用 `--locked`。本机已有 SparkEngine 检出时，可把 `.cargo/config.toml.example` 复制为 `.cargo/config.toml`（不入库）做 path 覆盖；该覆盖只用于本机调试，不改变发行解析，没有相邻 SparkEngine 仓库也能按锁定依赖构建。

```bash
cargo check --workspace --locked
cargo test --workspace --locked --no-fail-fast
```
