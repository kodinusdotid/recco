# Bukti uji manual: pintasan di luar jendela (REC-12, SET-05)

Keputusan: [ADR-0005](../../adr/ADR-0005-global-shortcuts.md). Lingkungan sasaran: Ubuntu 26.10, GNOME 48+ Wayland,
paket `.deb` atau `cargo build`. Sebelum mulai, pastikan portal tersedia:

```sh
gdbus introspect --session --dest org.freedesktop.portal.Desktop \
  --object-path /org/freedesktop/portal/desktop | grep -A2 GlobalShortcuts
```

Uji otomatis yang bisa dijalankan di sesi ini: `make system-test-shortcuts` (butuh `ydotool` dan `ydotoold`).

Status semua butir: **BELUM DIUJI**. Isi kolom Hasil dengan tanggal, versi Recco, versi GNOME, dan LULUS/GAGAL.

| # | Langkah | Hasil yang diharapkan | Hasil |
|---|---|---|---|
| 1 | Instalasi baru (tanpa `~/.config/recco`). Buka Recco, tekan **Lanjutkan** di ajakan Beranda, setujui dialog sistem. Fokuskan peramban, tekan F12. | Pemilih sumber sistem muncul; setelah memilih, rekaman mulai. Jendela Recco tidak maju ke depan. | BELUM DIUJI |
| 2 | Saat merekam dari butir 1, peramban masih fokus, tekan F12 lagi. | Rekaman berhenti dan berkas tersimpan. | BELUM DIUJI |
| 3 | Mulai rekaman, fokuskan aplikasi lain, tekan Shift+F12 dua kali. | Jeda, lalu lanjut. Satu tekanan = satu perubahan (tidak terpicu ganda). | BELUM DIUJI |
| 4 | Fokuskan aplikasi lain, tekan Ctrl+Shift+S. | Screenshot tersimpan. | BELUM DIUJI |
| 5 | Minimalkan Recco, tekan F12. | Sama seperti butir 1. | BELUM DIUJI |
| 6 | Pindahkan Recco ke ruang kerja lain, kembali ke ruang kerja pertama, tekan F12. | Sama seperti butir 1. | BELUM DIUJI |
| 7 | Putar video layar penuh atau game di depan, tekan F12 dua kali. | Rekaman mulai dan berhenti; aplikasi layar penuh tidak keluar dari layar penuh. | BELUM DIUJI |
| 8 | Saat pintasan aktif, jalankan `systemctl --user restart xdg-desktop-portal`. Buka halaman Pintasan. | Recco mencoba sekali lagi otomatis. Bila tetap gagal, status menampilkan pesan terputus dan tombol **Coba lagi**; menekannya memulihkan status Aktif. | BELUM DIUJI |
| 9 | Ganti tombol "Mulai atau hentikan rekaman" di Pengaturan, Keyboard, Lihat dan Ubah Pintasan, lalu kembali ke Recco. | Label tombol di halaman Pintasan ikut berubah dan bertanda "Dari sistem". | BELUM DIUJI |
| 10 | Hapus izin (atau gunakan pengguna baru), tekan **Lanjutkan**, lalu tolak dialog sistem. | Pintasan dalam jendela tetap bekerja; halaman Pintasan menampilkan alasan, **Coba lagi**, dan grup perintah `recco --toggle-record`. | BELUM DIUJI |
| 11 | Ikat F12 ke aplikasi lain di Pengaturan GNOME lebih dulu, lalu izinkan Recco. | Dialog sistem menampilkan bentrok atau tombol lain; label di Recco mengikuti tombol yang diberikan sistem. | BELUM DIUJI |
| 12 | Notifikasi hidup (Umum). Fokuskan aplikasi lain, tekan F12, pilih sumber, tunggu hitung mundur, tekan F12 lagi. | Satu notifikasi diperbarui: hitung mundur, Merekam, Dihentikan; ditarik setelah berkas selesai. Fokus tetap di aplikasi lain. | BELUM DIUJI |
| 13 | Pasang 0.3.4 dengan sakelar "Juga saat Recco tidak aktif" mati, lalu perbarui. Ulangi dengan sakelar hidup. | Mati: mode Otomatis dan ajakan muncul di Beranda. Hidup: mode Hidup, tanpa ajakan, pintasan langsung diminta. | BELUM DIUJI |
| 14 | Setel mode Mati. Dengan jendela Recco fokus, tekan F12, Shift+F12, Ctrl+Shift+S. | Ketiganya bekerja seperti 0.3.4; tidak ada dialog sistem. | BELUM DIUJI |

Tambahan untuk jalan keluar CLI (PLAT-03 sebagian):

| # | Langkah | Hasil yang diharapkan | Hasil |
|---|---|---|---|
| C1 | Recco terbuka. Jalankan `recco --toggle-record` dari terminal. | Proses keluar dengan kode 0; Recco memulai rekaman seperti menekan tombol rekam. | BELUM DIUJI |
| C2 | Recco tertutup. Jalankan `recco --toggle-record`. | Recco terbuka dan pemilih sumber sistem tampil; tidak merekam tanpa persetujuan. | BELUM DIUJI |
