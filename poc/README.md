# PoC / spike harness (BUKAN kode produksi)

Isi folder ini adalah skrip uji kecil untuk memvalidasi asumsi teknis di Phase 1 (lihat `docs/PRD.md` §26 dan `docs/adr/`).
Aturan:

- Tidak diimpor oleh, dan tidak boleh menjadi dependensi dari, kode aplikasi Recco.
- Setiap skrip menulis hasil mentah (JSONL/log) ke `docs/adr/evidence/<spike>/`.
- Encoder/codec yang dipakai di lab (mis. x264, FFmpeg-AAC) hanya untuk pengukuran. **Tidak** ada keputusan distribusi yang diambil dari penggunaannya di sini (lihat `docs/codec-licensing-matrix.md`).
- Hasil PoC hanya bernilai bukti untuk lingkungan yang tercatat pada berkas `environment.txt` di folder evidence terkait.


## Isi (per 2026-12-19)

| Folder | Spike | Skrip | Bukti |
|---|---|---|---|
| `a1/` | AI-1 A1 | `mutter_virtual_stream.py` (monitor virtual Mutter; tanpa menangkap layar pengguna) | `docs/adr/evidence/A1-mutter/` |
| `s1/` | S-1 (kapabilitas) | `portal_caps.sh` (baca-saja) | `evidence/S-1/` |
| `s7/` | S-7 | `crash_matrix.py`, `run_all.sh`, `run_v2.sh`, `soak.py`, `summarize.py`, `extras.py` (disk-penuh teremulasi, bitrate realistis + hash), `ptscompare.py` (PTS per paket), `player_check.html` | `evidence/S-7/` |
| `s9/` | S-9 | `pw_loopback_mix.sh`, `analyze_wav.py` | `evidence/S-9/` |
| `s-cursor/` | ADR-0003 opsi A | `s-cursor-probe` (Rust, proyek Cargo terpisah: portal + konsumen PipeWire, log meta kursor), `run_experiments.sh` (butuh pemilik), `summarize.py` | `docs/adr/evidence/S-cursor/` |
| `s16/` | S-14/S-16 | `encoder_inventory.sh`, `libva_probe.py` | `evidence/S-14/`, `evidence/S-16/` |

Beberapa skrip mengasumsikan folder codec lab sementara di luar repo (dengan `GST_PLUGIN_PATH`, `GST_REGISTRY` terpisah); folder itu **tidak** disertakan dan tidak boleh didistribusikan.
