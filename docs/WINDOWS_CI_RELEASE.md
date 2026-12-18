# Windows CI and release verification

## Required gates
- Frontend dependencies use `npm ci` with committed `package-lock.json`.
- Rust commands use `--locked` with committed `src-tauri/Cargo.lock`.
- Windows frontend build, Clippy, cargo check, and complete Rust tests pass.
- Unix path/symlink regression tests pass.
- NSIS EXE and MSI outputs are both present, non-empty, and have expected file signatures.
- A per-commit manifest records version, ref, installer size, file metadata, and SHA-256.

The manifest is an integrity inventory, not a digital signature or proof of publisher identity. Release artifacts are built only after verification, from the same commit.

## Reproduction (Windows, Node 22, Rust stable)
```powershell
npm ci --no-audit --no-fund
npm run build
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D clippy::dbg_macro -D clippy::todo
cargo check --locked --manifest-path src-tauri/Cargo.toml
cargo test --locked --manifest-path src-tauri/Cargo.toml
npm run tauri -- build
pwsh -File scripts/test-windows-artifact-verifier.ps1
pwsh -File scripts/verify-windows-artifacts.ps1
```

A skipped packaging job is not a successful package build. CI does not replace Windows 10 clean-install, upgrade, launch/shutdown, offline, and end-to-end workflow acceptance.
