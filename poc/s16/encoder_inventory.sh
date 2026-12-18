#!/usr/bin/env bash
# S-14 / S-16 (dasar): inventaris encoder yang TERDETEKSI pada host. Hanya baca. Bukan kode produksi.
# Keluaran: elemen GStreamer encoder/parser/muxer yang ada + status paket apt (kanal/komponen) + kapabilitas libva bila ada.
set -u
echo "# tanggal: $(date -Is)"; echo "# host: $(. /etc/os-release; echo "$PRETTY_NAME") kernel $(uname -r)"
echo "# GST_PLUGIN_PATH='${GST_PLUGIN_PATH:-}'  GST_REGISTRY='${GST_REGISTRY:-default}'"
echo "## elemen (ADA/TIDAK ADA)"
for e in x264enc openh264enc vah264enc vaapih264enc nvh264enc qsvh264enc v4l2h264enc avenc_h264_omx avenc_aac fdkaacenc voaacenc faac opusenc vorbisenc vp9enc vp8enc av1enc svtav1enc h264parse aacparse opusparse vp9parse matroskamux mp4mux qtmux isofmp4mux splitmuxsink pipewiresrc pipewiresink audiomixer compositor; do
  if gst-inspect-1.0 "$e" >/dev/null 2>&1; then
    lic=$(gst-inspect-1.0 "$e" 2>/dev/null | awk '/^ +License /{print $2;exit}')
    pkg=$(gst-inspect-1.0 "$e" 2>/dev/null | awk '/^ +Package /{$1="";sub(/^ /,"");print;exit}')
    echo "ADA        $e  (lisensi plugin: ${lic:-?}; paket: ${pkg:-?})"
  else echo "TIDAK ADA  $e"; fi
done
echo; echo "## paket apt (komponen arsip dan versi kandidat)"
for p in gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-plugins-ugly gstreamer1.0-libav gstreamer1.0-vaapi gstreamer1.0-va intel-media-va-driver libva2 openh264-gst-plugins; do
  echo "--- $p"; apt-cache policy "$p" 2>&1 | sed -n '1,6p'; done
echo; echo "## perangkat render"; ls -l /dev/dri/ 2>&1
