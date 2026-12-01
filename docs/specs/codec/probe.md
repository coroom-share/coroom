# coroom-codec: ffmpeg::probe, ffmpeg::probe_child

## ffmpeg::probe

Real probe of the FFmpeg encoders and decoders on this machine. Each combination is tried in its
own thread (`probe-<name>`) with a time limit (`PROBE_TIMEOUT`): a hung driver or a panic only
discards that combination (the stuck thread is abandoned).

- **Encoders**: create the GPU device of the backend (separately first, to get FFmpeg's reason on
  failure: no CUDA, a GPU without the encode block…), open the encoder with an `ENCODE_SIDE`²
  context and encode frames until a packet comes out. Hardware ones must also pass the **image
  check** (`check_encoder`): encode `CHECK_FRAMES` frames of a moving pattern (about 10 s of video,
  with predicted frames), decode them in software and compare each with the original
  (`MIN_PSNR_DB`). A driver that encodes badly (AV1 through Vulkan Video with some NVIDIA drivers,
  for example) is excluded on that machine with the reason (`Probed::rejected`); once the driver
  is fixed, the probe accepts it again on its own.
- **Decoders**: open the decoder (with its device and `hwaccel`) and decode a real `SAMPLE_SIDE`²
  sample made right here (OpenH264 for H.264, SVT-AV1 for AV1). A hardware one counts only if the
  frame really came out of the GPU (if hwaccel fails FFmpeg silently falls back to software) and
  its image matches the original. The HEVC sample is that of the first hardware HEVC encoder that
  passed the check; without one, software `hevc` counts if it opens, and a hardware one if the same
  backend really decoded H.264 and FFmpeg has HEVC hwaccel for that device (`opens_with_hwaccel`).
  H.264 is probed first because of that dependency. Decoders are then sorted by codec preference
  and backend.
- **4:4:4** (`probe_444`): each working hardware decoder must decode the embedded 4:4:4 sample of
  its codec (`SAMPLES_444`) on the GPU with the pattern's image. A hwaccel that cannot do 4:4:4
  (NVDEC before Turing, for example) does not error: FFmpeg continues in software and the guest
  would decode on the CPU without anybody knowing.
- On a machine without a GPU (or with lavapipe, which creates the Vulkan device but has no video
  queues) only software remains.
- **Vulkan Video in a child process** (`probe_child`): an old Vulkan loader (`libvulkan1` 1.3.239
  of Debian 12 with a 2026 driver) makes `avcodec_open2` of `av1_vulkan` **die with SIGSEGV**, and
  a thread with a timeout does not protect against that. When the binary enabled it
  (`probe_child::run_if_requested`), the first `open` of every Vulkan encoder and decoder runs in a
  child process (the same executable with an environment variable); if the child dies, the
  combination is "unavailable" with the reason and the probe continues.
- The probe raises expected errors (no CUDA, no VA-API…): FFmpeg logging is `quiet` while it runs
  and restored to `default_log_level` afterwards.

| constant | value | meaning |
|---|---|---|
| `PROBE_TIMEOUT` | 5 s | limit per combination |
| `ENCODE_SIDE` | 256 | encoder probe size; 64×64 would do, but NVENC and some Vulkan drivers reject widths under 129 or 145 px in HEVC and H.264; 256 measures the same without false negatives |
| `SAMPLE_SIDE` | 128 | decoder sample size |
| `ENCODE_ATTEMPTS` | 8 | extra frames fed, at most, until the encoder emits a packet |
| `CHECK_FRAMES` | 300 | image check frames: 10 s at 30 fps, so failures that appear with predicted frames or after some seconds (e.g. when AV1's 8-bit order hint wraps) also show |
| `SAMPLE_FRAMES` | 30 | frames of each decoder sample (one intra and predicted) |
| `SAMPLES_444` | `samples/hevc-444.bin`, `samples/av1-444.bin` | 4:4:4 8-bit pattern samples generated with `tools/probe-samples.sh` (no software encoder here does 4:4:4). Format: one frame per packet, each prefixed by its u32 little-endian length; unparseable → empty. Side `ENCODE_SIDE` (NVDEC does not decode HEVC under 144×144), 10 frames (one intra and predicted) |
| `MIN_PSNR_DB` | 25.0 | minimum luma PSNR per checked frame; the pattern at 1 Mbit/s exceeds 35 dB with any healthy encoder, a corrupt stream gives around 10 |
| `CHECK_TIMEOUT` | 20 s | limit of an encoder check (open, 300 frames and decode them) |
| `CHECK_BUDGET` | 17 s | budget of the check loop, below `CHECK_TIMEOUT` so a slow (not hung) encoder ends with what was measured (how many frames and per-frame time) instead of a bare "did not finish" |

| item | description |
|---|---|
| `worst_case()` | upper bound of `probe()`: every step waits at most its limit, so the sum bounds the whole probe; per encoder child + open + check, two samples, per decoder (and per 4:4:4 decoder) child + open. Used by the child-process probe parent to not wait for a hung child |
| `test_pattern(side, frame_id)` | BGRA test frame: gradient moving with `frame_id` (also used by encoder tests) |
| `luma_psnr(image)` | luma PSNR of a decoded image vs. the pattern of its `frame_id`, converted the way the encoder does (BT.709 limited range); `None` unless 8-bit 4:2:0 or 4:4:4 on CPU at the pattern size |
| `check_image` | `its image does not match the original (frame N: PSNR x dB, minimum 25)` below `MIN_PSNR_DB` |
| `check_encoder(encoder, codec, deadline)` | image check: returns the first `SAMPLE_FRAMES` encoded frames or the reason. Past `deadline`: `the image check did not finish: N of 300 frames in S s (encoding one took M ms median and X ms at most; L did not come out on the first try)`. Other errors: `no software decoder to check it`, `error encoding frame N`, `its stream does not decode (frame N)`, `of 300 frames, E came out encoded and D decoded` (fewer than half encoded, or more than two frames stuck in the decoder) |
| `open_and_encode(codec, backend)` | used in-process and by the probe child; errors: device error, `does not open: …`, `opens, but produces no frame` |
| `Probed` | `encoders`, `decoders` (working, in preference order), `rejected` (open but fail the image check: `encode AV1 with Vulkan Video: <reason>`), `unavailable` (hardware encoders of the build that do not open here, and isolated opens that failed, with the reason), `decoders_444` |
| `probe()` | runs everything; messages: `encode <codec> with <label>: …`, `decode <codec> with <label>: …`, `decode <codec> in 4:4:4 with <label>: …`; timeouts `did not answer within 5 s`, `the image check did not finish within 20 s`. Software encoders that fail are not listed (rare; they say so when used) |

Thread names: `probe-<codec>-<backend>`, `probe-check-…`, `probe-sample-h264`, `probe-sample-av1`,
`probe-dec-…`, `probe-open-…`.

Tests (`probe/tests.rs`): a check out of time reports how far it got (`0 of 300 frames` with no
time); the 4:4:4 samples decode in software to the pattern in I444 (truncated sample → empty); the
pattern matches itself and not another frame; a healthy SVT-AV1 passes and the sample starts with
an intra; an encoder corrupting predicted frames is rejected. Ignored `write_the_444_pattern`
writes raw `yuv444p` of the pattern to `COROOM_PATTERN_OUT` (input of `tools/probe-samples.sh`).

## ffmpeg::probe_child

Vulkan Video probe in a **child process**: the same executable, relaunched with `ENV_CHILD`, opens
the encoder or decoder and prints `ok` or `error: <reason>`; if the process dies (SIGSEGV of an old
Vulkan loader with a new driver, or a broken driver), the parent counts it as unavailable with the
reason and moves on.

The **whole** probe (`isolated_probe`) also runs in a child, at low priority: opening devices (CUDA,
VA-API, Vulkan) and encoding the check frames inside the app process stalls its UI (65 to 210 ms
frames on first start, without the `codecs.json` cache); in another process the window shares
neither driver nor CPU priority with it. That child still relaunches each Vulkan Video open in a
grandchild, so a Vulkan SIGSEGV only drops that combination.

Only used when the binary enabled it by calling `run_if_requested` at start (`coroom` does it
before parsing the command line): a test binary would not understand the variable and would run its
tests again, so without enabling everything runs in process.

| item | description |
|---|---|
| `ENV_CHILD = "COROOM_PROBE_CHILD"` (pub) | child order: `enc:<codec>:<backend>` / `dec:<codec>:<backend>` (short ids of `Codec::id`, `Backend::id`, `DecoderBackend::id`) or `caps` (whole probe) |
| `CAPS_LINE = "caps "` | prefix of the line where the whole-probe child prints the capabilities (`caps::to_wire`) |
| `ENV_IN_PROCESS = "COROOM_PROBE_IN_PROCESS"` (pub) | `1` disables relaunching (to debug in a debugger) |
| `CHILD_TIMEOUT` | 8 s: open device and encoder and get a packet |
| `run_if_requested() -> bool` (pub) | enables isolation for the rest of the run; if this process is a probe child, runs the order (FFmpeg log quiet), prints the result and returns `true` (the binary must exit) |
| `isolated_probe()` | whole probe in a low priority child. `None` if isolation is off or the child cannot be launched (probe in process then); `Some(Err)` if the child died, gave an unreadable result or did not finish within `worst_case() + CHILD_TIMEOUT`. The child is killed once the result is read |
| `isolated_encoder_open` / `isolated_decoder_open` | `Ok` if it opened (and produced a packet) or isolation is off; `Err` with the reason otherwise. Isolation applies in the app and in the whole-probe child, not in a single-combination child |
| verdict cache | each order is relaunched once per process even if asked several times (decoder and hwaccel) |
| low priority | Linux `nice` 10 (`nice(1)` default increment, inherited by grandchildren); Windows "below normal" class (also inherited). Failure is ignored |

Child failures: `the probe died abruptly (<status>); this is usually a Vulkan loader (libvulkan1)
too old for the driver or for FFmpeg: update it or use another backend`; `the probe in a separate
process did not answer within 8 s`; `could not launch the probe process`; `cannot tell which
executable to relaunch for the probe`. Order errors: `invalid probe order: …`, `invalid backend in
…`. Status text: signal name on Linux (`SIGSEGV 11`, `signal N`), else `code N` / `no code`
(Linux only: `libc` is a dependency only there). On Windows the child gets `CREATE_NO_WINDOW`.

Tests (`probe_child/tests.rs`): malformed orders fail; isolation is off until enabled.
