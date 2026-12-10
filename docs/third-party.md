# Third-party software

Coroom builds on these projects; their licenses are respected in every distribution. The Rust
dependencies and their licenses are checked by `cargo deny` (`deny.toml`).

- **AWS-LC** (through `aws-lc-rs`, statically linked): ISC and Apache-2.0, with MIT and
  BSD-3-Clause parts.
- **OpenH264** by Cisco (built from source and statically linked through the `openh264` crate):
  BSD-2-Clause. Cisco's H.264 patent license covers only its official binaries, not builds from
  source; it is the software H.264 fallback, and hardware encoders are preferred.
- **Inter** (Latin subset embedded as a fallback when the system has no known UI font): SIL
  OFL-1.1 ([`INTER-OFL.txt`](../apps/desktop/assets/licenses/INTER-OFL.txt)).
- **Lucide icons** (the embedded SVGs of the interface): ISC
  ([`LUCIDE-ISC.txt`](../apps/desktop/assets/licenses/LUCIDE-ISC.txt)).
- **iced** (`iced_wgpu` and `cryoglyph` with the changes in [`vendor/`](../vendor/README.md)): MIT
  (cryoglyph: MIT, Apache-2.0 or Zlib).
- **FFmpeg** (dynamically linked against BtbN's shared LGPL builds without GPL components, also
  shipped in the MSIX and the Windows `.zip`; the Flatpak uses the freedesktop runtime's, which is
  GPL with the `codecs-extra` extension because of x264 and x265, and Coroom does not distribute
  it): LGPL-2.1 or later, with SVT-AV1 (BSD-3-Clause-Clear and AOM patents), dav1d (BSD-2-Clause),
  libvpl (MIT) and the NVIDIA (`nv-codec-headers`) and AMF headers (MIT). The `rsmpeg` and
  `rusty_ffmpeg` bindings are MIT.
- **PipeWire** and **libei** on Linux: MIT. libei is spoken through `reis` (MIT), without linking
  the C library; **libudev** (LGPL-2.1+, dynamically linked) is used by `gilrs` for gamepads.
- **Vulkan loader** (through `wgpu`): Apache-2.0.
- **Opus** (libopus 1.6.1 bundled in `opusic-sys` and statically linked, with the DRED weights):
  BSD-3-Clause.
- **WebRTC audio processing module** (Linux and Windows; the PulseAudio package, built and
  statically linked by `webrtc-audio-processing`, whose build script for Windows is patched in
  [`vendor/`](../vendor/README.md)): BSD-3-Clause, with **abseil-cpp** (Apache-2.0).
- **FastEnhancer** (the M and L noise suppression models of the `onnx-48khz-v1` release, embedded
  unchanged in `coroom-denoise`): MIT
  ([`FASTENHANCER-MIT.txt`](../apps/desktop/assets/licenses/FASTENHANCER-MIT.txt)).
- **coroom-denoise** (the int8 runtime of those models, a Rust port of **faster-enhancer.c** with
  its own SIMD paths): MIT
  ([`COROOM-DENOISE-MIT.txt`](../apps/desktop/assets/licenses/COROOM-DENOISE-MIT.txt)). Where the
  processor lacks AVX2, FMA and F16C the models run with **tract** (`tract-onnx`, pure Rust):
  Apache-2.0 or MIT.
- **Project Fluent** (`fluent-bundle`, `fluent-syntax` and `unic-langid`, the text catalogs):
  Apache-2.0 or MIT.
