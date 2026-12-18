#!/usr/bin/env python3
"""S-7 arm tambahan (ADR-0002 kriteria 5, 6, 8). BUKAN kode produksi.
  diskfull <N> <out.jsonl>   : EMULASI disk penuh dengan RLIMIT_FSIZE (EFBIG), BUKAN ENOSPC asli. Tidak menyentuh disk nyata.
  realbitrate <detik> <out.json> [keep_dir] : MKV H.264 1080p30 ~8 Mbps (noise 'snow', entropi tinggi) -> remux MP4; waktu, hash payload, PTS, ukuran.
"""
import hashlib, json, os, random, resource, shutil, signal, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import crash_matrix as cm

WD = os.environ.get("S7_WORKDIR", "/tmp")

def diskfull(n, out):
    os.makedirs(WD, exist_ok=True); res = []
    for i in range(n):
        limit = random.randint(300_000, 900_000)
        path = os.path.join(WD, f"df_{i}.mkv")
        def pre():
            os.setsid(); signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
            resource.setrlimit(resource.RLIMIT_FSIZE, (limit, limit))
        t0 = time.monotonic()
        p = subprocess.Popen(cm.launch_cmd("mkv_h264_aac", path), shell=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, preexec_fn=pre)
        hung = False
        try: txt = p.communicate(timeout=60)[0]
        except subprocess.TimeoutExpired:
            hung = True; os.killpg(p.pid, signal.SIGKILL); txt = p.communicate()[0]
        dt = time.monotonic() - t0
        err = next((l.strip() for l in txt.splitlines() if "ERROR" in l or "No space" in l or "too large" in l or "File too large" in l), "")
        size = os.path.getsize(path) if os.path.exists(path) else 0
        rec = {"i": i, "limit_bytes": limit, "exit_s": round(dt, 2), "exit_rc": p.returncode, "hung": hung, "file_size": size, "first_error": err[:160]}
        final = path + ".remux.mp4"
        if size > 0:
            dt2, rc = cm.remux_mkv_to_mp4(path, final, ("h264parse", "aacparse")); rec["remux_s"] = round(dt2, 2); rec["remux_rc"] = rc
            pr = cm.probe_last_pts(final) if os.path.exists(final) and os.path.getsize(final) else {}
            rec["read_video_s"] = round(pr["video"], 2) if pr.get("video") else None
            rec["read_audio_s"] = round(pr["audio"], 2) if pr.get("audio") else None
        rec["controlled_stop"] = (not hung) and dt < 55
        rec["file_valid"] = bool(rec.get("read_video_s") and rec.get("read_audio_s"))
        rec["pass"] = rec["controlled_stop"] and rec["file_valid"]
        res.append(rec); open(out, "a").write(json.dumps(rec) + "\n")
        for f in (path, final):
            if os.path.exists(f): os.remove(f)
    return res

def md5_stream(cmd_tail_file):
    return hashlib.md5(open(cmd_tail_file, "rb").read()).hexdigest()

def md5_adts_payload(path):
    """MD5 payload AAC tanpa header ADTS (header direkonstruksi parser dan dapat berbeda antar-container; mis. indeks sample-rate)."""
    b = open(path, "rb").read(); i = 0; h = hashlib.md5(); n = 0
    while i + 7 <= len(b):
        assert b[i] == 0xFF and (b[i + 1] & 0xF0) == 0xF0, "sinkronisasi ADTS hilang"
        L = ((b[i + 3] & 3) << 11) | (b[i + 4] << 3) | (b[i + 5] >> 5); hdr = 7 if b[i + 1] & 1 else 9
        h.update(b[i + hdr:i + L]); i += L; n += 1
    return h.hexdigest(), n

def realbitrate(secs, out, keep=None):
    os.makedirs(WD, exist_ok=True)
    w = os.path.join(WD, "rb.mkv"); f = os.path.join(WD, "rb.mp4"); r = {"seconds_of_media": secs}
    nv = secs * 30; na = int(secs * 48000 / 1024)
    enc = (f"gst-launch-1.0 -e videotestsrc num-buffers={nv} pattern=snow ! video/x-raw,width=1920,height=1080,framerate=30/1,format=I420 ! "
           f"x264enc speed-preset=ultrafast bitrate=8000 key-int-max=60 ! video/x-h264,profile=high ! h264parse ! queue ! mux. "
           f"audiotestsrc num-buffers={na} wave=sine freq=440 ! audioconvert ! audioresample ! audio/x-raw,rate=48000,channels=2 ! avenc_aac bitrate=160000 ! aacparse ! queue ! mux. "
           f"matroskamux name=mux ! filesink location={w}")
    t = time.monotonic(); subprocess.run(enc, shell=True, capture_output=True, timeout=3600); r["encode_wall_s"] = round(time.monotonic() - t, 1)
    r["mkv_bytes"] = os.path.getsize(w); r["actual_mbps"] = round(r["mkv_bytes"] * 8 / secs / 1e6, 2)
    dt, rc = cm.remux_mkv_to_mp4(w, f, ("h264parse", "aacparse")); r["remux_s"] = round(dt, 2); r["remux_rc"] = rc
    r["mp4_bytes"] = os.path.getsize(f) if os.path.exists(f) else 0
    r["remux_MBps"] = round(r["mkv_bytes"] / 1e6 / dt, 1) if dt else None
    r["extrapolated_1h_8mbps_s"] = round(3600 * 8 / 8 * 1e6 / (r["remux_MBps"] * 1e6), 1) if r.get("remux_MBps") else None  # 3.6 GB / (MB/s)
    # hash payload elementer (stream-copy harus identik)
    A = os.path.join(WD, "rb_v_mkv.h264"); B = os.path.join(WD, "rb_v_mp4.h264"); C = os.path.join(WD, "rb_a_mkv.aac"); D = os.path.join(WD, "rb_a_mp4.aac")
    Q = "queue max-size-buffers=0 max-size-bytes=0 max-size-time=0"
    def dump(src, dem, vdst, adst):
        subprocess.run(f"gst-launch-1.0 -e filesrc location={src} ! {dem} name=d d.video_0 ! {Q} ! h264parse ! video/x-h264,stream-format=byte-stream,alignment=au ! filesink location={vdst} "
                       f"d.audio_0 ! {Q} ! aacparse ! audio/mpeg,stream-format=adts ! filesink location={adst}", shell=True, capture_output=True, timeout=600)
    dump(w, "matroskademux", A, C); dump(f, "qtdemux", B, D)
    r["video_payload_md5_equal"] = md5_stream(A) == md5_stream(B); ma, na_ = md5_adts_payload(C); mb, nb_ = md5_adts_payload(D)
    r["audio_payload_md5_equal"] = ma == mb; r["audio_frames"] = [na_, nb_]; r["audio_adts_header_md5_equal(info)"] = md5_stream(C) == md5_stream(D)
    r["video_bytes"] = [os.path.getsize(A), os.path.getsize(B)]; r["audio_bytes"] = [os.path.getsize(C), os.path.getsize(D)]
    pm, pp = cm.probe_last_pts(w), cm.probe_last_pts(f)
    r["last_pts_mkv"] = {k: pm.get(k) for k in ("video", "audio")}; r["last_pts_mp4"] = {k: pp.get(k) for k in ("video", "audio")}
    if pm.get("video") and pp.get("video"):
        r["max_pts_delta_ms"] = round(1000 * max(abs(pm["video"] - pp["video"]), abs((pm.get("audio") or 0) - (pp.get("audio") or 0))), 1)
    json.dump(r, open(out, "w"), indent=1); print(json.dumps(r, indent=1))
    if keep:
        os.makedirs(keep, exist_ok=True); shutil.move(f, os.path.join(keep, "rb.mp4"))
    for p_ in (w, f, A, B, C, D):
        if os.path.exists(p_): os.remove(p_)

if __name__ == "__main__":
    if sys.argv[1] == "diskfull": diskfull(int(sys.argv[2]), sys.argv[3])
    elif sys.argv[1] == "realbitrate": realbitrate(int(sys.argv[2]), sys.argv[3], sys.argv[4] if len(sys.argv) > 4 else None)
