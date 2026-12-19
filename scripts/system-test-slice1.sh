#!/usr/bin/env bash
# Uji sistem Slice 1 (docs/ARCHITECTURE.md §4.2): menjalankan binary nyata pada sesi GNOME Wayland yang aktif.
# Konfigurasi/state diisolasi di direktori sementara (tidak menyentuh ~/.config pengguna). Jendela Recco tampil sebentar.
# Prasyarat: cargo build; source scripts/dev-env.sh bila memakai sysroot lokal.
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd); BIN=${RECCO_BIN:-$ROOT/target/debug/recco}
T=$(mktemp -d); export XDG_CONFIG_HOME=$T/cfg XDG_STATE_HOME=$T/state
CFG=$XDG_CONFIG_HOME/recco/config.toml; LOG=$XDG_STATE_HOME/recco/recco.log
PASS=0; FAIL=0
ok()   { echo "PASS  $1"; PASS=$((PASS+1)); }
bad()  { echo "FAIL  $1"; FAIL=$((FAIL+1)); }
chk()  { if eval "$2"; then ok "$1"; else bad "$1  [$2]"; fi; }
has_owner() { gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus --method org.freedesktop.DBus.NameHasOwner id.kodinus.recco 2>/dev/null | grep -q true; }
wait_owner() { for _ in $(seq 1 100); do has_owner && return 0; sleep 0.1; done; return 1; }
wait_exit() { local pid=$1 max=$2; for _ in $(seq 1 $((max*10))); do kill -0 "$pid" 2>/dev/null || return 0; sleep 0.1; done; return 1; }
procs() { pgrep -x recco | wc -l; }
echo "# Slice 1 uji sistem  $(date -Is)  bin=$BIN"; echo "# sesi: ${XDG_SESSION_TYPE:-?} / ${XDG_CURRENT_DESKTOP:-?} / WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-?}"
[ "$(procs)" = 0 ] || { echo "ABORT: ada proses recco lain yang berjalan"; exit 3; }

echo "== A. peluncuran bersih (S1-AC2, AC5 sistem, AC7)"
"$BIN" 2> $T/stderr1.txt & P1=$!
chk "S1-AC2 nama D-Bus id.kodinus.recco dimiliki" "wait_owner"
sleep 1.5
chk "S1-AC2 log 'jendela utama ditampilkan' (status Siap, tombol rekam nonaktif)" "grep -q 'jendela utama ditampilkan.*state=\"Siap\".*record_enabled=false' $LOG"
chk "S1-AC5 config default dibuat" "test -s $CFG && grep -q 'schema_version = 3' $CFG"
chk "S1-AC7 log berkas ada dan stderr juga memuat log" "test -s $LOG && grep -q 'Recco dimulai' $T/stderr1.txt"
WIN=$(gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell/Introspect --method org.gnome.Shell.Introspect.GetWindows 2>&1 | head -c 300)
echo "INFO  daftar jendela compositor: ${WIN:0:160}"

echo "== B. instans kedua (S1-AC3)"
"$BIN" 2> $T/stderr2.txt & P2=$!; wait_exit $P2 5; R2=$?
wait $P2 2>/dev/null; RC2=$?
chk "S1-AC3 instans kedua keluar <= 5 s" "[ $R2 = 0 ]"
chk "S1-AC3 instans kedua kode 0" "[ $RC2 = 0 ]"
chk "S1-AC3 tepat satu proses recco tersisa" "[ \$(procs) = 1 ]"
chk "S1-AC3 instans pertama memfokuskan jendela" "grep -q 'jendela utama difokuskan' $LOG"

echo "== C. sumber daya idle 30 s (S1-AC10) dan jaringan (S1-AC11)"
echo "INFO  pemanasan 5 s (biaya startup tidak dihitung sebagai idle; AC-22 mengukur kondisi idle)"; sleep 5
hz=$(getconf CLK_TCK); t0=$(awk '{print $14+$15}' /proc/$P1/stat); s0=$(date +%s.%N); sleep 30
t1=$(awk '{print $14+$15}' /proc/$P1/stat); s1=$(date +%s.%N)
CPU=$(python3 -c "print(round(100*($t1-$t0)/$hz/($s1-$s0),3))"); RSS=$(awk '/VmRSS/{printf "%.1f",$2/1024}' /proc/$P1/status)
echo "INFO  CPU idle=${CPU}%  RSS=${RSS} MB"
chk "S1-AC10 CPU idle < 1%" "python3 -c 'import sys; sys.exit(0 if $CPU<1 else 1)'"
chk "S1-AC10 RSS < 150 MB" "python3 -c 'import sys; sys.exit(0 if $RSS<150 else 1)'"
INET=0; for fd in /proc/$P1/fd/*; do l=$(readlink "$fd" 2>/dev/null); case "$l" in socket:*) ino=${l//[^0-9]/}; for f in tcp tcp6 udp udp6 raw raw6; do grep -qw "$ino" /proc/$P1/net/$f 2>/dev/null && INET=$((INET+1)); done;; esac; done
chk "S1-AC11 tanpa soket INET (jumlah=$INET)" "[ $INET = 0 ]"

echo "== D. keluar lewat aksi D-Bus app.quit (S1-AC4)"
s=$(date +%s.%N); gdbus call --session --dest id.kodinus.recco --object-path /id/kodinus/recco --method org.gtk.Actions.Activate quit '[]' '{}' >/dev/null 2>&1
wait_exit $P1 3; RX=$?; e=$(date +%s.%N); wait $P1 2>/dev/null; RC1=$?
echo "INFO  waktu keluar: $(python3 -c "print(round($e-$s,2))") s"
chk "S1-AC4 app.quit menutup <= 3 s" "[ $RX = 0 ]"
chk "S1-AC4 kode keluar 0" "[ $RC1 = 0 ]"
chk "S1-AC4 tidak ada proses yatim" "[ \$(procs) = 0 ]"
chk "S1-AC4 log mencatat aksi quit dan berhenti" "grep -q 'aksi app.quit' $LOG && grep -q 'aplikasi berhenti' $LOG"

echo "== E. SIGTERM (S1-AC4)"
"$BIN" 2> $T/stderr3.txt & P3=$!; wait_owner; sleep 1; kill -TERM $P3
wait_exit $P3 3; RX=$?; wait $P3 2>/dev/null; RC3=$?
chk "S1-AC4 SIGTERM keluar anggun <= 3 s, kode 0 (rc=$RC3)" "[ $RX = 0 ] && [ $RC3 = 0 ]"
chk "S1-AC4 tidak ada proses yatim setelah SIGTERM" "[ \$(procs) = 0 ]"

echo "== F. config korup pada peluncuran nyata (S1-AC6)"
printf 'ini [bukan toml' > $CFG
"$BIN" 2> $T/stderr4.txt & P4=$!; wait_owner; sleep 1.5
chk "S1-AC6 aplikasi tetap berjalan dan tampil" "kill -0 $P4 && grep -q 'jendela utama ditampilkan' $T/stderr4.txt"
chk "S1-AC6 cadangan config.toml.corrupt-* berisi berkas asli" "grep -q 'ini \[bukan toml' $XDG_CONFIG_HOME/recco/config.toml.corrupt-*"
chk "S1-AC6 config default sah ditulis" "grep -q 'schema_version = 3' $CFG"
chk "S1-AC6 log memuat peringatan pemulihan" "grep -q 'konfigurasi tidak valid' $LOG"
kill -TERM $P4; wait_exit $P4 3; wait $P4 2>/dev/null

echo "== G. config skema lebih baru (S1-AC5)"
printf 'schema_version = 99\n' > $CFG
"$BIN" 2> $T/stderr5.txt & P5=$!; wait_owner; sleep 1.2
chk "S1-AC5 skema 99 dicadangkan (bukan ditimpa) dan aplikasi jalan" "kill -0 $P5 && grep -lq 'schema_version = 99' $XDG_CONFIG_HOME/recco/config.toml.corrupt-*"
kill -TERM $P5; wait_exit $P5 3; wait $P5 2>/dev/null

echo "== H. direktori state tidak dapat dibuat (S1-AC7 degradasi)"
BLOCK=$T/blocker; echo x > $BLOCK
RO_LOG=$(mktemp); XDG_STATE_HOME=$BLOCK/state "$BIN" 2> $RO_LOG & P6=$!; wait_owner; sleep 1
chk "S1-AC7 log berkas tidak dapat dibuat -> aplikasi tetap jalan" "kill -0 $P6"
chk "S1-AC7 peringatan 'log berkas dinonaktifkan' ke stderr" "grep -q 'log berkas dinonaktifkan' $RO_LOG"
kill -TERM $P6; wait_exit $P6 3; wait $P6 2>/dev/null

chk "akhir: tidak ada proses recco tersisa" "[ \$(procs) = 0 ]"
echo "== RINGKASAN: PASS=$PASS FAIL=$FAIL"; echo "# direktori sementara: $T"
[ $FAIL = 0 ]
