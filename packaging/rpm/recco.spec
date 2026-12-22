# Spec RPM Recco minimal. BELUM DIUJI: rpmbuild belum pernah dijalankan pada berkas ini.
# Nama paket mengikuti scripts/deps.sh (fedora). Encoder H.264 untuk MP4/MOV ada di RPM Fusion, jadi hanya disarankan.
#   rpmbuild -bb packaging/rpm/recco.spec --define "_sourcedir $PWD"
Name:           recco
Version:        0.5.1
Release:        1%{?dist}
Summary:        Perekam layar untuk desktop Linux (Wayland, PipeWire, GStreamer)
License:        MIT
URL:            https://github.com/kodinusdotid/recco

BuildRequires:  cargo, rust, gcc, pkgconf-pkg-config, clang-devel
BuildRequires:  glib2-devel, gtk4-devel, libadwaita-devel, gstreamer1-devel, gstreamer1-plugins-base-devel
BuildRequires:  pipewire-devel
Requires:       pipewire-gstreamer, gstreamer1-plugins-base, gstreamer1-plugins-good, xdg-desktop-portal
Recommends:     gstreamer1-plugin-libav
# Encoder perangkat keras (VA-API, NVENC).
Recommends:     gstreamer1-plugins-bad-free
# Font jam randik di watermark bar.
Recommends:     jetbrains-mono-fonts
Suggests:       gstreamer1-plugins-ugly

%description
Recco merekam layar, jendela, atau wilayah lewat portal ScreenCast dan PipeWire, dengan audio sistem dan mikrofon.

%build
cd %{_sourcedir}
cargo build --release --locked -p recco-linux

%install
cd %{_sourcedir}
install -Dm755 target/release/recco %{buildroot}%{_bindir}/recco
install -Dm644 data/linux/id.kodinus.recco.desktop %{buildroot}%{_datadir}/applications/id.kodinus.recco.desktop
install -Dm644 data/linux/id.kodinus.recco.metainfo.xml %{buildroot}%{_metainfodir}/id.kodinus.recco.metainfo.xml
mkdir -p %{buildroot}%{_datadir}/icons
cp -r data/linux/icons/hicolor %{buildroot}%{_datadir}/icons/

%files
%license %{_sourcedir}/LICENSE
%{_bindir}/recco
%{_datadir}/applications/id.kodinus.recco.desktop
%{_metainfodir}/id.kodinus.recco.metainfo.xml
%{_datadir}/icons/hicolor/*/apps/*
