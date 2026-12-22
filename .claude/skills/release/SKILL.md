---
name: release
description: Merilis versi baru Recco - naikkan versi, catatan perubahan, verifikasi, paket .deb, tag git, push, dan GitHub Release dengan aset. Pakai saat pengguna meminta rilis, tag, atau release (mis. "rilis 0.3.1", "push dengan tag dan release").
---

# Merilis Recco

Satu rilis = satu commit `chore(release): X.Y.Z`, satu tag beranotasi `vX.Y.Z`, dan satu GitHub Release berisi paket
`.deb` yang dibangun dari commit itu. Ikuti urutan di bawah; jangan melompati verifikasi.

## 0. Tentukan nomor versi (SemVer)

- **Patch** (0.3.0 -> 0.3.1): perbaikan bug, dokumentasi, skill, perkakas, tanpa fitur baru bagi pengguna.
- **Minor** (0.3.x -> 0.4.0): fitur atau perilaku baru yang terlihat pengguna.
- **Major**: perubahan yang memutus kompatibilitas (format config tanpa migrasi, dsb.). Belum dipakai sebelum 1.0.

Bila pengguna menyebut nomornya, pakai itu. Bila tidak, usulkan dengan alasan singkat.

## 1. Pastikan pohon kerja siap

```sh
git status --short          # perubahan yang belum di-commit?
git log --oneline origin/main..HEAD
```

- Perubahan fitur di-commit terpisah dulu (`feat(...)`, `fix(...)`), bukan dicampur ke commit rilis.
- Perubahan yang bukan buatanmu: tanyakan dulu apakah ikut rilis.
- Setiap perubahan untuk pengguna harus punya butir di `CHANGELOG.md` bagian `## [Belum dirilis]`, dalam Bahasa
  Indonesia, sebagai kalimat (bukan deretan kata kunci), di bawah `### Ditambahkan`, `### Diubah`, atau
  `### Diperbaiki`. Isi changelog juga tampil di halaman Tentang aplikasi (`crates/recco-ui-gtk/src/changelog.rs`).

## 2. Naikkan versi

Enam berkas, dalam satu commit rilis:

1. `Cargo.toml`: `version = "X.Y.Z"` di `[workspace.package]` (semua crate mewarisinya).
2. `Cargo.lock`: `bash -c 'source scripts/dev-env.sh && cargo update -w'`.
3. `README.md`: baris status `dalam pengembangan (X.Y.Z)`.
4. `packaging/arch/PKGBUILD` (`pkgver`) dan `packaging/rpm/recco.spec` (`Version`): versinya ditulis tangan.
5. `CHANGELOG.md` dan setiap `lang/{bahasa}/changelog.md` (rilis, bagian, dan jumlah butirnya harus sama; diuji):
   - Sisipkan `## [X.Y.Z] - YYYY-MM-DD` tepat di bawah `## [Belum dirilis]` (yang kini kosong).
   - Di daftar tautan di akhir berkas: ubah `[Belum dirilis]` menjadi `compare/vX.Y.Z...HEAD` dan tambahkan
     `[X.Y.Z]: https://github.com/kodinusdotid/recco/releases/tag/vX.Y.Z` di atas tautan versi sebelumnya.

## 3. Verifikasi

```sh
make verify          # fmt, check, clippy (-D warnings), uji, batas crate. Sekitar 2 menit.
```

Harus lulus seluruhnya. Jangan merilis dengan uji yang gagal atau dilewati.

## 4. Commit rilis, lalu bangun paket

Commit dulu, baru build, supaya `build-info.txt` mencatat commit rilis (bukan "dengan perubahan belum di-commit"):

```sh
git add Cargo.toml Cargo.lock README.md CHANGELOG.md packaging/arch/PKGBUILD packaging/rpm/recco.spec
git commit -m "chore(release): X.Y.Z"      # plus baris Co-Authored-By sesuai instruksi sesi
make build:release                          # dist/release/: recco, .deb, .deb.sha256, SHA256SUMS, build-info.txt
head -3 dist/release/build-info.txt         # versi dan commit harus cocok
```

`package-deb.sh` sudah memeriksa isi paket, maintainer script (`prerm`, `postrm`), dan checksum; peringatan
`dpkg-shlibdeps` tentang diversion libc6 sudah ada sejak awal dan boleh diabaikan.

## 5. Tag dan push

Tag beranotasi, pesan `Recco X.Y.Z`:

```sh
git tag -a vX.Y.Z -m "Recco X.Y.Z"
git push origin main vX.Y.Z
```

Push ke `main` dan tag adalah tindakan keluar: lakukan hanya bila pengguna meminta rilis atau push.

## 6. GitHub Release

Judul `Recco X.Y.Z`, lima aset dari `dist/release/`, catatan dari bagian changelog versi itu (judul `###` menjadi
`##`). Format catatan mengikuti rilis sebelumnya (`gh release view v<sebelumnya>`):

1. Satu kalimat ringkasan isi rilis + "Target: Ubuntu 26.10 dengan GNOME di Wayland."
2. `## Pasang`: `sha256sum -c recco_X.Y.Z_amd64.deb.sha256` dan `sudo apt install ./recco_X.Y.Z_amd64.deb`, lalu
   "Memperbarui dari versi sebelumnya cukup dengan perintah yang sama; pengaturan lama tetap dipakai."
3. `## Hapus`: `apt remove`, `apt purge`, `apt autoremove`; rekaman dan screenshot tidak pernah dihapus.
4. Tabel berkas (deb, sha256, binary `recco`, `SHA256SUMS`, `build-info.txt`).
5. Isi changelog versi itu.
6. `**Perubahan lengkap:** https://github.com/kodinusdotid/recco/compare/v<sebelumnya>...vX.Y.Z`

```sh
(cd dist/release && sha256sum -c --quiet SHA256SUMS)
gh release create vX.Y.Z --title "Recco X.Y.Z" --notes-file <catatan.md> --latest \
  dist/release/recco_X.Y.Z_amd64.deb dist/release/recco_X.Y.Z_amd64.deb.sha256 \
  dist/release/recco dist/release/SHA256SUMS dist/release/build-info.txt
```

Tulis berkas catatan di scratchpad, bukan di repo.

## 6a. AppImage dan artefak eksperimental (butuh persetujuan pemilik)

Aset di langkah 6 tetap lima berkas `.deb`. Yang berikut **tidak** dilampirkan kecuali pemilik menyetujuinya secara
eksplisit untuk rilis itu (ADR-0004 K2, K6); tanyakan, jangan menganggap persetujuan rilis sebelumnya berlaku:

- **AppImage slim** (`make build:appimage`, hanya di kontainer `debian:trixie` agar baseline glibc 2.41 terjaga;
  atau artefak job CI `appimage`). Aset: `Recco-X.Y.Z-x86_64.AppImage`, `.AppImage.zsync`, `.AppImage.sha256`.
  Periksa dulu `bash scripts/test-appimage.sh <AppImage>` lulus dan `build-info.txt` menyebut varian `slim`.
  Jangan pernah melampirkan varian `full` (memuat x264 dan libav).
- **Windows/macOS** (artefak job `windows-experimental` dan `macos-experimental`, berlabel
  `EKSPERIMENTAL-belum-diuji`). Bila disetujui, lampirkan sebagai pra-rilis atau dengan catatan tegas "Eksperimental,
  belum diuji di perangkat" di catatan rilis; jangan menyebutnya "berfungsi".

```sh
gh release upload vX.Y.Z dist/release/Recco-X.Y.Z-x86_64.AppImage dist/release/Recco-X.Y.Z-x86_64.AppImage.zsync \
  dist/release/Recco-X.Y.Z-x86_64.AppImage.sha256
```

Informasi pembaruan AppImage menunjuk `latest`: berkas `.zsync` harus ada di rilis yang sama dengan AppImage-nya.

## 7. Periksa hasil

```sh
gh release view vX.Y.Z --json assets -q '[.assets[].name]'
gh run list --limit 3
```

Workflow `.github/workflows/release.yml` seharusnya ikut membangun di kontainer Ubuntu 26.10 dan melampirkan `.deb`
serta checksum ke rilis yang sama. Sejak v0.2.1 run untuk tag gagal sebelum mulai (`startup_failure`, 0 detik),
jadi aset rilis saat ini hanya dari build lokal di langkah 4. Laporkan status itu ke pengguna; jangan mencoba
memperbaiki pengaturan Actions repo tanpa diminta.

## Bila ada yang salah

- **Tag sudah di-push tapi rilis belum dibuat:** cukup jalankan langkah 6.
- **Salah isi setelah tag di-push:** jangan memindahkan tag yang sudah publik. Perbaiki di commit baru dan rilis
  versi patch berikutnya.
- **`gh release create` gagal di tengah:** `gh release upload vX.Y.Z <berkas> --clobber` untuk aset yang kurang.
