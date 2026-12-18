#!/usr/bin/env python3
"""S-7/S-18 (dasar): soak rekaman sintetis 1080p30 H.264+AAC -> working MKV, sampling RSS/CPU proses gst-launch tiap 5 s, lalu stop normal + remux.
Mengukur: pertumbuhan memori (kebocoran kasar), ukuran file, waktu remux, rasio puncak disk. BUKAN kode produksi, BUKAN capture layar nyata.
Pemakaian: soak.py <detik> <out.json>   (env S7_WORKDIR)
"""
import os, signal, subprocess, sys, time, json, shutil
dur, out = int(sys.argv[1]), sys.argv[2]
wd = os.environ.get("S7_WORKDIR", "/tmp"); os.makedirs(wd, exist_ok=True)
w = os.path.join(wd, "soak.mkv"); f = os.path.join(wd, "soak.mp4")
for p in (w, f):
    if os.path.exists(p): os.remove(p)
pipe = (f"gst-launch-1.0 -e videotestsrc is-live=true pattern=ball ! video/x-raw,width=1920,height=1080,framerate=30/1,format=I420 ! "
        f"x264enc tune=zerolatency speed-preset=veryfast bitrate=8000 key-int-max=60 ! video/x-raw(ANY);video/x-h264,profile=high ! h264parse ! queue ! mux. "
        f"audiotestsrc is-live=true wave=sine freq=440 ! audioconvert ! audioresample ! audio/x-raw,rate=48000,channels=2 ! avenc_aac bitrate=160000 ! aacparse ! queue ! mux. "
        f"matroskamux name=mux ! filesink location={w}")
# catatan: filter caps 'video/x-raw(ANY);video/x-h264' tidak valid setelah encoder; gunakan caps h264 saja
pipe = pipe.replace("video/x-raw(ANY);video/x-h264,profile=high", "video/x-h264,profile=high")
p = subprocess.Popen(["bash", "-c", "exec " + pipe], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
def rss_kb(pid):
    try:
        for l in open(f"/proc/{pid}/status"):
            if l.startswith("VmRSS:"): return int(l.split()[1])
    except FileNotFoundError: return None
def cpu_ticks(pid):
    try:
        x = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split(); return int(x[11]) + int(x[12])
    except FileNotFoundError: return None
samples = []; t0 = time.monotonic(); hz = os.sysconf("SC_CLK_TCK"); prev = (t0, cpu_ticks(p.pid) or 0)
while time.monotonic() - t0 < dur:
    time.sleep(5)
    if p.poll() is not None: break
    now = time.monotonic(); c = cpu_ticks(p.pid) or 0
    samples.append({"t": round(now - t0, 1), "rss_mb": round((rss_kb(p.pid) or 0) / 1024, 1),
                    "cpu_pct": round(100 * (c - prev[1]) / hz / (now - prev[0]), 1), "file_mb": round(os.path.getsize(w) / 1e6, 2) if os.path.exists(w) else 0})
    prev = (now, c)
died = p.poll() is not None
if not died:
    p.send_signal(signal.SIGINT)
try: err = p.communicate(timeout=60)[1].decode(errors="replace")[-400:]
except subprocess.TimeoutExpired: p.kill(); err = "TIMEOUT stop"
wall = time.monotonic() - t0
size_w = os.path.getsize(w) if os.path.exists(w) else 0
Q = "queue max-size-buffers=0 max-size-bytes=0 max-size-time=0"
r0 = time.monotonic()
rr = subprocess.run(["bash", "-c", f"gst-launch-1.0 -e filesrc location={w} ! matroskademux name=d d.video_0 ! {Q} ! h264parse ! mux. d.audio_0 ! {Q} ! aacparse ! mux. mp4mux name=mux faststart=false ! filesink location={f}"],
                    capture_output=True, text=True, timeout=600)
remux_s = time.monotonic() - r0
size_f = os.path.getsize(f) if os.path.exists(f) else 0
rs = [s["rss_mb"] for s in samples]
res = {"planned_s": dur, "wall_s": round(wall, 1), "pipeline_died_early": died, "samples": samples,
       "rss_first_mb": rs[0] if rs else None, "rss_last_mb": rs[-1] if rs else None, "rss_max_mb": max(rs) if rs else None,
       "rss_growth_mb": round(rs[-1] - rs[0], 1) if rs else None,
       "rss_growth_second_half_mb": round(rs[-1] - rs[len(rs)//2], 1) if len(rs) > 4 else None,
       "cpu_mean_pct": round(sum(s["cpu_pct"] for s in samples) / len(samples), 1) if samples else None,
       "working_mkv_bytes": size_w, "mp4_bytes": size_f, "remux_s": round(remux_s, 2), "remux_rc": rr.returncode,
       "peak_disk_over_final": round((size_w + size_f) / size_f, 3) if size_f else None, "stderr_tail": err}
json.dump(res, open(out, "w"), indent=1)
print(json.dumps({k: v for k, v in res.items() if k != "samples"}, indent=1))
for p_ in (w, f):
    if os.path.exists(p_): os.remove(p_)
