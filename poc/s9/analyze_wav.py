#!/usr/bin/env python3
"""Analisis WAV S16LE: Goertzel pada frekuensi target, RMS, peak, jumlah sampel. Tanpa numpy."""
import sys, wave, struct, math
def goertzel(samples, rate, f):
    w = 2*math.pi*f/rate; c = 2*math.cos(w); s1 = s2 = 0.0
    for x in samples:
        s0 = x + c*s1 - s2; s2 = s1; s1 = s0
    p = s1*s1 + s2*s2 - c*s1*s2
    return math.sqrt(max(p,0))*2/len(samples)
for path in sys.argv[1:]:
    try:
        w = wave.open(path); n = w.getnframes(); ch = w.getnchannels(); rate = w.getframerate()
        raw = w.readframes(n)
    except Exception as e:
        print(path, "ERROR", e); continue
    vals = struct.unpack("<%dh" % (len(raw)//2), raw); left = [v/32768.0 for v in vals[0::ch]]
    # abaikan 2 s awal (start) dan 1 s akhir
    seg = left[rate*2:len(left)-rate] if len(left) > rate*4 else left
    peak = max(abs(x) for x in left) if left else 0
    rms = math.sqrt(sum(x*x for x in seg)/len(seg)) if seg else 0
    print(f"{path.split('/')[-1]}: frames={n} durasi={n/rate:.3f}s ch={ch} rate={rate} peak={20*math.log10(peak) if peak else -999:.1f}dBFS rms={20*math.log10(rms) if rms else -999:.1f}dBFS "
          f"A(440)={goertzel(seg,rate,440):.4f} A(1000)={goertzel(seg,rate,1000):.4f} A(2500)={goertzel(seg,rate,2500):.4f}")
