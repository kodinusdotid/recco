#!/usr/bin/env bash
# Paket Debian Recco dari binary rilis, lalu checksum, build-info.txt, dan pemeriksaan paket.
# Pemakaian: scripts/package-deb.sh <binary rilis> <folder keluaran>   (biasanya lewat `make build:release`)
#
# Versi dan pemelihara dibaca dari metadata Cargo (satu sumber). Depends pustaka bersama dihitung dpkg-shlibdeps dari
# binary itu sendiri; yang tidak terlihat oleh linker (plugin GStreamer, portal) didaftarkan di bawah beserta alasannya.
set -euo pipefail
umask 022

die() { echo "package-deb: $*" >&2; exit 1; }

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
bin=${1:?binary rilis belum diberikan}
out=${2:?folder keluaran belum diberikan}
[ -x "$bin" ] || die "binary tidak ditemukan: $bin"
for tool in cargo python3 dpkg dpkg-deb dpkg-shlibdeps strip sha256sum file; do
  command -v "$tool" >/dev/null || die "alat '$tool' tidak ada (Ubuntu: build-essential dpkg-dev file python3)"
done

# --- Metadata dari Cargo -------------------------------------------------------------------------------------------
meta=$(cd "$root" && cargo metadata --no-deps --format-version 1 --locked)
read -r version homepage author < <(printf '%s' "$meta" | python3 -c '
import json, sys
pkg = next(p for p in json.load(sys.stdin)["packages"] if p["name"] == "recco-linux")
print(pkg["version"], pkg["repository"] or "-", (pkg["authors"] or [""])[0])')
[ -n "$version" ] || die "versi recco-linux tidak terbaca dari Cargo"
[[ "$homepage" == https://* ]] || die "repository di Cargo.toml kosong atau bukan https: $homepage"
deb_version=${version//-/\~}   # 1.0.0-beta.1 -> 1.0.0~beta.1, agar urut sebelum 1.0.0 di dpkg
arch=$(dpkg --print-architecture)
[ "$arch" = amd64 ] || die "target rilis awal hanya amd64, mesin ini $arch"
# Debian meminta "Nama <email>". Cargo.toml hanya memuat nama organisasi; isi DEB_MAINTAINER untuk menambahkan alamat.
maintainer=${DEB_MAINTAINER:-$author}
[ -n "$maintainer" ] || die "pemelihara kosong: isi authors di Cargo.toml atau DEB_MAINTAINER"

# --- Kebutuhan runtime yang tidak terlihat oleh dpkg-shlibdeps ---------------------------------------------------------
# Wajib: tanpa ini tidak ada rekaman sama sekali.
#   gstreamer1.0-pipewire      pipewiresrc: gambar layar dan audio dari PipeWire
#   gstreamer1.0-plugins-base  videoconvert, videoscale, audioconvert, appsrc/appsink, opusenc, vorbisenc
#   gstreamer1.0-plugins-good  mp4mux/qtmux, matroskamux/webmmux, vp8enc/vp9enc
#   xdg-desktop-portal + backend ScreenCast/Screenshot/GlobalShortcuts (GNOME; backend lain yang menyediakan
#                              xdg-desktop-portal-backend juga diterima)
#   pipewire                   layanan sesi tempat portal membagikan layar dan audio
#   gstreamer1.0-plugins-ugly  x264enc (H.264) untuk MP4 dan MOV
#   gstreamer1.0-libav         avenc_aac (AAC) untuk MP4 dan MOV
# Encoder MP4/MOV wajib sejak 0.3.3 (sebelumnya Recommends): tanpa keduanya Recco hanya menawarkan WebM/MKV, dan
# pemasangan dengan --no-install-recommends membuat MP4 hilang tanpa penjelasan.
runtime_depends="gstreamer1.0-pipewire, gstreamer1.0-plugins-base, gstreamer1.0-plugins-good, gstreamer1.0-plugins-ugly, gstreamer1.0-libav, xdg-desktop-portal, xdg-desktop-portal-gnome | xdg-desktop-portal-backend, pipewire"
# Encoder perangkat keras (VA-API, NVENC) ada di plugins-bad dan driver VA-API milik GPU. Recommends, bukan Suggests:
# tanpanya rekaman jatuh ke CPU dan frame hilang di 1080p60. openh264 dan x265 ikut dari plugins-bad.
recommends="gstreamer1.0-plugins-bad, va-driver-all | va-driver, fonts-jetbrains-mono"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
stage=$work/debian/recco   # tata letak debhelper, tempat dpkg-shlibdeps mengharapkan binary

# --- Isi paket -----------------------------------------------------------------------------------------------------
install -Dm755 "$bin" "$stage/usr/bin/recco"
strip --strip-unneeded "$stage/usr/bin/recco"
install -Dm644 "$root/data/linux/id.kodinus.recco.desktop" "$stage/usr/share/applications/id.kodinus.recco.desktop"
install -Dm644 "$root/data/linux/icons/hicolor/scalable/apps/id.kodinus.recco.svg" \
  "$stage/usr/share/icons/hicolor/scalable/apps/id.kodinus.recco.svg"
install -Dm644 "$root/data/linux/deb/copyright" "$stage/usr/share/doc/recco/copyright"

# --- Depends dari pustaka yang benar-benar ditautkan ----------------------------------------------------------------
# Tanpa LD_LIBRARY_PATH dari scripts/dev-env.sh: pustaka harus ditemukan di sistem, milik paket yang terpasang, agar
# yang dideklarasikan adalah nama paket Debian, bukan berkas di .dev-sysroot.
mkdir -p "$work/debian"
printf 'Source: recco\n\nPackage: recco\nArchitecture: any\n' >"$work/debian/control"
if ! shlibs=$(cd "$work" && env -u LD_LIBRARY_PATH dpkg-shlibdeps -O -e debian/recco/usr/bin/recco 2>"$work/shlibdeps.log"); then
  cat "$work/shlibdeps.log" >&2
  die "dpkg-shlibdeps gagal: pasang paket runtime GTK/libadwaita/GStreamer/PipeWire di mesin build"
fi
if [ -s "$work/shlibdeps.log" ]; then sed 's/^/  /' "$work/shlibdeps.log" >&2; fi
lib_depends=${shlibs#shlibs:Depends=}
[ -n "$lib_depends" ] || die "dpkg-shlibdeps tidak menemukan satu pun pustaka"

installed_kb=$(du -sk --apparent-size "$stage/usr" | cut -f1)
mkdir -p "$stage/DEBIAN"
# prerm menutup Recco yang masih berjalan saat paket dihapus; postrm purge menghapus pengaturan, log, dan cache tiap
# pengguna. Menu dan cache ikon diperbarui oleh trigger desktop-file-utils dan hicolor-icon-theme, tanpa skrip.
for script in prerm postrm; do
  install -m755 "$root/data/linux/deb/$script" "$stage/DEBIAN/$script"
done
cat >"$stage/DEBIAN/control" <<EOF
Package: recco
Version: $deb_version
Architecture: $arch
Maintainer: $maintainer
Installed-Size: $installed_kb
Depends: $lib_depends, $runtime_depends
Recommends: $recommends
Section: video
Priority: optional
Homepage: $homepage
Description: Recco desktop screen recorder
 Records the whole screen, a window, a region, or a fixed-size area that
 follows the mouse, with system audio and microphone. Uses the desktop
 screen-sharing portal and PipeWire, so it works on GNOME Wayland.
 .
 Records MP4 and MOV (H.264 + AAC), WebM and MKV (VP8/VP9 + Opus).
EOF

# --- Keluaran ------------------------------------------------------------------------------------------------------
deb=recco_${deb_version}_${arch}.deb
rm -rf "$out"
mkdir -p "$out"
dpkg-deb --root-owner-group -Zxz --build "$stage" "$out/$deb" >/dev/null
install -m755 "$stage/usr/bin/recco" "$out/recco"
(cd "$out" && sha256sum "$deb" >"$deb.sha256" && sha256sum "$deb" recco >SHA256SUMS)
commit=$(git -C "$root" rev-parse --short=12 HEAD 2>/dev/null || echo tidak-diketahui)
git -C "$root" diff --quiet HEAD 2>/dev/null || commit="$commit (dengan perubahan belum di-commit)"
cat >"$out/build-info.txt" <<EOF
recco $version (paket $deb_version, $arch)
commit: $commit
dibangun: $(date -u +%Y-%m-%dT%H:%M:%SZ)
rustc: $(rustc --version 2>/dev/null || echo tidak-diketahui)
profil cargo: release
binary: $(file -b "$out/recco")
Depends: $lib_depends, $runtime_depends
Recommends: $recommends
EOF

# --- Pemeriksaan ---------------------------------------------------------------------------------------------------
fail() { echo "pemeriksaan paket gagal: $*" >&2; exit 1; }
file -b "$out/recco" | grep -q 'ELF 64-bit LSB pie executable, x86-64' || fail "binary bukan ELF x86-64: $(file -b "$out/recco")"
dpkg-deb --info "$out/$deb" >/dev/null || fail "dpkg-deb tidak dapat membaca paket"
for field in Package Version Architecture Maintainer Depends Section Priority Description; do
  [ -n "$(dpkg-deb --field "$out/$deb" "$field")" ] || fail "field $field kosong"
done
[ "$(dpkg-deb --field "$out/$deb" Version)" = "$deb_version" ] || fail "versi paket tidak sama dengan Cargo"
expected="./usr/bin/recco
./usr/share/applications/id.kodinus.recco.desktop
./usr/share/doc/recco/copyright
./usr/share/icons/hicolor/scalable/apps/id.kodinus.recco.svg"
actual=$(dpkg-deb --contents "$out/$deb" | awk '$1 !~ /^d/ {print $NF}' | sort)
[ "$actual" = "$expected" ] || fail "isi paket tidak terduga:
$actual"
dpkg-deb --contents "$out/$deb" | awk '{print $2}' | grep -qv '^root/root$' && fail "berkas paket bukan milik root"
ctrl=$work/ctrl
dpkg-deb --control "$out/$deb" "$ctrl"
for script in prerm postrm; do
  [ -x "$ctrl/$script" ] || fail "skrip $script tidak ada atau tidak dapat dijalankan"
  sh -n "$ctrl/$script" || fail "skrip $script tidak sah"
  if command -v shellcheck >/dev/null; then shellcheck -s sh "$ctrl/$script" || fail "shellcheck $script"; fi
done
if command -v desktop-file-validate >/dev/null; then
  desktop-file-validate "$stage/usr/share/applications/id.kodinus.recco.desktop" || fail "berkas .desktop tidak sah"
fi
(cd "$out" && sha256sum --quiet -c SHA256SUMS) || fail "checksum tidak cocok"

echo "paket: $out/$deb"
echo "Depends: $(dpkg-deb --field "$out/$deb" Depends)"
