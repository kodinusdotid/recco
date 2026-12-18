# S-7: ringkasan bukti (2026-12-19)

Tabel dan analisis lengkap: `docs/adr/ADR-0002-working-file-format-and-remux.md` §4a. **Status: IN PROGRESS.**

```
konfigurasi.mode                               N  pulih tail p50    p95   maks  remux s  seekable
fmp4_h264_aac.sigkill                         30  30/30     1.79   2.61   2.73     None     30/30
mkv_h264_aac.normal                           50  50/50     0.02   0.16   0.44     0.04     50/50
mkv_h264_aac.sigkill                          30  30/30     0.61   1.55    1.6     0.04     30/30
mkv_h264_aac_streamable.sigkill               30  30/30     1.01   1.61   1.67     0.04     30/30
mkv_vp9_opus.sigkill                          30  30/30     2.77   9.28  12.75     0.04     30/30
mp4_classic_h264_aac.sigkill                  10   0/10     None   None   None     None       0/0
run2_CONTAMINATED_registry-race.mkv_h264_aac_streamable.sigkill  30  20/30     1.01    1.6   1.62     0.03     19/20
```

Berkas:

| Berkas | Isi |
|---|---|
| `<konfigurasi>.<mode>.jsonl` | Satu baris per percobaan (kanonik, harness v2 kecuali `fmp4` dan `mp4_classic` yang tidak memakai remux) |
| `run1_harness-v1.*` | Run pertama dengan `queue` remux berbatas 1 s: **memperlihatkan deadlock remux** (bukan hasil produk) |
| `run2_CONTAMINATED_registry-race.*` | Arm `streamable` yang tercemar aktivitas saya sendiri (registry GStreamer ditulis ulang saat berjalan); **tidak dihitung** |
| `soak_10min.json` | Soak 600 s: sampel RSS/CPU/ukuran tiap 5 s, remux, rasio disk |
| `environment.txt`, `crash_matrix.py.snapshot` | Lingkungan dan salinan harness saat dijalankan |

Batasan penting: kill pada T 5–25 s (spesifikasi 5–300 s); sumber sintetis berentropi rendah (≈ 0,33 Mbps nyata); pemutar, hash paket, reset keras, disk penuh, 1 jam, Windows **tidak dijalankan**.
