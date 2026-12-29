# S3 v13 实现约束：`knowledge_store::table_exists`

`src-tauri/src/knowledge_store.rs` 中的 `table_exists` 由私有提升为 `pub(crate)`，供 `suspicion_store.rs`、`timeline_store.rs`、`snippet_store.rs` 在读取新表前执行存在性守卫。

v13 补丁基于 `develop @ 316be9f` 生成时，该文件在本地仍为未跟踪状态，导致可见性改动未纳入首版补丁，Windows CI 的 `Rust Clippy` 步骤报 `E0603: function table_exists is private`。已由修复提交 `5bdc3ad` 补齐，并将本约束固化于文档，防止后续补丁生成再次遗漏。
