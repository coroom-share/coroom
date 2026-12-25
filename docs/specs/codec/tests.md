# coroom-codec: build, tests, Tests

## build (build.rs, build/ffmpeg_dirs.rs)

`build.rs` checks the FFmpeg build before `rusty_ffmpeg` links it (printing what to run if it is
missing), adds the development `rpath` on Linux and, on Windows, copies the DLLs next to the
executables of `target/<profile>/`. Only with feature `ffmpeg` (`CARGO_FEATURE_FFMPEG`); otherwise
it does nothing. On success it also exports `COROOM_FFMPEG_LIB_DIR` (the library directory) to the
crate; on failure it prints `ffmpeg_help` and exits with status 1.

- `copy_windows_dlls(lib)`: copies the DLLs of `<lib>/../bin` to `target/<profile>/` and
  `target/<profile>/deps/` (where binaries and tests are) so Windows finds them without touching
  `PATH`. Missing bin directory or failed copies are `cargo:warning`s (`FFmpeg bin directory not
  found next to …`, `could not copy … to …: …`).

`build/ffmpeg_dirs.rs`: FFmpeg location shared (through `include!`) by the build scripts of
`coroom-codec`, `coroom-session`, `coroom` (desktop) and the Android app. FFmpeg is linked by
`rusty_ffmpeg` with `FFMPEG_INCLUDE_DIR`, `FFMPEG_LIBS_DIR` and `FFMPEG_LINK_MODE`, which
`.cargo/config.toml` sets by default to `third_party/ffmpeg/` (the build of `tools/ffmpeg.lock`);
whoever wants another build exports those variables, which take priority. This file checks, before
`rusty_ffmpeg` fails with a less helpful message, that headers and libraries exist and are FFmpeg
≥ 8.0 (`MIN_LIBAVCODEC_MAJOR = 62`, first libavcodec major of FFmpeg 8.0, read from
`LIBAVCODEC_VERSION_MAJOR` in `libavcodec/version_major.h`).

- `FfmpegDirs { include, lib, libavcodec_major }` (canonicalized paths when possible).
- `ffmpeg_dirs()` errors: `FFMPEG_INCLUDE_DIR is not set (is .cargo/config.toml missing?)` (same for
  `FFMPEG_LIBS_DIR`; empty counts as unset); `no FFmpeg headers in … (libavcodec/version_major.h is
  missing)`; `… does not declare LIBAVCODEC_VERSION_MAJOR`; `the headers in … are from libavcodec N,
  older than FFmpeg 8.0 (libavcodec 62)`; `no FFmpeg libraries in …` (looks for `libavcodec.so*`,
  `libavcodec.dylib`, `avcodec.lib` or `libavcodec.dll.a`). Emits `rerun-if-env-changed` for both
  variables and `rerun-if-changed` for the header and library directory.
- `ffmpeg_help(problem)`: multi-line English help: coroom needs shared FFmpeg 8 (LGPL); run
  `tools/fetch-ffmpeg.sh` (Linux) or `tools\fetch-ffmpeg.ps1` (Windows, PowerShell) from the
  repository root to download the pinned build into `third_party/ffmpeg/`; or export
  `FFMPEG_INCLUDE_DIR` and `FFMPEG_LIBS_DIR` for another FFmpeg ≥ 8.0 build (README.md, "FFmpeg").
- `emit_rpath(lib)`: on Linux and other Unix (not Windows, not macOS) adds `rpath` to the library
  directory in this package's binaries and tests so `cargo test` and `cargo run` find them without
  `LD_LIBRARY_PATH` (development only: Flatpak and MSIX package their own FFmpeg). Emitted as
  classic `DT_RPATH` (`--disable-new-dtags`), not `DT_RUNPATH`: the loader applies `RUNPATH` only
  to the executable's direct dependencies, and BtbN builds carry no `rpath` of their own, so
  `libswresample` and `libswscale` (dependencies of `libavcodec`, not of the binary) would not be
  found; `DT_RPATH` applies to the whole chain. Never to a system directory (`/usr`, `/lib`,
  `/lib64`): the loader already searches it, and a `DT_RPATH` there takes precedence over the
  paths the runtime adds (in Flatpak 1.6.2 it skipped the `codecs-extra` extension and loaded the
  Platform's trimmed FFmpeg).

## tests (integration)

- `tests/api.rs` (+ `tests/api/*.rs`): public-API tests moved out of the sources: `core` (trait
  object safety and `Send`, id round trips and English names, NV12 plane split), `caps` (table
  column alignment, probing never fails and lists the software codecs, preference sort), `color`
  (PQ reference points of ST 2084: 100 nits ≈ 0.508, 1000 nits ≈ 0.752, 10 000 nits = 1; primaries
  matrices inverse and white-preserving; sRGB round trip with sign; tone mapping keeps SDR, is
  monotonic, SDR white → 0.95 keeping hue; half floats both ways), `gpu` (fourcc values of
  `drm_fourcc.h`, GPU images compare by identity), `openh264` (30-frame round trip with luma PSNR
  > 30 dB; keyframes on request and bitrate changes; I420 input; bad configurations; IDR
  detection), `pool`, `select` (GPU input follows the preferred hardware backend: without a GPU
  NVENC imports nothing on Linux — no DMA-BUF → CUDA in FFmpeg — and would ask D3D11 textures on
  Windows; sets filter and open the best backend, NVENC failing without a GPU and OpenH264 opening;
  with feature `mediacodec` on non-Android: the Android set announces only hardware decoders, with
  the limits of each codec's preferred component and its profiles; removing a codec changes what
  is announced; outside Android there is no MediaCodec to open; a desktop set does not know its
  limits).
- `tests/ffmpeg.rs` (+ `tests/ffmpeg/{common,software,cap,formats}.rs`, feature `ffmpeg`): FFmpeg
  software codecs (those available in CI): AV1 round trip SVT-AV1 → dav1d (every SVT-AV1 option
  recognized, luma PSNR > 30 dB; each frame must come out in its own call: low latency); FFmpeg
  H.264 interchangeable with OpenH264 (PSNR within 0.5 dB); SVT-AV1 in FFmpeg 8.1 only reads the
  bitrate when opening, so a change reopens and restarts with an intra (same bitrate does not
  reopen); keyframe requests; I420 input and a size other than the configured one (e.g. the real
  screen) reopens the encoder. The `EncoderConfig` resolution cap is a maximum: a 1280 × 720 BGRA
  frame with a 640 × 360 cap comes out reduced (first decoded 640 × 360, close to a 2 × 2 average
  reference, PSNR > 28 dB, reduction measured and < 1 s), one of 320 × 180 comes out as is, and a
  later large frame is reduced again (the cap is not lost when reopening at the source size), with
  SVT-AV1 (FFmpeg CPU path: libswscale reduces and converts in one step) and OpenH264. A bitrate
  change reopens at the stream size, not the cap. HDR10 end to end in software: SVT-AV1 10-bit
  BT.2020 PQ → dav1d, which delivers P010 marked HDR10; decoded luma close to the conversion's.
  Format tables: dav1d and FFmpeg `hevc` declare 4:4:4 decoding; no software encoder produces it.
- `tests/rate_modes.rs` (+ `tests/rate_modes/{scene,measure}.rs`, feature `ffmpeg`, ignored):
  measured comparison of the rate modes (`RateMode`): constant rate against capped quality with
  the same cap, on every encoder of this machine. Ten seconds at 1080p60 in four 2.5 s phases
  (150 frames): still desktop, motion, a "particles" burst (16×16 noise blocks over 40 % of the
  image, like OSU effects) and still again. Per phase: spend (kbit/s), largest frame (its send time
  is latency), decoded luma PSNR against the original (one frame in ten; if the decoder cannot
  handle the stream only spend is measured), and how many intras came out (the cap control reopens
  the encoder on backends without live bitrate) and the largest. The scene is a deterministic
  "desktop" (gradient with thin stripes like text, xorshift RNG) that scrolls during motion.
  Run: `cargo test --release -p coroom-codec --test rate_modes -- --ignored --nocapture`
  (`RATE_CAP_KBPS` changes the cap, default 20 000; `RATE_ONLY=Vaapi` or `Hevc/Vaapi` measures only
  those).

- `tests/picture.rs` (+ `tests/picture/*.rs`): chat pictures through the public API. `stills` (captures
  come back identical, photos within a mean difference of 2.91, when a PNG wins, alpha only when used and
  without hidden colour, window corners, cut-outs, clipboard pixels, thumbnails, time), `orientation` (the
  eight EXIF values in JPEG, PNG and WebP, also on a scaled photo), `metadata` (only the needed chunks and
  segments come out), `colours` (Display P3 against the matrix, grey profiles, sRGB untouched, alpha
  kept), `limits` (headers and metadata that lie, memory of every kind, wire limits to the byte, noise that
  must shrink), `shrinking` (the pixel budget, sharp edges, what decides between size and transparency,
  the smaller budget of a caller), `moving` (what counts as an animation), `previews`, `animations`
  (rebuilt frame by frame identical, blocks dropped, empty and outside frames, small interlaced ones,
  limits), `broken_gifs` (cut at every byte, frames that lie or are too large),
  `received_gifs` (every block, bit and data length that `prepare` never writes is refused), `players`
  (disposal, delays, their floor, loops, final errors), `painter` (40 random animations against a plain
  painter), `hostile` (cut and damaged files, what a received file may hold), `odd_jpegs` (a generator of
  JPEG files with odd sampling, scans and restart intervals, and one with a frame hidden behind another).
  `samples` draws the pictures, `gifs` the animations, and `files` writes and reads the containers.

## Tests (behaviour they pin)

- picture: a frame lasts what the file says, or longer when its canvas or its cost ask for it; the size
  keeps the shape inside both limits; scaling equals the `image` crate within a level, keeps flat colours
  flat and never lets clear pixels bleed; a PNG is whole or refused at every limit, and the share it reports
  is exact when it counts to the end.
- picture::lzw: codes give back their pixels at every colour depth; cut codes hold the same pixels and
  nothing after them; a full table is read on; wrong codes are refused.
- scale: a solid colour halved and converted to NV12 gives the same Y, U, V (±2) as the crate's own
  BT.709 limited-range conversion and leaves no borrowed pointers; a horizontal gradient is reduced
  by averaging with "area" (I420 → I420), and the context reconfigures only when the output size
  changes; P010 → P010 keeps 10 bits; the I420 reducer hands out planes of the requested size; a 4K
  BGRA frame reduced to 1080p NV12 is timed (printed) and under 1 s; float and short frames are
  refused.
- import: mapping cache evicts idle and least-recent entries and recognises returning keys; every
  import path has its chain; the conversion filter scales only when the frame exceeds the cap; the
  chain filters exist in the FFmpeg build (`scale_qsv`, `scale_d3d11` only on Windows; if
  `scale_d3d11` were missing, `new_d3d11` detects it and scaling moves to the CPU path); DRM
  descriptors come from the planes; the DRM frame does not hold the capture buffer.
- fingerprint: stable and names the executable; `file_id` marks missing files; ICD manifests from
  Linux and Windows parse; libraries resolve; UMD version has four words (32.0.15.6094 as NVIDIA's
  `CheckInterfaceSupport` returns it); UTF-16 stops at the first NUL; `REG_MULTI_SZ` splitting.
