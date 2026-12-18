#!/usr/bin/env bash
# Menjalankan matriks S-7 (ADR-0002 §4). Butuh env lab: GST_PLUGIN_PATH/LD_LIBRARY_PATH/GST_REGISTRY bila encoder tidak terpasang di sistem.
set -u
OUT=${1:?dir evidence}; H=$(cd "$(dirname "$0")" && pwd)
run() { python3 -I "$H/crash_matrix.py" "$@"; }
( run mkv_h264_aac 30 "$OUT/mkv_h264_aac.sigkill.jsonl"
  run mkv_h264_aac_streamable 30 "$OUT/mkv_h264_aac_streamable.sigkill.jsonl"
  run mp4_classic_h264_aac 10 "$OUT/mp4_classic_h264_aac.sigkill.jsonl"
  run mkv_h264_aac 50 "$OUT/mkv_h264_aac.normal.jsonl" --normal ) &
( run fmp4_h264_aac 30 "$OUT/fmp4_h264_aac.sigkill.jsonl"
  run mkv_vp9_opus 30 "$OUT/mkv_vp9_opus.sigkill.jsonl" ) &
wait
echo done > "$OUT/.finished"
