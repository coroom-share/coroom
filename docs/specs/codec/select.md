# coroom-codec: caps

## caps

Video capabilities of this machine: which encoders and decoders really work.
`Capabilities::probe` opens each codec/backend combination with a real context (see
`ffmpeg::probe`) and keeps the result for the whole process. OpenH264 (H.264 software encode and
decode) is always there. Without feature `ffmpeg` there is nothing else.

With a cache file (`Capabilities::use_cache_file`) the result is stored on disk with the machine
fingerprint (`ffmpeg::fingerprint`: executable, FFmpeg, GPU, drivers) and the next start reuses it
without opening anything while the fingerprint is the same: probing costs about 13 s on an NVIDIA
GPU on Linux. If an encoder or decoder that the probe accepted does not open in a session, the
cache entry is deleted (`Capabilities::forget_cache`) and the next start probes again.

Private submodules: `caps::cache` (disk cache and wire format), `caps::table` (`Display`),
`caps::tests` (tests needing private items).

### encoder_supports(codec, backend, format)

Whether that encoder supports `format` in this version. Fixed table, checked against the pixel
formats and profiles of each FFmpeg 8.1 encoder (`ffmpeg -h encoder=…`; the test
`encoder_pixel_formats_back_the_table` re-checks it against the build's encoders) and against what
each vendor's hardware does:

| | 4:4:4 (8-bit) | HDR10 (10-bit 4:2:0) |
|---|---|---|
| OpenH264 (H.264 software) | no | no |
| SVT-AV1 (AV1 software) | no (only *main* profile) | yes (`yuv420p10le`) |
| NVENC | H.264 *High 4:4:4* and HEVC *Rext* (`yuv444p`) | HEVC *Main10* and AV1 (`p010le`) |
| Vulkan Video | H.264 `high444p`, HEVC `rext`, AV1 `high` (NV24; driver dependent) | HEVC `main10` and AV1 (P010) |
| QSV, VA-API, AMF | no (Intel HEVC 4:4:4 needs packed formats coroom does not convert yet) | HEVC and AV1 (P010) |

4:4:4 and HDR together are never negotiated (10-bit 4:4:4 barely exists in hardware): the session
picks one of the two. The default format (4:2:0 SDR) is always supported.

### decoder_supports(codec, backend, format)

Hardware 4:4:4 does not come from a table: the probe of this machine says it
(`Capabilities::decoders_444`, each one decoded a 4:4:4 sample on the GPU); without a probe, no.
The rest is a fixed table like `encoder_supports`:

| | 4:4:4 (8-bit) | HDR10 (10-bit 4:2:0) |
|---|---|---|
| OpenH264 (H.264 software) | no | no |
| dav1d (AV1) and FFmpeg `hevc` (software) | yes | yes |
| Hardware | HEVC and AV1 if the probe measured it (H.264 never) | HEVC and AV1 |

H.264 (OpenH264 and hardware H.264 decoders) is only 8-bit 4:2:0. 4:4:4 + HDR → never.

### Capabilities

What this machine encodes and decodes, in preference order (by codec AV1 → HEVC → H.264; within
each, from preferred backend to fallback; encoders follow `Backend::encoder_rank`, so on Windows
vendor-native ones go before Vulkan Video).

| field | meaning |
|---|---|
| `encoders` / `decoders` | combinations that passed the probe |
| `ffmpeg_version` | loaded FFmpeg version (`None` without feature `ffmpeg`) |
| `ffmpeg_dir` | directory of the loaded FFmpeg libraries (Linux; otherwise the build one) |
| `rejected` | encoders/decoders that open but failed the image check (their image does not match the original), with the reason |
| `unavailable` | hardware encoders FFmpeg ships that do not open on this machine, with the reason (normal if that GPU or its driver is missing) |
| `decoders_444` | hardware decoders of `decoders` that decode 4:4:4 (produced the 4:4:4 sample of their codec on the GPU) |

- `probe()`: probes the first time (hundreds of milliseconds to about 13 s depending on drivers)
  and returns the stored result afterwards. With `use_cache_file`, the first call of the process
  reads the result from disk if the machine fingerprint did not change.
- `use_cache_file(path)`: store the probe at `path` and reuse it on later starts while the
  fingerprint is the same. Must be called before the first `probe`; afterwards it changes nothing.
- `forget_cache()`: delete this executable's probe from the cache (others stay): the next start
  probes again. Called when something the probe accepted does not open, and from `coroom doctor`
  (which always probes for real).
- `is_probed()`: whether this process's probe has finished (or came from the cache): `probe` will
  not wait. `from_cache()`: whether it came from the disk cache (`None` if not done yet).
- Probing runs in a child process when the binary enabled it (`ffmpeg::probe_child`), so the app
  UI does not stall. If the child did not finish (died or hung), only OpenH264 remains, with the
  reason in `unavailable`, and the result is not stored. `probe_in_process()` (crate-private) probes
  in this process.
- `openh264_only()`: only H.264 software with OpenH264, no probing.
- `with(encoders, decoders)`: capabilities with given lists, sorted and deduplicated (tests and
  limiting what is announced).
- `has_hardware()`: whether any encoder or decoder uses the GPU.

### caps::cache

- Disk format (`CachedProbe`, JSON): fingerprint and the lists with stable codec/backend ids
  (`av1`, `vulkan`…); `decoders_444` defaults to empty when absent. An entry whose ids no longer
  exist in this binary is ignored.
- `to_wire` / `from_wire` (crate-private): `Capabilities` as one line of text (the cache format
  without fingerprint); how the isolated probe child (`ffmpeg::probe_child`) passes them to the
  application. `from_wire` → `None` if the text is not understood.
- `CACHED_PROBES = 4`: probes kept in the cache, one per fingerprint, newest first: two coroom
  executables on the same computer (installed and a built one, or two versions) do not erase each
  other's probe.
- Writing goes to a temporary file (`*.json.tmp`) then rename: a concurrent start never reads a
  half-written file.
- Lock file `codecs.json.lock` (`File::lock`): `cached_or_probe` returns the stored entry for the
  fingerprint (`true` = from cache) or runs the probe (`(capabilities, finished)`), stored only if
  finished. Taken with the lock so that two processes starting at once with a stale cache (host and
  guest after an update) do not both probe, which takes twice as long because the driver does not
  open devices in parallel; the second waits for the first and uses what it stored (re-checks the
  cache after taking the lock). If the lock cannot be taken it continues without it.
- `forget_cached(path, fingerprint)`: removes that fingerprint's probe under the lock; others stay.

### caps::table (Display)

Text for `coroom doctor`:

```
FFmpeg {version} (libraries in {dir})      | FFmpeg {version} | FFmpeg: not compiled into this binary (OpenH264 only)
Software only: no GPU detected or no accelerated codecs.      (only if !has_hardware)
Codec Encode … Decode                                          (header, then one row per codec in PREFERENCE order)
Hardware 4:4:4 decoding: {codec/label, …}
Hardware codecs that do not open on this computer:             (+ indented lines, if any)
Rejected by the image check (they open, but their video comes out damaged):   (+ lines, if any)
```

Empty lists print `—`. The Encode column widens to the longest list, counted in characters (not
bytes: labels may carry non-ASCII characters) so the Decode column stays aligned.
