# ADR-0005: Pintasan global yang andal (REC-12, SET-05)

| | |
|---|---|
| **Status** | Diterima untuk implementasi. Perilaku portal **BELUM DIUJI** di sesi GNOME nyata; bukti manual di `docs/evidence/shortcuts/README.md`. Butir bertanda *menunggu pemilik* di §8 belum diputuskan. |
| **Tanggal** | 2026-12-20 |
| **Terkait** | PRD REC-12 (P0), SET-05, PLAT-01, PLAT-03, NTF-01, REC-11; ARCHITECTURE §4.6 "Pintasan" |

## 1. Masalah

Di 0.3.4 pintasan rekam (F12, Shift+F12, Ctrl+Shift+S) hanya berlaku saat jendela Recco aktif. Penyebab pastinya:
`recording.global_shortcuts` bernilai bawaan `false`, sehingga yang terpasang hanya akselerator GTK. REC-12 menuntut
pintasan bekerja saat jendela Recco tidak fokus. Saat pintasan global dinyalakan pun, sesinya rapuh:

- akhir aliran `Activated` (mis. `xdg-desktop-portal` dimulai ulang) tidak dilaporkan, sehingga UI tetap "Aktif";
- `Failed` tidak bisa dicoba ulang tanpa mengubah pengaturan atau membuka ulang Recco;
- tiap perubahan tombol menutup sesi dan membuat sesi baru;
- `ShortcutsChanged` tidak dipantau, sehingga tombol di UI bisa berbeda dari tombol yang dipegang sistem;
- dialog persetujuan muncul tanpa jendela induk;
- langganan `Activated` dibuat setelah `BindShortcuts`, dan tidak ada debounce;
- tidak ada umpan balik saat jendela Recco di belakang.

Acuan perilaku "seperti Bandicam" yang dipakai di sini hanya dua hal yang pasti: pintasan berlaku walau aplikasi lain
fokus, dan ada umpan balik saat mulai dan berhenti. Detail tombol bawaan Bandicam tidak dijadikan acuan.

## 2. Keputusan

1. **Bawaan hidup.** `recording.global_shortcuts` menjadi `auto | on | off`, bawaan `auto`. `auto` meminta portal
   bila ada, dan bila portal tidak ada hanya menampilkan status di halaman Pintasan tanpa toast. `on` sama, tetapi
   kegagalan juga ditampilkan sebagai toast. Skema konfigurasi naik ke 4. Migrasi dari v3: `false` → `auto`,
   `true` → `on`. Alasannya: di 0.3.4 nilai `false` hampir pasti nilai bawaan, bukan pilihan sadar, dan REC-12
   menuntut pintasan aktif. *Menunggu pemilik:* alternatifnya, pengguna lama tetap `off` dan hanya melihat ajakan.
2. **Onboarding sebelum dialog sistem.** Permintaan pertama ke portal hanya dikirim setelah pengguna menekan
   **Lanjutkan** di banner Beranda. Jawabannya disimpan (`recording.global_shortcuts_onboarding`: `pending`,
   `accepted`, `later`). Setelah `accepted`, peluncuran berikutnya meminta portal langsung. `later` menyembunyikan
   banner Beranda secara permanen, dan ajakan yang sama tetap tersedia di halaman Pintasan.
3. **Identitas jendela.** `BindShortcuts` dan `ConfigureShortcuts` menerima identitas jendela berformat portal
   (`wayland:<handle>`), diekspor UI lewat `gdk4-wayland`. Kontrak `MediaPlatform` hanya membawa string, jadi tidak
   ada tipe GTK yang bocor. Di X11 identitas kosong, dan dialog tetap muncul tanpa induk.
4. **Satu sesi seumur aplikasi.** Sesi portal dibuat sekali. Perubahan tombol dikirim sebagai `BindShortcuts`
   ulang pada sesi yang sama. Sesi baru hanya dibuat setelah sesi gagal atau berakhir: otomatis satu kali, lalu
   lewat tombol **Coba lagi**. Langganan `Activated` dan `ShortcutsChanged` dibuat sebelum `BindShortcuts`.
5. **Sistem sebagai sumber kebenaran tombol.** Tombol efektif sebuah aksi adalah tombol yang dilaporkan sistem bila
   tidak kosong; bila kosong, tombol konfigurasi Recco berlaku sebagai akselerator jendela; bila keduanya kosong,
   aksi itu tanpa pintasan. Saat pintasan global aktif, **Ubah…** membuka dialog sistem (`ConfigureShortcuts`,
   antarmuka versi 2) bila tersedia; bila tidak, ia menampilkan petunjuk lokasi pengaturan sistem. Dialog penangkap
   tombol Recco hanya dipakai saat pintasan global tidak aktif.
6. **Akhir sesi terlihat.** Kejadian baru `GlobalShortcutEvent::Ended(alasan)` membuat UI berpindah ke "Terputus"
   dengan tombol **Coba lagi**. `ShortcutsChanged` dikirim sebagai `Bound` baru.
7. **Debounce 300 ms per aksi** di sisi UI. Satu tekanan tidak boleh memicu dua toggle, walau portal mengirim dua
   sinyal berdekatan.
8. **Umpan balik di luar jendela lewat `GNotification`**, hanya untuk aksi yang dipicu pintasan global saat jendela
   Recco tidak aktif, dan hanya bila `ui.notifications` hidup. Notifikasi tidak memanggil `present()` dan tidak
   merebut fokus. Hitung mundur dikirim sebagai **satu** notifikasi berisi lamanya hitung mundur, bukan pembaruan per
   detik: GNOME menampilkan ulang spanduk tiap pembaruan, dan lima spanduk dalam lima detik lebih mengganggu daripada
   membantu.
9. **Jalan keluar CLI/D-Bus.** Aksi `app.toggle-record`, `app.pause`, `app.screenshot` diekspor lewat `GApplication`,
   dengan opsi `recco --toggle-record | --pause | --screenshot`. Instans kedua meneruskan perintah ke instans
   pertama lalu keluar. Bila Recco belum berjalan, ia dibuka dan perintah dijalankan seperti tombol UI. Ini tetap
   lewat dialog pemilih portal, jadi tidak pernah merekam tanpa persetujuan. Halaman Pintasan menampilkan perintah
   ini sebagai petunjuk untuk mengikatnya di pengaturan keyboard desktop.

## 3. Ditolak

- **evdev untuk pintasan.** Recco membaca evdev hanya selama merekam dengan overlay keystroke aktif. Memantau
  keyboard terus-menerus untuk menunggu pintasan adalah keputusan privasi yang berbeda (penyadapan global sepanjang
  aplikasi hidup) dan butuh akses grup `input`. Ditolak.
- **X11 grab.** Tidak berlaku di sesi Wayland target, dan memberi perilaku berbeda per sesi.
- **Membuat ulang sesi tiap tombol diganti.** Di GNOME, tombol yang diusulkan hanya dipakai saat pengikatan pertama,
  jadi sesi baru tidak mengubah tombol yang dipegang sistem. Yang berubah hanya: dialog persetujuan muncul lagi, dan
  UI menampilkan tombol yang tidak berlaku. **[verifikasi di GNOME 48+]**
- **Notifikasi hitung mundur per detik.** Alasannya di §2.8.

## 4. Pengujian

- Fungsi murni (tanpa GTK/D-Bus): `to_portal_trigger`, tombol efektif, debounce, mesin status sesi, keputusan `auto`,
  dan migrasi konfigurasi.
- Pengendali sesi diuji dengan `MediaPlatform` palsu: perubahan pengaturan lain tidak membuat sesi baru, perubahan
  tombol memicu rebind pada sesi yang sama, `Ended` mengubah status, dan `Activated` memanggil aksi tepat sekali.
- **Integrasi D-Bus palsu tidak dikerjakan.** Mesin ini tidak punya `dbus-run-session`, dan peniru
  `org.freedesktop.portal.Request`/`Session` yang setia pada perilaku GNOME (dialog, penolakan, `ShortcutsChanged`)
  lebih mahal daripada pengendali yang sudah diuji tanpa D-Bus. Celahnya ditutup uji sistem dan daftar bukti manual.
- Uji sistem `scripts/system-test-shortcuts.sh` menyuntik F12 lewat `ydotool` di sesi GNOME nyata. Skrip berhenti
  dengan pesan jelas bila alat itu tidak ada.

## 5. Risiko

- Portal `GlobalShortcuts` baru ada di GNOME 48. Di GNOME yang lebih lama, `auto` diam, dan jalan keluarnya CLI.
- GNOME dapat mengubah perilaku `preferred_trigger` dan `ShortcutsChanged`; semua butir bertanda **[verifikasi]** di
  §3 dan di daftar bukti belum dijalankan di perangkat.

## 6. Opsi latar (diusulkan, TIDAK diterapkan)

Menutup jendela kini menutup Recco, sehingga pintasan global ikut mati. Bandicam tetap berjalan di latar. Usulannya:
bila pintasan global aktif dan tidak sedang merekam, menutup jendela hanya menyembunyikannya (`Application::hold`).
Recco lalu meminta izin latar lewat portal Background (`RequestBackground`), dengan jalan keluar penuh lewat Ctrl+Q,
menu, dan daftar aplikasi latar GNOME. Dampaknya:

- S1-AC4 (keluar ≤ 3 s tanpa proses yatim) berubah makna, karena "tutup jendela" tidak lagi berarti keluar;
- S1-AC10 (RSS idle < 150 MB) berlaku sepanjang Recco di latar.

*Menunggu persetujuan eksplisit pemilik.*

## 7. Tidak dikerjakan di perubahan ini

- **Isyarat suara** (`ui.audio_cue`): ditunda. Butuh pemutaran lewat `MediaPlatform` yang dijamin tidak terekam di
  audio sistem. Itu perlu diuji di PipeWire nyata dengan rekaman audio sistem aktif, dan belum ada uji untuk itu.
- **Asisten custom keybinding GNOME lewat GSettings**: ditunda. Fitur ini menulis ke pengaturan sistem pengguna,
  jadi butuh keputusan pemilik dan uji pemulihan per jenis paket. Sementara itu, CLI dan petunjuk manual menutup
  kebutuhan yang sama.

## 8. Menunggu pemilik

1. Migrasi `false → auto` untuk pengguna lama (§2.1).
2. Isyarat suara: dikerjakan atau tidak, dan bawaan hidup atau mati (§7).
3. Opsi latar (§6).
4. Asisten GSettings (§7).
