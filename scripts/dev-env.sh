# source scripts/dev-env.sh : aktifkan sysroot lokal (hanya bila RECCO_SYSROOT/.dev-sysroot ada)
_R=$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")/.." && pwd); _S=${RECCO_SYSROOT:-$_R/.dev-sysroot}/root
# Taruh satu jalur di depan VAR, sekali saja: salinan lama dibuang dulu. Dimuat berulang kali (terminal, editor, make)
# hasilnya sama, jadi build script yang memantau variabel ini (pkg-config, bindgen) tidak dijalankan ulang tanpa sebab.
_recco_prepend() { # VAR jalur [nilai bawaan bila VAR kosong]
  eval "_v=\${$1-}"
  [ -n "$_v" ] || _v=${3-}
  _v=$(printf '%s' "$_v" | tr ':' '\n' | { grep -vxF -- "$2" || true; } | paste -sd: -)
  export "$1=$2${_v:+:$_v}"
}
if [ -d "$_S" ]; then
  _recco_prepend PKG_CONFIG_PATH "$_S/usr/share/pkgconfig"
  _recco_prepend PKG_CONFIG_PATH "$_S/usr/lib/x86_64-linux-gnu/pkgconfig"
  _recco_prepend LIBRARY_PATH "$_S/usr/lib/x86_64-linux-gnu"
  _recco_prepend LD_LIBRARY_PATH "$_S/usr/lib/x86_64-linux-gnu"
  _recco_prepend C_INCLUDE_PATH "$_S/usr/include"
  _recco_prepend XDG_DATA_DIRS "$_S/usr/share" /usr/local/share:/usr/share
fi
unset -f _recco_prepend
unset _v
# Header bawaan clang cadangan untuk bindgen (crate pipewire), hanya bila sistem belum punya header bawaan untuk LLVM
# yang sama (libclang-common-N-dev, ikut libclang-dev). Bila keduanya dipakai, salinan cadangan ada di depan
# direktori resource libclang sendiri: `#include_next <stdint.h>` lalu mengenai stdint.h clang kedua yang sudah
# terlindungi guard, stdint.h glibc tidak pernah dibaca, dan bindgen gagal dengan `unknown type name 'intmax_t'`.
_C=$(ls -d "${RECCO_SYSROOT:-$_R/.dev-sysroot}"/clang/usr/lib/llvm-*/lib/clang/*/include 2>/dev/null | head -1)
_L=${_C#*/clang/usr/}   # lib/llvm-N/lib/clang/N/include, jalur yang sama dengan milik libclang-common-N-dev
# Buang -I cadangan yang diwarisi dari `source` sebelumnya (mis. versi skrip lama di terminal yang sama), agar
# skrip ini aman dimuat berulang kali dan keputusan di bawah selalu berlaku.
if [ -n "$_C" ] && [ -n "${BINDGEN_EXTRA_CLANG_ARGS-}" ]; then
  _B=${BINDGEN_EXTRA_CLANG_ARGS//"-I$_C"/}
  _B=$(printf '%s' "$_B" | tr -s ' ' | sed 's/^ //; s/ $//')
  if [ -n "$_B" ]; then export BINDGEN_EXTRA_CLANG_ARGS="$_B"; else unset BINDGEN_EXTRA_CLANG_ARGS; fi
fi
if [ -n "$_C" ] && [ ! -d "/usr/$_L" ]; then
  export BINDGEN_EXTRA_CLANG_ARGS="-I$_C${BINDGEN_EXTRA_CLANG_ARGS:+ $BINDGEN_EXTRA_CLANG_ARGS}"
fi
unset _R _S _C _L _B
