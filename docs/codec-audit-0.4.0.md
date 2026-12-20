# Codec licensing, patents, and distribution: audit of Recco 0.4.0

| | |
|---|---|
| **Status** | Audit and recommendations. **Not legal advice, not a decision.** Nothing in the repository was changed by this audit. |
| **Project license** | Recco stays **MIT**. GPL or LGPL components inside one distribution channel (e.g. the AppImage) create obligations for that channel; they do not change the license of Recco's own code. |
| **Date** | 2026-12-20 |
| **Audited artifacts** | `main` at `98390cb` (tag `v0.4.0`); `dist/release/recco_0.4.0_amd64.deb`; `dist/release/Recco-0.4.0-x86_64.AppImage` (slim, built locally on Ubuntu 26.10, **not published**) |
| **Builds on** | `PATENT_AND_LICENSING.md` and `CODECS.md` on branch `feat/lisensi-codec` (same date, pre-AppImage). Where this audit disagrees, this one reflects 0.4.0. |
| **Related** | `docs/codec-licensing-matrix.md` (L-1), ADR-0002, ADR-0004 (K2, K4), PRD §18 |

Labels: **[F]** fact with a cited source, **[Obs]** observed on the audit host or inside the artifacts, **[unverified]**
not confirmed from a primary source, **[Interp]** the auditor's reading of a license or legal situation, widely held
but **not confirmed by counsel**, **[Legal]** needs qualified legal review (collected in §8).

How to read the sections: §2 and §4 are confirmed technical findings about the 0.4.0 artifacts. §3 explains the
licensing concepts and marks interpretations. §5 to §7 are recommendations. §8 lists the questions for counsel, and
§9 the owner's decisions.

Three questions are kept apart throughout, because answering one does not answer the others:

1. **Copyright licensing** (MIT, GPL, LGPL, BSD): what the code's authors allow.
2. **Redistribution obligations**: duties that arise only when someone *distributes* a copy (notices, license texts,
   corresponding source).
3. **Patent licensing** for the compression standards (H.264/AVC, AAC, HEVC, and also VP9/AV1): a separate set of
   rights held by other parties. Complying with the GPL grants no patent license, and an open-source implementation
   does not by itself remove patent obligations.

## 1. Summary

- **Recco itself contains no codec.** The `recco` binary links GStreamer and asks for encoder *elements* by name at
  runtime. It does not link x264, FFmpeg, OpenH264, or any AAC library, and never runs an `ffmpeg` executable. [Obs]
- **The `.deb` distributes none of those components.** It carries one binary, a desktop file, an icon, and
  `copyright`. x264 and FFmpeg arrive as Ubuntu packages the user's package manager installs (hard `Depends` since
  0.3.3). [Obs]
- **The AppImage is different: it distributes about 100 third-party libraries**, including LGPL and some
  GPL-2.0-or-later ones, even in the "slim" variant (§4.2). That creates source-code obligations **before any codec
  question arises**. The slim AppImage has not been published, so nothing is out of compliance today [Interp].
- **H.264 does not require Recco to buy a commercial license by default** [Interp]. x264 is GPL-2.0-or-later [F],
  and MIT code may be combined with GPL code [Interp]. A commercial x264 license is only needed by someone who wants to
  ship x264 under non-GPL terms, which Recco does not. The open question for H.264 is the **patent** license (Via LA AVC pool), and whether
  Kodinus, as a free distributor, owes anything under it [Legal].
- **AAC is the harder patent question**: the Via LA AAC page lists no free tier [F]. Bundling an AAC encoder is
  the decision with the most patent exposure.
- **Recommended direction:** keep MIT; keep the `.deb` on system codecs exactly as now; publish the AppImage with
  VP9/Opus by default and H.264 only through host-provided paths (VA-API/NVENC drivers, a host-installed OpenH264
  binary); do not bundle x264 or AAC until counsel answers Q4 and Q5; fix the existing notice and source-offer gaps
  first (§7).

## 2. Dependency and license matrix

### 2.1 Codec-related components

"How it reaches the user" is the decisive column for obligations: only rows marked **bundled** are distributed by
Kodinus.

| Component | Role in Recco | Copyright license | `.deb` 0.4.0 | AppImage slim 0.4.0 | Source |
|---|---|---|---|---|---|
| GStreamer core, `-base`, `-good` | pipeline, muxers (`matroskamux`, `webmmux`, `mp4mux`, `qtmux`), `vp8enc`/`vp9enc`, `opusenc`, `vorbisenc`, `flacenc` | LGPL-2.0+/2.1+ per file | host package (Depends) | **bundled** (28 plugins) | [Obs] Debian `copyright` files; [F] GStreamer licensing appendix |
| `x264enc` plugin (`-ugly`) | H.264 software encoder | plugin reports `GPL` | host package (Depends) | not bundled | [Obs] `gst-inspect-1.0 x264` |
| libx264 | H.264 software encoder | **GPL-2.0-or-later**, also offered commercially by its authors | host package (pulled by `-ugly`) | not bundled (checked by `test-appimage.sh`) | [F] `x264.c` header, videolan.org/developers/x264.html |
| `gst-libav` (`avenc_aac`) | AAC encoder | plugin LGPL, loads `libavcodec` | host package (Depends) | not bundled | [Obs] |
| libavcodec (Ubuntu 26.10 build) | used by `avenc_aac` | **GPL-2.0-or-later build** (`--enable-gpl`, links libx264 and libx265) | host package | not bundled | [Obs] `strings`/`ldd` on `libavcodec.so.62` |
| `openh264enc` plugin (`-bad`) + libopenh264 | H.264 software encoder, 2nd choice | plugin LGPL; library source BSD-2-Clause; Cisco binary carries a conditional AVC patent license | host only if installed (Suggests `-bad`) | not bundled | [F] openh264.org/BINARY_LICENSE.txt |
| `fdkaacenc` | AAC encoder candidate | FDK AAC license: **explicitly grants no patent license**; Debian treats it as non-free | not provided by Ubuntu main [unverified] | not bundled | [F] Debian copyright for fdk-aac; Fedora legal issue #52 |
| `voaacenc` | AAC encoder candidate | Apache-2.0 (VisualOn code) [unverified] | host only if installed | not bundled | |
| `vah264enc` / `vah265enc` / `vavp9enc` (`va` plugin) | GPU encoding through VA-API | plugin LGPL; encoding done by host driver (Mesa, intel-media-driver) | host only if installed | not bundled (not on build host) | [Obs] |
| `nvh264enc` (`nvcodec` plugin) | NVENC | plugin LGPL; loads the NVIDIA driver's library at runtime | host only if installed | not bundled | [Obs] |
| libvpx | VP8/VP9 | BSD-3-Clause | host package | **bundled** | [Obs] |
| libopus, libvorbis, libogg | Opus, Vorbis | BSD-style | host package | **bundled** | [Obs] |
| libFLAC | FLAC (muxer side) | library LGPL-2.1+ / BSD-3, tools GPL-2+ | host package | **bundled** | [Obs] |
| x265, AV1 encoders | candidates only | x265 GPL-2.0+; libaom/SVT-AV1 BSD | host only | not bundled | [Obs] |

macOS and Windows code lists `vtenc_h264`/`atenc` (Apple VideoToolbox/AudioToolbox) and `mfh264enc` (Media
Foundation). These use encoders shipped with the OS. Both ports are experimental and have never been distributed.

### 2.2 Recco's own code and statically linked crates

| Item | Finding |
|---|---|
| Recco license | MIT in `Cargo.toml`, README, and `data/linux/deb/copyright`. **No `LICENSE` file exists on `main`.** One is drafted on `feat/lisensi-codec` (decision D2 pending). [Obs] |
| Rust crates in the binary | 154 crates (`cargo tree -p recco-linux -e normal --locked` at `98390cb`). Licenses from `cargo metadata`: 61 MIT, 67 MIT OR Apache-2.0, 14 Apache-2.0 OR MIT, and the rest dual- or triple-licensed with MIT, Zlib, BSD-3-Clause, Unlicense, or Unicode-3.0. Every one offers a permissive option; each has an MIT, BSD, or Zlib option, which the auditor reads as compatible with GPL-2.0 combination [Interp]. Their license texts are **not shipped** in the `.deb` or the AppImage. [Obs] |
| Font Awesome icons (embedded) | CC BY 4.0, needs attribution; not mentioned in the `.deb` `copyright`. [Obs] |
| GTK 4, libadwaita, GLib, Pango, Cairo | LGPL-2.1+ (Cairo LGPL-2.1 or MPL-1.1). Host packages in the `.deb`; bundled in the AppImage. |

### 2.3 Linking model

| Component | How it is joined to Recco |
|---|---|
| Rust crates | statically linked into `recco` |
| GTK, libadwaita, GLib, GStreamer core/base libraries, PipeWire | dynamically linked (`NEEDED` entries; 20 in total) |
| Every encoder and muxer | **not linked**: GStreamer loads plugin modules at runtime by element name; each plugin then loads its own library (libx264, libavcodec, libvpx, ...) |
| GPU encoders | plugin loads host driver libraries (libva + driver, libnvidia-encode) |
| `ffmpeg` / `ffprobe` executables | never used |

Runtime loading matters for copyright analysis (whether something is a "combined work" is a legal question
[Legal Q6]), but it does not change who *distributes* a component, which is what triggers the obligations below.

## 3. GPL/LGPL compliance vs. patent licensing

| | Copyright licenses (GPL/LGPL/MIT) | Patent licenses (AVC, AAC, HEVC, VP9/AV1 pools) |
|---|---|---|
| Who grants it | the code's authors | patent holders, often through pools (Via LA, Access Advance, Sisvel) |
| Triggered by | distributing copies (GPL/LGPL), or including the code at all (MIT notice) [Interp] | making, selling, distributing, or using a product that practices the standard, depending on the pool's terms and the jurisdiction |
| Satisfied by | notices, license texts, corresponding source (or a written offer), allowing relinking for LGPL | a patent license, a royalty-free grant from the holders, expiry, or the patent not being in force in the relevant country |
| Does open source help? | yes, that is the point of these licenses | **no automatic effect.** x264's GPL license says nothing about H.264 patents, and FDK AAC's license explicitly excludes them [F] |

Consequences for Recco:

- **GPL compliance never "clears" H.264 or AAC** [Interp; consistent with FFmpeg's own patent FAQ, F]. A fully GPL-compliant AppImage with x264 can still carry an AVC
  patent question.
- **Via LA's AAC page draws a line between products** [F]: "Licensee's products that are not end-user products
  (e.g. components or implementations) are not covered", and the party incorporating such a component into an
  end-user product is the one that needs the license. Whether a free desktop app or an AppImage counts as an
  end-user product is part of Q5.
- **Not shipping a codec moves the patent question to whoever distributes it** [Interp]. For the `.deb`, x264 and libavcodec
  come from Ubuntu's archive, so Kodinus does not distribute them. Whether depending on them creates any
  obligation for Kodinus is Q6 [Legal]; this audit does not conclude that it is risk-free.
- **"Royalty-free" positioning is not a guarantee.** VP8, VP9, AV1, Opus, Vorbis, and FLAC are promoted as
  royalty-free by their developers. Yet Sisvel has run licensing programs for VP9 and AV1 since 2019, aimed at
  consumer devices, with published per-device rates. Reports say content is not covered [F, secondary sources;
  primary terms on sisvel.com not read in this audit]. Whether those programs could apply to a free software
  encoder is [Legal Q11].

## 4. What each artifact actually distributes

### 4.1 `.deb` 0.4.0

- Contents: `/usr/bin/recco`, `.desktop`, SVG icon, `/usr/share/doc/recco/copyright` (MIT). [Obs]
- `Depends` include `gstreamer1.0-plugins-ugly` (x264enc) and `gstreamer1.0-libav` (avenc_aac). They became hard
  dependencies in 0.3.3, so that `--no-install-recommends` installs still get MP4. Ubuntu distributes these
  packages, not Kodinus.
- **Gaps:** no Rust crate license texts; no Font Awesome attribution. Both are copyright-notice gaps, not codec
  issues.

### 4.2 AppImage slim 0.4.0 (unpublished)

- 28 GStreamer plugins and 125 other shared-library files from 97 packages, each package with its Ubuntu
  `copyright` file under `usr/share/doc/` (linuxdeploy copies them). [Obs]
- No libx264, libavcodec, libx265, or libfdk-aac; `test-appimage.sh` enforces this. [Obs]
- **GPL-2.0-or-later-only libraries are already inside:**
  - `libjbig0`, needed through `libgtk-4` → `libtiff`, so it cannot be removed without dropping GTK's TIFF support;
  - `liblzo2-2`, needed only by `libcairo-script-interpreter`, which Recco does not use. [Obs]
- **Consequence** [Interp]: publishing even the slim AppImage means distributing GPL and LGPL object code. That
  requires the corresponding source for those libraries (GPL-2.0 §3, LGPL-2.1 §6), either published alongside the
  AppImage or through a written offer. **No source arrangement exists yet.** This was not known when ADR-0004 called slim
  "publishable" (meaning "free of the codec licensing doubts in L-1"). It remains publishable once sources are
  provided.
- **H.264 is not available at all in slim.** AppRun deliberately loads only bundled plugins (ADR-0004 K4), and the
  build host had no `va`/`nvcodec` plugins. Auto therefore records WebM (VP9 + Opus), and an explicit MP4 choice is
  refused with a reason. This works as designed, but it conflicts with the goal of keeping H.264 available where
  appropriate (§6).
- The local build has a glibc 2.43 baseline. A published build should come from `debian:trixie`; that also changes
  which source packages must be offered.

### 4.3 Flatpak manifest (never built)

The manifest bundles no codecs. H.264 and AAC would come from the runtime's codec extension, which Flathub
distributes separately. That extension is `org.freedesktop.Platform.codecs-extra`, successor to `ffmpeg-full`,
built from source with libx264 and libx265 [F, secondary sources]. This keeps the distribution of x264 and AAC with
the runtime maintainers.

## 5. Feasibility: shipping Recco without bundled patent-sensitive codecs

**Technically feasible, and already how 0.4.0 works.**

| Channel | H.264 available? | AAC available? | Who distributes the encoder |
|---|---|---|---|
| `.deb` (Ubuntu 26.10) | yes: x264 by default; VA-API/NVENC/OpenH264 if installed | yes, `avenc_aac` | Ubuntu archive |
| AppImage slim, as built | **no** | no | n/a |
| AppImage slim + host-path changes (§7, C4 and C5) | yes, if the user's system has a GPU encoder driver or OpenH264 | no | GPU vendor / distro / Cisco |
| Flatpak | yes, through `codecs-extra` | yes | Flathub / runtime maintainers |

**System codecs vs. bundling:**

| | System-provided | Bundled in Recco's artifacts |
|---|---|---|
| Copyright obligations for Kodinus | none for the codec itself | source + notices for every GPL/LGPL component |
| Patent position for Kodinus [Interp] | another party distributes the encoder (open question Q6) | Kodinus is the distributor of an encoder product (Q4, Q5) |
| User experience | depends on what is installed; Recco already explains what is missing, per distro | works the same everywhere |
| Maintenance | none | rebuilds for security fixes in x264/FFmpeg |
| Fit with "no network" (NFR-S3) | yes | yes |

## 6. Recommended codec configuration

**No default is changed by this audit.** Changes to defaults need your approval (item 8 of the request).

| Channel | Recommended default | H.264 | AAC | Change from 0.4.0 |
|---|---|---|---|---|
| `.deb` | Auto as today: MP4 with H.264 (GPU, then x264, then OpenH264) + AAC; falls back to WebM VP9 + Opus with a visible notice | system x264 and GPU encoders | system `avenc_aac` | **none** |
| AppImage (public) | WebM VP9 + Opus (what slim already does) | optional, host-provided only: bundle the `va` and `nvcodec` plugins, which load host drivers (ADR-0004 K4 already allows this); optionally the `openh264` plugin without libopenh264, so it loads only when the user's distro installed Cisco's binary [unverified: soname compatibility across distros] | none | packaging only, after approval |
| AppImage "full" (x264 + AAC) | keep local-only, as ADR-0004 K2 already says | bundled x264 | bundled `avenc_aac` | none until Q3 to Q5 are answered |
| Flatpak | same Auto as `.deb` | `codecs-extra` | `codecs-extra` | n/a (unreleased) |

H.264 without AAC in the AppImage means H.264 recordings with audio land in MKV (H.264 + Opus). The container rules
in `container_supports` keep MP4/MOV to H.264/H.265 + AAC (or no audio). This audit does not propose changing that
matrix.

**Open-source alternatives, compared:**

| Codec | Encoder in Recco | Copyright license | Patent picture | Notes |
|---|---|---|---|---|
| VP9 | `vp9enc` (libvpx) | BSD-3 | developer royalty-free grant; Sisvel pool exists (Q11) | current AppImage default; CPU-heavy at 1080p60 |
| VP8 | `vp8enc` (libvpx) | BSD-3 | developer royalty-free grant | fallback; lower quality per bit |
| AV1 | not on `main` (added on `feat/lisensi-codec`) | BSD (libaom, SVT-AV1) | AOM royalty-free grant; Sisvel pool exists (Q11) | software encoding speed for real-time capture unmeasured |
| Opus / Vorbis | `opusenc` / `vorbisenc` | BSD-style | promoted as royalty-free | Opus is the default audio for WebM |
| FLAC | `flacenc` | BSD-3 / LGPL | promoted as royalty-free | lossless; large files |
| H.264 via OpenH264 | `openh264enc` | BSD-2 source | Cisco's AVC patent license covers **only its own binaries, downloaded separately to the end user's device** [F] | cannot be bundled under Cisco's terms; fine when the distro provides it |

## 7. Concrete changes (proposed, none applied)

Grouped by whether they need a decision. Codec defaults and functionality are untouched in every item.

**A. Notice and source gaps (no codec impact; recommended before the next public artifact):**

- **C1.** Add `LICENSE` (MIT) at the repository root. Decision D2: the text is ready on `feat/lisensi-codec`.
- **C2.** Generate third-party notices for the statically linked Rust crates (the inventory script exists on
  `feat/lisensi-codec`) and install them into `/usr/share/doc/recco/` in the `.deb` and in the AppImage.
- **C3.** Add the Font Awesome CC BY 4.0 attribution stanza to `data/linux/deb/copyright`.
- **C4.** Before any AppImage is published: produce a source bundle for every bundled package (for a
  `debian:trixie` build, `apt-get source` of each package with the exact versions recorded in `build-info.txt`).
  Attach it to the same release or host it next to it, and add a `SOURCES.txt` to the AppImage pointing at it.
  The exact form of the offer is Q3.
- **C5.** Exclude `libcairo-script-interpreter` and therefore `liblzo2` from the AppImage. It is unused, and
  removing it means one GPL-only library fewer. `libjbig` stays, through GTK.

**B. Keep H.264 optional in the AppImage without bundling an encoder (needs approval):**

- **C6.** Build the AppImage on a host that has the `va` and `nvcodec` plugins and add them to
  `plugins-slim.txt`. Both plugins are LGPL and load host drivers at runtime. Recco's existing 5-frame test encode
  decides whether to offer them.
- **C7.** Optionally bundle the `openh264` GStreamer plugin **without** libopenh264, and let `test-appimage.sh`
  allow that one missing library. Encoding then works only with a host-installed Cisco binary, which is what
  Cisco's terms require. Needs a soname check across Ubuntu, Fedora, and Arch, and tests.

**C. Only after legal answers (Q3 to Q5, Q10):**

- **C8.** Publish an x264 AppImage variant. Copyright-wise this adds one more GPL component to a bundle that already
  needs a source offer (§4.2). Patent-wise it is the AVC question (Q4). Keep it a separately named variant so the
  switch between configurations is never silent, as ADR-0004 already requires.
- **C9.** Bundle an AAC encoder. Prefer `voaacenc` (Apache-2.0 [unverified]) or `fdk-aac-free` (LC-AAC only, per Fedora) over `avenc_aac`,
  because `avenc_aac` drags in a GPL libavcodec with x265. The patent question (Q5) is the same for all three.

**D. Explicitly not recommended:**

- Relicensing Recco to GPL to "enable" x264: not needed, since MIT code can be distributed inside a GPL combined
  work [Interp]. Recco's license stays MIT. Relicensing is a separate ownership decision (D1, Q1, Q2).
- Buying a commercial x264 license: only useful for shipping x264 under non-GPL terms, which an open-source Recco
  never needs.
- Downloading codecs at runtime: violates NFR-S3 (no network).

## 8. Questions for qualified legal counsel

Q1 to Q10 are carried over from `PATENT_AND_LICENSING.md` (branch `feat/lisensi-codec`), shortened here; Q11 to Q13
are new in this audit.

| ID | Question |
|---|---|
| Q1 | Does Kodinus hold copyright in all code in the repository (single git author)? |
| Q2 | Copyright status of AI-assisted contributions, and any effect on licensing or relicensing. |
| Q3 | For the AppImage: is publishing corresponding source next to the download sufficient, or is a three-year written offer needed? Which source counts for Debian-built libraries? |
| Q4 | Is Kodinus, as a free distributor of an AppImage containing x264, a supplier of an AVC encoder product under the Via LA program? How are free downloads counted, and does the 100,000-unit no-royalty tier apply? |
| Q5 | Same as Q4 for AAC, where no free tier is listed. |
| Q6 | Does a `.deb` that only *depends on* distro packages containing x264 and libavcodec create GPL or patent obligations for Kodinus? |
| Q7 | Do GPU vendor or OS patent licenses cover third-party apps that call hardware encoders (VA-API, NVENC, VideoToolbox, Media Foundation)? |
| Q8 | Which AVC and AAC patents remain in force in Indonesia and in the target user countries? |
| Q9 | If relicensing to GPL-2.0-or-later is ever chosen, is a GStreamer plugin exception needed, and in what wording? |
| Q10 | Channel policies (GitHub Releases, AppImageHub, Flathub) for bundles containing x264 or AAC. |
| Q11 | Could the Sisvel VP9 and AV1 programs apply to free software that encodes VP9/AV1, given that they target consumer devices? |
| Q12 | Is bundling the `openh264` GStreamer plugin (without the Cisco library) and using a user-installed Cisco binary consistent with Cisco's binary license terms? |
| Q13 | Does bundling GTK's GPL-2.0+ dependency `libjbig` affect how the AppImage as a whole must be licensed, beyond providing its source? |

## 9. Decisions waiting for the owner

| ID | Decision | Input |
|---|---|---|
| D1 | Keep MIT (recommended) or relicense | §7 D |
| D2 | Approve the drafted `LICENSE` file | C1 |
| D3 | Public AppImage contents: slim as is, slim + host H.264 paths (C6, C7), or a full variant after legal review | §6, §7 B and C |
| D4 | If a full variant is approved: x264 only, or x264 + AAC | C8, C9 |
| D5 | Source-offer approach for the AppImage | C4, Q3 |

## Sources

All links were checked on 2026-12-20 and loaded (HTTP 200). The quoted claims were matched against page text,
except the Sisvel page, whose content is rendered by script and could not be read automatically; the Sisvel claims
rest on the two Streaming Media articles.

- x264 license: https://github.com/mirror/x264/blob/master/x264.c and https://www.videolan.org/developers/x264.html
  (read for the `feat/lisensi-codec` audit, 2026-12-20)
- FFmpeg legal: https://ffmpeg.org/legal.html
- GStreamer licensing: https://gstreamer.freedesktop.org/documentation/application-development/appendix/licensing.html
- Via LA AVC: https://www.via-la.com/licensing-programs/avc-h-264/ ; AAC: https://www.via-la.com/licensing-programs/aac/
- OpenH264 binary license: http://www.openh264.org/BINARY_LICENSE.txt
- Sisvel VP9/AV1: https://sisvel.com/licensing-programmes/audio-and-video-coding-decoding/video-coding-platform ;
  https://www.streamingmedia.com/Articles/News/Online-Video-News/Sisvel-Launches-Patent-Pools-for-VP9-and-AV1-130840.aspx ;
  https://streamingmedia.com/Articles/News/Online-Video-News/No-Content-Royalties-in-Sisvel-VP9-AV1-Patent-Pools-130849.aspx
- FDK AAC: https://metadata.ftp-master.debian.org/changelogs/non-free/f/fdk-aac/stable_copyright (Debian non-free
  area; "NO EXPRESS OR IMPLIED LICENSES TO ANY PATENT CLAIMS") ;
  https://gitlab.com/fedora/legal/fedora-license-data/-/issues/52. Current Debian status of `fdk-aac-free`: [unverified].
- Flatpak codecs-extra: https://lwn.net/Articles/1015408 ; https://news.itsfoss.com/freedesktop-sdk-drops-openh264
- Local observations: `dpkg-deb -c`/`-f` and `readelf -d` on the 0.4.0 `.deb` (20 `NEEDED` entries; codec names
  appear only as element-name strings, no codec library is linked); `--appimage-extract`, `readelf -d`, and the bundled
  `usr/share/doc/*/copyright` files of the 0.4.0 AppImage; `crates/recco-gst/src/discovery.rs`,
  `crates/recco-platform-linux/src/discovery.rs`, `packaging/appimage/AppRun`.
