# Bukti Slice 1: Application Skeleton (2026-12-19, Ubuntu 26.10, GNOME 51 Wayland)

Kriteria: `docs/ARCHITECTURE.md` §4.2. Berkas: `gates.txt` (build/lint/test/boundary), `system_test.txt` (uji sistem pada sesi nyata; skrip `scripts/system-test-slice1.sh`).

| ID | Hasil | Bukti / catatan |
|---|---|---|
| S1-AC1 | **LULUS** | `gates.txt`: fmt, clippy `-D warnings`, 29 tes, build debug dan release (biner release 1,9 MB) |
| S1-AC2 | **LULUS dengan batasan** | Nama D-Bus `id.kodinus.recco` dimiliki; log "jendela utama ditampilkan" (status Siap, tombol rekam nonaktif). **Batasan:** compositor menolak `GetWindows` (AccessDenied), sehingga keberadaan jendela di layar tidak diverifikasi secara terprogram; hanya dari log aplikasi dan bahwa dialog menu dapat dibuka tanpa galat |
| S1-AC3 | LULUS | Instans kedua keluar kode 0, satu proses tersisa, instans pertama memfokuskan jendela |
| S1-AC4 | LULUS | `app.quit` via D-Bus: 0,12 s, kode 0; SIGTERM: kode 0 ≤ 3 s; tidak ada proses yatim |
| S1-AC5 | LULUS | 17 tes unit store + sistem (default dibuat; skema 99 dicadangkan) |
| S1-AC6 | LULUS | Config korup pada peluncuran nyata: aplikasi tampil, cadangan berisi berkas asli, default sah, log memuat peringatan. **Batasan:** toast pemberitahuan di UI tidak diverifikasi secara terprogram |
| S1-AC7 | LULUS | Log ke stderr dan berkas; rotasi diuji unit; log berkas gagal dibuat tidak menjatuhkan aplikasi |
| S1-AC8 | **LULUS sebagian** | State machine: 7 tes unit (semua 19 transisi sah diterima, 62 lainnya ditolak). Kebijakan tombol rekam: 2 tes unit. **Batasan:** properti widget (tombol nonaktif, teks alasan) tidak diperiksa secara terprogram; hanya dari log `record_enabled=false` |
| S1-AC9 | LULUS (unit) | Tes memastikan laporan tidak memuat username, hostname, atau path rumah. Isi dialog tidak diperiksa visual |
| S1-AC10 | LULUS | Idle (setelah pemanasan 5 s): CPU 0,03–0,1%, RSS ≈ 113–115 MB (batas: <1%, <150 MB). *Catatan temuan:* pengukuran pertama gagal (2,37%) karena menyertakan startup debug; harness diperbaiki dengan pemanasan, bukan kriteria dilonggarkan; diukur ulang 5x pada debug dan release |
| S1-AC11 | LULUS | Tanpa soket INET |
| S1-AC12 | LULUS | `scripts/check-boundaries.py`; uji negatif (menambahkan `glib` ke store) terdeteksi |
| S1-AC13 | LULUS | Lint workspace `unwrap_used/expect_used/panic = deny` dan clippy lulus |
| S1-AC14 | **TIDAK DIVERIFIKASI** | Aksesibilitas (pembaca layar) belum diuji. Hanya tooltip/label dasar yang diberikan |

**Tidak ada peringatan GTK/GLib** pada stderr selama jalan penuh termasuk pembukaan dialog diagnostik dan tentang.

## Keterbatasan dan risiko yang dicatat

- Build memakai sysroot lokal tanpa root (`scripts/dev-sysroot.sh`); belum diuji dengan paket `-dev` sistem (OR-8).
- Tidak ada CI (Phase 0). Gerbang dijalankan manual.
- Navigasi: hanya satu halaman + menu (Diagnostik, Tentang, Keluar). Halaman tambahan sengaja tidak dibuat sebelum ada isinya (Slice 2: preview; Slice 5: library).
- Timestamp log berformat UTC.
- CLI/IPC selain single instance (PLAT-03 sisanya) belum ada.
