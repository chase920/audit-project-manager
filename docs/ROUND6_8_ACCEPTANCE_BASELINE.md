# Round 6–8 当前验收基线

## 功能状态
- Round 6：schema v6 FTS5、本地项目索引、重建/搜索 IPC 和前端入口已提交；DOCX/XLSX/PDF 正文提取、增量索引、筛选和性能测试未完成。
- Round 7：schema v7 成果模板、草稿、来源快照/哈希、人工复核状态机和 JSON manifest 已提交；DOCX/XLSX 文件渲染未完成。
- Round 8：一致性 SQLite 快照、目录型备份包、确定性 manifest、逐文件 SHA-256、恢复预检、临时目录恢复和原子发布已提交；ZIP 单文件、断点续传、磁盘不足/并发压力演练未完成。

## 数据库迁移
- v4：日志分类/标签。
- v5：异常事项字段、状态历史和证据快照。
- v6：FTS5。
- v7：成果模板/草稿/来源/复核历史/导出记录。
- Round 8 复用既有 backup_records，不改变 schema 版本。

## 质量门禁
最终 head 必须通过前端 TypeScript/Vite、前端回归测试、Rust fmt、Clippy、check、test，以及 Windows NSIS/MSI 构建和产物校验。历史 head 的 CI 通过不能替代最终 head 验证。

## 设备验收
Windows 10/11 全新安装、升级保留数据、资料导入、SQL 人工运行记录、日志、异常、全文搜索、备份恢复和卸载均须实机记录。CI 构建成功不能代替实机验收。
