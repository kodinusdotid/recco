# Makefile pengembangan Recco (GNU Make). Daftar target: make help
#
# Setiap perintah cargo dijalankan setelah `source scripts/dev-env.sh`, yang hanya mengubah lingkungan bila
# sysroot lokal (.dev-sysroot atau $RECCO_SYSROOT) ada; tanpa sysroot, pustaka sistem yang dipakai.
# Variabel dapat diganti dari baris perintah, mis.: make build BUILD_PROFILE=release CARGO=cargo-1.92

SHELL := bash
.SHELLFLAGS := -eu -o pipefail -c
.DEFAULT_GOAL := help
MAKEFLAGS += --no-print-directory

CARGO         ?= cargo
APP_NAME      ?= recco
PACKAGE       ?= recco-linux
BUILD_PROFILE ?= dev
CARGO_FLAGS   ?=
RUN_ARGS      ?=

# Folder keluaran cargo untuk sebuah profil (profil `dev` memakai target/debug).
profile_dir = $(if $(filter dev,$(1)),debug,$(1))
TARGET_DIR  ?= target
DIST_DIR    ?= dist/release
ENV         := source scripts/dev-env.sh &&

.PHONY: help check fmt fmt-fix clippy test test-verbose test-pipewire build build-release build\:release build\:appimage test-appimage run run-release \
        verify boundaries audit deps deps-debian deps-fedora deps-arch deps-opensuse system-test system-test-shortcuts install-desktop uninstall-desktop sysroot clean

##@ Development
help: ## Tampilkan daftar target
	@awk '/^##@/ {printf "\n%s\n", substr($$0, 5)} \
		/^[a-zA-Z_][a-zA-Z_\\:-]*:.*## / { \
			i = index($$0, " ## "); name = substr($$0, 1, i - 1); \
			gsub(/\\:/, "\001", name); sub(/:.*/, "", name); gsub(/\001/, ":", name); \
			printf "  %-18s %s\n", name, substr($$0, i + 4)}' $(MAKEFILE_LIST)
	@echo

check: ## cargo check untuk semua crate dan target
	$(ENV) $(CARGO) check --workspace --all-targets $(CARGO_FLAGS)

fmt: ## Periksa format kode (tanpa mengubah berkas)
	$(CARGO) fmt --all --check

fmt-fix: ## Rapikan format kode
	$(CARGO) fmt --all

clippy: ## Clippy, peringatan dianggap galat
	$(ENV) $(CARGO) clippy --workspace --all-targets $(CARGO_FLAGS) -- -D warnings

test: ## Uji otomatis (tanpa layar, mikrofon, atau portal)
	$(ENV) $(CARGO) test --workspace $(CARGO_FLAGS)

test-verbose: ## Uji otomatis dengan keluaran lengkap
	$(ENV) $(CARGO) test --workspace $(CARGO_FLAGS) -- --nocapture --test-threads=1

test-pipewire: ## Uji di PipeWire nyata: audio (sink virtual sementara) dan Sekitar Tetikus (node video uji); tanpa layar/mikrofon
	$(ENV) $(CARGO) test -p recco-platform-linux audio_independence $(CARGO_FLAGS) -- --ignored --test-threads=1
	$(ENV) $(CARGO) test -p recco-platform-linux follow_tests $(CARGO_FLAGS) -- --ignored --test-threads=1

##@ Build
build: ## Build pengembangan (BUILD_PROFILE=dev)
	$(ENV) $(CARGO) build -p $(PACKAGE) --profile $(BUILD_PROFILE) $(CARGO_FLAGS)

build-release: ## Build rilis yang dioptimalkan (binary saja)
	$(ENV) $(CARGO) build -p $(PACKAGE) --release $(CARGO_FLAGS)

build\:release: ## Build rilis + paket .deb, checksum SHA-256, dan pemeriksaan paket di dist/release
	$(ENV) $(CARGO) build -p $(PACKAGE) --release --locked $(CARGO_FLAGS)
	bash scripts/package-deb.sh $(TARGET_DIR)/release/$(APP_NAME) $(DIST_DIR)

build\:appimage: ## AppImage x86_64 + .zsync, checksum, dan uji isi di dist/release (RECCO_APPIMAGE_CODECS=slim|full)
	$(ENV) $(CARGO) build -p $(PACKAGE) --release --locked $(CARGO_FLAGS)
	bash scripts/package-appimage.sh $(TARGET_DIR)/release/$(APP_NAME) $(DIST_DIR)
	bash scripts/test-appimage.sh $$(ls -t $(DIST_DIR)/Recco-*.AppImage | head -n1)

test-appimage: ## Uji AppImage terbaru di dist/release; CONTAINERS=1 untuk uji di kontainer distro (docker/podman)
	bash scripts/test-appimage.sh $(if $(CONTAINERS),--containers) $$(ls -t $(DIST_DIR)/Recco-*.AppImage | head -n1)

run: build ## Build lalu jalankan Recco
	$(ENV) $(TARGET_DIR)/$(call profile_dir,$(BUILD_PROFILE))/$(APP_NAME) $(RUN_ARGS)

run-release: build-release ## Build rilis lalu jalankan
	$(ENV) $(TARGET_DIR)/release/$(APP_NAME) $(RUN_ARGS)

##@ Quality Assurance
verify: fmt check clippy test boundaries ## fmt, check, clippy, uji, dan batas crate berurutan

boundaries:
	python3 scripts/check-boundaries.py

audit: ## Periksa advisory keamanan dependensi (cargo-audit)
	@if ! $(CARGO) audit --version >/dev/null 2>&1; then \
		echo "cargo-audit belum terpasang. Pasang dengan: $(CARGO) install cargo-audit --locked" >&2; \
		exit 1; \
	fi
	$(CARGO) audit

system-test: build ## Uji sistem Slice 1 (membuka jendela Recco di sesi GNOME ini, sekitar 1 menit)
	$(ENV) bash scripts/system-test-slice1.sh

system-test-shortcuts: build ## Uji sistem pintasan di luar jendela (sesi GNOME 48+ nyata, butuh ydotool/ydotoold)
	$(ENV) bash scripts/system-test-shortcuts.sh

deps: ## Tampilkan dependensi sistem dan alat yang dibutuhkan
	@echo "Rust $$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml) atau lebih baru (rustup, cargo, rustfmt, clippy)"
	@echo
	@echo "Build (Ubuntu 26.10):"
	@echo "  sudo apt install build-essential pkg-config libglib2.0-dev-bin libgtk-4-dev libadwaita-1-dev \\"
	@echo "    libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev libpipewire-0.3-dev libclang-dev"
	@echo "  Tanpa sudo: make sysroot, lalu target make lain memakainya otomatis."
	@echo
	@echo "Runtime (perekaman):"
	@echo "  sudo apt install gstreamer1.0-pipewire gstreamer1.0-plugins-base gstreamer1.0-plugins-good \\"
	@echo "    xdg-desktop-portal-gnome"
	@echo "  MP4 (H.264 + AAC), opsional: sudo apt install gstreamer1.0-plugins-ugly gstreamer1.0-libav"
	@echo
	@echo "Alat opsional: cargo-audit (make audit), python3 (make verify), desktop-file-utils (make install-desktop)"
	@echo
	@echo "Distro lain: make deps-debian, deps-fedora, deps-arch, deps-opensuse (hanya Ubuntu 26.10 yang tervalidasi)"

deps-debian: ## Paket build dan runtime untuk Debian/Ubuntu
	@bash scripts/deps.sh debian install

deps-fedora: ## Paket build dan runtime untuk Fedora (belum divalidasi)
	@bash scripts/deps.sh fedora install

deps-arch: ## Paket build dan runtime untuk Arch (belum divalidasi)
	@bash scripts/deps.sh arch install

deps-opensuse: ## Paket build dan runtime untuk openSUSE (belum divalidasi)
	@bash scripts/deps.sh opensuse install

##@ Packaging
# Paket .deb: `make build:release` (lihat scripts/package-deb.sh). Target di bawah hanya integrasi desktop untuk
# build pengembangan.
install-desktop: build ## Pasang id.kodinus.recco.desktop ke ~/.local/share/applications (build dev)
	bash scripts/install-desktop-entry.sh

uninstall-desktop: ## Hapus berkas .desktop build dev
	bash scripts/install-desktop-entry.sh --uninstall

##@ Maintenance
sysroot: ## Unduh paket -dev ke .dev-sysroot tanpa root (apt-get download)
	bash scripts/dev-sysroot.sh

clean: ## Hapus hasil build cargo (folder target)
	$(CARGO) clean
