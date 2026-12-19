#!/usr/bin/env bash
# Eksperimen spike ADR-0003 (opsi A). Butuh pemilik di depan layar: setiap langkah membuka dialog berbagi layar
# GNOME, dan probe hanya membaca stream setelah pemilik memilih monitor. Tidak ada yang direkam ke berkas video;
# yang disimpan hanya log meta per buffer (posisi kursor, ukuran bitmap, ukuran chunk, timestamp).
#
# Pemakaian:  bash poc/s-cursor/run_experiments.sh
# Hasil:      docs/adr/evidence/S-cursor/{environment.txt,E*.jsonl,E*.log,summary.json}
set -euo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
out=$repo/docs/adr/evidence/S-cursor
mkdir -p "$out"
source "$repo/scripts/dev-env.sh"
clang_inc=$(ls -d "$repo"/.dev-sysroot/clang/usr/lib/llvm-*/lib/clang/*/include 2>/dev/null | head -1 || true)
[ -n "$clang_inc" ] && export BINDGEN_EXTRA_CLANG_ARGS="-I$clang_inc"
(cd "$repo/poc/s-cursor" && cargo build --release -q)
probe=$repo/poc/s-cursor/target/release/s-cursor-probe

{
  echo "tanggal: $(date -Is)"
  grep PRETTY_NAME /etc/os-release
  echo "sesi: $XDG_SESSION_TYPE / $XDG_CURRENT_DESKTOP"
  dpkg-query -W -f='${Package} ${Version}\n' gnome-shell libmutter-51-0 pipewire libpipewire-0.3-0t64 \
    xdg-desktop-portal xdg-desktop-portal-gnome gstreamer1.0-pipewire 2>/dev/null || true
  echo "crate: pipewire $(grep -A1 'name = "pipewire"' "$repo/poc/s-cursor/Cargo.lock" | sed -n 's/version = //p')"
  echo "ukuran kursor: $(gsettings get org.gnome.desktop.interface cursor-size), tema: $(gsettings get org.gnome.desktop.interface cursor-theme)"
  gdbus call --session --dest org.gnome.Mutter.DisplayConfig --object-path /org/gnome/Mutter/DisplayConfig \
    --method org.gnome.Mutter.DisplayConfig.GetCurrentState 2>/dev/null \
    | grep -oE "\(-?[0-9]+, -?[0-9]+, [0-9.]+, uint32 [0-9]+, (true|false)" | sed 's/^/monitor logis (x, y, skala, rotasi, utama): /' || true
} > "$out/environment.txt"
cat "$out/environment.txt"

step() { # nama detik mode petunjuk...
  local name=$1 secs=$2 mode=$3; shift 3
  echo
  echo "== $name (mode kursor: $mode, $secs s)"
  printf '   %s\n' "$@"
  read -r -p "   Tekan Enter untuk membuka dialog berbagi layar (pilih SATU monitor) ... " _
  set +e
  "$probe" --mode "$mode" --seconds "$secs" --out "$out/$name.jsonl" 2> >(tee "$out/$name.log" >&2)
  echo "   kode keluar: $?" | tee -a "$out/$name.log"
  set -e
}

step E1-static 45 metadata \
  "Tutup atau sembunyikan jendela yang beranimasi (video, terminal yang bergulir)." \
  "0-10 s: gerakkan kursor pelan dan terus di area desktop yang KOSONG, jangan klik." \
  "10-20 s: gerakkan cepat (lingkaran besar)." \
  "20-25 s: diam." \
  "25-35 s: sentuh keempat tepi dan keempat sudut monitor." \
  "35-45 s: arahkan ke kolom teks, tautan, dan tepi jendela (bentuk kursor berubah)."
step E2-stop-sharing 60 metadata \
  "Setelah sekitar 5 s, hentikan berbagi layar dari indikator GNOME di bilah atas." \
  "Probe harus keluar sendiri dengan alasan 'stream terputus' sebelum 60 s."
step E3-embedded 10 embedded \
  "Gerakkan kursor seperti E1. Ini mode yang dipakai Recco sekarang: diharapkan tanpa meta kursor."
step E4-cancel 10 metadata \
  "Tekan Batal di dialog. Probe harus berhenti dengan pesan pembatalan, tanpa menggantung."

python3 -I "$repo/poc/s-cursor/summarize.py" "$out"/E1-static.jsonl "$out"/E2-stop-sharing.jsonl "$out"/E3-embedded.jsonl \
  > "$out/summary.txt" 2>/dev/null || true
echo
echo "Selesai. Ringkasan: $out/summary.txt"
