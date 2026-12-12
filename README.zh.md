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

| 深色 | 浅色 |
| --- | --- |
| ![已完成的对话](docs/chat-dark.png) | ![浅色模式下的对话](docs/chat-light.png) |
| ![带运行中工具的工作状态](docs/working.png) | ![审批对话框](docs/approval.png) |

| 实时流式输出 |
| --- |
| ![Working 行之前的临时 assistant 文本](docs/streaming.png) |
| ![已暂存 Minimal 预设的 agent preset 选择器](docs/presets.png) |
| ![Extensions Profile 中的 preset 组合编辑器](docs/presets-editor.png) |

| 空状态 | 提问 | 窄窗口 |
| --- | --- | --- |
| ![空状态](docs/empty.png) | ![结构化提问](docs/question.png) | ![窄窗口](docs/narrow.png) |

| 工作区 | 自动化任务 | Extensions |
| --- | --- | --- |
| ![工作区注册表](docs/workspaces.png) | ![自动化任务](docs/automation.png) | ![Extensions 视图中已安装的插件](docs/extensions-installed.png) |

| 审查变更 | 供应商路由 | 连接器授权 |
| --- | --- | --- |
| ![带行级差异的审查面板](docs/changes.png) | ![供应商与模型选择器](docs/providers.png) | ![连接器授权对话框](docs/connector-auth.png) |

| Activity | Activity 钻取 |
| --- | --- |
| ![轮次、步骤、工具调用与按轮次统计](docs/activity.png) | ![一步的工具调用及其会话日志事件](docs/activity-drilldown.png) |

| 检查器 | 环境 | 附加选项 |
| --- | --- | --- |
| ![工作区文件与预览](docs/inspector.png) | ![Git、目标、子代理、任务与后台作业](docs/environment.png) | ![附加图片、文件或工作区引用](docs/attach-chooser.png) |

| 终端 | 设置 | 插件配置 | 账户 |
| --- | --- | --- | --- |
| ![交互式 PTY 终端](docs/terminal.png) | ![分页设置](docs/settings.png) | ![插件配置详情页](docs/extensions-plugin-detail.png) | ![DeepSeek 账户设置](docs/settings-account.png) |
| ![包含 agent preset 与 subagent 路由的 Models 设置](docs/settings-models.png) | | | |

| 权限下拉菜单 |
| --- |
| ![输入区权限芯片上的权限下拉菜单](docs/permission-dropdown.png) |

| 模型选择器 | 管理模型 |
| --- | --- |
| ![带搜索、收藏和最近项的模型选择器](docs/model-picker.png) | ![管理模型可见性列表](docs/manage-models.png) |

| Integrations | Provider 详情 |
| --- | --- |
| ![含已连接 provider 和添加模板的 Integrations 对话框](docs/integrations.png) | ![Settings Models 中的 Provider 详情页](docs/provider-detail.png) |

| Integrations 自定义表单 |
| --- |
| ![窄宽下协议胶囊折行且仍在对话框内的 Integrations 自定义表单](docs/integrations-custom-form.png) |

| Bundle 详情 | Bundle 未安装 |
| --- | --- |
| ![核心 bundle 的详情页](docs/extensions-bundle-detail.png) | ![未安装 bundle 的详情页](docs/extensions-bundle-detail-not-installed.png) |

| Extensions: Profile | 添加连接器 | 文件编辑器 |
| --- | --- | --- |
| ![Extensions Profile 标签的 patch 与 config 路径](docs/extensions-profile.png) | ![MCP 连接器表单](docs/connector-form.png) | ![工作区文件编辑器](docs/file-editor.png) |

| 反馈对话框 | 图片附件 | 文件引用 | 排队提示词 |
| --- | --- | --- | --- | --- |
| ![回复评分的类别与可选备注](docs/feedback-dialog.png) | ![输入区中的图片附件胶囊](docs/attachment.png) | ![输入 @ 后的工作区文件补全](docs/references.png) | ![带编辑与移除操作的排队提示词](docs/queued.png) |

| 已上传文件附件 |
| --- |
| ![输入区中暂存的已上传文件](docs/attachment-file.png) |

| 失败轮次重试 |
| --- |
| ![失败轮次上的 Retry 操作](docs/retry.png) |

| Sidebar 未读 |
| --- |
| ![侧边栏中标记为未读的会话](docs/sidebar-unread.png) |

| Inspector 浮层 | 窄屏 Inspector |
| --- | --- |
| ![1000px 时浮在会话上方的 Inspector](docs/inspector-overlay.png) | ![700px 时的 Inspector 浮层](docs/narrow-inspector.png) |

| 会话标签页 |
| --- |
| ![Chat 与 Activity 标签上方的打开会话标签页](docs/session-tabs.png) |

| 快捷键设置 |
| --- |
| ![带固定附加与退出键的快捷键分配](docs/settings-shortcuts.png) |

| Plan 与 todos |
| --- |
| ![输入区上方的 todo 进度](docs/todos.png) |

| Runtime 诊断 |
| --- |
| ![带更新检查与诊断的 Runtime 设置](docs/runtime.png) | ![失败运行时与脱敏诊断](docs/diagnostics.png) |

| 插件推荐 | Markdown、代码与复制 |
| --- | --- |
| ![推荐插件的 action card](docs/action-card.png) | ![Markdown 表格、高亮代码与 Copy code](docs/markdown.png) |

| 内嵌浏览器 |
| --- |
| ![显示 Example Domain 的内嵌 Chromium 面板](docs/browser.png) |

| 关于 DSH Rune |
| --- |
| ![显示版本与运行时路径的 About 面板](docs/about.png) |

| API Keys |
| --- |
| ![Config 页列出 API Key 是否存在及掩码值](docs/credentials.png) |

| Extensions: Discover |
| --- |
| ![Extensions 中的插件市场索引与搜索结果](docs/extensions-discover.png) |

| 市场详情 |
| --- |
| ![插件条目长描述](docs/market-detail.png) |

| Extensions: Connectors | Extensions: Skills |
| --- | --- |
| ![Extensions 中已配置的 MCP 连接器](docs/extensions-connectors.png) | ![Extensions 中的 Host 技能清单](docs/extensions-skills.png) |

| 编辑连接器 |
| --- |
| ![编辑连接器](docs/connector-form-edit.png) |

| 插件安装失败 |
| --- |
| ![插件安装失败与重试](docs/install-plugin-failed.png) |

| 插件安装进行中 |
| --- |
| ![包含规格检查、进度与取消的插件安装](docs/install-plugin-progress.png) |

| 需要 GitHub 登录 |
| --- |
| ![显示 GitHub 需要登录徽标的拉取请求](docs/review-prs-signin.png) |

| Extensions: Installed（浅色） | Activity（浅色） | Activity 钻取（浅色） | 附加选项（浅色） |
| --- | --- | --- | --- |
| ![浅色模式下 Extensions 视图中已安装的插件](docs/extensions-installed-light.png) | ![浅色模式下的按轮次统计](docs/activity-light.png) | ![浅色模式下的一步及其会话日志事件](docs/activity-drilldown-light.png) | ![浅色模式下的附加选项](docs/attach-chooser-light.png) |

| Pull Requests |
| --- |
| ![Review 页中的 GitHub pull requests](docs/pull-requests.png) |

| Pull request diff |
| --- |
| ![单个 pull request 的统一 diff](docs/pull-diff.png) |

| Pull request review |
| --- |
| ![单个 pull request 的 comment review](docs/pr-review.png) |

| 行内 review comment |
| --- |
| ![带文件与行号的行内 review comment](docs/pr-inline.png) |

## 已实现

- **磁盘上的会话。** 在后台线程解码
  `$DSH_HOME/sessions/<workspace>/<id>/session.v4.jsonl.zstd`（支持多帧 zstd），并通过与实时
  运行时相同的事件归约器重放。打开已有会话后发送消息会先执行 resume。侧栏支持搜索、固定、
  今天/昨天/本周/更早分组、本地归档、未读标记、重命名、Markdown 与持久化归档导出，以及
  右键菜单；菜单可在独立的
  Rune 窗口中打开已保存会话。
- **深链接。** 使用 `dsh-rune --session <id>` 或 `dsh-rune dsh://session/<id>` 启动；历史扫描
  完成后会直接打开该持久化会话。`dsh://extensions/<tab>` 打开对应的 Extensions 标签
  （installed、discover、connectors、skills、profile）；旧名称 `dsh://plugins`、
  `dsh://discover`、`dsh://skills`、`dsh://connectors` 与 `dsh://profile` 也会落到对应标签。
  General 会通过 `.desktop` 条目与 `xdg-mime` 将 Rune 注册为
  桌面 `x-scheme-handler/dsh`。会话右键菜单可复制该链接，用于本地分享。
  可在最近完成的轮次处分叉会话。
- **实时轮次。** 提示词、排队输入、步骤活动、工具调用与结果、推理、token 用量、重试、上下文
  压缩、命令、子代理通知，以及轮次失败。已完成回复提供 Copy 与 Helpful / Not helpful
  操作；评分通过 message-feedback 服务写入共享会话日志，并可在反馈对话框中添加类别与备注。
  排队中的提示词可以在开始前编辑、移除，或 steer 到当前轮次。
  `todo/write` 投影会在输入区上方显示 Plan 条，包含完成计数与每项状态。`action-card` fence
  会渲染为推荐插件卡片，Enable 与 Dismiss 通过 `action-cards/act` 执行，决策记录由 Host 负责。失败的轮次会显示 Retry，提交 Host 的空续写提示词。每个已完成的轮次都会显示 Edit prompt 与
  Regenerate：二者在上一轮结束 seq 处分叉，并在子会话中重放编辑后或原始提示词。
- **审批与提问。** `approval/request` 显示一次性的 Allow/Reject；`ask_user_question` 工具显示
  结构化选项。未回答的对话框按失败关闭处理。
- **模型路由。** 可选择 `deepseek-flash` 与 `deepseek-v4-pro`；切换路由会重启运行时，并在新
  路由上恢复当前会话。选择器读取已组合的 profile，因此所有已启用的供应商都会出现，并带有
  各自的推理强度。
- **工作区。** Host 的项目目录会连同会话数量和默认标记一起列出。**Add workspace** 使用
  原生目录选择器并将目录追加到 Host 存储；每一行都可以重命名或移除。在其中启动会话会在首次
  发送前设置该会话的工作目录。会话头部与侧栏底部的工作区标签可打开 Workspaces。
- **自动化任务。** Host 的定时任务存储会按时显示状态、重复类型、下次运行时间和投递目标。
  Pause/Resume、Run now 与 Delete 通过 `schedule/edit` 和 `schedule/run` 调用 Host
  scheduler，并显示冲突码。新建任务与推荐模板会打开一个已预填 schedule 工具指令的会话。
- **Extensions。** Installed 标签按 bundle 分组列出已组合 `sdk` profile 的每个条目，并显示
  生效状态与已安装版本，每行还有 Configure 操作可打开生成的设置表单。manager 报告 bundle
  时，Installed 会在 Bundles 分组下列出版本、描述与选择状态，并通过
  `plugins/set-bundle-enabled` 执行 Select/Deselect；核心 base 与 sdk-app bundle 受保护。每个 bundle 行都会打开详情页：已发布的 bundle 通过 plugin manager 选择或取消选择，
目录中的 bundle 在 **Install bundle** 后打开预填的安装对话框，核心 bundle 则显示说明而非操作。
详情页按已组合的 profile 列出该 bundle 的成员；不在已组合 profile 中的 bundle 在安装前显示空状态。
  Check updates 会查询各包的 npm registry 最新版本，不同时显示 Registry 标记。运行时挂载
  plugin manager 时，安装与移除使用 `plugins/install` / `plugins/remove`，Enable/Disable
  使用 `plugins/set-enabled`，`plugins/list` 补充实时 fiber 阶段与只读标记。没有该
  manager 时，安装器回退到后台线程中的官方 `dsh plugin --profile sdk` 命令。
- **Extensions: Discover。** Discover 标签通过 `market/list-indexes` 列出插件市场已配置的 JSON 或 Git 索引源，使用
  `market/set-indexes` 添加索引，并通过 `market/search` 搜索选中的索引。结果显示标题、包名、
  默认版本、安装状态与描述；Install 会把条目的默认 spec 交给 `plugins/install`。
- **审查。** write、edit 与 apply-patch 结果携带实际应用的 hunks；审查面板按文件收集，并
  渲染新增、删除与上下文行。Pull requests 标签在仓库中运行 `gh pr list`，显示 draft 与
  review 状态，可打开浏览器、用 `gh pr diff` 读取统一 diff、用 `gh pr review` 提交 approve 或
  comment、点击新增 diff 行并预填行内评论后通过 GitHub review API 提交、在终端标签中运行 `gh auth login`
  完成 GitHub 登录，或在新会话中请 agent 审查该 PR。
- **首次引导。** 首启卡片介绍主要快捷键与 Extensions（已安装插件、连接器与技能），点击 **Got it** 后由 session state 记住。
- **会话视图。** Chat 与 Activity 是同一会话上的两个标签页。Activity 从持久化事件流推导
  轮次、步骤、工具调用、耗时与 token 用量，并按轮次聚合总时长、工具耗时、缓存读取与
  输出速度。选中一步可钻取到该步的工具调用与结果，以及覆盖它的会话日志事件（带筛选
  字段）；不属于任何步骤的事件列在概览的步骤外区域。
- **检查器。** 右侧面板可打开工作区文件（遵循 gitignore，并带有有界预览、在桌面应用中
  打开、通过原生保存对话框写入副本的 Save、在路径检查后原子保存 UTF-8 文本的 Edit 操作、
  可拖动调整宽度的边缘，以及通过
  pdftotext 或 LibreOffice 生成的 PDF/Office/HTML 文本预览，以及由 Rune 图片缓存渲染的
  图片预览），以及一个包含 Git 信息、Goals 分区（当前目标与插件时间线报告）、子代理
  （点击会在新窗口打开子会话）、团队任务和后台作业的 Environment 标签。会话日志位于
  Activity 中（见会话视图）。
- **复制。** 回复与每个围栏代码块都有独立 Copy 操作。
- **浏览器。** 内嵌 Chromium 面板可打开任意 HTTP(S) URL，带标签栏、地址栏、后退/前进/刷新和页面输入。
  Usage 与 Top up 链接在面板内打开。**Host UI** 打开配置的 Web 客户端，因此插件页面与远程或
  Liveshare 查看器 URL 会在同一面板内渲染；非默认 Host URL 用 `DSH_WEB_URL` 指定。引擎是按需的
  OpenCode Browser Engine sidecar：调试构建设置 `OPENCODE_BROWSER_ENGINE_BIN`，或使用
  `OPENCODE_BROWSER_ENGINE_SOURCE` 与 `OPENCODE_BROWSER_ENGINE_TRUST` 编译；获取、信任规则与
  Linux 沙箱限制见 [browser-engine.md](docs/browser-engine.md)。
- **草稿。** 未发送的输入按会话保存，在切换会话、打开另一个窗口或重启后恢复。
- **附加。** 输入区的加号与 `Ctrl+K` 打开仅含附加选项的选择器：Attach image、Attach file
  与 Workspace reference。输入区的模型胶囊打开模型选择器，权限胶囊打开
  Settings → Permissions。输入 `/` 会通过 `commands/list` 列出当前会话的实时命令，并补全
  选中的名称；`/goal`、`/plan`、`/compact` 与 `/permission` 在运行时列出它们时走该
  斜杠命令路径。图片路径会把 PNG、JPEG、WebP 或 GIF 暂存给下一条提示词；
  输入 `@` 会补全工作区相对路径。Attach file 会把非图片文件上传到 Host 并暂存 receipt，
  用于持久化文件块。可以同时暂存多张图片和多个文件，各自带移除控件，
  Browse… 打开系统 Zenity 选择器。把文件拖到输入区会以同样方式暂存，
  拖到工作区文件树会把它们复制到工作区。
- **系统托盘。** 系统托盘图标提供 Show window、Hide to tray、New window 与 Quit。关闭主窗口会隐藏而不是退出，激活图标会恢复窗口。
  有回合运行时退出会先请求确认。
- **终端。** 检查器的 Term 标签在会话工作区打开交互式 PTY，用 Rune 渲染 shell 屏幕，并把
  键盘输入转发给子进程。可以打开、切换和关闭多个独立的 shell 标签。
  Copy 会把当前屏幕写入剪贴板，Paste 会把剪贴板文本送入当前 shell。
  Older/Newer/Live 可在保留的回滚缓冲中移动。General 可为新标签设置 shell 路径与保留行数。
- **设置。** General、Models、Permissions、Config、Account 与 Runtime 页面覆盖外观
  （配色方案与四种强调色）、路径、当前路由、Config 中可实时切换的 product-analytics
  `enabled` 偏好、来自 `presets/list` 的 agent preset 清单（含设为默认操作）与 subagent 模型路由选择器、权限状态、生成的配置表单、
  账户状态与余额、浏览器登录、本地登出、可操作与忽略的账户通知、带掩码状态的已声明
  API Key 凭据，以及启动诊断。没有独立的 Plugins 或 Profile 设置页：插件管理与 Profile
  编辑位于 Extensions。
  审批与轮次失败的桌面通知与提示音可以开关；窗口宽度低于 1,100 点时检查器保持隐藏。
  About 显示运行时与构建路径，轮次运行时 Quit 会先确认。Runtime 会将 npm registry 版本与
  当前 checkout 对比，并可复制脱敏诊断报告。
  General 显示工作区路径、仓库与 Harness home，可在桌面文件管理器中打开工作区，并在
  `~/.local/bin` 安装或修复通过 tsx 运行当前 checkout CLI 的 `dsh` 启动器。
- **Extensions: Skills。** Extensions 的 Skills 标签列出 Host 技能注册表，显示名称、路由
  描述、来源、provider 与 model/user 调用标记，并可按这些字段在客户端搜索；发现范围跟随当前工作区。
- **连接器。** 已配置的 MCP client 条目出现在 Extensions 的 Connectors 标签下，显示服务器名、
  传输方式、命令或 URL，以及启用状态；数据来自已组合的 profile。该标签的 Add connector
  操作（Profile 标签也有）通过 profile patch 添加 MCP 条目。挂载 MCP manager 的运行时通过
  `connectors/list` 与 `connectors/restart` 补充实时连接状态和重启操作。等待 OAuth 的
  连接器提供 Authorize，通过 `connectors/authorize` 启动并显示浏览器 URL；运行时挂载
  回环 host web server 接收回调。Cancel attempt 与本地 Sign out 使用对应的 SDK 方法。
- **Profile 配置。** Extensions 的 Profile 标签显示 patch 与 config 路径，可打开原始
  `cordis.patch.yml` 编辑器（Edit patch）、添加 MCP 连接器（Add connector，Connectors
  标签也有），并在 patch 中通过 id 覆盖启用/禁用插件。保存会保留 `.bak`、运行
  `dsh --profile sdk --dump-config`，只有校验通过才重启运行时。
- **设计系统。** 页面上一张内嵌内容卡片、256 点会话栏、696 点时间线列、720 点输入区，以及
  Session Spine：每个轮次一条发丝线，运行中显示强调色圆点，失败显示危险色圆点。

## 面板

侧栏在会话与 Host 面板之间切换；会话保留自己的运行时，返回时会正常恢复。面板在后台
线程读取数据；没有任何视图直接访问管道或存储。

| 面板 | 数据源 | 操作 |
| --- | --- | --- |
| 工作区 | `$DSH_HOME/storages/workspace.json` | 在某个工作区启动会话 |
| 自动化任务 | `$DSH_HOME/storages/schedule.json` | 刷新；通过 Host scheduler 暂停、恢复、立即运行与删除；让 agent 创建任务 |
| Extensions | `dsh --profile sdk --dump-config` 与 Host 的 `plugins/*`、`connectors/*`、`market/*` 及技能 API | 安装或移除软件包；浏览发现、连接器、技能与 profile patch |
| 审查 | write/edit 结果的 `meta.diffs` | 浏览文件与 hunks；请求审查 |
| 供应商 | Profile 的适配器条目 | 应用路由与推理强度 |

自动化任务归 Host 所有：面板读取持久化存储，并把创建链接到 schedule 工具，而不是绕过 Host
直接写存储；暂停、恢复、立即运行与删除走 `schedule/edit` 与 `schedule/run`。插件变更由 profile 中的 `pnpm` 应用，并需要客户端随后执行的运行时重启。

## Web 对齐

这一轮让会话界面更接近 Web GUI，同时保持原生客户端模型。尚未完全对齐；下表记录已经原生的
部分与仍待完成的部分。完整且持续更新的清单见 [docs/parity.md](docs/parity.md)。

对齐计数：116 Yes / 15 Partial / 4 No，共 135 行。

| 界面 | DSH Rune 现状 | 下一步 |
| --- | --- | --- |
| Chat、Activity | 基于同一事件流的原生标签页；Activity 聚合按轮次统计，并钻取一步的工具调用与覆盖它的会话日志事件 | 临时文本的 Markdown 渲染 |
| 工作区文件 | 检查器文件树、有界预览、原子文本编辑、`@` 文件引用、文件树行文件操作，以及带覆盖确认的工作区上传 | — |
| Goals（位于 Environment 下） | 检查器 Environment 标签中的当前目标与插件时间线报告 | 完整时间线树与操作 |
| 会话日志（位于 Activity） | 步骤钻取中覆盖它的事件，加上概览的步骤外区域；有界、从新到旧、可搜索 | 在日志视图中导出 |
| 环境 | 分支、工作树、差异计数、目标、子代理、任务、作业 | 远程环境 |
| 附加选项与斜杠命令 | 通过加号或 `Ctrl+K` 附加图片、文件或工作区引用；模型与权限胶囊；通过斜杠菜单使用 `/goal`、`/plan`、`/compact` 与 `/permission` | — |
| 终端 | 检查器内的交互式 PTY，支持复制、粘贴、滚动历史与逐格颜色 | — |
| 连接器与 MCP | 已配置清单、添加表单、profile patch 安装、Host 连接器 API 与 OAuth 授权，另有官方连接器目录 | — |
| 插件配置 | 基于 `settings/describe` 与 `settings/mutate` 生成表单（Installed 行的 Configure），并在 Extensions Profile 中保留原始 patch 编辑 | 结构化数组/字典编辑器 |
| GitHub 代码审查 | 本地 hunks 与审查面板 | 通过 forge 提供方读取变更请求 |
| 设置 | General、Models、Permissions、Config、Account、Runtime（Profile 编辑位于 Extensions Profile），另有运行时远程连接 | — |

Web GUI 通过 Host 的 Typert 网关与 WebSocket API 通信，并挂载数十个客户端包；SDK profile
只暴露 agent 循环、会话日志与 Host 的一小部分。完全对齐意味着采用该 Host 协议，或逐面
原生实现。这一轮补齐了终端的复制、粘贴与滚动历史以及设置，并加入带校验的 profile 编辑，
因此无需手写 YAML 就能修改插件状态与连接器条目。插件表单中的结构化数组和字典编辑器仍是下一步工作。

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

首次构建会编译 Rune 及其 GPU 依赖。Rune 固定在 `dev` 修订上；所有 Rune 依赖和
`[patch.crates-io]` 条目必须保持同一修订（当前为
`9a5d05d872a9ee3e07b7fb8f8a37e54f40a2e6d4`）。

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

| 按键 | 操作 |
| --- | --- |
| `Ctrl+N` | 新建会话 |
| `Ctrl+B` | 显示/隐藏会话栏 |
| `Ctrl+,` | 设置（General）|
| `Ctrl+1` | 会话 |
| `Ctrl+2` | 工作区 |
| `Ctrl+3` | 自动化任务 |
| `Ctrl+4` | Extensions |
| `Ctrl+6` | Extensions（Discover）|
| `Ctrl+5` | 审查变更 |
| `Ctrl+I` | 显示/隐藏检查器 |
| `Ctrl+K` | 附加选项 |
| `Ctrl+Shift+C` | Chat 标签 |
| `Ctrl+Shift+A` | 账户设置 |
| `Ctrl+Shift+F` | 插件配置表单 |
| `Ctrl+Shift+T` | Activity 标签 |
| `Ctrl+Shift+K` | 分叉当前会话 |
| `Ctrl+Shift+L` | Extensions（Skills）|
| `Ctrl+Shift+U` | Extensions 与插件更新检查 |
| `Ctrl+Q` | 退出；轮次运行时先确认 |
| `Ctrl+Shift+S` | Activity 标签 |
| `Ctrl+Shift+X` | 终端标签 |
| `Enter` | 发送 |
| `Shift+Enter` | 换行 |
| `Escape` | 关闭当前对话框（审批按 cancelled 回答） |

## 无头场景

Debug 构建包含 Rune 的 agent 工具。每个场景都是真实应用状态，因此快照可以覆盖布局、字体、
焦点和无障碍，而不需要显示服务器。

```sh
cargo run -- --list-scenes
cargo run -- --scene review --snap out.png --size 1280x820 --scale 2 --theme dark --settle
cargo run -- --scene approval --snap approval.png --size 1280x820
cargo run -- --scene working --tree tree.json
```

运行 `cargo run -- --list-scenes` 查看当前场景列表。场景覆盖对话状态、面板、对话框、设置、
审查、终端、附件与 pull requests。统一后的界面有各自的场景：Extensions 标签为
`extensions-installed`、`extensions-discover`、`extensions-connectors`、
`extensions-skills` 与 `extensions-profile`；Activity 标签及其步骤钻取为 `activity` 与
`activity-drilldown`；附加对话框为 `attach-chooser`。bundle 详情页为 `extensions-bundle-detail` 与
`extensions-bundle-detail-not-installed`，Extensions 搜索字段为 `extensions-installed-search` 与
`extensions-installed-search-none`（`zen` 匹配与无匹配空状态），窄宽下的添加 provider 表单为
`integrations-custom-form` 与 `integrations-opencode-zen-form`，最满芯片负载的
输入区为 `composer-worst-case` 与 `composer-worst-case-inspector`。

渲染快照需要 GPU。无头主机可使用 Vulkan 软件驱动；在渲染器能够回退时，也可以用 `--tree`
检查元素树。

## 实现结构

| 路径 | 职责 |
| --- | --- |
| `src/main.rs` | `AppSpec`、setup、poll |
| `src/entry.rs` 与 `src/entry/scenes.rs` | 无头入口、按键、深链接、夹具场景 |
| `src/app/` | 应用状态、运行时生命周期、桥接事件、覆盖层、导航辅助 |
| `src/runtime/` | 启动发现、stdio JSON-RPC 传输、审批、关闭 |
| `src/history.rs` | 有界的 zstd/JSONL 会话发现与重放 |
| `src/dsh_state.rs` | Host 工作区、定时任务、插件与供应商读取器 |
| `src/review.rs` | 工具差异收窄与统一行级差异 |
| `src/trajectory.rs` | 由事件推导的轮次、步骤、工具、统计与 Host 记录 |
| `src/workspace_files.rs` | 遵循 gitignore 的文件树、预览与 Git 信息 |
| `src/terminal.rs` | PTY 会话、屏幕快照与输入 |
| `src/connectors.rs` | MCP 连接器清单与 profile 路径 |
| `src/host_state.rs` | SDK `plugins/*` 与 `connectors/*` 投影 |
| `sdk-rune.cordis.patch.yml` | SDK 运行时的回环 OAuth 回调服务器与 preset registry |
| `src/profile_config.rs` | 带校验的 profile patch 读写、备份与条目构建 |
| `src/model/` | 会话、轮次、条目模型；事件归约器；夹具 |
| `src/theme.rs` | 设计 token、字号、尺寸、弹簧 |
| `src/brand.rs` | 鲸鱼标志与 `DSH | Rune` 字标 |
| `src/ui/` | 外壳、侧栏、会话标签、Activity、检查器（Files、带 Goals 的 Environment、Terminal）、Extensions（Installed、Discover、Connectors、Skills、Profile）、输入区、对话框、设置、面板 |

桥接层把所有 I/O 放在工作线程：reader、writer、stderr 环形缓冲、timer 与 reaper。UI 在
`poll` 中排空类型化事件，从不阻塞管道。审批与提问在用户决定后由 UI 线程回答，因此 reader
在轮次等待期间仍可继续流式读取。

800 行文件上限由 `scripts/check_line_cap.py` 检查（见测试），且当前全部文件均在上限内。带阶段的行为使用显式枚举与
单一转换路径；运行时、轮次、
覆盖层与会话加载状态都遵循该规则。视图中没有文件或网络 I/O。

## 测试

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

两个仅依赖标准库的检查器位于 `scripts/`，路径按脚本自身位置解析，从仓库根目录或
`apps/rune` 都可以运行：

```sh
python3 apps/rune/scripts/check_parity.py
python3 apps/rune/scripts/check_line_cap.py
```

`check_parity.py` 校验 `docs/parity.md` 的每一行，当其 Yes、Partial、No 计数与本 README
中的计数不一致时失败。`check_line_cap.py` 列出超过 800 行的每个 `src/**/*.rs` 文件，
任一文件超限时以非零码退出。

单元测试覆盖启动解析、帧分帧与分类、事件归约器、审批与提问结构，以及会话日志解码（包括
多帧 zstd 与损坏尾部）、工作区与定时任务存储、profile dump 解析、软件包校验与审查 hunk
渲染、轨迹聚合、Activity 统计与钻取覆盖、工作区扫描。默认忽略的 `runtime::client` 冒烟测试会在存在完整检出时
启动真实运行时。终端测试覆盖解析快照、真实 PTY printf 往返、resize、dirty 状态与幂等关闭；
连接器解析使用真实 dump 夹具；profile patch 构建器覆盖 id 覆盖、连接器条目、重复拒绝、
备份/恢复与真实 CLI 校验往返；SDK host 记录在进入视图前完成解析与边界处理。

```sh
DSH_RUNE_REPO=/path/to/deepseek-harness cargo test -- --ignored
```

## 升级 Rune

1. 选择新的 `anomalyco/rune` `dev` 修订，并把所有 Rune 依赖与 patch 更新到同一修订。
2. 运行 `cargo check`，确认没有 `Patch ... was not used` 警告，且 `cargo tree` 中没有第二份
   Rune。
3. 重新渲染上面的场景，并与 `docs/` 中的截图比较。

## 限制

- 界面语言覆盖全部界面与应用标签，支持英文与简体中文：完整目录（每种语言 1,325 个键，`scripts/check_i18n.py` 白名单为空）支持每个界面，设置 > 通用 > 语言 会把选择持久化到本地并立即切换，简体中文文案为代理起草、待所有者审校。Host 提供的数据（会话标题、模型与提供方名称、文件路径、运行时错误）保持不翻译。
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
