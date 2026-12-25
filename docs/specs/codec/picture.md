# coroom-codec: picture

## picture

Still pictures for the chat: turns whatever the user picked, dropped or pasted into a small file
without metadata, and opens what other people send without trusting it. Pure CPU, no FFmpeg, and it
builds without the default features of the crate. Every call is heavy enough to run off the UI
thread.

| Item | Description |
|---|---|
| `Format` | Container of a prepared picture: `Jpeg` or `Png`. |
| `Picture` | Result of `prepare`: `format`, `width`, `height`, the encoded `bytes` and the `preview`. |
| `Preview` | Tiny RGB8 copy (`width`, `height`, `rgb`) that travels with the message. |
| `Pixels` | Decoded RGBA8 picture (`width`, `height`, `rgba`, no padding, straight alpha). |
| `PictureError` | `Unsupported` (not a format Coroom takes), `TooLarge` (over a limit), `Corrupt` (damaged, or pixels that do not match their size), `Encode` (the encoder failed). |
| `prepare(source)` | File or clipboard bytes → `Picture`. Takes PNG, JPEG and WebP, recognised by content, never by name. |
| `prepare_rgba(width, height, rgba)` | The same for raw clipboard pixels (straight alpha, no padding). |
| `probe(bytes)` | Container and size of a received picture, from its header only. |
| `decode(bytes, max_side)` | Received picture → `Pixels`, scaled down (never up) when `max_side` is smaller. |
| `preview_rgba(preview, side)` | The preview enlarged to `side` pixels (1 to 1024) on its longer side, blurred: the placeholder shown while the picture arrives. A malformed preview gives one grey pixel. |

## Limits

`picture::limits` holds them all.

| What | Limit |
|---|---|
| Source | 40 MiB, 12 000 px a side, 768 MiB decoded. Checked on the header, before any allocation. |
| Prepared or received picture | 2 MiB, 4 194 304 pixels, 8192 px a side. |
| Preview | 16 px a side. |

## Preparing

1. `picture::source` decodes the first image to 8-bit RGB or RGBA and reads the EXIF orientation.
2. The picture is scaled down to the limits (never up), then turned as EXIF says.
3. `Raster::tidy` drops the alpha channel when every pixel is opaque; otherwise it clears the colour
   of fully transparent pixels, so nothing erased in an editor travels hidden.
4. `picture::encode` writes a new file. It is always re-encoded, so EXIF (with its place and camera),
   XMP, ICC profiles, text and unknown blocks never leave the computer: a PNG holds only `IHDR`,
   `IDAT` and `IEND`, a JPEG only its JFIF header, tables, frame and scan.

### Container

- Opaque: JPEG at quality 88 (4:4:4) first, then PNG with room for 1.25 times those bytes. The PNG
  wins when it fits: captures and drawings stay identical, photos and game scenes go out as JPEG.
  `Sink` refuses the write that passes the limit, so a hopeless PNG stops after a fraction of the rows
  instead of being compressed to the end.
- Over 2 MiB: JPEG at 80, 70 and 60; if none fits, the picture is scaled by the square root of what is
  over and tried again.
- With alpha: always PNG, unfiltered (deflate 6) and then with adaptive filters (deflate 4); if neither
  fits, scaled down in the same way.
- An unfiltered PNG compresses captures better than an adaptive one, because equal glyphs stay equal
  bytes. Lossless WebP lost to it on every capture, and its decoder allocates by an inner size
  that its limits do not see (233 KiB that claim 16 × 16 took 207 MiB), so WebP is only a source.

| Sample | JPEG 88 | PNG | Lossless WebP |
|---|---|---|---|
| Interface 1920 × 1080, dark, small text | 455 KiB | 388 KiB, 66 ms | 430 KiB, 17 ms |
| Interface 2720 × 1530, light | 803 KiB | 622 KiB, 100 ms | 700 KiB, 30 ms |
| Desktop window with pictures 1280 × 900 | 135 KiB | 155 KiB, 22 ms | 318 KiB, 8 ms |
| Game scene 2560 × 1440 | 495 KiB | 2477 KiB | 2948 KiB |
| Photo 2048 × 2048 with grain | 316 KiB | 9072 KiB | 5865 KiB |
| Logo with alpha 2048 × 2048 | – | 61 KiB, 39 ms | 46 KiB, 27 ms |

In a release build a photo of 4 Mi pixels is ready in about 0.25 s and one of 50 megapixels in 0.9 s;
the test `a_four_megapixel_photo_is_ready_in_time` watches 1.5 s (6 s in a debug build).

## Receiving

A received picture is hostile until decoded. `probe` accepts only what `prepare` writes: PNG of 8 bits,
RGB or RGBA, not interlaced, and baseline JPEG with three components (no progressive scans, which
multiply the work per byte). `decode` checks that the decoder sees the size `probe` read, gives the
PNG decoder 4 MiB for its own buffers and never more than 4 Mi pixels of output. A truncated JPEG is
shown as far as it goes. Nothing panics on any input.

## Scaling

`picture::scale` resamples row by row with a separable filter: Catmull-Rom for the pictures that are
sent, triangle for thumbnails and previews, cubic B-spline for the blurred placeholder. Only the rows
under the filter are in memory, so scaling a photo of 12 megapixels takes 11 MiB and 0.11 s instead of
the 121 MiB and 0.65 s of the `image` crate, with the same result within one level (test
`scaling_matches_the_image_crate`). Colours are weighted by alpha: transparent pixels never bleed into
their neighbours. The preview is flattened on mid grey (128).
