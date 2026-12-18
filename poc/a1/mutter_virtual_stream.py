#!/usr/bin/env python3
"""AI-1 / S-1 (sebagian): konsumsi stream PipeWire dari monitor VIRTUAL Mutter. BUKAN kode produksi.

Memakai API privat org.gnome.Mutter.ScreenCast.RecordVirtual: membuat monitor virtual sementara, TANPA menangkap layar pengguna.
Yang diuji: apakah node PipeWire muncul, caps/jenis memori yang dinegosiasikan pipewiresrc (DMABuf vs memori sistem),
dan apakah frame pertama datang. Yang TIDAK diuji: portal ScreenCast (dialog persetujuan), konten layar nyata, throughput berkelanjutan
(monitor virtual kosong => frame hanya dikirim saat ada perubahan/damage).

Pemakaian: mutter_virtual_stream.py <out_dir>
"""
import os, subprocess, sys, time, json
import gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

out = sys.argv[1]
os.makedirs(out, exist_ok=True)
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
BUS, ROOT = "org.gnome.Mutter.ScreenCast", "/org/gnome/Mutter/ScreenCast"
result = {"started": time.strftime("%Y-%m-%dT%H:%M:%S%z")}

def call(path, iface, method, params, sig):
    return bus.call_sync(BUS, path, iface, method, params, GLib.VariantType(sig), Gio.DBusCallFlags.NONE, 10000, None)

session = call(ROOT, BUS, "CreateSession", GLib.Variant("(a{sv})", ({},)), "(o)").unpack()[0]
result["session"] = session
stream = call(session, "org.gnome.Mutter.ScreenCast.Session", "RecordVirtual",
              GLib.Variant("(a{sv})", ({"cursor-mode": GLib.Variant("u", 0)},)), "(o)").unpack()[0]
result["stream"] = stream

loop = GLib.MainLoop()
node = {}
def on_signal(_c, _s, _p, _i, sig, params):
    if sig == "PipeWireStreamAdded":
        node["id"] = params.unpack()[0]; loop.quit()
bus.signal_subscribe(BUS, "org.gnome.Mutter.ScreenCast.Stream", "PipeWireStreamAdded", stream, None,
                     Gio.DBusSignalFlags.NONE, on_signal)
call(session, "org.gnome.Mutter.ScreenCast.Session", "Start", None, "()")
GLib.timeout_add_seconds(10, loop.quit)
loop.run()
result["node_id"] = node.get("id")
print("node:", node.get("id"), flush=True)

def run(tag, pipeline, timeout=15):
    t0 = time.monotonic()
    try:
        r = subprocess.run(["bash", "-c", pipeline], capture_output=True, text=True, timeout=timeout)
        txt, rc = r.stdout + r.stderr, r.returncode
    except subprocess.TimeoutExpired as e:
        txt, rc = (e.stdout or b"").decode(errors="replace") + (e.stderr or b"").decode(errors="replace") + "\n[TIMEOUT]", 124
    open(os.path.join(out, f"{tag}.log"), "w").write(txt)
    result[tag] = {"rc": rc, "seconds": round(time.monotonic() - t0, 2),
                   "dmabuf_in_caps": "memory:DMABuf" in txt, "mentions_modifier": "modifier" in txt.lower(),
                   "got_eos": "Got EOS" in txt or "EOS received" in txt, "timeout": "[TIMEOUT]" in txt}

if node.get("id") is not None:
    n = node["id"]
    # (1) negosiasi apa adanya: apa yang ditawarkan/diterima pipewiresrc
    run("negotiate_any", f"gst-launch-1.0 -v pipewiresrc path={n} num-buffers=1 ! fakesink 2>&1")
    # (2) paksa memori sistem: simulasi jalur CPU (download + konversi)
    run("cpu_path", f"gst-launch-1.0 -v pipewiresrc path={n} num-buffers=1 ! video/x-raw ! videoconvert ! fakesink 2>&1")
    # (3) paksa DMABuf: apakah produsen menyediakannya
    run("dmabuf_only", f"gst-launch-1.0 -v pipewiresrc path={n} num-buffers=1 ! 'video/x-raw(memory:DMABuf)' ! fakesink 2>&1")
    # (4) tampilkan format yang diiklankan node lewat pw-dump
    try:
        dump = subprocess.run(["pw-dump", str(n)], capture_output=True, text=True, timeout=10).stdout
        open(os.path.join(out, "pw_dump_node.json"), "w").write(dump)
    except Exception as e:
        result["pw_dump_err"] = str(e)

call(session, "org.gnome.Mutter.ScreenCast.Session", "Stop", None, "()")
result["session_stopped"] = True
open(os.path.join(out, "result.json"), "w").write(json.dumps(result, indent=1))
print(json.dumps(result, indent=1))
