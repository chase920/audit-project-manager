#!/usr/bin/env bash
# 构建统信 UOS 20 专业版（1032，x86_64 / 兆芯，Debian 10 代系，webkit2gtk-4.0 2.36 + glibc 2.28）安装包。
#
# 用法：
#   ./scripts/build-uos20-deb.sh
#   # 在 Debian 10 容器内运行（与 UOS 20 同代依赖），需要已安装 Node 22 + Rust 工具链 + libwebkit2gtk-4.0-dev
#   ./scripts/build-uos20-deb.sh
#
# 产物：src-tauri/target/release/bundle/deb/audit-project-manager_<version>_amd64.deb
set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v pkg-config >/dev/null 2>&1 || ! pkg-config --exists webkit2gtk-4.0; then
  echo "[build-uos20-deb] 缺少 pkg-config 或 webkit2gtk-4.0 开发库；请在 UOS 20 或 Debian 10 环境中运行。" >&2
  exit 1
fi

if [ ! -d node_modules ]; then
  npm ci --no-audit --no-fund
fi

rm -rf src-tauri/target/release/bundle/deb/*
npm run tauri -- build --bundles deb --config src-tauri/tauri.linux.conf.json

DEB=$(ls src-tauri/target/release/bundle/deb/*.deb | head -n 1)
echo "[build-uos20-deb] built: $DEB"
dpkg-deb --info "$DEB" | grep -E 'Package|Version|Architecture|Depends|Section' || true
