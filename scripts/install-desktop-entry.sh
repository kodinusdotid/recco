#!/usr/bin/env bash
# Pasang berkas .desktop Recco untuk build pengembangan ke ~/.local/share/applications.
# Juga memasang ikon aplikasi ke ~/.local/share/icons/hicolor/scalable/apps.
# GNOME mengambil nama "Recco" dan ikon untuk dock, ringkasan aktivitas, dialog berbagi layar, dan indikator
# bilah atas dari berkas ini (dicocokkan dengan app ID id.kodinus.recco). Exec menunjuk ke target/debug/recco
# di repo ini lewat scripts/dev-env.sh. Hapus dengan: scripts/install-desktop-entry.sh --uninstall
set -euo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
data=${XDG_DATA_HOME:-$HOME/.local/share}
dir=$data/applications
dest=$dir/id.kodinus.recco.desktop
icon_dir=$data/icons/hicolor/scalable/apps
icon=$icon_dir/id.kodinus.recco.svg
if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$dest" "$icon"
  update-desktop-database "$dir" 2>/dev/null || true
  echo "dihapus: $dest $icon"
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
mkdir -p "$icon_dir"
install -m 644 "$repo/data/linux/icons/hicolor/scalable/apps/id.kodinus.recco.svg" "$icon"
# Cache ikon hanya diperbarui bila tema hicolor pengguna sudah memakainya; tanpa cache GTK membaca folder langsung.
if [ -f "$data/icons/hicolor/icon-theme.cache" ] && command -v gtk-update-icon-cache >/dev/null; then
  gtk-update-icon-cache -q -t "$data/icons/hicolor" || true
fi
update-desktop-database "$dir" 2>/dev/null || true
echo "terpasang: $dest"
echo "terpasang: $icon"
