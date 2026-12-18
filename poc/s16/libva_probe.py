#!/usr/bin/env python3
"""S-16 (dasar): tanya driver libva apa yang didukung GPU (profil + entrypoint encode). Hanya baca, tidak encode apa pun. Bukan kode produksi.
Pemakaian: libva_probe.py [/dev/dri/renderD128]   (env LIBVA_DRIVERS_PATH / LIBVA_DRIVER_NAME bila driver di luar sistem)
"""
import ctypes, os, sys, json
dev = sys.argv[1] if len(sys.argv) > 1 else "/dev/dri/renderD128"
va = ctypes.CDLL("libva.so.2"); drm = ctypes.CDLL("libva-drm.so.2")
fd = os.open(dev, os.O_RDWR)
drm.vaGetDisplayDRM.restype = ctypes.c_void_p
dpy = ctypes.c_void_p(drm.vaGetDisplayDRM(fd))
maj, mnr = ctypes.c_int(), ctypes.c_int()
st = va.vaInitialize(dpy, ctypes.byref(maj), ctypes.byref(mnr))
res = {"device": dev, "vaInitialize": st, "libva": f"{maj.value}.{mnr.value}"}
if st != 0:
    va.vaErrorStr.restype = ctypes.c_char_p
    res["error"] = va.vaErrorStr(st).decode(); print(json.dumps(res, indent=1)); sys.exit(2)
va.vaQueryVendorString.restype = ctypes.c_char_p
res["vendor"] = va.vaQueryVendorString(dpy).decode()
n = va.vaMaxNumProfiles(dpy); arr = (ctypes.c_int * n)(); cnt = ctypes.c_int()
va.vaQueryConfigProfiles(dpy, arr, ctypes.byref(cnt))
NAMES = {1:"MPEG2Main",5:"H264Baseline(depr)",6:"H264Main",7:"H264High",13:"H264ConstrainedBaseline",14:"H264MultiviewHigh",15:"H264StereoHigh",
         17:"HEVCMain",18:"HEVCMain10",19:"VP9Profile0",20:"VP9Profile1",21:"VP9Profile2",22:"VP9Profile3",23:"AV1Profile0",24:"AV1Profile1"}
EP = {6:"EncSlice",7:"EncPicture",8:"EncSliceLP",1:"VLD"}
prof = {}
for i in range(cnt.value):
    p = arr[i]; m = va.vaMaxNumEntrypoints(dpy); eps = (ctypes.c_int * m)(); ec = ctypes.c_int()
    va.vaQueryConfigEntrypoints(dpy, p, eps, ctypes.byref(ec))
    prof[f"{NAMES.get(p, p)}({p})"] = [EP.get(eps[k], eps[k]) for k in range(ec.value)]
res["profiles"] = prof
res["h264_encode_capable"] = any(k.startswith(("H264Main","H264High","H264ConstrainedBaseline")) and any(str(e).startswith("Enc") for e in v) for k, v in prof.items())
print(json.dumps(res, indent=1))
