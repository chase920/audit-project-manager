# Native project registry

## Purpose
Keep the recent-project list and active-project selection outside browser local storage so the desktop application can restore them after a frontend storage reset or application update.

## Storage
- The registry is stored as UTF-8 JSON in Tauri's platform-specific application data directory.
- The registry stores only project ID, display name, absolute project path, last-used display value, and active project ID. It never stores project contents, SQL text, database credentials, or evidence data.
- Registry format is versioned; current format is version 1.
- Maximum 100 recent projects; each ID, name, and path has an explicit length bound.

## Safety and recovery
- Reject registry files and application-data roots that are symlinks or special files.
- Write to a unique temporary file, flush it, and publish by same-directory rename. On platforms where replacement rename is not supported, use a guarded backup/rollback sequence.
- Reject malformed JSON, unknown versions, duplicate IDs, duplicate paths, control characters, non-absolute paths, and active IDs that do not exist in the project list.
- Keep stale project paths in the list: removable drives and offline project directories may become available again.
- A corrupt native registry is not silently overwritten at startup. Legacy browser-local entries are migrated only when the native registry can be read successfully and is empty.

## Validation
- 55 Rust unit tests cover empty/default state, serialization, ordering, active-project changes, migration compatibility, malformed input, path formats, duplicates, bounds, stale projects, file replacement, symlink rejection, and data minimization.
- Windows and Unix CI must pass before merge. The Windows 10 clean-install/upgrade/launch test remains a separate release gate.
