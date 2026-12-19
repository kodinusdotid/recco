#!/usr/bin/env bash
# Pasang berkas .desktop Recco untuk build pengembangan ke ~/.local/share/applications.
# GNOME mengambil nama "Recco" dan ikon untuk dock, ringkasan aktivitas, dialog berbagi layar, dan indikator
# bilah atas dari berkas ini (dicocokkan dengan app ID id.kodinus.recco). Exec menunjuk ke target/debug/recco
# di repo ini lewat scripts/dev-env.sh. Hapus dengan: scripts/install-desktop-entry.sh --uninstall
set -euo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
dir=${XDG_DATA_HOME:-$HOME/.local/share}/applications
dest=$dir/id.kodinus.recco.desktop
if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$dest"
  update-desktop-database "$dir" 2>/dev/null || true
  echo "dihapus: $dest"
  exit 0
fi
case "$repo" in *[[:space:]\"\$\`\\]*) echo "path repo berisi spasi atau karakter khusus: $repo" >&2; exit 1;; esac
mkdir -p "$dir"
tmp=$(mktemp "$dir/.recco-XXXXXX.desktop")
trap 'rm -f "$tmp"' EXIT
sed "s|^Exec=.*|Exec=bash -c \". $repo/scripts/dev-env.sh \&\& exec $repo/target/debug/recco\"|" \
  "$repo/data/linux/id.kodinus.recco.desktop" > "$tmp"
if command -v desktop-file-validate >/dev/null; then desktop-file-validate "$tmp"; fi
mv "$tmp" "$dest"
update-desktop-database "$dir" 2>/dev/null || true
echo "terpasang: $dest"
