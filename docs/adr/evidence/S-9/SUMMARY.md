# S-9 (mekanisme mixing audio): ringkasan (2026-12-19)

**Status spike: IN PROGRESS.** Mekanisme lulus; uji perangkat nyata dan drift **tidak dijalankan** (S-17 PENDING APPROVAL).

Skrip: `poc/s9/pw_loopback_mix.sh`, `poc/s9/analyze_wav.py`. Dua sink virtual PipeWire (`recco-poc-sys` 440 Hz, `recco-poc-mic` 1000 Hz) dibuat dengan `pw-cli`, diumpani `pw-play`, ditangkap `pipewiresrc` (target = `object.serial`) lalu dicampur `audiomixer`. Tidak menyentuh mikrofon/speaker nyata; sink default sebelum/sesudah/akhir identik; node virtual terhapus (0 tersisa).

| Berkas | Durasi | Puncak | RMS | Komponen |
|---|---|---|---|---|
| `sys.wav` | 59,947 s | −12,0 dBFS | −15,1 dBFS | 440 Hz = 0,2500; 1000 Hz = 0 |
| `mic.wav` | 59,947 s | −12,0 dBFS | −15,1 dBFS | 1000 Hz = 0,2500; 440 Hz = 0 |
| `mix.wav` | 59,989 s | −6,0 dBFS | −12,0 dBFS | 440 Hz = 0,2500 **dan** 1000 Hz = 0,2500 |

Waktu dinding capture 60,011 s: selisih durasi file vs dinding ≤ 0,064 s (≈ 0,1%).

Temuan: (1) `target-object` harus berupa `object.serial`, bukan nama node. (2) Pada host ini, `pipewiresrc` **macet di PAUSED** bila pengumpannya adalah GStreamer `pipewiresink` (direproduksi dua kali), padahal `pw-play` dan `pw-record` bekerja; penyebab belum diselidiki, bukan klaim tentang produk. (3) Mixer menghasilkan puncak −6 dBFS untuk dua sinus −12 dBFS yang sefase puncak: **tidak ada clipping, tetapi penjumlahan sederhana dapat clipping pada sinyal nyata**: perlu limiter/headroom (AUD-xx). (4) Kedua sumber memakai clock graph PipeWire yang sama, sehingga **drift antar-clock perangkat nyata tidak diuji**.
