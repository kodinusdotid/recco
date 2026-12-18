# S-7 kriteria 8: kompatibilitas pemutar (2026-12-19, Ubuntu 26.10)

Skrip: `poc/s7/player_check.html` (elemen `<video>`: muat, seek ke 50%, putar 3 s, baca `getVideoPlaybackQuality`). Berkas uji: (a) `killed.mp4` = recovery MKV setelah `SIGKILL` pada 14 s (13,6 s terbaca), (b) `snow60.mp4` = 60 s 1080p30 ~7,3 Mbps H.264 High + AAC, dari MKV lalu remux.

| Pemutar | Hasil | Catatan |
|---|---|---|
| **Google Chrome (headless, `--headless=new`)** | **Lulus** untuk (a) dan (b): metadata + durasi benar (13,613 s; 60,032 s), 1920x1080, seek ke 50% berhasil, putar maju 2,96 s, 117 dan 94 frame ter-decode, 0 dropped | Hanya satu pemutar. Mode headless tanpa GPU (`--disable-gpu`): bukan bukti performa tampilan nyata |
| **VLC (snap)** | **BLOCKED** | Snap rusak di host ini: "Content snap command-chain ... not found: ensure slot is connected". Exit code 0 menyesatkan; tidak ada pemutaran terjadi |
| Firefox (snap, terpasang) | **NOT EXECUTED** | Tidak ada cara pengambilan hasil headless yang andal tanpa kerangka tambahan |
| Pemutar bawaan GNOME (Showtime/Totem), thumbnailer file manager, mpv | **NOT EXECUTED** | Showtime/Totem/mpv tidak terpasang; thumbnailer tidak diuji (butuh sesi interaktif) |
| `gst-play-1.0` | tidak dihitung | Memakai stack GStreamer yang sama dengan pembuat file; bukan pemeriksa independen |

Kesimpulan: kriteria 8 (pemutar) **sebagian**: 1 dari ≥4 pemutar wajib terverifikasi. Bukan PASSED.
