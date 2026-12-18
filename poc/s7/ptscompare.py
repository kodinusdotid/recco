#!/usr/bin/env python3
"""S-7 kriteria 8: bandingkan PTS PER PAKET antara working MKV dan MP4 hasil remux (stream copy). BUKAN kode produksi.
Pemakaian: ptscompare.py <out.json> [detik_media=30]  (membangun klip sintetis sendiri; env S7_WORKDIR)"""
import json, os, re, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import crash_matrix as cm
WD = os.environ.get("S7_WORKDIR", "/tmp"); out = sys.argv[1]; secs = int(sys.argv[2]) if len(sys.argv) > 2 else 30
os.makedirs(WD, exist_ok=True); w = os.path.join(WD, "pc.mkv"); f = os.path.join(WD, "pc.mp4")
subprocess.run(f"gst-launch-1.0 -e videotestsrc num-buffers={secs*30} pattern=snow ! video/x-raw,width=1920,height=1080,framerate=30/1,format=I420 ! x264enc speed-preset=ultrafast bitrate=8000 key-int-max=60 ! video/x-h264,profile=high ! h264parse ! queue ! mux. "
               f"audiotestsrc num-buffers={int(secs*48000/1024)} ! audioconvert ! audioresample ! audio/x-raw,rate=48000,channels=2 ! avenc_aac bitrate=160000 ! aacparse ! queue ! mux. matroskamux name=mux ! filesink location={w}", shell=True, capture_output=True, timeout=900)
cm.remux_mkv_to_mp4(w, f, ("h264parse", "aacparse"))
def pts(path):
    """PTS setiap paket via appsink (PyGObject), bukan parsing log: log -v kehilangan notifikasi pada laju tinggi."""
    import gi; gi.require_version("Gst", "1.0"); from gi.repository import Gst, GLib
    Gst.init(None)
    dem = "matroskademux" if path.endswith(".mkv") else "qtdemux"
    pl = Gst.parse_launch(f"filesrc location={path} ! {dem} name=d d.video_0 ! queue max-size-buffers=0 max-size-bytes=0 max-size-time=0 ! appsink name=v sync=false emit-signals=true "
                          f"d.audio_0 ! queue max-size-buffers=0 max-size-bytes=0 max-size-time=0 ! appsink name=a sync=false emit-signals=true")
    d = {"iv": [], "ia": []}
    def cb(sink, key):
        s = sink.emit("pull-sample"); b = s.get_buffer(); d[key].append(b.pts / 1e9 if b.pts != Gst.CLOCK_TIME_NONE else float("nan")); return Gst.FlowReturn.OK
    pl.get_by_name("v").connect("new-sample", cb, "iv"); pl.get_by_name("a").connect("new-sample", cb, "ia")
    loop = GLib.MainLoop(); bus = pl.get_bus(); bus.add_signal_watch()
    bus.connect("message::eos", lambda *_: loop.quit()); bus.connect("message::error", lambda *_: loop.quit())
    GLib.timeout_add_seconds(120, loop.quit); pl.set_state(Gst.State.PLAYING); loop.run(); pl.set_state(Gst.State.NULL)
    return d
a, b = pts(w), pts(f); res = {"seconds_of_media": secs}
for k, n in (("iv", "video"), ("ia", "audio")):
    x, y = sorted(a[k]), sorted(b[k]); res[n] = {"packets_mkv": len(x), "packets_mp4": len(y)}
    if len(x) == len(y) and x:
        d = [abs(p - q) * 1000 for p, q in zip(x, y)]
        res[n].update(first_pts_mkv=round(x[0], 4), first_pts_mp4=round(y[0], 4), max_abs_delta_ms=round(max(d), 3), mean_abs_delta_ms=round(sum(d) / len(d), 3),
                      constant_offset_ms=round((y[0] - x[0]) * 1000, 3))
res["av_offset_mkv_ms"] = round((a["ia"][0] - a["iv"][0]) * 1000, 3) if a["iv"] and a["ia"] else None
res["av_offset_mp4_ms"] = round((b["ia"][0] - b["iv"][0]) * 1000, 3) if b["iv"] and b["ia"] else None
res["av_offset_change_ms"] = round(abs(res["av_offset_mp4_ms"] - res["av_offset_mkv_ms"]), 3) if res["av_offset_mkv_ms"] is not None else None
json.dump(res, open(out, "w"), indent=1); print(json.dumps(res, indent=1))
for p in (w, f):
    if os.path.exists(p): os.remove(p)
