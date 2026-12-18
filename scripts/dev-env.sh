# source scripts/dev-env.sh : aktifkan sysroot lokal (hanya bila RECCO_SYSROOT/.dev-sysroot ada)
_R=$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")/.." && pwd); _S=${RECCO_SYSROOT:-$_R/.dev-sysroot}/root
if [ -d "$_S" ]; then
  export PKG_CONFIG_PATH="$_S/usr/lib/x86_64-linux-gnu/pkgconfig:$_S/usr/share/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
  export LIBRARY_PATH="$_S/usr/lib/x86_64-linux-gnu${LIBRARY_PATH:+:$LIBRARY_PATH}"
  export LD_LIBRARY_PATH="$_S/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
  export C_INCLUDE_PATH="$_S/usr/include${C_INCLUDE_PATH:+:$C_INCLUDE_PATH}"
  export XDG_DATA_DIRS="$_S/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
fi
unset _R _S
