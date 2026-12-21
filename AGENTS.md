## GitHub 发版

日常开发和修复在本地进行，最多编译本地 Release 包。只有用户在当前任务明确要求发版时，才可发布新的 GitHub 版本或执行触发发布的推送、打标签等操作。一次发版指令仅授权当次发布，后续修复需要用户再次明确要求发版。

收到明确的“发布”指令时，在仓库根目录执行以下流程。

1. 确认当前分支为 `main`，检查本次变更并提交要发布的内容。不要包含无关文件或本地工具链。
2. 运行 `python scripts/release.py --publish`。默认递增补丁版本，用户指定版本时加 `--version X.Y.Z`。脚本会先在临时目录验证构建，再提交版本号并原子推送 `main` 和同名数字标签。
3. 等待 [Windows Release](https://github.com/qcbf/Translate/actions/workflows/release.yml) 完成，核对标签、提交、公开 Release 及下载的 `Translate.exe` 的版本和 SHA-256，再给出发布页与下载链接。
4. 如果推送或构建失败，先检查远端分支、标签及 Actions 状态。优先重试同一提交或同一工作流。若标签已推送，且没有对应的运行记录或 Release，从 `main` 调用 `release.yml` 的 `workflow_dispatch`，将已有版本号作为 `tag` 输入。不要重复递增版本或覆盖已发布的标签。
