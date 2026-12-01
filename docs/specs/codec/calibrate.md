# coroom-codec: calibrate

## calibrate

**Measured** encoder calibration for automatic mode. Instead of a fixed per-vendor preference,
with several backends available for a codec each is opened, a few synthetic frames are encoded and
the per-frame latency from submission to packet is measured (`calibrate`). Then, with a hard image
and a requested intra, the largest frame is measured against what the link carries in one
interval (`CalibrationResult::peak_ratio`): the winner is the lowest p95 among those that **respect
the ceiling** (`CalibrationResult::fits`; equal p95 → lower p50: `pick`). An encoder that does not
respect it forces the ceiling control to cut its target, and where that reopens the encoder
(VA-API, Vulkan, AMF, SVT-AV1) a big intra comes out each time. The result is stored
(`CalibrationCache`, JSON) under the key of GPU and driver, codec, resolution class and pixel
format (`CalibrationKey`), and re-measured only if the key changes or the stored backend no longer
opens. Orchestrated by `crate::EncoderSet::open_calibrated`; explicit backend settings
(`only_backend`) leave a single candidate and calibrate nothing.

Layout: `calibrate.rs` (constants, `CalibrationResult`) with private submodules `frames`,
`measure`, `cache`, `process`, all re-exported at `calibrate::` (public paths unchanged).

| constant | value | meaning |
|---|---|---|
| `FRAMES` | 30 | synthetic frames per candidate |
| `WARMUP` | 5 | first frames not counted (encoder start, intra, GPU pools) |
| `OPEN_LIMIT` | 1 s | max open time; open runs in a separate thread and is not waited for longer (the thread ends on its own and drops the encoder) |
| `ENCODE_BUDGET` | 400 ms | encode budget per candidate; past it, measuring stops with what there is (at least `MIN_SAMPLES`, otherwise the candidate does not count) |
| `MIN_SAMPLES` | 8 | minimum samples for a valid measurement |
| `PEAK_FRAMES` | 6 | hard-image frames after the latency run; an intra is requested before the third, the last two let a delaying encoder flush |
| `PEAK_TOLERANCE` | 1.1 | times one interval's worth of link the largest frame may weigh to respect the ceiling; same tolerance as the FFmpeg encoders' ceiling control (`ffmpeg::encoder::CEILING_TOLERANCE`, test-enforced) |

| item | description |
|---|---|
| `CalibrationResult` | `backend`, `opened` (opened in time and delivered ≥ `MIN_SAMPLES`), `p50`, `p95` (submission → packet latency), `kbit_s` (real bitrate at the config cadence), `samples`, `peak_ratio_milli` (largest hard-image frame, intra included, vs. one interval at the config bitrate, ×1000), `note` (why it does not count) |
| `peak_ratio()`, `fits()` | ratio as f64; `≤ PEAK_TOLERANCE` |
| `Display` | `<backend>: p50 x ms, p95 y ms, k kbit/s (n frames), largest frame r× the interval[ (does not respect the ceiling)]` or `<backend>: dropped (<note or "did not open">)` |
| `synthetic_frame(w, h, id)` | BGRA gradient moving with `id`; BGRA is what the CPU capture delivers and what the FFmpeg encoders convert to all their input formats (I420/NV12, I444/NV24 for 4:4:4, P010 for HDR10), so it measures any `config.format` |
| `hard_frame(w, h, id)` | BGRA of 16×16 random-colour blocks (xorshift64 seeded by `id`: deterministic, no dependencies): changes abruptly and is full of edges. An encoder respecting the ceiling compresses it by raising QP; one ignoring it spends what its quality floor asks |
| `calibrate(candidates, config)` | measures each backend opened with `select::create_encoder` + `configure` |
| `measure(backend, config, open)` | measures one encoder from `open` (separate to test with fakes). Latency of a frame runs from submission to its packet (with a one-frame-delay encoder, from the oldest pending submission). Drop reasons: open error/timeout, `failed to encode: …`, `delivered N measurable frames (minimum 8)`, `failed to encode the hard image: …` |
| open in thread | thread `calibration`; errors `could not open in a separate thread`, `does not open: …`, `took more than 1 s to open (abandoned)` |
| percentile | nearest-rank (rounded up) percentile of a sorted list; zero when empty |
| `pick(results)` | among opened: ceiling first, then p95, then p50 |
| `rank(result)` | `(!fits, p95, p50)`, the `pick` order |
| `resolution_class(w, h)` | by pixel count: `720p` ≤ 921 600, `1080p` ≤ 2 073 600, `1440p` ≤ 3 686 400, `2160p` ≤ 8 294 400, else `larger`; changes encode cost without making every window size a key |
| `CalibrationKey` | `adapter` (`adapter_identity`), `codec` (`Codec::id`), `resolution_class`, `pixel_format` (`VideoFormat` text); `of(config)`, `with_adapter(adapter, config)` |
| `CachedChoice` | `key`, `backend` (`Backend::id`), `p50_us`, `p95_us`, `kbit_s`, `peak_ratio_milli` (`Option`, serde default: entries stored before it was measured lack it and are re-measured), `timestamp` (Unix seconds); `backend()`, `p50()`, `p95()` |
| `CalibrationCache` | in memory and, with a path, a JSON file (list of `CachedChoice`). Read/write errors stop nothing: without a readable file it calibrates and tries to save. `load`, `lookup` (only entries with `peak_ratio_milli`), `store` (replace by key, write file creating parent dirs), `forget`, `entries` |
| `choice_from(key, result)` | `CachedChoice` from a measurement |
| `adapter_identity()` | GPU identity of this machine for the cache key: Vulkan device name and driver version (`<GPU> / driver 1.2.3 / vulkan 1.4.0`). A Vulkan device is created only if the probe (`Capabilities::probe`) accepted some Vulkan codec: if the probe discarded it (the old loader that kills the process on open), the identity is `no-vulkan` and Vulkan is not touched in the host process. Computed once per process |
| process cache | `remember`, `remembered`, `remembered_all`, `forget_remembered` (crate-private): in-memory cache for the process (the file one is also read/written when there is a path), so renegotiating with another guest does not measure again |

Tests: `calibrate/tests.rs` (percentiles and resolution classes; a fake encoder measured counts
only after warmup — 2000 B × 8 × 60 fps = 960 kbit/s, 2000 B vs. 10 Mbit/s / 60 fps = 20 833 B per
interval → ratio 96 — a failing open is dropped with its note, a hanging open is abandoned after the
limit and its thread ends on its own); `tests/calibrate.rs` (lowest p95 wins and unopened are
dropped, equal p95 → lower p50; respecting the ceiling beats latency, latency decides if none
does; `PEAK_TOLERANCE == CEILING_TOLERANCE`; hard frames deterministic and changing; cache hits on
the same key and misses on another GPU, resolution or format, replaces, forgets, and ignores old
entries without `peak_ratio_milli`).
