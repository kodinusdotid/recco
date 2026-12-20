#!/usr/bin/env bash
# Bundel Recco.app dan .dmg untuk macOS. EKSPERIMENTAL: belum pernah dijalankan di perangkat macOS.
# Pemakaian (di macOS dengan Homebrew): scripts/package-macos.sh target/release/recco-macos dist/macos
#
# Butuh: brew install gtk4 libadwaita gstreamer dylibbundler. Pustaka dari Homebrew disalin ke
# Contents/Frameworks dan jalurnya ditulis ulang dengan dylibbundler. Plugin GStreamer hanya dari
# packaging/macos/plugins.txt (tanpa x264, libav, fdk-aac; ADR-0004 K2).
#
# Tanpa penandatanganan dan notarisasi (butuh akun pengembang Apple milik pemilik). Gatekeeper menolak membuka
# bundel ini secara langsung: klik kanan Recco.app, pilih Buka, lalu Buka lagi; atau jalankan
#   xattr -dr com.apple.quarantine /Applications/Recco.app
set -euo pipefail
die() { echo "package-macos: $*" >&2; exit 1; }

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
bin=${1:?binary rilis belum diberikan}
out=${2:?folder keluaran belum diberikan}
[ "$(uname -s)" = Darwin ] || die "hanya berjalan di macOS"
[ -x "$bin" ] || die "binary tidak ditemukan: $bin"
for tool in brew dylibbundler hdiutil python3 glib-compile-schemas shasum; do
  command -v "$tool" >/dev/null || die "alat '$tool' tidak ada"
done
brew_prefix=$(brew --prefix)
gst_prefix=$(brew --prefix gstreamer)

version=$(cd "$root" && cargo metadata --no-deps --format-version 1 --locked | python3 -c '
import json, sys
print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "recco-macos"))')
arch=$(uname -m)
name="Recco-$version-macos-$arch-EKSPERIMENTAL-belum-diuji"

mkdir -p "$out"
app="$out/Recco.app"
rm -rf "$app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Frameworks" "$contents/Resources/lib/gstreamer-1.0" "$contents/Resources/share"
sed "s/@VERSION@/$version/g" "$root/packaging/macos/Info.plist" >"$contents/Info.plist"
cp "$bin" "$contents/MacOS/recco-bin"

# Plugin dari daftar izin saja.
plugins=()
while read -r line; do
  line=${line%%#*}; line=$(echo "$line" | tr -d '[:space:]')
  [ -n "$line" ] || continue
  optional=0; case "$line" in *\?) optional=1; line=${line%\?} ;; esac
  src="$brew_prefix/lib/gstreamer-1.0/libgst$line.dylib"
  if [ -f "$src" ]; then
    cp "$src" "$contents/Resources/lib/gstreamer-1.0/"
    plugins+=("$contents/Resources/lib/gstreamer-1.0/libgst$line.dylib")
  elif [ $optional = 0 ]; then
    die "plugin wajib tidak ada: $line"
  fi
done <"$root/packaging/macos/plugins.txt"
scanner="$gst_prefix/libexec/gstreamer-1.0/gst-plugin-scanner"
[ -x "$scanner" ] && cp "$scanner" "$contents/MacOS/gst-plugin-scanner"

# Salin pustaka dan tulis ulang jalurnya. Semua berkas yang dimuat dari Contents/MacOS memakai
# @executable_path/../Frameworks.
args=(-od -b -cd -d "$contents/Frameworks" -p @executable_path/../Frameworks/ -x "$contents/MacOS/recco-bin")
[ -f "$contents/MacOS/gst-plugin-scanner" ] && args+=(-x "$contents/MacOS/gst-plugin-scanner")
for p in "${plugins[@]}"; do args+=(-x "$p"); done
dylibbundler "${args[@]}"

if find "$app" -iname '*x264*' -o -iname '*avcodec*' -o -iname '*fdk*' -o -iname '*openh264*' | grep -q .; then
  die "x264/libav/fdk-aac/openh264 ikut terbundel; bundel ini tidak boleh memuatnya (ADR-0004 K2)"
fi

# Skema GSettings, ikon, dan loader gdk-pixbuf.
mkdir -p "$contents/Resources/share/glib-2.0/schemas"
cp "$brew_prefix"/share/glib-2.0/schemas/*.xml "$contents/Resources/share/glib-2.0/schemas/"
glib-compile-schemas "$contents/Resources/share/glib-2.0/schemas"
mkdir -p "$contents/Resources/share/icons"
for theme in Adwaita hicolor; do
  if [ -d "$brew_prefix/share/icons/$theme" ]; then
    cp -R "$brew_prefix/share/icons/$theme" "$contents/Resources/share/icons/"
  fi
done

# Peluncur: lingkungan GStreamer/GTK menunjuk isi bundel, registri plugin di cache pengguna (bundel hanya-baca).
cat >"$contents/MacOS/Recco" <<'LAUNCH'
#!/bin/sh
here=$(cd "$(dirname "$0")" && pwd)
res="$here/../Resources"
export GST_PLUGIN_SYSTEM_PATH_1_0="$res/lib/gstreamer-1.0"
export GST_PLUGIN_PATH_1_0=""
export GST_PLUGIN_SCANNER_1_0="$here/gst-plugin-scanner"
mkdir -p "$HOME/Library/Caches/Recco"
export GST_REGISTRY_1_0="$HOME/Library/Caches/Recco/gst-registry.bin"
export XDG_DATA_DIRS="$res/share"
export GSETTINGS_SCHEMA_DIR="$res/share/glib-2.0/schemas"
exec "$here/recco-bin" "$@"
LAUNCH
chmod +x "$contents/MacOS/Recco"

cat >"$out/build-info.txt" <<INFO
Recco $version untuk macOS ($arch) - EKSPERIMENTAL, BELUM DIUJI DI PERANGKAT.
commit: $(cd "$root" && git rev-parse HEAD)
rustc: $(rustc --version)
gstreamer: $(brew list --versions gstreamer)
gtk4: $(brew list --versions gtk4)
libadwaita: $(brew list --versions libadwaita)
codec: tanpa x264, libav/FFmpeg, fdk-aac, openh264; H.264/AAC lewat VideoToolbox/AudioToolbox.
tanda tangan: tidak ada (tanpa notarisasi).
INFO

dmg="$out/$name.dmg"
rm -f "$dmg"
hdiutil create -volname "Recco $version" -srcfolder "$app" -ov -format UDZO "$dmg" >/dev/null
(cd "$out" && shasum -a 256 "$name.dmg" >"$name.dmg.sha256")
echo "$dmg"
