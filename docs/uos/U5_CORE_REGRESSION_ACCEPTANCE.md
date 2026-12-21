# U5 索引重建与核心回归验收说明

> 基线：`develop @ 082bd13`（2026-12-21）
> 环境：容器内 `cargo test --lib` 验证；UOS 20 专业版 1032 实机验收待执行。
> 说明：按用户确认「以 develop 为基线重做」——原 `uos/u5-core-regression` 分支与 develop 架构不同（未合并），本次按 develop 现有 `asset_store` 架构重写。

## 一、交付内容

| 能力 | 实现 |
|---|---|
| schema v5 | `project_store.rs` 迁移新增 `search_assets` 表 + `search_assets_fts` FTS5 外部内容表（`content='search_assets'`, `tokenize='unicode61'`）+ AI/AD/AU 三个触发器 |
| 全文检索 | `asset_store::search_assets(project_path, query)`：少于 2 字返回空；查询词加引号转义做短语匹配；`f.search_assets_fts MATCH ?1` 关联 `search_assets` 与 `assets`，只返回未删除资料 |
| 索引同步 | `import_asset` 成功后写入 `search_assets`；`update_asset_metadata` 与 `bulk_update_asset_metadata` 后调用 `refresh_asset_search_row` 刷新标题/正文 |
| 索引重建 | `rebuild_asset_search_index`：单事务内删除失效行、补齐缺失行、刷新过期行、`INSERT INTO search_assets_fts(search_assets_fts) VALUES('rebuild')`，返回索引条目数；幂等 |
| 自然排序键 | `archive_sort_key`：小写、`\`→`/`、去空白、数字段零填充 20 位，用于归档文件名稳定排序（`export_asset_manifest` 按此键排序输出） |
| 前端 | 项目资料清单增加「检索资料（2 字起）」输入框与「重建检索索引」按钮（确认后执行并提示索引条数） |

## 二、测试覆盖

- `asset_store.rs` 内 U5 专项测试（5 个）：导入写入索引并可按关键词检索、重建修复缺失与过期行、删除资料后索引行同步移除且不影响其他实体、重建幂等、`archive_sort_key` 数值排序与路径归一。
- `project_persistence_regression.rs` 中相关场景：元数据同步索引（`u4_19`）、重建持久化（`u4_20`）、多项目索引隔离（`u4_37`）、空项目重建 no-op（`u4_38`）、清单导出确定性（`u4_29`）、排序键（`u4_30`）。
- Tauri 命令：`search_assets`、`rebuild_search_index` 已注册。

## 三、验收对照

| 编号 | 检查项 | 验证方式 | 容器状态 |
|---|---|---|---|
| U5-01 | schema v5 迁移含 FTS5 外部内容表与三触发器 | `project_store` 测试 + `u4_03` | 通过 |
| U5-02 | 导入/元数据更新同步索引 | `import_writes_search_index_entry_and_finds_by_keyword`、`u4_19` | 通过 |
| U5-03 | 检索阈值与结果正确 | `search_assets` 测试（<2 字返回空） | 通过 |
| U5-04 | 重建幂等、修复缺失/过期、多项目隔离 | `rebuild_*` 测试、`u4_37`/`u4_38` | 通过 |
| U5-05 | 自然排序键稳定 | `archive_sort_key_*`、`u4_30` | 通过 |

## 四、待 UOS 20 1032 实机验收

1. 在目标机导入大批量资料后执行「重建检索索引」，确认耗时与结果计数正确。
2. 中文关键词检索在 WebKitGTK 2.30.6 下的输入体验与结果刷新。
3. 断言 FTS5 扩展在目标机 bundled SQLite（3.46.0）中可用。

## 五、结论

U5 能力与测试在容器内全部通过；按 DoD 仍需 UOS 20 专业版 1032 实机验收后方可关闭。
