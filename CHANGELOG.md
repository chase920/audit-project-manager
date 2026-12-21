# 更新日志

## [0.2.0-2 测试构建（test-build-latest）] - 2026-12-21

### 新增
- PR #113 合入（`dca4ec9`）：U4 项目管理与持久化回归（40 场景）、U5 资料检索索引（schema v5 + FTS5）检索与重建、U6 成果模板/人工复核链/DOCX·XLSX·ZIP 成果包导出与字体兼容。
- CI：合并进 `develop` 时自动构建 Windows NSIS `.exe` / MSI `.msi` 并刷新预发布 Release `test-build-latest`（含 `SHA256SUMS.txt`），说明见 `docs/TEST_BUILD.md`。
- 新增已合并/已关闭旧分支清理工作流（`.github/workflows/branch-cleanup.yml` + 清单文件）。

### 验证状态
- `cargo test --lib` 225 passed / 0 failed；Windows 质量门禁（前端构建与测试、fmt、Clippy、cargo check/test）通过。
- 本条目为测试构建记录，不是稳定版；Windows 10/11 与 UOS 20 专业版 1032 实机验收均未完成。

## [0.2.0-2] - 2026-12-19（Windows 候选版）

### 新增
- 项目驾驶舱：七个审计阶段任务及手动进度维护。
- 项目基本信息、SQL 方言、标签、审计期间，个人资料与 Word 事实确认书导出。
- Rust + SQLite 项目初始化首版：项目主记录、schema 版本标记、标准目录创建、从项目数据库重新打开。

### 修复
- 将预发布版本号改为数字标识 `0.2.0-2`，以满足 Tauri/WiX MSI 对预发布版本标识的限制。
- 打开普通文件夹前先检查项目数据库，避免误创建项目元数据。

### 验证状态
- Actions run [50500416931](https://github.com/chase920/audit-project-manager/actions/runs/50500416931)：前端构建/测试、Rust fmt、Clippy、cargo check、cargo test 全部通过；NSIS 成功，MSI 因旧版本字符串 `rc.1` 失败。
- 本轮新版本号和 SQLite 代码仍待新 Actions 验证；当前没有可确认交付的新版安装包。
- Windows 10 实机安装、升级、启动和卸载尚未验收。

### 已知边界
- 项目列表缓存、驾驶舱清单、个人资料、事实确认编号和显示偏好仍有 localStorage 数据。
- SQLite 目前只保存项目主记录；资料导入、SQL 管理、日志、异常、证据关系、搜索和备份恢复仍待开发。
