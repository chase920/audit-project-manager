# Windows CI 排障记录（2026-12-23）

基线：`integration/rebuild-develop-2026-12-22`

## 1. Rust 测试：清理测试目录 os error 5/32（已修复）

- 现象：Windows CI `Rust automated tests` 21 项失败，均集中在 `backup_store::tests` 等测试清理环节，报 `Access is denied (os error 5)` 或 `os error 32`（文件被占用）。
- 根因（清理环节）：测试结束立即 `fs::remove_dir_all` 清理临时目录；Windows 下 SQLite 连接/句柄释放和 Defender 扫描存在延迟。Linux 无此限制。
- 修复：`25c2d27` 在 `lib.rs` 增加 `#[cfg(test)] mod test_support::remove_dir_all_retry`，仅 Windows 对 5/32 做退避重试（最多 20 次）；各测试模块的 `fs::remove_dir_all(...).unwrap()` 统一替换。
- 补充（`317a630`、`ec014a0`）：`search_store` 3 个测试、`deliverable_store` 1 个测试在 `Connection` 仍存活时清理目录（重试 20 次仍报 32）；`backup_store::tests::backup_records_success_in_source_project` 同样在 `db` 连接未释放时清理，导致 387/388 通过时仅剩 1 项失败。5 处均已补 `drop(...)`。

## 2. Rust 测试：`backup_project` 全部失败，返回 `Access is denied (os error 5)`（已修复）

- 现象：Windows CI `Rust automated tests`（run `51232562783`）16 项 `backup_store::tests` 在 `backup_project(...).unwrap()` 处报 `"Access is denied. (os error 5)"`，无中文上下文，说明来自裸 `io::Error` 的 `map_err(|e| e.to_string())`。
- 根因：`backup_project_once` 写完 `manifest.json` 后用 `File::open(...)`（只读句柄）调用 `sync_all()`；Windows 上 `FlushFileBuffers` 要求写权限句柄，只读句柄报 `ERROR_ACCESS_DENIED (os error 5)`。Linux 上对只读 fd 做 `fsync` 成功，本地门禁无法暴露。
- 修复（`317a630`）：新增 `write_file_synced`（`File::create` → `write_all` → `sync_all`），`manifest.json` / `manifest.sha256` 统一走该函数；同时给 `copy_and_hash` 及备份子目录创建等裸错误补中文上下文，便于定位。
- 验证：本地 `cargo test --lib backup_store` 32 项通过；`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings` 通过。

## 3. Rust Clippy：`sqlite_database_path` 在 `cfg(windows)` 下编译失败（已修复）

- 现象：Windows CI `Rust Clippy` 失败；PR 评论诊断（run `51230994772`）：
  `error[E0599]: no method named 'into_owned' found for reference '&str'` at `src-tauri/src/backup_store.rs:103`
- 根因：`#[cfg(windows)] let text = text.strip_prefix(r"\\?\").unwrap_or(&text);` 把 `Cow<str>` 遮蔽为 `&str`，随后 `text.into_owned()` 在 Windows 目标上不存在。Linux 下该行不参与编译，本地门禁全绿，无法暴露。
- 修复：`14eef96` 在 Windows 分支内 `if let Some(stripped) = text.strip_prefix(...) { return stripped.to_owned(); }`，其余平台保持 `text.into_owned()`。
- 验证：本地 `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings` 通过；等价分支 `rustc` 验证 `\\?\C:\audit\project.db` 返回 `C:\audit\project.db`。

## 4. 经验

- Windows-only 分支（`#[cfg(windows)]`）必须经 Windows CI 才能发现编译/类型错误；本地 Linux 门禁不能覆盖。
- Windows 上 `FlushFileBuffers` 需要写权限句柄：`File::open` 只读句柄调用 `sync_all()` 会报 `os error 5`，Linux 无此限制。写盘后的同步请用写句柄，或直接 `File::create` → `write_all` → `sync_all`。
- 测试里不要在 SQLite `Connection` 未释放时删除目录/文件（Windows 会 os error 32）。
- CI 失败时优先让 workflow 输出诊断到 PR 评论，避免匿名 API 限流拿不到日志。
