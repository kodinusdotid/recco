#!/usr/bin/env bash
# Uji sistem pintasan di luar jendela (ADR-0005): Recco berjalan, aplikasi lain difokuskan, F12 disuntik di tingkat
# perangkat (uinput lewat ydotool), lalu log Recco harus mencatat aktivasi dalam 2 detik.
# Butuh sesi GNOME 48+ Wayland nyata, ydotool + ydotoold yang berjalan (akses /dev/uinput), dan persetujuan dialog
# sistem pada percobaan pertama. Konfigurasi/state diisolasi di direktori sementara.
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd); BIN=${RECCO_BIN:-$ROOT/target/debug/recco}
FOCUS_APP=${RECCO_FOCUS_APP:-gnome-text-editor}
T=$(mktemp -d); export XDG_CONFIG_HOME=$T/cfg XDG_STATE_HOME=$T/state
LOG=$XDG_STATE_HOME/recco/recco.log
PASS=0; FAIL=0
ok()  { echo "PASS  $1"; PASS=$((PASS+1)); }
bad() { echo "FAIL  $1"; FAIL=$((FAIL+1)); }
need() { command -v "$1" >/dev/null 2>&1 || { echo "BERHENTI: $1 tidak ditemukan. $2"; exit 2; }; }
wait_log() { local pat=$1 max=$2; for _ in $(seq 1 $((max*10))); do grep -q "$pat" "$LOG" 2>/dev/null && return 0; sleep 0.1; done; return 1; }

echo "# uji sistem pintasan  $(date -Is)  bin=$BIN"
echo "# sesi: ${XDG_SESSION_TYPE:-?} / ${XDG_CURRENT_DESKTOP:-?}"
[ "${XDG_SESSION_TYPE:-}" = wayland ] || { echo "BERHENTI: butuh sesi Wayland"; exit 2; }
need ydotool "Pasang paket ydotool dan jalankan ydotoold (butuh akses tulis ke /dev/uinput)."
need "$FOCUS_APP" "Atur RECCO_FOCUS_APP ke aplikasi lain yang terpasang."
ydotool key 0:0 >/dev/null 2>&1 || { echo "BERHENTI: ydotoold tidak dapat dihubungi (jalankan ydotoold, periksa YDOTOOL_SOCKET)."; exit 2; }
pgrep -x recco >/dev/null && { echo "BERHENTI: ada proses recco lain yang berjalan"; exit 3; }
[ -x "$BIN" ] || { echo "BERHENTI: $BIN tidak ada; jalankan cargo build"; exit 2; }

mkdir -p "$XDG_CONFIG_HOME/recco"
cat > "$XDG_CONFIG_HOME/recco/config.toml" <<CFG
schema_version = 4
[recording]
global_shortcuts = "on"
global_shortcuts_onboarding = "accepted"
CFG

echo "== A. sesi sistem"
"$BIN" 2>"$T/stderr.txt" & P=$!
echo "INFO  setujui dialog sistem bila muncul (batas 60 s)"
if wait_log 'pintasan di luar jendela terpasang' 60; then ok "pintasan terpasang di sistem"; else bad "pintasan tidak terpasang (lihat $LOG)"; fi
grep -o 'pintasan di luar jendela terpasang.*' "$LOG" | tail -1 | sed 's/^/INFO  /'

echo "== B. aplikasi lain fokus, F12 disuntik"
"$FOCUS_APP" >/dev/null 2>&1 & F=$!
sleep 3
before=$(grep -c 'pintasan di luar jendela ditekan' "$LOG" 2>/dev/null || true)
ydotool key 88:1 88:0   # KEY_F12
ok_press=1
for _ in $(seq 1 20); do
    now=$(grep -c 'pintasan di luar jendela ditekan' "$LOG" 2>/dev/null || true)
    [ "${now:-0}" -gt "${before:-0}" ] && { ok_press=0; break; }
    sleep 0.1
done
if [ $ok_press = 0 ]; then ok "F12 diterima Recco dalam 2 s saat aplikasi lain fokus"; else bad "F12 tidak tercatat dalam 2 s"; fi
if grep -q 'id=toggle-record\|id="toggle-record"' "$LOG"; then ok "aktivasi untuk toggle-record"; else bad "ID aksi bukan toggle-record"; fi
sleep 1
grep -E 'status rekaman|state=' "$LOG" | tail -3 | sed 's/^/INFO  /'
echo "INFO  pemilih sumber sistem mungkin terbuka; batalkan secara manual"

echo "== C. selesai"
kill "$F" 2>/dev/null
kill -TERM "$P" 2>/dev/null; wait "$P" 2>/dev/null
echo "# hasil: $PASS lulus, $FAIL gagal  (log: $LOG)"
[ $FAIL = 0 ]
