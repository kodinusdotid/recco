#!/usr/bin/env bash
# Daftar paket sistem per keluarga distro, satu sumber untuk `make deps-*` dan job CI build-matrix.
# Pemakaian: scripts/deps.sh <debian|fedora|arch|opensuse> <build|runtime|mp4|install>
#   build    paket untuk `cargo build` (pustaka -dev, pkg-config, libclang untuk bindgen PipeWire)
#   runtime  paket agar rekaman berjalan (plugin GStreamer, portal)
#   mp4      encoder H.264 dan AAC untuk MP4/MOV (sebagian dari repositori pihak ketiga, lihat catatan)
#   install  perintah pemasangan build + runtime untuk ditampilkan
#
# Nama paket dicek di repositori tiap distro (2026-12-20). Yang ditandai [belum diverifikasi] belum pernah dipasang
# dalam uji; job CI build-matrix menjadi buktinya.
set -euo pipefail

family=${1:?keluarga distro: debian, fedora, arch, opensuse}
what=${2:?build, runtime, mp4, atau install}

case "$family" in
  debian)
    build="build-essential pkg-config libglib2.0-dev-bin libgtk-4-dev libadwaita-1-dev libgstreamer1.0-dev
      libgstreamer-plugins-base1.0-dev libpipewire-0.3-dev libclang-dev"
    runtime="gstreamer1.0-pipewire gstreamer1.0-plugins-base gstreamer1.0-plugins-good xdg-desktop-portal"
    mp4="gstreamer1.0-plugins-ugly gstreamer1.0-libav"
    cmd="sudo apt install"
    note=""
    ;;
  fedora)
    build="gcc pkgconf-pkg-config glib2-devel gtk4-devel libadwaita-devel gstreamer1-devel
      gstreamer1-plugins-base-devel pipewire-devel clang-devel"
    runtime="pipewire-gstreamer gstreamer1-plugins-base gstreamer1-plugins-good xdg-desktop-portal"
    mp4="gstreamer1-plugins-ugly gstreamer1-plugin-libav"
    cmd="sudo dnf install"
    note="gstreamer1-plugins-ugly (x264) ada di RPM Fusion; encoder AAC di gstreamer1-plugin-libav Fedora [belum diverifikasi]."
    ;;
  arch)
    build="base-devel pkgconf gtk4 libadwaita gstreamer gst-plugins-base pipewire clang"
    runtime="gst-plugin-pipewire gst-plugins-base gst-plugins-good xdg-desktop-portal"
    mp4="gst-plugins-ugly gst-libav"
    cmd="sudo pacman -S --needed"
    note=""
    ;;
  opensuse)
    build="gcc pkgconf glib2-devel gtk4-devel libadwaita-devel gstreamer-devel gstreamer-plugins-base-devel
      pipewire-devel clang-devel"
    runtime="gstreamer-plugin-pipewire gstreamer-plugins-base gstreamer-plugins-good xdg-desktop-portal"
    mp4="gstreamer-plugins-ugly gstreamer-plugins-libav"
    cmd="sudo zypper install"
    note="x264 (gstreamer-plugins-ugly) dan encoder AAC lengkap ada di repositori Packman [belum diverifikasi]."
    ;;
  *)
    echo "deps: keluarga tidak dikenal: $family (debian, fedora, arch, opensuse)" >&2
    exit 2
    ;;
esac

# Backend portal mengikuti desktop pengguna (GNOME: xdg-desktop-portal-gnome, KDE: -kde, wlroots: -wlr); hanya
# GNOME yang tervalidasi.
words() { printf '%s\n' "$1" | tr -s ' \n' '  ' | sed 's/^ //; s/ $//'; }
case "$what" in
  build) words "$build" ;;
  runtime) words "$runtime" ;;
  mp4) words "$mp4" ;;
  install)
    echo "Build:   $cmd $(words "$build")"
    echo "Runtime: $cmd $(words "$runtime") <backend portal desktop Anda, mis. xdg-desktop-portal-gnome>"
    echo "MP4:     $cmd $(words "$mp4")"
    [ -z "$note" ] || echo "Catatan: $note"
    ;;
  *)
    echo "deps: jenis tidak dikenal: $what (build, runtime, mp4, install)" >&2
    exit 2
    ;;
esac
