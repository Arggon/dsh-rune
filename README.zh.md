---
description: "DSH Rune 是 DeepSeek Harness 的原生桌面客户端，使用 Rune 绘制：会话、工作区、自动化任务、扩展、代码审查、供应商、审批与文件变更。"
---

# DSH Rune

[English](README.md) | 中文

![深色主题下一轮已完成的对话](docs/chat-dark.png)

## 概述

DSH Rune 是 DeepSeek Harness 的原生桌面客户端，使用 anomalyco 的 GPU UI 框架 Rune 绘制：
没有 Electron，主界面没有系统 WebView，只有一个 Rust 二进制。可选的浏览器面板内嵌
Chromium 引擎 sidecar。设计沿用 anomalyco 的 OpenCode 设计语言
（Inter、IBM Plex Mono、细发丝线、弹簧动画），并融入 DeepSeek Harness 的身份：鲸鱼标志、
DeepSeek 蓝、DSH 的偏蓝中性色阶，以及 Session Spine。

客户端通过 stdio 上的换行分隔 JSON-RPC 驱动 `sdk` profile，并直接读取 `$DSH_HOME` 中持久化的
会话日志，因此已有的 Harness 会话无需导入即可出现在侧栏。

同一侧栏现在也能打开 Host 的工作区、自动化任务和扩展（已安装插件、发现、连接器、技能与
Profile），会话头部可以打开本轮所有文件变更的审查。全部使用同一套导航模型：打开面板时会话保持存活。

这是社区客户端，不是 DeepSeek 官方产品。请参阅
[DeepSeek Harness 品牌使用规范](https://github.com/deepseek-ai/deepseek-harness/blob/main/BRAND_GUIDELINES.zh.md)。

## 截图

![A finished turn in DSH Rune, dark theme](docs/chat-dark.png)

完整截图集合见磁盘上的 `docs/*.png`——本文件中每个本地图片引用都由 `python3 scripts/check_parity.py` 检查是否存在；场景名称来自 `cargo run -- --list-scenes`。

## 已实现

见持续更新的清单 [docs/parity.md](docs/parity.md)（对齐计数：132 Yes / 2 Partial / 2 No，共 136 行；`python3 scripts/check_parity.py` 重新计算）与上方截图。各面板（工作区、自动化任务、Extensions、审查、提供方）在工作线程读取 Host 存储/API；自动化操作走 `schedule/edit`/`schedule/run`，插件变更走 Host plugin manager，从不绕过 Host 直接写其存储。

## 运行

要求：

- Rust 1.99 或更新版本（crate 使用 edition 2024）。
- 一个独立的 [DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness) 检出，
  且已安装 `node_modules`（`sdk` profile 通过 `tsx` 从 TypeScript 源码启动）。本仓库只有
  Rust 客户端；运行时不会打包进来。把 Harness 检出克隆到任意位置，并将 `DSH_RUNE_REPO`
  指向它（见下一节）。
- 支持 Vulkan 的 GPU，以及 Wayland 或 X11 会话。Rune 使用 wgpu 渲染，不需要系统 WebView。

```sh
DSH_RUNE_REPO=/path/to/deepseek-harness cargo run
```

首次构建会编译 Rune 及其 GPU 依赖。所有 Rune 依赖与 `[patch.crates-io]` 条目固定同一 `dev` 修订——`python3 scripts/check_parity.py` 在不一致时失败（browser-pane sidecar 是唯一例外）。

应用按以下顺序查找运行时检出：`DSH_RUNE_REPO`、`DSH_INSTALL_DIR` 的父目录、从工作目录向上
查找、当前目录。完整的检出包含 `package.json`、`apps/cli/src/bin.ts`、
`apps/cli/src/sdk-source.cordis.patch.yml` 与已安装的 `node_modules`。没有检出时应用仍会
打开，显示离线横幅和重新连接按钮。实际启动命令为：

```text
node --import tsx/esm apps/cli/src/bin.ts --profile sdk \
  --patch apps/cli/src/sdk-source.cordis.patch.yml
```

子进程工作目录为检出根目录，并设置 `TSX_TSCONFIG_PATH`。这里刻意不使用 `pnpm`：它的横幅会
污染 JSON-RPC 流。

## 配置

| 变量 | 默认值 | 含义 |
| --- | --- | --- |
| `DSH_RUNE_REPO` | 自动检测 | 包含 `apps/cli` 与 `node_modules` 的 Harness 检出 |
| `DSH_RUNE_WORKSPACE` | 当前目录 | 传给 `initialize` 的会话工作目录 |
| `DSH_RUNE_PROVIDER` | `deepseek-official` | 运行时挂载的供应商路由 |
| `DSH_RUNE_MODEL` | `deepseek-flash` | 新会话使用的模型 id |
| `DSH_RUNE_EFFORT` | 供应商默认 | 推理强度：`off`、`low`、`high` 或 `max` |
| `DSH_HOME` | `~/.dsh` | 凭据、profile 和会话日志所在的 Harness 主目录 |
| `DSH_RUNE_NODE` | 自动检测 | 不在 `PATH` 上时使用的 Node 可执行文件 |

`deepseek-official` 需要运行时环境中的 DeepSeek API key。已登录 DeepSeek 的机器可使用
`DSH_RUNE_PROVIDER=deepseek-account` 走账号授权。模型错误会以可操作的文案显示在时间线中，
原始供应商信息不会被隐藏。

## 快捷键

按键映射在 `src/keymap.rs`；锁定映射测试（`locked_shortcut_map_is_unchanged`）在漂移时失败。可自定义命令在设置 > 快捷键；attach/quit 固定键以代码为准。

## 无头场景

Debug 构建包含 Rune 的 agent 工具。每个场景都是真实应用状态，快照可覆盖布局、字体、焦点与无障碍，无需显示服务器。

```sh
cargo run -- --list-scenes
cargo run -- --scene review --snap out.png --size 1280x820 --scale 2 --theme dark --settle
cargo run -- --scene approval --snap approval.png --size 1280x820
cargo run -- --scene working --tree tree.json
```

运行 `cargo run -- --list-scenes` 获取当前场景列表（代码即列表，不在此手维护名称）。快照需要 GPU；无头主机使用 Vulkan 软件驱动，或在渲染器可回退时用 `--tree` 检查元素树。

## 实现结构

布局见 `src/` 目录树。不变量：桥接层把全部 I/O 放在工作线程，UI 在 `poll` 中排空类型化事件（从不阻塞管道；审批由 UI 线程回答，reader 继续流式读取）；带阶段的行为使用显式枚举与单一转换路径；视图中没有文件或网络 I/O。800 行上限见 `scripts/check_line_cap.py`（见测试）。

## 测试

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

四个仅依赖标准库的检查器位于 `scripts/`，从仓库根目录运行 `python3 scripts/check_<name>.py`（各自 `--help`）：`check_parity`（账本形状、README 计数、单一 Rune 修订、过时路径、本地图片引用）、`check_line_cap`（800 行上限）、`check_i18n`（未本地化的界面字面量）、`check_a11y`（可按压链的 focusable/label）。

覆盖清单即测试名本身（`cargo test -- --list`）；默认忽略的 `runtime::client` 冒烟测试在具备完整检出时启动真实运行时。

```sh
DSH_RUNE_REPO=/path/to/deepseek-harness cargo test -- --ignored
```

## 升级 Rune

1. 选择新的 `anomalyco/rune` `dev` 修订，并把所有 Rune 依赖与 patch 更新到同一修订。
2. 运行 `cargo check`，确认没有 `Patch ... was not used` 警告，且 `cargo tree` 中没有第二份
   Rune。
3. 重新渲染上面的场景，并与 `docs/` 中的截图比较。

## 限制

- 界面语言覆盖全部界面与应用标签，支持英文与简体中文：键集合一致性由 `cargo test` 强制，未本地化字面量由 `scripts/check_i18n.py` 强制（白名单为空），设置 > 通用 > 语言 会把选择持久化到本地并立即切换，简体中文文案为代理起草、待所有者审校。Host 提供的数据（会话标题、模型与提供方名称、文件路径、运行时错误）保持不翻译。
- `$DSH_HOME` 是共享可变状态：应用强制只有一个实时实例，共享同一 home 启动会竞争改写 profile——不要对实时实例拥有的 home 再启动第二实例或脚本化启动；无头运行使用隔离的临时 `DSH_HOME`（实测事故：并行无头轮询覆盖了 `session-state.json`）。
- 步骤运行期间会实时显示 assistant 文本：临时推理与正文以纯文本呈现（正文降低不透明度），
  位于 Working 行之前，步骤落地时由完整消息取代。工具调用参数只累积不渲染；中途加入的会话
  看不到临时文本。
- 协议没有取消方法。停止会重启运行时、恢复会话，并让被修复的 `interrupted` 轮次结束。
- 定时任务创建通过自动化任务的“新建任务”结构化对话框（`schedule/create`，推荐磁贴会预填新会话）或会话中的 schedule 工具完成。暂停、恢复、立即运行与删除
  通过 Host scheduler（`schedule/edit` 与 `schedule/run`）执行。
- 插件安装与移除在运行时挂载插件管理器时走 Host plugin manager，否则在工作线程回退到
  `dsh plugin --profile sdk` 命令。两条路径都需要网络访问与用户自己的 profile；测试不会
  对网络执行这些路径。安装失败时对话框保留包名、模式与安装后启用选择，并显示失败详情与 Retry；移除需要二次确认；安装进度、取消、spec 检查、pending-build 审批与未确认安装的恢复尚未展示，因为 SDK 线上协议还没有暴露插件管理器 Remote 中对应这些动作的表面；该 Host 表面已经存在，SDK 暴露被推迟。
- 审查只覆盖文件系统 write/edit 工具报告的 hunks。只读工具、重命名以及这些结果之外的 Host
  变更不会出现。
- 供应商路由来自已组合的 profile；修改 `cordis.patch.yml` 后使用面板的刷新按钮，而不是重启
  客户端。
- 检查器预览有界：文本预览上限 64 KiB，PDF 与 Office/HTML 文档在检查器中显示提取文本，并通过 Render 在浏览器中完整渲染（Office 文件先在工作线程转成 PDF），图片通过图片
  缓存显示。Edit 在工作区路径检查后原子保存 UTF-8 文本，Save a copy 通过原生保存对话框
  写入；文件树遵循 `.gitignore` 并跳过噪声目录。
- 远程主机通过 Host 网关连接：在设置 > 运行时粘贴打印出的 `dsh web` URL 配对一次（或设置
  `DSH_RUNE_REMOTE_URL` 与 `DSH_RUNE_REMOTE_TOKEN`），会话、提示、审批与多数管理面板均经网关运行。
  预设默认值与组合、连接器 OAuth 授权、按 cwd 的技能（列表与详情）以及更改会话工作目录在远程模式下
  均经网关运行；speech 与 session-status 的实时 follow 流由有记录依据的快照等价读取覆盖，私有 CA 主机不受支持，终端与工作区面板仍留在本机。配对在主机重启后失效；粘贴新的 URL 并选择重新配对。
- 远程环境、GitLab 仓库的 merge request 列表、挂载实验性 forge 提供方以及完整 Web 设置后端尚未原生实现；参见对齐表。GitHub 与 GitLab 的就绪状态会针对仓库远程主机分别用 `gh auth status` 与 `glab auth status` 探测，并以类型化徽标显示在 Pull requests 标签页，登录使用主机感知的终端命令。
- 终端按逐格前景色与背景色渲染 VT 解析结果（`src/terminal.rs` 的 `Screen::runs`），包含粗体、暗淡与斜体属性。复制、粘贴与
  Older/Newer/Live 滚动历史可用；连接器可在 profile patch 中添加、编辑、删除与启用/停用（每行同时保留 Restart 与 Authorize），OAuth 授权通过 SDK 运行时
  回环服务器进行。
- 权限默认值列出 describe 值中提供的预设（未提供表格时为 shipped 的 read-only、workspace-write 与 danger-full-access，并始终包含当前默认值）。超出所提供表格的部署专用预设目录未单独列出；danger-full-access 始终需要第二次确认点击。
- Profile 编辑是原始 YAML，只做组合校验：不会逐插件类型检查配置，连接器表单中的环境密钥
  以明文写入 YAML。启用 Conditional 条目只在 loader 接受该 id 时才会覆盖其条件。
- 实时阶段与 SDK 启停要求运行时实现 host-management 方法。旧 SDK 运行时仍会列出已组合
  profile 并使用 profile patch 回退；连接器只显示配置条目。
- OAuth 授权需要浏览器与 credentials 服务；Sign out 只删除本地授权，不会在 provider
  侧撤销 token。回调服务器只绑定临时回环端口，并随 Rune 启动的运行时退出。
- DeepSeek 账户登录会打开 Platform 浏览器流程，并通过同一个回环服务器返回；账户登出
  只删除本地授权并保留 API key。
- preset 选择是显式-only：composer 的 preset 芯片为下一个提示词在空白会话上暂存预设，以
  `agentPreset` 发送并记录到会话头部或 `agent-preset/selected` 事件中；恢复时挂载已记录的预设，
  Settings > Models 可持久化新的默认预设。未命名的新会话保留主机平面组合，不挂载 registry 默认。
  standard、PTC、minimal 与 Cordis 声明通过额外 patch 传入。Extensions > Profile 以 YAML 编辑某个 preset 的整个
  `plugins` 列表，写入前先校验，以 `preset-<id>` profile patch 覆盖的形式经 dump 校验（失败回滚）保存，
  并重启运行时以刷新名册，包括新的 broken 诊断。
- 支持文件拖放：拖到输入区会内联暂存图片并排队上传其他文件，拖到检查器文件树会复制到
  工作区根目录（覆盖时先确认）。图片也可通过路径附加：图片内联到下一条提示词，文件上传到 Host 并生成
  持久化文件块。内嵌浏览器面板需要配置其 Chromium 引擎 sidecar，见
  [browser-engine.md](docs/browser-engine.md)。工作区编辑器、PTY 与文件预览以文本为主，PDF 与
  Office 文档预览为提取文本，并在浏览器中通过 Render 完整渲染。
- 一个运行时服务一个窗口。新窗口是独立的 Rune 进程，各自有自己的运行时，因此同一
  `$DSH_HOME` 上的第二个客户端会受会话锁约束。
