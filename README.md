# RustLab · Windows Rust 学习工作台

中文桌面课程，共 12 个阶段 120 节，面向有其他语言编程经验的 Rust 初学者。课程从命令行任务清单起步，逐步学习所有权、集合、抽象、测试、并发、异步和后端开发，最后交付可在本机启动的 TaskFlow 服务。

**[v0.7.0 正式版](https://github.com/SYGod-shen/RustLab/releases/tag/v0.7.0) · 写出能发现错误的测试**　在 07-08 对照三种错误实现，试试自己写的断言能发现什么问题。在 04-10 把自编场景存成 Rust 回归测试。改完代码按 **F8** 重跑。个人测试和连续自测都不计分，原有评分规则不变。

| Windows x64 下载 | 使用方式 | SHA-256 校验文件 |
| --- | --- | --- |
| **[中文安装包（EXE）](https://github.com/SYGod-shen/RustLab/releases/download/v0.7.0/RustLab-0.7.0-Setup-x64.exe)** | 首次安装，或从官方 v0.3.3、v0.4.0、v0.5.0、v0.6.0 升级 | [安装包校验文件](https://github.com/SYGod-shen/RustLab/releases/download/v0.7.0/RustLab-0.7.0-Setup-x64.exe.sha256) |
| **[便携版（ZIP）](https://github.com/SYGod-shen/RustLab/releases/download/v0.7.0/RustLab-windows-x64.zip)** | 完整解压，双击 `RustLab\RustLab.exe` | [便携版校验文件](https://github.com/SYGod-shen/RustLab/releases/download/v0.7.0/RustLab-windows-x64.zip.sha256) |

[安装与升级](#安装与升级) · [个人测试入门](#个人测试) · [v0.7.0 版本说明与校验值](docs/v0.7.0.md) · [最新稳定版](https://github.com/SYGod-shen/RustLab/releases/latest) · [从源代码开发](#从源代码开发)

## 版本需求与演示

| 版本 | 需求文档 | 体验重点 |
| --- | --- | --- |
| v0.1 | [用示例学会 Rust](docs/v0.1-requirements.md) | 运行示例、完成练习、复习错题、导出 [TaskFlow 毕业项目](courses/advanced/README.md) |
| v0.2 | [交互、外观与学习连续性](docs/v0.2-requirements.md) | [主题与布局](docs/appearance.gif)、[缩放预览](docs/zoom.gif)、[诊断与通过反馈](docs/feedback.gif) |
| v0.3 | [编辑器与语义补全](docs/v0.3-requirements.md) | [批量编辑与版本对比](docs/editor.gif)、[跨模块补全](docs/semantic.gif)、[字符串成员补全](docs/string-completion.gif) |
| v0.4 | [交互式教学](docs/v0.4-requirements.md) | [v0.4.0 正式版说明](docs/v0.4.0.md) · 所有权与借用对照、八个分步时间轴、中文安装向导 |
| v0.5 | [看懂报错，独立改对](docs/v0.5-requirements.md) | [v0.5.0 正式版说明](docs/v0.5.0.md) · 关联诊断、[逐例验收](docs/v0.5.0.md#一次练习三个结果)、三道独立复练 |
| v0.6 | [连续自测，找到第一处偏差](docs/v0.6-requirements.md) | [v0.6.0 正式版说明](docs/v0.6.0.md) · 自编清单、逐步回放、文件读写与损坏保护 |
| v0.7 | [自己写出能发现错误的测试](docs/v0.7-requirements.md) | [v0.7.0 正式版说明](docs/v0.7.0.md) · 搜索反例、三种错误样本、场景转回归测试和批量重跑 |

第一次体验可以从 **03-05「引用与借用」** 开始。先运行会触发 `E0382` 的示例，尝试借用字符串，再进入练习独立完成紧急任务识别。更多版本说明、原生回放和测试入口见[文档索引](docs/README.md)。

## 安装与升级

安装包和客户端均未签名，Windows 可能提示未知发布者。请将下载的文件和对应的 `.sha256` 校验文件放在同一个目录，在该目录中用 PowerShell 7 核对。下面以安装包为例，校验便携版时将第一行的文件名换成 `RustLab-windows-x64.zip`。

```powershell
$file = '.\RustLab-0.7.0-Setup-x64.exe'
$expected = (Get-Content -LiteralPath "$file.sha256" -Raw -ErrorAction Stop).Split(' ')[0]
if ((Get-FileHash -LiteralPath $file -Algorithm SHA256 -ErrorAction Stop).Hash -ne $expected) { throw '文件校验失败，请重新下载。' }
'文件校验通过'
```

1. 保存练习并退出 RustLab。双击安装程序，按中文向导选择目录并安装。无需管理员权限，安装程序不会下载 Rust 工具链。
2. 默认安装在 `%LOCALAPPDATA%\Programs\RustLab`。从官方 v0.3.3 脚本安装版升级时，使用默认目录。从 v0.4.0、v0.5.0 或 v0.6.0 安装版升级时，保留原安装目录。更换目录前请先卸载旧版。若遇到同名文件或快捷方式冲突，请先确认原文件用途。
3. 可按需勾选桌面快捷方式，在完成页选择启动。以后从 Windows 设置的「应用 → 已安装的应用」卸载 RustLab。学习进度、源码、笔记、快照、复练草稿、自编场景和个人测试保留在 `%LOCALAPPDATA%\RustLab` 或 `RUSTLAB_HOME` 指定的位置。请勿用旧版脚本卸载向导安装的程序。

**便携使用**　将 ZIP 解压到新目录，直接运行 `RustLab\RustLab.exe`。默认与安装版共用学习目录，设置过 `RUSTLAB_HOME` 时请沿用原路径。独立试用版的 `trial-data` 不会自动导入。ZIP 中的 `install.ps1` 仅供脚本部署，便携使用时无需执行。使用安装向导后请避免混用该脚本。

阅读课程和查看图解不需要编译器。运行代码需要 Windows x64、Rust 2024 工具链、MSVC C++ Build Tools 和 Windows SDK。优先使用 mise，也能检测已有的独立 Rust 工具链。进入「环境与设置 → 环境与数据」点击「检测环境」可检查编译和链接，也可以从底栏的环境状态直接进入。使用系统中文字体，推荐安装微软雅黑。

### 自定义外观和布局

打开「环境与设置 → 外观与布局」，可选择深色或浅色，再搭配蓝紫、冰蓝或 Rust 橙。默认沿用深色蓝紫。主题会同步到编辑器、实验室和支持自定义颜色的 Windows 标题栏。

拖动缩放滑块可预览百分比，松开后应用并保存，按 Esc 取消拖动。缩放范围为 85% 到 120%，每档 5 个百分点，点击「恢复默认」回到 100%。

「界面动效」默认开启。关闭后，首页插画、页面和面板切换、快捷键弹窗、进度和实验室连线会直接显示最终状态。下次启动会沿用你的选择。

可以将讲解面板放在编辑器左侧或右侧，拖动分隔线调整宽度，拖动控制台上沿调整高度。窗口缩小时会临时压缩面板。再次打开时会记住之前的窗口位置、大小、最大化状态、面板尺寸和收起状态。选择「恢复默认布局」可重置面板和导航栏，保留主题、缩放和学习数据。

### 导航与快捷键

按 Ctrl + Shift + P 或点击底栏的「命令面板」，输入「浅色」「右侧」或课程编号 `03-05`，用方向键选择后按 Enter。面板会根据当前页面列出可用操作。在工作台内还可以保存、运行、检查或提交验收。按 Esc 退出。

| 操作 | 快捷键 |
| --- | --- |
| 打开或关闭快捷键面板 | F1 |
| 打开或关闭命令面板 | Ctrl + Shift + P |
| 搜索全部课程 | Ctrl + K，首页和课程中心也可按 / |
| 在课程中心聚焦搜索框 | Ctrl + F |
| 在搜索框中选择、打开课程 | ↑ 或 ↓，按 Enter 打开 |
| 清空搜索，再按一次退出输入 | Esc |
| 后退或前进 | Alt + ← 或 Alt + →，也支持鼠标侧键和底栏箭头 |
| 切换讲解面板、收起或展开控制台 | Ctrl + B、Ctrl + J |
| 保存代码和笔记、运行代码 | Ctrl + S、Ctrl + Enter |
| 在 04-10、05-10 的练习中开关连续自测、运行当前场景 | F6、Ctrl + F6 |
| 查看自测的上一步、下一步 | Alt + Page Up、Alt + Page Down |
| 07-08 开关「写测试」、检验用例 | F6、Ctrl + F6 |
| 04-10 保存当前场景为回归测试 | Alt + F8 |
| 04-10、07-08 查看我的测试、运行本课全部测试 | Shift + F8、F8 |
| 只测选中项，或在 07-08 设计页测试当前用例 | Ctrl + Shift + F6 |
| 缩小、放大、恢复默认大小 | Ctrl + −、Ctrl + 加号、Ctrl + 0 |
| 在实验室播放、暂停或分步查看 | 空格、← 或 → |

从搜索结果打开课程后可以用后退键返回原来的列表和选中项。示例和练习分别保存，切换时保留专注模式。刚写下的笔记会在离开工作台前保存。

实验室的演示需要主动开始。每步停留约 3 秒，到最后一步自动停下。手动选择步骤会停止播放，窗口失焦或打开快捷键面板时会暂停。

### 编辑器

工作台文件栏右侧提供撤销、重做、查找、格式化和版本对比。窄窗口会保留查找和对比，其余操作也可以通过「工具 → 编辑」、命令面板或快捷键执行。按 F1，切到「编辑器」查看按键。

| 操作 | Windows 快捷键 |
| --- | --- |
| 在当前文件内查找、替换、跳到行或行列 | Ctrl + F、Ctrl + H、Ctrl + G |
| 上一个、下一个匹配 | Shift + F3、F3 |
| 选择当前单词和下一个相同项 | 重复按 Ctrl + D |
| 选择全部相同项 | Ctrl + Shift + L |
| 添加上下行光标、在指定位置增减光标、退出多光标 | Ctrl + Alt + ↑ 或 ↓、Alt + 单击、Esc |
| 缩进、反缩进、切换行注释 | Tab、Shift + Tab、Ctrl + / |
| 折叠或展开当前代码块、展开全部 | Ctrl + Shift + [、Ctrl + Shift + ] |
| 撤销、重做 | Ctrl + Z、Ctrl + Y 或 Ctrl + Shift + Z |
| 手动唤出补全、查看函数参数 | F2 或 Ctrl + 空格、Ctrl + Shift + 空格 |
| 格式化当前项目 | Alt + Shift + F |
| 对比快照、切换差异、返回编辑 | Ctrl + Shift + D、F7 或 Shift + F7、Esc |

**读代码**　单击行号可选中整行，行号旁的箭头可收起多行代码块。点击省略标记可以展开。折叠仅改变显示，保存与运行始终使用完整源码。输入左括号或双引号会按上下文配对，在成对括号之间按 Enter 可以自动缩进。单引号保留给 Rust 生命周期和字符字面量。

**批量修改**　查找栏按字面匹配，支持区分大小写和全词。替换框中按 Enter 替换当前项，点击「全部替换」将所有匹配作为一次操作。多光标输入也能一次撤销。没有选区时，复制和剪切按当前行操作。Ctrl + G 支持 `8` 或 `8:12`，行列从 1 开始。

**版本对比**　对比视图将当前文件的编辑内容与初始版本或已有快照逐行比较，蓝色加号表示新增，红色减号表示删除。点击差异行可回到对应位置。大文件差异过多时会合并显示中间的变化。对比视图只读，正常自动保存仍然生效。编辑历史按文件保留在当前项目会话中，每个文件最多 128 条，适合短期回退。跨课程、重启或整项目回退请使用快照。格式化使用 `cargo fmt`，会先备份项目。撤销只影响当前文件。

**自动补全**　在函数体内输入 `pri`，可以选择 `println!` 或 `print!`。输入变量名和句点，列表会根据变量类型显示可访问的字段和方法。输入 `::` 查看模块或类型的关联项。支持前缀和首字母匹配，例如键入 `rt` 可匹配 `rename_title`。用 ↑ ↓ 选择，Tab、Enter 或单击插入，Esc 关闭。模板支持 Tab 与 Shift + Tab 切换填写位置。

**字符串方法**　输入 `let mut title = String::from("学习");`，另起一行输入 `title.`。首次索引时，光标下方会提示正在分析，保持光标位置即可等到成员列表。继续输入 `pu`，选择 `push_str`，按 Tab 后直接填写参数。把变量改成 `let title = "学习";`，再输入 `title.`，就能看到 `len()`、`trim()` 等 `&str` 方法。候选由 rust-analyzer 根据实际类型提供。按 Esc 可以取消等待。

在「环境与设置 → 环境与数据」中，「输入时自动补全」和「rust-analyzer 语义分析」默认开启。两个开关相互独立。关闭自动弹出后，仍可用 F2 或 Ctrl + 空格查看候选。写注释、字符串、粘贴、多光标编辑和输入法选词时不自动弹出。

**语义分析**　首次打开项目时底栏显示索引进度。索引完成后会自动刷新尚未关闭的补全列表。同一 Cargo 项目内切换文件会复用分析器。分析范围包括未保存的当前源码、项目模块和本机可用的依赖。指向符号可查看类型和文档。为避免意外改写其他位置，补全不自动添加导入，也不插入需要额外编辑或复杂变量转换的模板。

首次从旧版升级时，原来的关闭标记无法区分旧默认值和主动关闭，统一按新默认值启用语义分析。之后手动关闭会持续生效。分析在本机离线运行，已禁用分析器的构建脚本和过程宏展开。缺失的依赖、生成代码和部分宏可能影响候选。索引未完成或分析器不可用时，基础提示使用当前文件声明、语言关键字和构建时从 rust-src 提取的标准库预导入名称，不猜测成员列表。

### 第一次练习

1. 点击「开始学习」打开示例，用 Ctrl + Enter 运行。要测试输入，在底部「输入与参数」填标准输入，启动参数每行一个。
2. 选择「进入练习」，补全函数并点击「提交验收」。可以随时切回示例，两个目录分别保存。测试在独立副本中追加，学员源文件不会被修改。
3. 试试第 3 阶段第 5 课。这个示例故意触发 E0382。点击诊断跳转，观察「实验室」中的移动与借用，再修复参数类型和传参方式。
4. 在「提示」中逐步展开思路和参考实现。仅查看答案不会计入通过。连续两次失败会加入错题本，通过后自动移出。
5. 在「我的项目」保存快照、查看目录和导出源码。使用外部编辑器修改后请点「重新加载」。重置和恢复前会保留一个快照。

工作台会自动保存，Ctrl + S 立即保存。缺少 rust-analyzer 时仍能使用 Cargo 运行和验收。内存图为逐步教学示意，不能自动分析任意用户源码。

**执行边界** 代码、依赖和构建脚本以当前用户权限在本机执行。只运行可信代码。单次执行限制为 5 分钟，输出限制为 1 MiB 或 5000 行。运行服务时可点击「停止」。需要长时间运行服务，请导出项目后从 PowerShell 7 启动。

### 连续自测

在 04-10 或 05-10 的「练习」中点「连续自测」。可以先点左侧的步骤，预览每一步应该得到的结果。第一次打开练习时，先把 04-10 的 `apply` 或 05-10 的 `sync` 中的 `todo!` 换成自己的实现，再选好场景，点击「运行这组操作」。

客户端会用当前代码运行这组操作。如果有差异，面板会停在第一次出错的步骤。可以逐步查看、回放或展开原始输出，查看记录时不会再次执行代码。点「回到代码」修改，再按 Ctrl + F6 重跑。

- **04-10 任务清单**　依次完成同一项两次，看看它会不会又变回待办。复制「删除后再完成」，尝试只改一个下标，比较删除第一项与最后一项的结果。自编输入可以命名保存。
- **05-10 重启后找回任务**　选择「读写清单」，对比 `sync` 的返回值与临时文件里实际保存的清单。最后一步在同一进程再次读取。选择「损坏保护」，可进一步检查返回 `InvalidData` 时原始字节是否还在。自测每次使用新的内置样本，练习目录中的 `taskflow.json` 不会被带入。

**自测不计分。** 仅「提交验收」更新成绩。04-10 仍按原 8 个用例评分，05-10 沿用原课程测试。动效可在「环境与设置 → 外观与布局」关闭。

### 个人测试

**07-08 测试驱动的任务搜索**　在「练习」中按 F6，先用「阅读 Rust 书籍」搜索「阅读」，选择预期，按 Ctrl + F6 检验。再把关键词改成 `rust`，比较参考实现和样本 A。尝试用制表符和空输入发现样本 B、C 的问题。预期正确后可以保存用例，或在补全 `matches` 后点「测我的代码」。也可以切换到「手写一行」。

**04-10 任务清单**　按 F6，选择已有场景或新建一组操作，按 Alt + F8 预览每一步的长度、顺序和完成状态，确认保存。之后修改或删除场景都不会更改已保存的测试。连续自测可以继续观察后续步骤，回归测试在本条断言失败时停止，后续步骤标为「未验证」。

按 Shift + F8 打开「我的测试」，可以改名、调整顺序或确认删除。按 F8 在当前练习副本中运行本课已保存的有效测试，按 Ctrl + Shift + F6 只测选中项。未完成的草稿不会运行。修改源码后重新运行才能确认修复。重开列表、查看详情、回放或复制 Rust 代码都不会运行测试。独立保存的测试不会加入课程验收。自行把复制的代码粘贴到练习后，提交时会运行源码中包含的测试。

### 数据与离线学习

默认目录为 `%LOCALAPPDATA%\RustLab`。其中 `rustlab.db` 保存进度、收藏、笔记和快照，`TaskFlow` 存储实际 Cargo 项目，`exports` 存储导出副本。`self-tests/04-10.json` 单独保存自编场景和选择信息。`self-tests/07-08.json` 保存搜索测试及未完成的草稿，`regression-tests/04-10.json` 保存独立的回归测试。可通过环境变量 `RUSTLAB_HOME` 选择其他本地数据根目录。

课程正文与示例随程序发布。联网时在设置里点击「预下载依赖」，完成后开启「离线构建」。该功能只限制 Cargo 获取依赖。自行增加的依赖需单独下载。毕业项目的容器练习还需准备 Docker 和镜像。

### 项目路线

| 阶段 | 实践目标 |
| --- | --- |
| 01 入门 | 创建 TaskFlow、检查环境、读懂 Cargo 和编译器 |
| 02 基础语法 | 根据用户输入渲染任务行 |
| 03 所有权 | 借用、修改与校验任务标题 |
| 04 建模 | 用枚举与集合实现任务清单 |
| 05 错误处理 | 读写文件并处理 JSON |
| 06 抽象设计 | 在存储实现之间切换 |
| 07 工程化 | 拆分模块、测试命令行检索 |
| 08 智能指针与并发 | 线程、通道、共享状态和小型 HTTP 服务 |
| 09 异步 | Tokio、Future、Stream、超时和取消 |
| 10 高级 Rust | 宏、类型、FFI、性能与 unsafe 边界 |
| 11 后端 | Axum、SQLx、SQLite 与 HTTP 接口 |
| 12 毕业项目 | 从数据模型逐步组装任务服务、集成测试和部署 |

前 11 个阶段使用独立练习和阶段项目，可以跳转到任意课。第 12 阶段从前面步骤的标准实现继续，也可以在练习页选择「沿用上一节通过验收的代码」。第 12.10 课验收通过后，填写参数 `--serve` 启动服务。导出项目中的 README 包含 HTTP 和 Docker Compose 操作示例。服务使用 alice 和 bob 两个可切换的本机演示身份，数据分别存入 SQLite。没有真实账号认证，仅供本机教学。

## 从源代码开发

使用 PowerShell 7，工具版本由项目 `mise.toml` 和 `Cargo.lock` 管理。先检查项目内配置再信任。Rust 1.100.1、rust-src 和 rust-analyzer 通过 mise 准备。Windows MSVC 的链接器和 Windows SDK 由系统提供。

```powershell
mise trust .
mise install
$env:RUSTLAB_HOME = Join-Path $PWD 'target/try-rustlab'
mise run dev
mise run verify
pwsh -File .\scripts\verify.ps1 -Courses -Analyzer
pwsh -File .\scripts\package.ps1
pwsh -File .\scripts\build-setup.ps1
pwsh -File .\scripts\test-package.ps1
```

### GitHub Actions 持续集成

推送到 `main` 或向 `main` 提交 Pull Request 时，[Windows CI](https://github.com/SYGod-shen/RustLab/actions/workflows/windows-ci.yml) 会在 Windows x64 环境里通过 mise 准备工具链，运行下方验证、打包，并测试当前用户安装、快捷方式和卸载。也可以在这个页面选择 **Run workflow** 手动执行。

主分支推送和手动运行成功后，开发者可在运行记录的 **Artifacts** 中下载该次构建的文件，保留 14 天。正式版请从 [GitHub Releases](https://github.com/SYGod-shen/RustLab/releases/latest) 获取。Pull Request 也会执行验证和打包，跳过上传。工作流仅申请仓库内容读取权限，不会自动创建标签或修改正式发行版。

`build-setup.ps1` 临时下载固定的 Inno Setup 6.7.4 与对应简体中文翻译，也可以用 `-ToolDirectory` 指定含这两个文件的本地缓存。构建前会核对 SHA-256。本地执行 `test-package.ps1` 会核对 ZIP 结构、内容、版本和校验文件，同目录有安装包时也会检查其 SHA-256。指定 `-UpgradeFromZip` 和官方 v0.3.3、v0.4.0、v0.5.0 或 v0.6.0 ZIP 路径，可用模拟档案验证便携版升级。安装、从这四个版本升级、卸载和重装的测试只在临时的 GitHub 托管 Windows 环境中执行。详细步骤见[工作流配置](.github/workflows/windows-ci.yml)。

验证脚本会运行格式检查、严格 Clippy、工作区测试、真实运行器、格式化回退、20 节课程与 3 道复练的错解和正确实现、离线毕业项目测试。`-Courses` 检查全部示例、参考实现和验收用例。`-Analyzer` 额外验证本机 rust-analyzer 的悬停文档、参数提示及补全。第 03-05 课检查过程中的 E0382 属于预期结果。发布包生成在 `dist`。

交互回归测试覆盖主题与布局恢复、中文输入、命令面板、搜索与导航、面板拖拽、缩放、诊断定位、验收反馈和实验室播放。要逐帧复查实际渲染，可以在仓库根目录运行以下命令。

```powershell
mise exec -- cargo test --locked -p rustlab-app interaction_tests
mise exec -- cargo run --release --locked -p rustlab-app --features ui-replay --target-dir target/ui-replay -- --replay
```

回放程序只向自己的 egui 窗口输入操作，数据隔离在 `target` 内。截图场景使用每秒 40 帧的固定时间步长，方便逐帧复查。正式版可以回放学习者的连续自测记录，自动操作窗口和逐帧截图仅用于开发测试。

| 加在第二条命令末尾的参数 | 回放场景 | 输出目录 |
| --- | --- | --- |
| 留空 | 搜索、进入工作台、收放面板、快捷键和后退 | `target/replay` |
| `--editor` | 折叠、全词替换、快照对比、多光标、撤销、参数提示与补全 | `target/editor-replay` |
| `--autocomplete` | 在关闭分析器时逐字输入，自动筛选宏和变量并用方向键、Enter、Tab 选择 | `target/autocomplete-replay` |
| `--strings` | 首次索引时输入句点，分别验证 `String` 和 `&str` 的成员、长列表滚动和参数插入 | `target/strings-replay` |
| `--semantic` | 使用真实 rust-analyzer 解析另一个模块的自定义结构体并补全调用 | `target/semantic-replay` |
| `--editor-small` | 在 940 × 620 窗口、120% 缩放和浅色冰蓝模式下重复编辑流程 | `target/editor-small-replay` |
| `--narrow` | 在 940 × 620 窗口、120% 缩放下重复上述操作 | `target/narrow` |
| `--lab` | 逐步查看所有权移动 | `target/lab-replay` |
| `--zoom` | 来回拖动缩放滑块、松开并恢复默认 | `target/zoom-replay` |
| `--appearance` | 命令面板、切换配色、讲解面板换侧和工作台收放 | `target/appearance-replay` |
| `--feedback` | 离线执行 03-05，定位 E0382，在隔离项目粘贴内置参考解并实际验收 | `target/feedback-replay` |
| `--borrow`、`--borrow-small` | 修复 03-05、提交错解和正解、完成归档复练 | `target/borrow[-small]-replay` |
| `--conflict`、`--conflict-small` | 03-07 的 E0502 三处定位、借用演示和双项验收。窄窗版关闭动效 | `target/conflict[-small]-replay` |
| `--practice` | 跳过一题、从复习中心恢复 03-08 草稿，纠错通过后返回原来的进度 | `target/practice-replay` |
| `--sequence`、`--sequence-small` | 04-10 重复完成、删除顺序、回放和自编清单。窄窗版使用浅色、120% 缩放并关闭动效 | `target/sequence[-small]-replay` |
| `--files`、`--files-small` | 05-10 追加和再次读取、文件前后对照、损坏保护及修复重跑 | `target/files[-small]-replay` |
| `--case`、`--case-small` | 07-08 设计、手写、检验断言与修复重跑 | `target/case[-small]-replay` |
| `--batch`、`--batch-small` | 07-08 三个错误样本、筛选和批量执行 | `target/batch[-small]-replay` |
| `--regression`、`--regression-small` | 04-10 保存场景、断言定位、逐步查看和批量重跑 | `target/regression[-small]-replay` |
| `--stop` | 运行隔离的本地练习，点击停止并检查提示 | `target/stop-replay` |
| `--timings` | 关闭截图并使用真实时钟，重复三次学习路径 | `target/timings/frame-times.csv` |

使用 PowerShell 7 运行 `pwsh -File .\scripts\replay.ps1` 可批量核对常规场景并汇总时间。真实语义回放需要本机 rust-analyzer，可按场景单独运行 `pwsh -File .\scripts\replay.ps1 -Scene strings` 或 `pwsh -File .\scripts\replay.ps1 -Scene semantic`。脚本会创建独立的测试项目和 PNG 序列，首次编译和录制请预留足够的磁盘空间。`interval_ms` 是连续两次界面更新起点之间的时间，`update_ms` 是客户端构建这一帧界面所用的时间。两项均以毫秒为单位，显示器实际呈现时间还会受到驱动和桌面合成影响。

客户端基于 eframe / egui。编辑、运行、课程、SQLite 存储、通用 UI 和可视化为独立 crate。运行器在工作线程使用标准库进程、通道与 Windows Job Object，Tokio 用于异步教学和毕业项目。课程采用 [Rust 官方教材](https://doc.rust-lang.org/book/) 的知识范围，参考 [Rust By Example](https://doc.rust-lang.org/rust-by-example/) 和 [Rustlings](https://rustlings.rust-lang.org/) 的实践形式。

## 维护课程

第 1 至 4 阶段存放在 `courses/foundation.json`。第 5 至 12 阶段使用 `rustlab-course` 的 intermediate 和 advanced 模块复用 Rust 教学模板，毕业项目资源在 `courses/advanced`。正文支持基础 Markdown。课程随构建嵌入程序，更新后重新打包。使用稳定的课程编号，避免将已有进度映射到其他课程。

每节课包含目标、讲解、示例、初始代码、参考解、测试和提示。可附加依赖和项目文件。新增内容后运行课程审计，并用单节独立项目复核，避免共享工作空间的特性合并掩盖依赖问题。
