# coroom-codec: picture

## picture

Pictures for the chat, still and animated: turns whatever the user picked, dropped or pasted into a
small file without metadata, and opens what other people send without trusting it. Pure CPU, no
FFmpeg, and it builds without the default features of the crate. Every call is heavy enough to run off
the UI thread.

| Item | Description |
|---|---|
| `Format` | Container of a prepared picture: `Jpeg` or `Png` for a still, `Gif` always for an animation. |
| `Picture` | Result of `prepare`: `format`, `width`, `height`, the encoded `bytes` and the `preview`. |
| `Preview` | Tiny RGB8 copy (`width`, `height`, `rgb`) that travels with the message. |
| `Pixels` | Decoded RGBA8 picture (`width`, `height`, `rgba`, no padding, straight alpha). |
| `PictureError` | `Unsupported` (not a format Coroom takes), `TooLarge` (over a limit), `Corrupt` (damaged, or pixels that do not match their size), `Encode` (the encoder failed). |
| `prepare(source)` | File or clipboard bytes → `Picture`. Takes PNG, JPEG, WebP and GIF, recognised by content, never by name. Animated PNG and WebP give their first frame. |
| `SOURCE_MAX_BYTES` | The largest source `prepare` takes (40 MiB): whoever reads a file for it reads one byte more at most, enough to know it is too large. |
| `prepare_rgba(width, height, rgba)` | The same for raw clipboard pixels (straight alpha, no padding). |
| `is_animation(source)` | Whether it is a GIF with two or more frames, counted without decoding them: to choose between the forms a clipboard offers. |
| `probe(bytes)` | Container and size of a received picture, from its header only. |
| `decode(bytes, max_side)` | Received picture → `Pixels`, scaled down (never up) when `max_side` is smaller. An animation gives its first frame. |
| `Player` | A received animation, decoded frame by frame: `open(bytes, max_side)` checks the whole file, `next_frame()` gives the next `Frame` and starts again at the end, for ever. |
| `Frame` | One composed frame: `pixels` (the whole canvas) and its `delay`. |
| `preview_rgba(preview, side)` | The preview enlarged to `side` pixels (1 to 1024) on its longer side, blurred: the placeholder shown while the picture arrives. A malformed preview gives one grey pixel. |

## Limits

`picture::limits` holds them all.

| What | Limit |
|---|---|
| Source | 40 MiB, 12 000 px a side, 768 MiB decoded. Checked on the header, before any allocation. |
| Prepared or received still | 2 MiB, 4 194 304 pixels, 8192 px a side. |
| Prepared or received animation | 8 MiB, 2 097 152 pixels, 8192 px a side, 2000 frames. A larger one is refused, not shrunk. |
| Preview | 16 px a side. |

## Preparing a still

1. `picture::source` decodes the first image to 8-bit RGB or RGBA and scales it down to the limits (never
   up).
2. `Raster::tidy` drops the alpha channel when every pixel is opaque; otherwise it clears the colour of
   fully transparent pixels, so nothing erased in an editor travels hidden.
3. `picture::colour` converts pictures with a colour profile (Display P3 photos of many phones, Adobe RGB,
   captures of calibrated screens) to sRGB, because the profile itself does not travel. A profile that
   moves no colour of a 6 × 6 × 6 cube by more than 2 levels counts as sRGB, and one that cannot be read or
   does not describe RGB is ignored: in both cases the pixels stay as they are.
4. The picture is turned as its EXIF orientation says.
5. `picture::encode` writes a new file. It is always re-encoded, so EXIF (with its place and camera),
   XMP, ICC profiles, text and unknown blocks never leave the computer: a PNG holds only `IHDR`,
   `IDAT` and `IEND`, a JPEG only its JFIF header, tables, frame and scan.

### Container

- Opaque: JPEG at quality 88 (4:4:4) first, then a PNG with room for 1.25 times those bytes. The PNG
  wins when it fits: captures and drawings stay identical, photos and game scenes go out as JPEG.
- Over 2 MiB: JPEG at 80, 70 and 60; if none fits, the picture is scaled by the square root of what is
  over and tried again.
- With alpha: always PNG; if it does not fit in 2 MiB, scaled down in the same way.
- A PNG is written twice and the smaller one stays: unfiltered (deflate 6), where equal glyphs are equal
  bytes, which suits captures; and with adaptive filters (deflate 5), which suits gradients and smooth
  drawings, up to 30 times smaller there. `Sink` refuses the write that passes the limit (the room left,
  or the first PNG), so a hopeless one stops after a fraction of the rows.
- Lossless WebP lost to PNG on every capture, and its decoder allocates by an inner size that its limits
  do not see (233 KiB that claim 16 × 16 took 207 MiB), so WebP is only a source.

| Sample | JPEG 88 | PNG | Lossless WebP |
|---|---|---|---|
| Interface 1920 × 1080, dark, small text | 455 KiB | 388 KiB, 66 ms | 430 KiB, 17 ms |
| Interface 2720 × 1530, light | 803 KiB | 622 KiB, 100 ms | 700 KiB, 30 ms |
| Desktop window with pictures 1280 × 900 | 135 KiB | 155 KiB, 22 ms | 318 KiB, 8 ms |
| Game scene 2560 × 1440 | 495 KiB | 2358 KiB | 2948 KiB |
| Photo 2048 × 2048 with grain | 316 KiB | 5839 KiB | 5865 KiB |
| Gradient 2560 × 1440 | 119 KiB | 129 KiB, 57 ms | 385 KiB, 26 ms |
| Logo with alpha 2048 × 2048 | – | 61 KiB, 39 ms | 46 KiB, 27 ms |

In a release build a photo of 4 Mi pixels is ready in about 0.25 s and one of 50 megapixels in 0.9 s;
the test `a_four_megapixel_photo_is_ready_in_time` watches 1.5 s (6 s in a debug build).

## Preparing an animation

- `frames::survey` walks the file without decoding pixels: it counts the frames, finds the canvas (the
  declared one, enlarged to hold the first frame, as browsers do) and applies the limits. With one frame
  the GIF is a still and goes the way of the others.
- `picture::animation` then decodes every frame to palette indices and writes it again with the same
  palette, transparent index, delay, disposal and loop count: identical pixels in a new file. Comments,
  plain text, XMP, ICC and any other block are not written. Interlacing and the "wait for input" flag
  go too. Frames that stick out are cut to the canvas, and one that lies wholly outside becomes a
  transparent dot that keeps its time.
- A source that ends without its trailer, or with other bytes after the last whole frame, is taken up to
  that frame. One that ends inside a frame, or whose frame has fewer pixels than it claims, is damaged.
- The preview comes from the first frame of the rebuilt file, read back through the receiving side.

A GIF of 480 × 270 with 100 frames and 6.8 MiB is ready in 0.37 s.

## Receiving

A received picture is hostile until decoded. `probe` accepts only what `prepare` writes: PNG of 8 bits,
RGB or RGBA, not interlaced, baseline JPEG with three components (no progressive scans, which multiply
the work per byte), and GIF. `decode` checks that the decoder sees the size `probe` read, gives the
PNG decoder 4 MiB for its own buffers and never more than 4 Mi pixels of output. A truncated JPEG is
shown as far as it goes. Nothing panics on any input: the fuzz target `codec_picture` checks it.

`Player::open` surveys the whole file first: every frame inside the canvas, at most 2000, and a trailer
at the end. It keeps the canvas, one decoded frame and, for frames that restore what was under them, that
part of the canvas: at most 18 MiB however long the animation is. `picture::canvas` composes as browsers
do: a clear background, colours missing from the palette in black, and a delay of 10 ms or less shown for
100 ms. A frame of 480 × 270 takes 1 ms.

## Scaling

`picture::scale` resamples row by row with a separable filter: Catmull-Rom for the pictures that are
sent, triangle for thumbnails and previews, cubic B-spline for the blurred placeholder. Only the rows
under the filter are in memory, so scaling a photo of 12 megapixels takes 11 MiB and 0.11 s instead of
the 121 MiB and 0.65 s of the `image` crate, with the same result within one level (test
`scaling_matches_the_image_crate`). Colours are weighted by alpha: transparent pixels never bleed into
their neighbours. The preview is flattened on mid grey (128).
