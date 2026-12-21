# 第二至第六轮集成验收矩阵

## 当前集成基线
- 基线分支：develop
- 恢复分支：integration/round2-round3-round5-recovery
- 数据库迁移：v4 日志分类/标签 → v5 异常事项状态历史及证据快照 → v6 FTS5 搜索索引。
- 验收 PR：#76（集成代码主线）。

## 自动化门禁
- 前端：npm install、TypeScript/Vite production build、前端 persistence regression tests。
- Rust：cargo fmt --check、cargo clippy、cargo check、cargo test。
- Windows：Tauri NSIS/MSI 构建，检查产物存在、非空、SHA-256 和 artifact 上传。
- 所有门禁必须针对最终 PR head SHA；旧 head 的成功记录不能替代最新代码验证。

## 功能验收
| 轮次 | 核心验收点 | 当前边界 |
|---|---|---|
| 2 | 批量分类/标签事务回滚、manifest 哈希、版本比较、路径穿越/符号链接防护 | 目录导入进度/取消、Office/PDF 预览待完成 |
| 3 | LCS 差异边界、跨脚本版本拒绝、恢复为新版本、归档哈希 | 运行结果附件和高级统计待完成 |
| 5 | 状态机合法/非法跳转、关闭前复核条件、证据目标存在性、来源快照/哈希、项目级统计 | 统一删除保护和文件地图待完成 |
| 6 | 项目隔离、索引重建幂等、空/超长查询、结果上限、异常与日志检索 | Office/PDF 正文提取、增量更新、筛选、取消、性能待完成 |

## Windows 设备验收
必须在 Windows 10 和 Windows 11 记录：
1. 全新安装与首次启动；
2. 从上一正式版升级并保留项目数据库/资料；
3. 创建/打开项目、资料导入、SQL 版本/人工运行记录、检查日志、异常事项、全文搜索；
4. 备份/恢复和故障回滚（第八轮交付后）；
5. 卸载后用户项目数据按产品策略保留，不发生意外删除。

CI 安装包构建成功不等于实机安装验收成功。设备验收需记录 OS build、安装包 SHA-256、项目 schema 版本、步骤结果和缺陷编号。
