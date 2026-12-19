#!/usr/bin/env bash
# Fallback TANPA ROOT untuk membangun Recco di Ubuntu 26.10 bila paket -dev tidak dapat dipasang dengan sudo.
# Pilihan utama (disarankan):  sudo apt install libgtk-4-dev libadwaita-1-dev libgstreamer1.0-dev \
#     libgstreamer-plugins-base1.0-dev libpipewire-0.3-dev libclang-dev pkg-config build-essential
# Skrip ini mengunduh paket -dev yang belum terpasang (apt-get download, tanpa root), mengekstrak ke
# $RECCO_SYSROOT (default: <repo>/.dev-sysroot, di-ignore git), memperbaiki symlink .so dan path pada .pc.
# Pemakaian:  scripts/dev-sysroot.sh   lalu   source scripts/dev-env.sh
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
SYS=${RECCO_SYSROOT:-$ROOT/.dev-sysroot}
PKGS=(libgtk-4-dev libadwaita-1-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev libpipewire-0.3-dev)
mkdir -p "$SYS/debs" "$SYS/root"
mapfile -t TODO < <(apt-get install -s "${PKGS[@]}" 2>/dev/null | awk '/^Inst/{print $2}')
echo "paket yang diunduh: ${#TODO[@]}"
cd "$SYS/debs"
for p in "${TODO[@]}"; do ls "${p}"_*.deb >/dev/null 2>&1 || apt-get download "$p" >/dev/null; done
for d in *.deb; do dpkg -x "$d" "$SYS/root"; done
LIB="$SYS/root/usr/lib/x86_64-linux-gnu"
# symlink .so yang menunjuk ke pustaka runtime yang terpasang di sistem (target tidak ikut diekstrak)
find "$SYS/root/usr" -xtype l | while read -r l; do
  base=$(basename "$(readlink "$l")")
  for dir in /usr/lib/x86_64-linux-gnu /lib/x86_64-linux-gnu /usr/lib; do
    if [ -e "$dir/$base" ]; then ln -sf "$dir/$base" "$l"; break; fi
  done
done
left=$(find "$SYS/root/usr" -xtype l | wc -l); echo "symlink rusak tersisa: $left"
# path pada .pc: prefix=/usr -> prefix=$SYS/root/usr (hanya definisi variabel)
find "$SYS/root/usr" -name '*.pc' -print0 | xargs -0 sed -i -E "s#^((prefix|exec_prefix|libdir|includedir|datarootdir|datadir|sharedlibdir|pkgdatadir|pluginsdir|girdir|typelibdir|toolsdir|plugindir)\s*=\s*)/usr#\1$SYS/root/usr#"
# Header bawaan clang untuk bindgen (crate pipewire): libclang.so biasanya sudah terpasang, headernya tidak.
if ! ls -d /usr/lib/llvm-*/lib/clang/*/include >/dev/null 2>&1 && ! ls -d "$SYS"/clang/usr/lib/llvm-*/lib/clang/*/include >/dev/null 2>&1; then
  so=$(ls /usr/lib/x86_64-linux-gnu/libclang-[0-9]*.so.1 2>/dev/null | head -1 || true)
  ver=$(basename "${so:-}" | sed -n 's/^libclang-\([0-9]*\)\.so\.1$/\1/p')
  if [ -n "$ver" ]; then
    (cd "$SYS/debs" && { ls libclang-common-"$ver"-dev_*.deb >/dev/null 2>&1 || apt-get download "libclang-common-$ver-dev" >/dev/null; })
    mkdir -p "$SYS/clang" && dpkg -x "$SYS"/debs/libclang-common-"$ver"-dev_*.deb "$SYS/clang"
    echo "header clang $ver: $SYS/clang"
  else
    echo "libclang tidak ditemukan: pasang libclang-dev (sudo apt install libclang-dev)" >&2
  fi
fi
echo "selesai: $SYS/root  (muat dengan: source scripts/dev-env.sh)"
