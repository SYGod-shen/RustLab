# RustLab 文档

[返回项目首页](../README.md) · [课程与练习说明](v0.1-requirements.md) · [TaskFlow 本地运行指南](../courses/advanced/README.md)

需求文档按产品版本说明用户场景、功能边界和验收条件。带补丁号的发布记录保留当时的运行结果、截图和环境，历史默认值可能与当前版本不同。

## 各版需求与发布记录

| 产品版本 | 需求与验收 | 版本说明与验证材料 |
| --- | --- | --- |
| v0.1 | [学习流程与 120 节课程](v0.1-requirements.md) | 首版需求为回溯整理，可用[课程目录](../crates/rustlab-course/src/lib.rs)及[课程审计](../crates/rustlab-course/examples/audit.rs)复查 |
| v0.2 | [主题、布局、缩放、过渡和通知](v0.2-requirements.md) | [v0.2.0 交互与外观](v0.2.0.md) · [窗口回调计时](v0.2.0-frame-times.csv) · [v0.2.1 停止提示](stopped-window.png) |
| v0.3 | [编辑器、自动补全及异常恢复](v0.3-requirements.md) | [v0.3.0 编辑器](v0.3.0.md) · [窗口回调计时](v0.3.0-frame-times.csv) · [v0.3.1 输入联想回放](autocomplete.gif) · [v0.3.2 语义分析](v0.3.2.md) · [v0.3.3 成员补全](v0.3.3.md) |
| v0.4 | [交互式教学](v0.4-requirements.md) | [v0.4.0 正式版说明](v0.4.0.md) · 所有权与借用、八个时间轴、中文安装与升级 |
| v0.5 | [看懂报错，独立改对](v0.5-requirements.md) | [v0.5.0 正式版说明](v0.5.0.md) · 四类编译诊断、二十节课的验收反馈、三道复练 |
| v0.6 | [连续自测，找到第一处偏差](v0.6-requirements.md) | [v0.6.0 正式版说明](v0.6.0.md) · 04-10 清单顺序与自编场景、05-10 文件读写与损坏保护 |
| v0.7 | [自己写出能发现错误的测试](v0.7-requirements.md) | [v0.7.0 正式版说明](v0.7.0.md) · 07-08 三样本对照与批量测试、04-10 场景转回归测试 |

## 按任务查看

| 想了解的操作 | 界面与演示 |
| --- | --- |
| 下载或升级 Windows 版 | [下载 v0.7.0](https://github.com/SYGod-shen/RustLab/releases/tag/v0.7.0) · [从旧版升级](v0.7.0.md#从旧版升级) · [SHA-256 校验](v0.7.0.md#发布文件校验) · [Windows 验收结果](v0.7.0.md#windows-验收结果) |
| 从课程回到工作台 | [学习首页](home.png) · [课程中心](course.png) · [工作台](learn.png) · [复习中心](review.png) |
| 理解所有权与借用 | [实验室分步演示](lab-motion.gif) · [诊断定位](diagnostic.png) · [练习验收](feedback.gif) |
| 调整使用习惯 | [六种配色](themes.png) · [缩放预览](zoom.gif) · [主题和面板](appearance.gif) · [命令面板](commands.png) |
| 读写与对比代码 | [编辑操作回放](editor.gif) · [窄窗口](editor-narrow.png) · [版本差异](editor-diff.png) |
| 理解补全来源 | [基础名称](autocomplete.gif) · [跨模块字段和方法](semantic.gif) · [字符串成员](string-completion.gif) · [参数提示](semantic-signature.png) |
| 找出多次操作中的第一次偏差 | [清单顺序](v06-list-order.png) · [完成了哪一项](v06-list-next.png) · [返回值与落盘内容](v06-file-return.png) · [损坏文件字节对照](v06-byte-check.png) |
| 设计搜索反例 | [07-08 写测试](v0.7.0.md#07-08-从一条搜索断言开始) · [三样本对照](v07-search.png) · [批量运行](v07-batch.png) |
| 保存回归测试 | [04-10 保存并重跑](v0.7.0.md#04-10-用同一组操作验证下一次修改) · [顺序偏差](v07-order.png) · [未验证的下一步](v07-unverified.png) |

## 如何复查

在仓库根目录使用 PowerShell 7。按[开发说明](../README.md#从源代码开发)准备 mise 管理的 Rust 工具链和本机编译环境。验证脚本会调用 Cargo，界面回放需要可用的 Windows 桌面。

```powershell
pwsh -NoProfile -File .\scripts\verify.ps1 -Courses -Analyzer
.\scripts\replay.ps1 -Scene normal,narrow,appearance,zoom,feedback,stop,lab
.\scripts\replay.ps1 -Scene editor,editor-small,autocomplete,semantic,strings
.\scripts\replay.ps1 -Scene borrow,borrow-small,conflict,conflict-small,practice
.\scripts\replay.ps1 -Scene sequence,sequence-small,files,files-small
.\scripts\replay.ps1 -Scene case,case-small,batch,batch-small,regression,regression-small
```

[验证脚本](../scripts/verify.ps1)覆盖格式、严格 Clippy、工作区测试、真实运行器、课程审计和分析器集成。[回放脚本](../scripts/replay.ps1)使用 `target` 下的临时数据与原生窗口，逐帧校验输出。部分演示动图缩短了编译和索引等待并延长了菜单停留时间，不能用作性能基准。
