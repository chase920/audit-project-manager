# 测试安装包（Windows）获取与验证

> 适用范围：`develop` 分支最新代码的**测试候选包**。仅用于研发/测试验证，不是稳定版；稳定版仍需完成 Windows 10/11 实机验收。

## 在哪里下载

- 滚动预发布 Release：https://github.com/chase920/audit-project-manager/releases/tag/test-build-latest
  （仓库 Releases 页面中的 **develop 测试构建（滚动更新）**，标记为 Pre-release）
- 每次有改动合并进 `develop`，CI `Windows Release Build and Package` 的 `package-windows` job 会重新构建安装包、生成 `SHA256SUMS.txt`，并整体刷新该 Release（先删除旧 Release/旧 tag 再重建，刷新期间链接可能短暂 404；不保留旧包）。
- Release 资产（GitHub 会剥离发布资产名中的非 ASCII 字符，因此 CI 先把安装包重命名为 ASCII 名再上传，`SHA256SUMS.txt` 中的文件名与 Release 资产名一致）：
  - NSIS 安装包：`audit-project-manager_<version>_x64-setup.exe`
  - MSI 安装包：`audit-project-manager_<version>_x64_zh-CN.msi`
  - `SHA256SUMS.txt`：上面两个安装包的 SHA-256（小写十六进制）
  - 当前 `src-tauri/tauri.conf.json` 版本为 `0.2.0-2`，实际文件名/版本号以 Release 页面为准。
- 也可以在 Actions 中查看构建日志：仓库 **Actions → Windows Release Build and Package → 对应 push develop 的 run**。
- PR 触发时同一 job 也会构建安装包，但只上传为 Actions artifact（保留 14 天，需登录 GitHub 下载），不发布到 Releases。

## 校验 SHA-256

PowerShell（Windows）：

```powershell
Get-FileHash .\audit-project-manager_0.2.0-2_x64-setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```

Linux / macOS：

```bash
sha256sum -c SHA256SUMS.txt
```

哈希不一致时不要安装，请在 issue 中附上下载的文件名与哈希。

## 安装

- 双击 `.exe`（NSIS 向导）或 `.msi` 按提示安装；Windows 10 需已安装 WebView2 Runtime（Windows 11 自带）。
- 测试建议使用独立的测试项目目录，不要指向真实审计资料。
- 该测试包来自 `develop` 最新代码（含 PR #113 合入的 U4/U5/U6），**不包含**尚未合并的 round5–round8 功能分支。

## 建议测试范围

- U4 项目管理与持久化回归：`docs/uos/U4_PROJECT_PERSISTENCE_ACCEPTANCE.md`
- U5 资料/SQL/日志/异常/检索核心回归：`docs/uos/U5_CORE_REGRESSION_ACCEPTANCE.md`
- U6 成果模板、复核与导出：`docs/uos/U6_REPORT_TEMPLATES_ACCEPTANCE.md`
- 测试结果请记录：Release 下载日期、文件哈希、系统版本、复现步骤与实际结果，反馈到 GitHub issue（注明测试包 tag 与 `SHA256SUMS.txt` 对应版本）。

## 自动化说明

- 触发器：`.github/workflows/windows-build.yml` 的 `package-windows` job 在 `pull_request`、`workflow_dispatch`、`refs/tags/v*` 以及 `push` 到 `develop` 时运行；
  `Publish rolling test-build release` 步骤只在 `push` 到 `develop` 时执行。
- UOS 20 安装包不在本流水线内：现有 UOS 预编译包见 Release `v0.1.0-uos20`（Tauri 1.8 / `uos/tauri1` 分支构建，Debian 10 容器）。
