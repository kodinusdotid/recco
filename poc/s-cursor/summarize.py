#!/usr/bin/env python3
"""Ringkas log JSONL s-cursor-probe menjadi angka untuk ADR-0003. BUKAN kode produksi.

Pemakaian: summarize.py LOG.jsonl [LOG2.jsonl ...]
Yang dihitung per log:
- buffer berpiksel vs "kursor saja" (tanpa piksel, meta kursor sah) vs kosong;
- perubahan posisi total dan yang datang lewat buffer kursor saja;
- jeda terpanjang antarpembaruan posisi selama kursor bergerak (dua posisi berbeda berturut-turut);
- rentetan terpanjang pembaruan posisi tanpa satu pun frame berpiksel (bukti layar diam);
- bitmap: jumlah gambar baru, ukuran dan hotspot unik, tak-terlihat, tidak sah;
- latensi pts -> diterima (ms) bila pts memakai CLOCK_MONOTONIC.
"""
import json
import statistics
import sys


def summarize(path):
    rows = [json.loads(line) for line in open(path) if line.strip()]
    if not rows:
        return {"log": path, "buffer": 0}
    pix = sum(r["pixels"] for r in rows)
    cur_only = sum(1 for r in rows if not r["pixels"] and r["cursor"] and r["cursor"]["id"] != 0)
    empty = sum(1 for r in rows if not r["pixels"] and not (r["cursor"] and r["cursor"]["id"] != 0))
    meta = sum(r["cursor_meta"] for r in rows)
    id0 = sum(1 for r in rows if r["cursor"] and r["cursor"]["id"] == 0)
    last, last_t = None, None
    changes = changes_co = 0
    gaps = []
    run = best_run = 0
    xs, ys = [], []
    for r in rows:
        c = r["cursor"]
        if r["pixels"]:
            run = 0
        if not c or c["id"] == 0:
            continue
        pos = (c["x"], c["y"])
        if pos != last:
            changes += 1
            if not r["pixels"]:
                changes_co += 1
                run += 1
                best_run = max(best_run, run)
            if last_t is not None:
                gaps.append(r["t_ms"] - last_t)
            last, last_t = pos, r["t_ms"]
            xs.append(pos[0])
            ys.append(pos[1])
    bitmaps = [r["cursor"]["bitmap"] for r in rows if r["cursor"]]
    images = [b for b in bitmaps if b.startswith("image")]
    shapes = sorted({b.split(" hash=")[0] + " hot=%s,%s" % (r["cursor"]["hx"], r["cursor"]["hy"])
                     for r in rows if r["cursor"] and r["cursor"]["bitmap"].startswith("image")
                     for b in [r["cursor"]["bitmap"]]})
    lat = [(r["mono_ns"] - r["header"]["pts"]) / 1e6 for r in rows
           if r["header"] and 0 <= r["mono_ns"] - r["header"]["pts"] < 10e9]
    dur = (rows[-1]["t_ms"] - rows[0]["t_ms"]) / 1e3
    # jeda selama bergerak: abaikan jeda > 500 ms (kursor berhenti)
    moving = [g for g in gaps if g <= 500]
    return {
        "log": path,
        "durasi_s": round(dur, 1),
        "buffer": len(rows),
        "berpiksel": pix,
        "kursor_saja": cur_only,
        "kosong": empty,
        "meta_kursor": meta,
        "kursor_id0": id0,
        "posisi_berubah": changes,
        "posisi_berubah_lewat_kursor_saja": changes_co,
        "rentetan_posisi_tanpa_frame_berpiksel": best_run,
        "jeda_posisi_saat_bergerak_ms": {
            "median": round(statistics.median(moving), 1) if moving else None,
            "p95": round(sorted(moving)[int(len(moving) * 0.95) - 1], 1) if len(moving) >= 20 else None,
            "maks": round(max(moving), 1) if moving else None,
        },
        "rentang_x": [min(xs), max(xs)] if xs else None,
        "rentang_y": [min(ys), max(ys)] if ys else None,
        "bitmap_baru": len(images),
        "bentuk_unik": shapes,
        "bitmap_tak_terlihat": sum(b.startswith("invisible") for b in bitmaps),
        "bitmap_tidak_sah": sum(b.startswith("invalid") for b in bitmaps),
        "latensi_ms": {
            "median": round(statistics.median(lat), 2) if lat else None,
            "maks": round(max(lat), 2) if lat else None,
        },
        "rusak": sum(r["corrupt"] for r in rows),
    }


if __name__ == "__main__":
    for p in sys.argv[1:]:
        print(json.dumps(summarize(p), ensure_ascii=False, indent=1))
