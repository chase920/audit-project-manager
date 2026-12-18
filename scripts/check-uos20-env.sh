#!/usr/bin/env bash
# 统信 UOS 20 实机预检脚本：只读取信息，不做任何修改。
# 用法（在 UOS 20 桌面打开终端后执行）：
#   bash check-uos20-env.sh
# 将输出整体复制回到对话中，用于确认 webkit2gtk-4.0 版本、glibc、中文字体、输入法、GPU 等。
set -u

line() { printf '\n===== %s =====\n' "$1"; }

line "系统版本"
cat /etc/os-release 2>/dev/null || true
cat /etc/debian_version 2>/dev/null | sed 's/^/debian-release: /' || true
uname -a
printf 'arch: %s\n' "$(uname -m)"

line "glibc"
ldd --version 2>&1 | head -n 1

line "webkit2gtk-4.0 相关包"
dpkg -l 2>/dev/null | awk '/libwebkit2gtk-4\.0|libjavascriptcoregtk-4\.0|libgtk-3-0|libsoup2\.4/' || true
for p in libwebkit2gtk-4.0-37 libgtk-3-0 libsoup2.4-1; do
  printf '%-28s %s\n' "$p" "$(dpkg-query -W -f='${Version}' "$p" 2>/dev/null || echo '(not installed)')"
done

line "中文字体"
fc-list :lang=zh family 2>/dev/null | sort -u | head -n 20 || echo '(fc-list not available)'

line "输入法框架"
for cmd in fcitx fcitx5 ibus; do
  if command -v "$cmd" >/dev/null 2>&1; then
    printf '%s: %s\n' "$cmd" "$(command -v "$cmd")"
  fi
done
printf 'env XMODIFIERS=%s QT_IM_MODULE=%s GTK_IM_MODULE=%s\n' "${XMODIFIERS:-}" "${QT_IM_MODULE:-}" "${GTK_IM_MODULE:-}"
ls /usr/share/inputmethod 2>/dev/null | head -n 5 || true

line "显卡 / GPU"
command -v lspci >/dev/null 2>&1 && lspci 2>/dev/null | grep -iE 'vga|3d|display|zhaoxin' || echo '(lspci not available)'
glxinfo -B 2>/dev/null | head -n 12 || echo '(glxinfo not available)'

line "内存 / CPU"
free -h 2>/dev/null | head -n 2
nproc 2>/dev/null
grep -m1 'model name' /proc/cpuinfo 2>/dev/null || true

line "已安装的审计项目管理器"
dpkg -s audit-project-manager 2>/dev/null | grep -E 'Status|Version' || echo '(not installed via dpkg)'
ls -la /usr/bin/audit-project-manager 2>/dev/null || true
