# coroom desktop: `avatar`

## overview

Avatars in the app, without UI: preparing the image the user picks for upload, reading the avatars
the server sends with limits, and the disk cache. Items carry no doc comments: documentation lives
in this spec.

- `prepare`: PNG, JPEG or WebP (with its EXIF orientation) → centre square → reduced to
  `AVATAR_SIDE_MAX` at most (small ones are not enlarged) → PNG. `prepare_file` reads a path and
  prepares it. What cannot be read, is too large or too small is explained by `PrepareError`:
  `Unreadable` (the file cannot be read), `TooLarge` (over `SOURCE_MAX_BYTES`, 40 MiB, or
  `SOURCE_MAX_SIDE`, 12 000 px), `Unsupported` (not PNG, JPEG or WebP), `Damaged`, `TooSmall` (the
  short side under `AVATAR_SIDE_MIN`); `PrepareError::message` is the user text. The decoder may use
  at most `SOURCE_MAX_ALLOC` (768 MiB).
- Memory: the only large copy is the decoded image. Cropping and reducing read it as it is (it is
  not converted to RGBA first nor the square copied) and the orientation is applied to the reduced
  result; rotating or flipping keeps the centre square in place, so order does not matter.
  `centred_square` returns the centre square of `target` px (at most the short side) in the same
  pixel format, allocating only the result, with an area average (fast and without the aliasing of
  a resampler that skips pixels); an unknown pixel format goes pixel by pixel in 8-bit RGBA.
- `encode_png`: RGBA PNG with high compression (writing to a `Vec` cannot fail: the sizes and
  colour type are the image's).
- `matches_version`: whether `png` is version `version` (the server computes it the same way).
- `decode`: a server avatar PNG (already validated and re-encoded by the server; read again with
  limits) → square RGBA pixels: PNG only, square and of an allowed side, with memory limits; `None`
  otherwise (the initial stays).
- `levels`: the reduced copies for the UI: the largest is the image, each the half of the previous
  down to 32 px, so a 24 px row never draws a 256 px image reduced at once (without mipmaps the
  linear filter leaves jagged edges).

## disk cache (`cache`)

`DiskCache`: `avatars/<version in hex>.png` in the data directory (`DiskCache::in_data_dir`). The
version is the server's (`avatar_version`, part of the PNG's SHA-256); each file is checked when
read and one that does not match is deleted, so the cache never returns another image than the one
asked. `load` returns the PNG of a version if it is there and is what it claims; `store` saves it in
one go (a temporary file renamed, so a crash never leaves a cut file) and trims the cache to
`DISK_CACHE_MAX_FILES` (400, each at most 320 KiB): `prune` deletes the oldest by modification
time.

## tests

Unit tests cover the centre crop (red left half, green centre, blue right half), the eight EXIF
orientations on a 600 × 300 image (a hand-made big-endian TIFF with one IFD entry 0x0112), 8-bit
grey and 16-bit RGB/RGBA sources (not converted to RGBA first), a PNG whose header claims
50 000 × 50 000 (refused without allocating), a changed cache file (not returned and deleted) and
trimming by modification time. `tests/avatar.rs` measures, on Linux only and in its own binary, the
resident memory peak (`VmHWM`, reset with `clear_refs`) while preparing a 24 Mpx JPEG: about the
decoded image, not several copies (it used to exceed 1.5 GB for a 12 000 px photo).
