#!/usr/bin/env bash
# AppImage Recco dari binary rilis: AppDir lewat linuxdeploy (+ plugin gtk dan gstreamer), lalu appimagetool.
# Pemakaian: scripts/package-appimage.sh <binary rilis> <folder keluaran>   (biasanya lewat `make build:appimage`)
#
# Varian (ADR-0004 K2):
#   RECCO_APPIMAGE_CODECS=slim  (bawaan) hanya plugin di packaging/appimage/plugins-slim.txt; varian yang boleh
#                               dipublikasikan.
#   RECCO_APPIMAGE_CODECS=full  slim + x264 dan gst-libav. Hanya build lokal: nama berkas berakhiran -full, tanpa
#                               informasi pembaruan, dan peringatan di build-info.txt.
#
# Baseline glibc = glibc mesin build. Build publik dibuat di kontainer debian:trixie (glibc 2.41); build di mesin
# lain hanya untuk menguji resep ini.
#
# Alat diunduh sekali ke $RECCO_APPIMAGE_TOOLS (bawaan target/appimage-tools) dan selalu dipakai dalam mode ekstrak,
# jadi FUSE tidak dibutuhkan. SHA-256 tiap alat dicatat di build-info.txt.
set -euo pipefail
umask 022

die() { echo "package-appimage: $*" >&2; exit 1; }

# Pustaka dan metadata yang dibundel harus milik sistem, bukan sysroot pengembangan (scripts/dev-env.sh berisi header
# dan berkas .pc saja).
unset LD_LIBRARY_PATH
case "${PKG_CONFIG_PATH-}" in *.dev-sysroot*) unset PKG_CONFIG_PATH ;; esac
case "${XDG_DATA_DIRS-}" in *.dev-sysroot*) unset XDG_DATA_DIRS ;; esac

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
bin=${1:?binary rilis belum diberikan}
out=${2:?folder keluaran belum diberikan}
codecs=${RECCO_APPIMAGE_CODECS:-slim}
case "$codecs" in slim | full) ;; *) die "RECCO_APPIMAGE_CODECS harus slim atau full, bukan '$codecs'" ;; esac
[ -x "$bin" ] || die "binary tidak ditemukan: $bin"
[ "$(uname -m)" = x86_64 ] || die "AppImage hanya dibangun untuk x86_64, mesin ini $(uname -m)"
for tool in cargo python3 curl file objdump sha256sum zsyncmake glib-compile-schemas pkg-config; do
  command -v "$tool" >/dev/null || die "alat '$tool' tidak ada (Debian: curl file binutils python3 zsync libglib2.0-bin pkgconf)"
done

# --- Metadata --------------------------------------------------------------------------------------------------------
version=$(cd "$root" && cargo metadata --no-deps --format-version 1 --locked | python3 -c '
import json, sys
print(next(p for p in json.load(sys.stdin)["packages"] if p["name"] == "recco-linux")["version"])')
[ -n "$version" ] || die "versi recco-linux tidak terbaca dari Cargo"
commit=$(git -C "$root" rev-parse --short=12 HEAD 2>/dev/null || echo tidak-diketahui)
dirty=""
git -C "$root" diff --quiet HEAD 2>/dev/null || dirty=" (dengan perubahan belum di-commit)"
if [ "$codecs" = full ]; then
  name="Recco-$version-full-x86_64.AppImage"
else
  name="Recco-$version-x86_64.AppImage"
fi
update_info="gh-releases-zsync|kodinusdotid|recco|latest|Recco-*x86_64.AppImage.zsync"

# --- Alat ------------------------------------------------------------------------------------------------------------
tools=${RECCO_APPIMAGE_TOOLS:-$root/target/appimage-tools}
mkdir -p "$tools"
fetch() { # fetch <nama berkas> <url>; unduh hanya bila belum ada
  if [ ! -s "$tools/$1" ]; then
    curl -fsSL --retry 3 -o "$tools/$1.part" "$2" || die "gagal mengunduh $2"
    mv -f "$tools/$1.part" "$tools/$1"
  fi
  chmod +x "$tools/$1"
}
fetch linuxdeploy-x86_64.AppImage \
  "${LINUXDEPLOY_URL:-https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage}"
fetch appimagetool-x86_64.AppImage \
  "${APPIMAGETOOL_URL:-https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage}"
fetch linuxdeploy-plugin-gtk.sh \
  "${LINUXDEPLOY_GTK_URL:-https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/master/linuxdeploy-plugin-gtk.sh}"
fetch linuxdeploy-plugin-gstreamer.sh \
  "${LINUXDEPLOY_GST_URL:-https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gstreamer/master/linuxdeploy-plugin-gstreamer.sh}"
extract() { # extract <AppImage> -> folder <AppImage>.d berisi squashfs-root
  local d="$tools/$1.d"
  if [ ! -x "$d/squashfs-root/AppRun" ] || [ "$tools/$1" -nt "$d/squashfs-root/AppRun" ]; then
    rm -rf "$d" && mkdir -p "$d"
    (cd "$d" && "$tools/$1" --appimage-extract >/dev/null) || die "$1 tidak dapat diekstrak"
  fi
  echo "$d/squashfs-root"
}
ld_root=$(extract linuxdeploy-x86_64.AppImage)
ait_root=$(extract appimagetool-x86_64.AppImage)
# linuxdeploy mencari plugin di PATH; plugin gstreamer butuh patchelf (dibawa linuxdeploy).
export PATH="$tools:$ld_root/usr/bin:$PATH"
export LINUXDEPLOY="$ld_root/AppRun"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
appdir=$work/AppDir

# Plugin gtk membaca gtk4.pc dan kawan-kawan. Di mesin pengembangan tanpa paket -dev, berkas .pc hanya ada di sysroot
# scripts/dev-env.sh dengan prefix sysroot; salinannya diarahkan kembali ke /usr, tempat pustaka sebenarnya.
if ! pkg-config --exists gtk4 2>/dev/null; then
  sysroot=${RECCO_SYSROOT:-$root/.dev-sysroot}/root
  [ -d "$sysroot/usr/lib/$(gcc -print-multiarch 2>/dev/null || echo x86_64-linux-gnu)/pkgconfig" ] ||
    die "gtk4.pc tidak ditemukan; pasang libgtk-4-dev (atau jalankan scripts/dev-env.sh untuk sysroot)"
  mkdir -p "$work/pc"
  for pc in "$sysroot"/usr/lib/*/pkgconfig/*.pc "$sysroot"/usr/share/pkgconfig/*.pc; do
    [ -f "$pc" ] && sed "s|$sysroot||g" "$pc" >"$work/pc/$(basename "$pc")"
  done
  export PKG_CONFIG_PATH="$work/pc"
fi

# Ubuntu 25.10+ memakai uutils coreutils; `cp --parents --target-directory=<dir>/` (dipakai plugin gtk) menyalin ke
# tempat asal dan gagal "are the same file". GNU cp (`gnucp`) dipakai bila ada.
if cp --version 2>/dev/null | grep -q uutils; then
  command -v gnucp >/dev/null || die "cp milik uutils tidak cocok untuk plugin gtk; pasang paket coreutils-from-gnu (gnucp)"
  mkdir -p "$work/gnu"
  ln -s "$(command -v gnucp)" "$work/gnu/cp"
  export PATH="$work/gnu:$PATH"
fi

# --- Plugin GStreamer yang dibundel -----------------------------------------------------------------------------------
multiarch=$(gcc -print-multiarch 2>/dev/null || echo x86_64-linux-gnu)
# pkg-config bisa menunjuk ke sysroot pengembangan (scripts/dev-env.sh) yang hanya berisi header; yang dipakai adalah
# folder yang benar-benar memuat plugin.
gst_plugins=${GSTREAMER_SYSTEM_PLUGINS_DIR:-}
for d in "$(pkg-config --variable=pluginsdir gstreamer-1.0 2>/dev/null)" "/usr/lib/$multiarch/gstreamer-1.0" /usr/lib64/gstreamer-1.0 /usr/lib/gstreamer-1.0; do
  [ -z "$gst_plugins" ] && [ -n "$d" ] && [ -f "$d/libgstcoreelements.so" ] && gst_plugins=$d
done
[ -n "$gst_plugins" ] || die "folder plugin GStreamer tidak ditemukan (atur GSTREAMER_SYSTEM_PLUGINS_DIR)"
gst_helpers=""
for d in "/usr/lib/$multiarch/gstreamer1.0/gstreamer-1.0" /usr/libexec/gstreamer-1.0 /usr/lib/gstreamer-1.0; do
  [ -z "$gst_helpers" ] && [ -x "$d/gst-plugin-scanner" ] && gst_helpers=$d
done
[ -n "$gst_helpers" ] || die "gst-plugin-scanner tidak ditemukan"
mkdir -p "$work/plugins" "$work/helpers"
lists=("$root/packaging/appimage/plugins-slim.txt")
[ "$codecs" = full ] && lists+=("$root/packaging/appimage/plugins-full.txt")
bundled=()
skipped=()
while read -r p; do
  optional=0
  case "$p" in *\?) optional=1; p=${p%\?} ;; esac
  f="$gst_plugins/libgst$p.so"
  if [ -f "$f" ]; then
    cp "$f" "$work/plugins/"
    bundled+=("$p")
  elif [ "$optional" = 1 ]; then
    skipped+=("$p")
  else
    die "plugin wajib tidak ada di mesin build: $f"
  fi
done < <(grep -hv '^\s*\(#\|$\)' "${lists[@]}")
# Hanya pemindai plugin; gst-ptp-helper (jaringan, butuh hak khusus) tidak dibundel.
cp "$gst_helpers/gst-plugin-scanner" "$work/helpers/"

# --- AppDir ----------------------------------------------------------------------------------------------------------
install -Dm755 "$bin" "$work/bin/recco"
strip --strip-unneeded "$work/bin/recco"
install -Dm644 "$root/data/linux/id.kodinus.recco.metainfo.xml" "$appdir/usr/share/metainfo/id.kodinus.recco.metainfo.xml"
install -Dm644 "$root/data/linux/deb/copyright" "$appdir/usr/share/doc/recco/copyright"
mkdir -p "$appdir/usr/lib/gio/modules"

# Dari host (K4); pola glob linuxdeploy.
excludes=(
  'libpipewire-0.3.so*' 'libspa-*.so*'
  'libwayland-*.so*'
  'libGL.so*' 'libGLX*.so*' 'libGLdispatch.so*' 'libOpenGL.so*' 'libEGL*.so*' 'libGLES*.so*'
  'libdrm*.so*' 'libgbm.so*' 'libva.so*' 'libva-*.so*' 'libvulkan.so*'
)
exclude_args=()
for e in "${excludes[@]}"; do exclude_args+=(--exclude-library "$e"); done

DEPLOY_GTK_VERSION=4 \
GSTREAMER_PLUGINS_DIR="$work/plugins" \
GSTREAMER_HELPERS_DIR="$work/helpers" \
NO_STRIP=${NO_STRIP-} \
  "$LINUXDEPLOY" --appdir "$appdir" \
  --executable "$work/bin/recco" \
  --desktop-file "$root/data/linux/id.kodinus.recco.desktop" \
  --icon-file "$root/data/linux/icons/hicolor/scalable/apps/id.kodinus.recco.svg" \
  --custom-apprun "$root/packaging/appimage/AppRun" \
  --plugin gtk --plugin gstreamer \
  "${exclude_args[@]}" >"$work/linuxdeploy.log" 2>&1 || { tail -n 60 "$work/linuxdeploy.log" >&2; die "linuxdeploy gagal"; }

# Bila plugin memasang hook, linuxdeploy mengganti AppRun dengan pembungkus `set -e` yang memuat hook lalu menjalankan
# AppRun.wrapped (AppRun kita). Pembungkus itu berhenti diam-diam bila satu perintah di hook gagal, dan memuat hook
# sebelum AppRun kita sempat menyimpan GDK_BACKEND/GTK_THEME milik pengguna. AppRun kita memuat hook sendiri.
install -m755 "$root/packaging/appimage/AppRun" "$appdir/AppRun"
rm -f "$appdir/AppRun.wrapped"

# Jaring pengaman: pustaka K4 tidak boleh ikut walau linuxdeploy berubah perilaku.
for e in "${excludes[@]}"; do find "$appdir" -name "$e" -delete; done

# --- Baseline glibc dan versi --------------------------------------------------------------------------------------
glibc=$(find "$appdir" -type f -exec file {} + | awk -F: '/ELF/ {print $1}' |
  xargs objdump -T 2>/dev/null | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/GLIBC_//' | sort -Vu | tail -n1)
[ -n "$glibc" ] || die "baseline glibc tidak dapat dihitung"
build_id="$version-$commit-$codecs"
printf 'version=%s\nid=%s\nglibc=%s\ncodecs=%s\n' "$version" "$build_id" "$glibc" "$codecs" >"$appdir/.recco-build"
# linuxdeploy menamai berkas dengan soname (libgtk-4.so.1), jadi versi dibaca dari pkg-config mesin build, sumber
# pustaka yang sama.
gtk_v=$(pkg-config --modversion gtk4 2>/dev/null || echo tidak-diketahui)
adw_v=$(pkg-config --modversion libadwaita-1 2>/dev/null || echo tidak-diketahui)
gst_v=$(pkg-config --modversion gstreamer-1.0 2>/dev/null || echo tidak-diketahui)
build_os=$(. /etc/os-release 2>/dev/null && echo "${PRETTY_NAME:-tidak-diketahui}")

# --- Pemeriksaan isi sebelum dikemas ---------------------------------------------------------------------------------
if [ "$codecs" = slim ]; then
  forbidden=$(find "$appdir" \( -name 'libx264*' -o -name 'libx265*' -o -name 'libavcodec*' -o -name 'libavformat*' \
    -o -name 'libfdk*' -o -name 'libgstx264*' -o -name 'libgstlibav*' -o -name 'libgstfdkaac*' \) -print)
  [ -z "$forbidden" ] || die "varian slim memuat komponen yang tidak boleh dibundel:
$forbidden"
fi

# --- AppImage --------------------------------------------------------------------------------------------------------
mkdir -p "$out"
rm -f "$out/$name" "$out/$name.zsync" "$out/$name.sha256"
ait_args=(--no-appstream)
[ "$codecs" = slim ] && ait_args+=(-u "$update_info")
[ -n "${APPIMAGE_RUNTIME_FILE-}" ] && ait_args+=(--runtime-file "$APPIMAGE_RUNTIME_FILE")
(cd "$out" && ARCH=x86_64 VERSION="$version" "$ait_root/AppRun" "${ait_args[@]}" "$appdir" "$name") \
  >"$work/appimagetool.log" 2>&1 || { tail -n 40 "$work/appimagetool.log" >&2; die "appimagetool gagal"; }
[ -x "$out/$name" ] || die "AppImage tidak terbentuk"
if [ "$codecs" = slim ]; then
  [ -s "$out/$name.zsync" ] || die "berkas .zsync tidak terbentuk (zsyncmake?)"
fi

# --- Checksum dan build-info --------------------------------------------------------------------------------------
(cd "$out" && sha256sum "$name" >"$name.sha256")
sums=$out/SHA256SUMS
touch "$sums"
grep -v "  Recco-.*\.AppImage\(\.zsync\)\?$" "$sums" >"$work/sums" || true
(cd "$out" && sha256sum "$name" && { [ ! -f "$name.zsync" ] || sha256sum "$name.zsync"; }) >>"$work/sums"
cp "$work/sums" "$sums"
tool_sums=$(cd "$tools" && sha256sum linuxdeploy-x86_64.AppImage appimagetool-x86_64.AppImage \
  linuxdeploy-plugin-gtk.sh linuxdeploy-plugin-gstreamer.sh | sed 's/^/  /')
{
  echo
  echo "[AppImage $name]"
  echo "recco $version, x86_64"
  echo "commit: $commit$dirty"
  echo "dibangun: $(date -u +%Y-%m-%dT%H:%M:%SZ) di $build_os"
  echo "rustc: $(rustc --version 2>/dev/null || echo tidak-diketahui)"
  echo "varian codec: $codecs"
  if [ "$codecs" = full ]; then
    echo "PERINGATAN: varian full memuat x264 (GPL) dan FFmpeg/libav (dibangun GPL di Debian). Jangan dipublikasikan"
    echo "  sebelum keputusan lisensi dan paten (ADR-0004 K2, docs/codec-licensing-matrix.md L-1)."
  fi
  echo "baseline glibc: $glibc (AppImage menolak berjalan di glibc yang lebih lama)"
  echo "GTK $gtk_v, libadwaita $adw_v, GStreamer $gst_v (dibundel)"
  echo "plugin GStreamer: ${bundled[*]}"
  [ ${#skipped[@]} -eq 0 ] || echo "plugin opsional tidak ada di mesin build: ${skipped[*]}"
  echo "dari host (tidak dibundel): ${excludes[*]}"
  [ "$codecs" = slim ] && echo "informasi pembaruan: $update_info"
  echo "alat:"
  echo "$tool_sums"
} >>"$out/build-info.txt"

echo "AppImage: $out/$name"
echo "baseline glibc: $glibc; varian: $codecs; plugin: ${#bundled[@]}"
