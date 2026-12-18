#!/usr/bin/env bash
# Putaran 2 (harness v2: queue remux tanpa batas) untuk arm yang memakai remux MKV->MP4.
set -u; OUT=${1:?dir evidence}; H=$(cd "$(dirname "$0")" && pwd)
export S7_KEEP_DIR="${S7_KEEP_DIR:-}"
for c in mkv_h264_aac mkv_h264_aac_streamable mkv_vp9_opus; do
  python3 -I "$H/crash_matrix.py" "$c" 30 "$OUT/$c.sigkill.jsonl"
done
echo done > "$OUT/.finished_v2"
