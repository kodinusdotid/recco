# Ikon Recco

Ikon berasal dari [Font Awesome Free](https://fontawesome.com) 7.3.1, © Fonticons, Inc., dilisensikan di bawah
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Perubahan: hanya `viewBox` dan data path yang diambil,
viewBox dibuat persegi (isi dipusatkan), dan atribut `fill` dihapus agar GTK mewarnai ikon sesuai tema. Komentar
atribusi Font Awesome dipertahankan di setiap berkas.

Jangan menyunting SVG secara manual. Untuk menambah atau mengganti ikon, ubah daftar `ICONS` di
`scripts/import-fa-icons.py`, jalankan dengan direktori paket npm `@fortawesome/fontawesome-free`, lalu tambahkan
konstantanya di `src/icons.rs`.

Pengecualian: ikon aplikasi Recco (`scalable/apps/id.kodinus.recco.svg` di GResource) bukan dari Font Awesome dan
tidak disalin ke folder ini. Sumbernya satu berkas, `data/linux/icons/hicolor/scalable/apps/id.kodinus.recco.svg`,
yang dirujuk langsung oleh `icons.gresource.xml` dan dipasang ke tema hicolor.
