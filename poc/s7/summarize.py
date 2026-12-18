#!/usr/bin/env python3
"""Ringkas hasil S-7 dari *.jsonl terhadap kriteria ADR-0002 §4."""
import json, sys, glob, os, statistics as st
d = sys.argv[1]
def q(v, p):
    v = sorted(v); 
    if not v: return None
    k = (len(v) - 1) * p; f = int(k); c = min(f + 1, len(v) - 1)
    return round(v[f] + (v[c] - v[f]) * (k - f), 2)
rows = []
for f in sorted(glob.glob(os.path.join(d, "*.jsonl"))):
    recs = [json.loads(l) for l in open(f) if l.strip()]
    if not recs: continue
    n = len(recs); ok = [r for r in recs if r.get("recovered")]
    tails = [r["tail_loss_s"] for r in ok if "tail_loss_s" in r]
    remux = [r["remux_s"] for r in recs if "remux_s" in r]
    seek = sum(1 for r in ok if r.get("seekable"))
    rows.append((os.path.basename(f).replace(".jsonl", ""), n, len(ok), q(tails, .5), q(tails, .95), max(tails) if tails else None,
                 round(st.mean(remux), 2) if remux else None, f"{seek}/{len(ok)}"))
print(f"{'konfigurasi.mode':44} {'N':>3} {'pulih':>6} {'tail p50':>8} {'p95':>6} {'maks':>6} {'remux s':>8} {'seekable':>9}")
for r in rows: print(f"{r[0]:44} {r[1]:>3} {str(r[2])+'/'+str(r[1]):>6} {str(r[3]):>8} {str(r[4]):>6} {str(r[5]):>6} {str(r[6]):>8} {r[7]:>9}")
