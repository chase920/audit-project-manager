# Project schema migration policy

## Current schema

The current project database schema is version 5. Schema versions are forward-only and recorded in `.audit/project.db` in `schema_migrations`.

| Version | Change |
| --- | --- |
| 1 | Initial project, evidence, SQL, logs, anomaly, deliverable, and search schema |
| 2 | Immutable deliverable version history |
| 3 | Stable evidence-link identifiers and lookup indexes |
| 4 | Audit task planning, task events, and task-to-evidence relationships |
| 5 | SQLite guards that make task event history append-only |

## Upgrade sequence

The central coordinator first validates the project root, `.audit` directory, and database as ordinary non-symlink paths. It then invokes the existing migration owners in dependency order: deliverables (v2), evidence links (v3), audit tasks (v4), and append-only history guards (v5).

The first read of an existing project remains read-only validation. The application then runs the forward-only upgrade coordinator and reopens the database read-only for normal project metadata validation. New projects are upgraded to the current schema before creation is reported as successful.

Each module-owned migration remains idempotent and transactional. The coordinator verifies that the final schema version is exactly 5, runs `PRAGMA foreign_key_check`, and requires `PRAGMA integrity_check` to return `ok`. Unknown future schema versions fail closed.

## Regression fixtures

The migration tests use temporary synthetic project databases. They cover v1-to-v5, v2-to-v5, v3-to-v5, v4-to-v5, idempotent repeated upgrades, preserved legacy records, and path validation. No real audit/customer files are used.

## Compatibility rule

Never edit or delete an applied migration. Add a new numbered migration, preserve existing project data, and test backup/restore compatibility before increasing the current schema version.
