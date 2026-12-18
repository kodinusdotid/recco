#!/usr/bin/env python3
"""Penegak boundary dependensi (NFR-M1, AC-29): crate netral tidak boleh (transitif) bergantung pada API platform/UI."""
import json, os, subprocess, sys
NEUTRAL = {"recco-core", "recco-store", "recco-app", "recco-media"}
FORBIDDEN = {"gtk4", "libadwaita", "gtk4-sys", "gdk4", "gio", "glib", "zbus", "ashpd", "windows", "windows-sys", "slint", "gstreamer", "gstreamer-app", "pipewire", "libspa", "gstreamer-video"}
meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1"] + ([] if os.environ.get("RECCO_UNLOCKED") else ["--locked"]), check=True, capture_output=True, text=True).stdout)
pk = {p["id"]: p for p in meta["packages"]}
graph = {n["id"]: [d["pkg"] for d in n["deps"] if any(k.get("kind") in (None, "build") for k in d["dep_kinds"])] for n in meta["resolve"]["nodes"]}
bad = []
checked = []
for pid, p in pk.items():
    if p["name"] not in NEUTRAL: continue
    checked.append(p["name"])
    seen, stack = set(), [pid]
    while stack:
        cur = stack.pop()
        for d in graph.get(cur, []):
            if d in seen: continue
            seen.add(d); stack.append(d)
            if pk[d]["name"] in FORBIDDEN: bad.append(f'{p["name"]} -> {pk[d]["name"]}')
print("crate netral diperiksa:", ", ".join(sorted(checked)))
if bad:
    print("PELANGGARAN BOUNDARY:"); [print(" ", b) for b in sorted(set(bad))]; sys.exit(1)
print("boundary OK: tidak ada ketergantungan terlarang")
