#!/usr/bin/env python3
"""S-7 PoC: uji crash-recovery working file (ADR-0002 §4). BUKAN kode produksi.

Memakai gst-launch-1.0 + gst-discoverer-1.0 dari environment saat ini.
Pemakaian: crash_matrix.py <config> <N> <out.jsonl> [--normal]
  --normal : hentikan dengan SIGINT (EOS normal) lalu remux+verifikasi (uji NFR-R1)
"""
import json, os, random, signal, subprocess, sys, time, re, shutil, tempfile

V_H264 = ("videotestsrc is-live=true pattern=ball ! "
          "video/x-raw,width=1920,height=1080,framerate=30/1,format=I420 ! "
          "x264enc tune=zerolatency speed-preset=veryfast bitrate=8000 key-int-max=60 ! "
          "video/x-h264,profile=high ! h264parse")
V_VP9 = ("videotestsrc is-live=true pattern=ball ! "
         "video/x-raw,width=1920,height=1080,framerate=30/1 ! videoconvert ! "
         "vp9enc deadline=1 cpu-used=8 threads=4 keyframe-max-dist=60 target-bitrate=8000000")
A_COMMON = "audiotestsrc is-live=true wave=sine freq=440 ! audioconvert ! audioresample ! audio/x-raw,rate=48000,channels=2"
A_AAC = A_COMMON + " ! avenc_aac bitrate=160000 ! aacparse"
A_OPUS = A_COMMON + " ! opusenc bitrate=160000"

CONFIGS = {
    # nama: (video, audio, muxer, ext, remux_parsers(v,a) atau None bila tidak ada remux)
    "mkv_h264_aac":            (V_H264, A_AAC,  "matroskamux name=mux", "mkv", ("h264parse", "aacparse")),
    "mkv_h264_aac_streamable": (V_H264, A_AAC,  "matroskamux name=mux streamable=true", "mkv", ("h264parse", "aacparse")),
    "fmp4_h264_aac":           (V_H264, A_AAC,  "mp4mux name=mux fragment-duration=1000", "mp4", None),
    "mp4_classic_h264_aac":    (V_H264, A_AAC,  "mp4mux name=mux", "mp4", None),
    "mkv_vp9_opus":            (V_VP9,  A_OPUS, "matroskamux name=mux", "mkv", ("vp9parse", "")),
}

def launch_cmd(cfg, path):
    v, a, mux, _, _ = CONFIGS[cfg]
    return (f"gst-launch-1.0 -e {v} ! queue ! mux. {a} ! queue ! mux. "
            f"{mux} ! filesink location={path}")

def discover(path, timeout=60):
    try:
        r = subprocess.run(["gst-discoverer-1.0", path], capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return {"ok": False, "err": "discoverer timeout"}
    out = r.stdout + r.stderr
    m = re.search(r"Duration:\s*(\d+):(\d+):([\d.]+)", out)
    dur = None
    if m:
        dur = int(m.group(1)) * 3600 + int(m.group(2)) * 60 + float(m.group(3))
    return {"ok": r.returncode == 0 and dur is not None and dur > 0,
            "duration": dur, "video": "video #" in out, "audio": "audio #" in out,
            "seekable": "Seekable: yes" in out, "rc": r.returncode,
            "err": None if r.returncode == 0 else out.strip().splitlines()[-1][:200] if out.strip() else "no output"}


def probe_last_pts(path, timeout=90):
    """Ukur isi file yang benar-benar terbaca: PTS paket terakhir per track (bukan header durasi).
    Demux sesuai ekstensi lalu cetak tiap paket lewat identity; ambil pts+duration terbesar."""
    demux = "matroskademux" if path.endswith(".mkv") else "qtdemux"
    cmd = (f"gst-launch-1.0 -v filesrc location={path} ! {demux} name=d "
           f"d.video_0 ! queue ! identity name=iv silent=false ! fakesink sync=false "
           f"d.audio_0 ! queue ! identity name=ia silent=false ! fakesink sync=false")
    res = {"video": None, "audio": None, "vpkts": 0, "apkts": 0, "err": None}
    try:
        r = subprocess.run(cmd, shell=True, capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        res["err"] = "probe timeout"; return res
    pat = re.compile(r"\((iv|ia):sink\).*?pts: (\d+):(\d+):([\d.]+).*?duration: (?:(\d+):(\d+):([\d.]+)|none|CLOCK_TIME_NONE)")
    for line in r.stdout.splitlines():
        m = pat.search(line)
        if not m:
            continue
        end = int(m.group(2)) * 3600 + int(m.group(3)) * 60 + float(m.group(4))
        if m.group(5) is not None:
            end += int(m.group(5)) * 3600 + int(m.group(6)) * 60 + float(m.group(7))
        k = "video" if m.group(1) == "iv" else "audio"
        res[k] = max(res[k] or 0, end); res["vpkts" if k == "video" else "apkts"] += 1
    if res["video"] is None and res["audio"] is None:
        res["err"] = (r.stderr.strip().splitlines() or ["tidak ada paket terbaca"])[-1][:120]
    return res

def remux_mkv_to_mp4(src, dst, parsers):
    vp, ap = parsers
    # v2: queue TANPA BATAS. Queue default (1 s) membuat remux file terpotong macet (deadlock interleave) - lihat evidence S-7.
    Q = "queue max-size-buffers=0 max-size-bytes=0 max-size-time=0"
    vchain = f"d.video_0 ! {Q} ! {vp} ! {Q} ! mux." if vp else f"d.video_0 ! {Q} ! mux."
    achain = f"d.audio_0 ! {Q} ! {ap} ! {Q} ! mux." if ap else f"d.audio_0 ! {Q} ! mux."
    cmd = (f"gst-launch-1.0 -e filesrc location={src} ! matroskademux name=d "
           f"{vchain} {achain} mp4mux name=mux ! filesink location={dst}")
    t = time.monotonic()
    try:
        r = subprocess.run(cmd, shell=True, capture_output=True, text=True, timeout=int(os.environ.get('REMUX_TIMEOUT','60')))
        rc = r.returncode
    except subprocess.TimeoutExpired:
        rc = -999
    return time.monotonic() - t, rc

def one_trial(cfg, i, workdir, normal):
    v, a, mux, ext, rp = CONFIGS[cfg]
    path = os.path.join(workdir, f"{cfg}_{i}.{ext}")
    T = random.uniform(5, 25) if not normal else random.uniform(3, 6)
    p = subprocess.Popen(launch_cmd(cfg, path), shell=True, stdout=subprocess.PIPE,
                         stderr=subprocess.STDOUT, text=True, preexec_fn=os.setsid)
    started = False
    t_dead = time.monotonic() + 30
    while time.monotonic() < t_dead:
        line = p.stdout.readline()
        if not line:
            break
        if "New clock" in line:
            started = True
            break
    rec = {"cfg": cfg, "i": i, "mode": "normal" if normal else "sigkill", "T": round(T, 2), "harness": 2}
    if not started:
        rec.update(recovered=False, error="pipeline gagal start")
        try: os.killpg(p.pid, signal.SIGKILL)
        except ProcessLookupError: pass
        p.wait(); return rec
    time.sleep(T)
    os.killpg(p.pid, signal.SIGINT if normal else signal.SIGKILL)
    try:
        p.wait(timeout=60)
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL); p.wait(); rec["note"] = "EOS timeout, di-kill"
    rec["file_size"] = os.path.getsize(path) if os.path.exists(path) else 0
    final = path
    if rp is not None and rec["file_size"] > 0:      # jalur MKV -> MP4 (recovery/finalisasi)
        final = path + ".remux.mp4"
        dt, rc = remux_mkv_to_mp4(path, final, rp)
        rec["remux_s"] = round(dt, 2); rec["remux_rc"] = rc
    d = discover(final) if os.path.exists(final) and os.path.getsize(final) > 0 else {"ok": False, "err": "file kosong/tidak ada"}
    pr = probe_last_pts(final) if os.path.exists(final) and os.path.getsize(final) > 0 else {"video": None, "audio": None, "err": "no file"}
    rec["header_duration"] = d.get("duration"); rec["seekable"] = d.get("seekable"); rec["discover_err"] = d.get("err")
    rec["read_video_s"] = round(pr["video"], 2) if pr.get("video") else None
    rec["read_audio_s"] = round(pr["audio"], 2) if pr.get("audio") else None
    rec["probe_err"] = pr.get("err")
    rec["recovered"] = bool(pr.get("video") and pr.get("audio") and pr["video"] > 0)
    if rec["recovered"]:
        rec["tail_loss_s"] = round(T - pr["video"], 2)        # T diukur dari "New clock"; termasuk latensi start pipeline
    keep = os.environ.get("S7_KEEP_DIR")
    for f in (path, final):
        if os.path.exists(f):
            if keep and not rec["recovered"]:
                os.makedirs(keep, exist_ok=True); shutil.copy(f, os.path.join(keep, f"{cfg}_{i}_{os.path.basename(f)}")); rec["kept"] = True
            os.remove(f)
    return rec

def main():
    cfg, n, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]
    normal = "--normal" in sys.argv
    random.seed(int(os.environ.get("SEED", "7")))
    wd = tempfile.mkdtemp(prefix="s7_", dir=os.environ.get("S7_WORKDIR"))
    with open(out, "a") as fh:
        for i in range(n):
            rec = one_trial(cfg, i, wd, normal)
            fh.write(json.dumps(rec) + "\n"); fh.flush()
    shutil.rmtree(wd, ignore_errors=True)

if __name__ == "__main__":
    main()
