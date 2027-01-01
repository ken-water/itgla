# 项目协作与交付规则

## 用户统一交付要求

- 提供预览、方案、演示、视频等成果时，主要交付入口必须是用户可以点击打开观看的本地 HTTP URL，例如 `http://localhost:端口/具体页面`。
- 方案应做成可直接查看的网页；视频应提供可直接播放的页面或媒体 URL。
- 不以 Markdown 文件、`file://` 链接、文件夹路径或要求用户自行查找文件的方式作为交付入口。文档和源码可以内部保留。
- 交付前必须实际启动所需本地服务，检查 URL 返回成功且内容正确；不能只给启动命令或尚未启动的地址。
- 服务必须在交付后保持运行。Windows 后台服务使用隐藏窗口启动，输出日志写入项目 `output/`；记录端口和对应页面，恢复会话时先检查并复用。
- 本规则适用于当前任务和后续会话。用户后续的明确指令优先。

## 当前官网设计方案预览

- 服务地址：`http://localhost:18767/`，仅绑定本机回环地址。
- 服务目录：`D:/devops/itgla/docs`。
- 完整方案网页：`http://localhost:18767/website-design-proposal-20270101.html`。
- 交互视觉预览：`http://localhost:18767/website-design-preview-20270101.html`。
- 启动/访问日志：`output/local-preview-18767/`。端口失效时先恢复服务、验证页面，再提供 URL。

## 当前官网改造本地预览

- 官网本地服务：`http://localhost:18768/`，目录 `D:/devops/itgla/website`，仅绑定本机回环地址。
- 英文首页：`http://localhost:18768/?lang=en`。
- 德语首页：`http://localhost:18768/de/`；法语首页：`http://localhost:18768/fr/`。
- 下载页：`http://localhost:18768/downloads.html?lang=en`。
- 服务日志与 PID：`output/local-preview-18768/`。这是未部署的本地工作区预览。

## 构建与发布

- Windows/Linux 安装包仅在本地构建并上传官网；GitHub 用于代码存储，不用 GitHub runner 构建这两个平台。
- 外部网络异常时使用本地代理 `127.0.0.1:5670`。
- macOS DMG 允许使用 GitHub Actions，仅手动触发 ARM64 和 Intel 两个 DMG 构建。Windows/Linux 仍仅在本地构建。
- 为节省额度，官网及其他工作流不要因 push/PR 自动触发；检查和验收在本地执行。DMG 使用 Actions artifact 交付后上传官网，不创建 GitHub Release。
