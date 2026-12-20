#!/usr/bin/env bash
# Uji AppImage Recco tanpa layar. Dipakai `make build:appimage`, `make test-appimage`, dan job CI appimage.
# Pemakaian: scripts/test-appimage.sh [--containers] <Recco-*.AppImage>
#
# Pemeriksaan:
#   1. ldd: tidak ada pustaka "not found" selain yang sengaja diambil dari host (ADR-0004 K4).
#   2. Varian slim: tidak ada x264, x265, libav/FFmpeg, atau fdk-aac di dalam bundel.
#   3. Metadata: berkas .desktop dan AppStream di dalam bundel sah (bila alat validasinya ada).
#   4. Uji asap: RECCO_MEDIA_PROBE=1 lewat runtime AppImage (mode ekstrak-dan-jalankan, tanpa FUSE) memuat vp9enc,
#      opusenc, matroskamux (container mkv), webmmux (container webm), dan versi GStreamer bundel, bukan milik host.
#   5. --containers: uji asap yang sama di kontainer distro (docker atau podman). Distro dengan glibc di bawah
#      baseline harus menolak dengan pesan glibc yang jelas.
set -euo pipefail

containers=0
if [ "${1-}" = --containers ]; then containers=1; shift; fi
img=${1:?berkas AppImage belum diberikan}
[ -f "$img" ] || { echo "test-appimage: tidak ada: $img" >&2; exit 1; }
img=$(readlink -f "$img")
chmod +x "$img"

failures=0
pass() { echo "  lulus: $*"; }
fail() { echo "  GAGAL: $*" >&2; failures=$((failures + 1)); }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
(cd "$work" && "$img" --appimage-extract >/dev/null) || { echo "test-appimage: tidak dapat diekstrak" >&2; exit 1; }
root=$work/squashfs-root
build() { sed -n "s/^$1=//p" "$root/.recco-build"; }
codecs=$(build codecs)
glibc=$(build glibc)
[ -n "$codecs" ] && [ -n "$glibc" ] || { echo "test-appimage: .recco-build tidak lengkap" >&2; exit 1; }
echo "AppImage: $(basename "$img") (varian $codecs, baseline glibc $glibc)"

# Pustaka yang boleh "not found" di ldd: disediakan host (K4) dan tidak dibundel.
host_libs='^(libpipewire-0\.3|libspa-|libwayland-|libGL\.|libGLX|libGLdispatch|libOpenGL|libEGL|libGLES|libdrm|libgbm|libva\.|libva-|libvulkan)'

# --- 1. ldd ----------------------------------------------------------------------------------------------------------
echo "[1] ldd"
missing=$(find "$root/usr" -type f \( -name '*.so*' -o -path '*/bin/*' -o -name gst-plugin-scanner \) -print0 |
  xargs -0 file | awk -F: '/ELF/ {print $1}' |
  while read -r f; do env -u LD_LIBRARY_PATH ldd "$f" 2>/dev/null | awk -v f="${f#"$root"/}" '/not found/ {print $1 "\t" f}'; done |
  sort -u)
unexpected=$(printf '%s\n' "$missing" | awk -F'\t' 'NF' | grep -Ev "$host_libs" || true)
if [ -z "$unexpected" ]; then
  pass "semua pustaka ditemukan (dari host: $(printf '%s\n' "$missing" | awk -F'\t' 'NF {print $1}' | sort -u | paste -sd' ' -))"
else
  fail "pustaka tidak ditemukan:
$unexpected"
fi

# --- 2. Isi varian slim ------------------------------------------------------------------------------------------------
echo "[2] isi bundel"
forbidden=$(find "$root" \( -iname 'libx264*' -o -iname 'libx265*' -o -iname 'libavcodec*' -o -iname 'libavformat*' \
  -o -iname 'libavutil*' -o -iname 'libswresample*' -o -iname 'libfdk*' -o -name 'libgstx264*' -o -name 'libgstx265*' \
  -o -name 'libgstlibav*' -o -name 'libgstfdkaac*' \) -printf '%P\n')
if [ "$codecs" = slim ]; then
  if [ -z "$forbidden" ]; then pass "tanpa x264/x265/libav/fdk-aac"; else fail "varian slim memuat:
$forbidden"; fi
else
  echo "  varian $codecs memuat (sengaja): $(printf '%s' "$forbidden" | paste -sd' ' -)"
fi
for lib in libpipewire-0.3 libwayland-client libEGL libGL libdrm libgbm libva; do
  if find "$root" -name "$lib.so*" | grep -q .; then fail "$lib dibundel (harus dari host, K4)"; fi
done
pass "pustaka host (K4) tidak dibundel"

# --- 3. Metadata -------------------------------------------------------------------------------------------------------
echo "[3] metadata"
desktop=$(find "$root/usr/share/applications" -name 'id.kodinus.recco.desktop' | head -n1)
[ -n "$desktop" ] || fail "berkas .desktop tidak ada"
for kv in Exec=recco Icon=id.kodinus.recco StartupWMClass=id.kodinus.recco; do
  if grep -qx "$kv" "$desktop" 2>/dev/null; then pass "$kv"; else fail ".desktop tanpa $kv"; fi
done
if command -v desktop-file-validate >/dev/null; then
  if desktop-file-validate "$desktop"; then pass "desktop-file-validate"; else fail "desktop-file-validate"; fi
fi
if command -v appstreamcli >/dev/null; then
  if appstreamcli validate --no-net "$root/usr/share/metainfo/id.kodinus.recco.metainfo.xml" >/dev/null; then
    pass "appstreamcli validate"
  else
    fail "appstreamcli validate"
  fi
fi

# --- 4. Uji asap -------------------------------------------------------------------------------------------------------
# Versi GStreamer bundel = versi libgstreamer di dalam bundel, dibandingkan dengan baris runtime dari probe.
bundled_gst=$(sed -n 's/^GTK .*GStreamer \([0-9.]*\) (dibundel)$/\1/p' "$(dirname "$img")/build-info.txt" 2>/dev/null | tail -n1)
check_probe() { # check_probe <label> <berkas keluaran>
  local ok=1
  for want in $'venc\tvp9enc' $'aenc\topusenc' $'container\tmkv' $'container\twebm' 'end'; do
    grep -q "^$want" "$2" || { fail "$1: keluaran probe tanpa '${want//$'\t'/ }'"; ok=0; }
  done
  if [ "$codecs" = slim ] && grep -Eq $'^(venc\tx26[45]enc|aenc\t(avenc_aac|fdkaacenc))' "$2"; then
    fail "$1: varian slim memakai encoder host (plugin host tercampur)"
    ok=0
  fi
  if [ -n "$bundled_gst" ] && ! grep -qx $'runtime\tGStreamer '"$bundled_gst" "$2"; then
    fail "$1: GStreamer yang termuat bukan $bundled_gst bundel: $(head -n1 "$2")"
    ok=0
  fi
  [ "$ok" = 0 ] || pass "$1: vp9enc, opusenc, matroskamux, webmmux${bundled_gst:+, GStreamer $bundled_gst bundel}"
}
echo "[4] uji asap"
# Folder cache terpisah: registri plugin tidak memakai sisa uji sebelumnya.
export XDG_CACHE_HOME=$work/cache
if RECCO_MEDIA_PROBE=1 APPIMAGE_EXTRACT_AND_RUN=1 "$img" >"$work/probe.txt" 2>"$work/probe.err"; then
  check_probe "ekstrak-dan-jalankan (APPIMAGE_EXTRACT_AND_RUN=1)" "$work/probe.txt"
else
  fail "ekstrak-dan-jalankan gagal: $(tail -n5 "$work/probe.err")"
fi
if RECCO_MEDIA_PROBE=1 "$img" --appimage-extract-and-run >"$work/probe2.txt" 2>"$work/probe2.err"; then
  check_probe "--appimage-extract-and-run" "$work/probe2.txt"
else
  fail "--appimage-extract-and-run gagal: $(tail -n5 "$work/probe2.err")"
fi
if [ -e /dev/fuse ] && { command -v fusermount3 >/dev/null || command -v fusermount >/dev/null; }; then
  if RECCO_MEDIA_PROBE=1 "$img" >"$work/probe3.txt" 2>"$work/probe3.err"; then
    check_probe "FUSE" "$work/probe3.txt"
  else
    echo "  dilewati: mount FUSE tidak tersedia di sini ($(tail -n1 "$work/probe3.err"))"
  fi
fi

# --- 5. Kontainer ------------------------------------------------------------------------------------------------------
if [ "$containers" = 1 ]; then
  echo "[5] kontainer"
  engine=$(command -v podman || command -v docker || true)
  if [ -z "$engine" ]; then
    fail "--containers tanpa docker atau podman"
  else
    # <image> <ok|tolak> <perintah pemasangan pustaka host>. Nama paket pustaka host (K4) [belum diverifikasi di
    # semua distro; hasil CI menjadi buktinya].
    deb='apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq libpipewire-0.3-0t64 libwayland-client0 libwayland-cursor0 libwayland-egl1 libegl1 libgl1 libdrm2 libgbm1 >/dev/null'
    cases=(
      "ubuntu:26.10|ok|$deb"
      "debian:trixie|ok|$deb"
      "fedora:latest|ok|dnf -y -q install pipewire-libs libwayland-client libwayland-cursor libwayland-egl mesa-libEGL mesa-libGL libdrm mesa-libgbm >/dev/null"
      "archlinux:latest|ok|pacman -Sy --noconfirm --needed libpipewire wayland libglvnd libdrm mesa >/dev/null"
      "opensuse/tumbleweed|ok|zypper -n -q install libpipewire-0_3-0 libwayland-client0 libwayland-cursor0 libwayland-egl1 libEGL1 libGL1 libdrm2 libgbm1 >/dev/null"
      "ubuntu:24.04|tolak|true"
    )
    printf '  %-22s %-8s %s\n' IMAGE HARAPAN HASIL
    for c in "${cases[@]}"; do
      IFS='|' read -r image expect setup <<<"$c"
      out=$work/c-${image//[:\/]/_}.txt
      code=0
      "$engine" run --rm -v "$img:/recco.AppImage:ro" -e RECCO_MEDIA_PROBE=1 -e APPIMAGE_EXTRACT_AND_RUN=1 \
        -e XDG_CACHE_HOME=/tmp/cache "$image" sh -c "$setup && cd /tmp && /recco.AppImage" >"$out" 2>&1 || code=$?
      if [ "$expect" = ok ]; then
        if [ "$code" = 0 ]; then
          before=$failures
          check_probe "$image" "$out" >/dev/null
          if [ "$failures" = "$before" ]; then result=lulus; else result="GAGAL (keluaran probe)"; fi
        else
          failures=$((failures + 1))
          result="GAGAL (keluar $code): $(tail -n2 "$out" | tr '\n' ' ')"
        fi
      elif [ "$code" != 0 ] && grep -q 'membutuhkan glibc' "$out"; then
        result="ditolak dengan pesan glibc (sesuai harapan)"
      else
        failures=$((failures + 1))
        result="GAGAL: tidak ditolak dengan jelas (keluar $code): $(tail -n2 "$out" | tr '\n' ' ')"
      fi
      printf '  %-22s %-8s %s\n' "$image" "$expect" "$result"
    done
  fi
fi

if [ "$failures" -gt 0 ]; then
  echo "test-appimage: $failures pemeriksaan gagal" >&2
  exit 1
fi
echo "test-appimage: semua pemeriksaan lulus"
