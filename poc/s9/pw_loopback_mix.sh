#!/usr/bin/env bash
# S-9 (mekanisme saja): tangkap "monitor" dua sink virtual PipeWire (analog audio sistem dan mic) dengan pipewiresrc,
# campur dengan audiomixer, ukur frekuensi/amplitudo/jumlah sampel/laju terhadap jam dinding.
# TIDAK menyentuh mikrofon/speaker nyata, TIDAK mengubah sink default.
# Keterbatasan: kedua sumber memakai clock graph PipeWire yang sama -> TIDAK menguji drift antar-clock perangkat nyata (S-17).
# Catatan harness: feeder = pw-play. Feeder GStreamer pipewiresink + pipewiresrc bersamaan membuat pipewiresrc macet di PAUSED (2x reproduksi).
set -u
OUT=${1:?dir evidence}
DUR=${2:-60}
mkdir -p "$OUT"
T=$(mktemp -d)

def() { wpctl inspect @DEFAULT_AUDIO_SINK@ 2>/dev/null | awk -F'"' '/node.name/{print $2; exit}'; }
BEFORE=$(def)

python3 -I - "$T" "$DUR" <<'PY'
import sys, wave, math, struct
d, dur = sys.argv[1], int(sys.argv[2]) + 15
for name, f in (("sys", 440), ("mic", 1000)):
    w = wave.open(f"{d}/{name}_tone.wav", "wb"); w.setnchannels(2); w.setsampwidth(2); w.setframerate(48000)
    w.writeframes(b"".join(struct.pack("<hh", v, v) for v in (int(8192*math.sin(2*math.pi*f*i/48000)) for i in range(48000*dur)))); w.close()
PY

{ for n in recco-poc-sys recco-poc-mic; do
    echo "create-node adapter { factory.name=support.null-audio-sink node.name=$n media.class=Audio/Sink object.linger=false audio.position=[FL FR] priority.session=1 priority.driver=1 }"
  done
  sleep $((DUR+45)); } | pw-cli > "$T/pwcli.log" 2>&1 &
PWPID=$!
sleep 3
AFTER=$(def)
echo "default_sink_before=$BEFORE"
echo "default_sink_after_create=$AFTER"
if [ "$BEFORE" != "$AFTER" ]; then echo "ABORT: sink default berubah"; kill $PWPID; exit 3; fi

serial() { pw-dump 2>/dev/null | python3 -c "
import json,sys
for o in json.load(sys.stdin):
    i=o.get('info')
    if isinstance(i,dict) and i.get('props',{}).get('node.name')=='$1': print(i['props']['object.serial'])"; }
SS=$(serial recco-poc-sys)
SM=$(serial recco-poc-mic)
echo "serial sys=$SS mic=$SM"

pw-play --target recco-poc-sys "$T/sys_tone.wav" > "$T/play_sys.log" 2>&1 &
P1=$!
pw-play --target recco-poc-mic "$T/mic_tone.wav" > "$T/play_mic.log" 2>&1 &
P2=$!
sleep 2

W0=$(date +%s.%N)
timeout -s INT $((DUR+30)) gst-launch-1.0 -e \
  pipewiresrc target-object=$SS stream-properties="props,stream.capture.sink=true" do-timestamp=true ! audioconvert ! audioresample ! audio/x-raw,rate=48000,channels=2,format=S16LE ! tee name=t1 \
  pipewiresrc target-object=$SM stream-properties="props,stream.capture.sink=true" do-timestamp=true ! audioconvert ! audioresample ! audio/x-raw,rate=48000,channels=2,format=S16LE ! tee name=t2 \
  t1. ! queue ! wavenc ! filesink location="$T/sys.wav" \
  t2. ! queue ! wavenc ! filesink location="$T/mic.wav" \
  t1. ! queue ! mix. t2. ! queue ! mix. \
  audiomixer name=mix ! audio/x-raw,rate=48000,channels=2,format=S16LE ! wavenc ! filesink location="$T/mix.wav" \
  > "$T/capture.log" 2>&1 &
CP=$!
sleep "$DUR"
W1=$(date +%s.%N)
pkill -INT -P $CP gst-launch-1.0 2>/dev/null || kill -INT $CP 2>/dev/null
sleep 4
wait $CP 2>/dev/null
kill $P1 $P2 $PWPID 2>/dev/null
echo "wall_capture_s=$(python3 -c "print(round($W1-$W0,3))")" | tee "$T/wall.txt"

cp "$T"/*.log "$T"/sys.wav "$T"/mic.wav "$T"/mix.wav "$T/wall.txt" "$OUT/" 2>/dev/null
echo "default_sink_end=$(def)"
echo "node virtual tersisa: $(pw-dump 2>/dev/null | grep -c 'recco-poc')"
