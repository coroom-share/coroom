# coroom-codec: picture

## picture

Pictures for the chat, still and animated: turns whatever the user picked, dropped or pasted into a
small file without metadata, and opens what other people send without trusting it. Pure CPU, no
FFmpeg, and it builds without the default features of the crate. Every call but `preview_rgba` is heavy
enough to run off the UI thread; `Player` is `Send`.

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
| `probe(bytes)` | Container and size of a received picture. Walks the whole file without decoding pixels, in code of its own, and takes only what `prepare` writes: under 1 ms. |
| `decode(bytes, max_side)` | Received picture → `Pixels`, scaled down (never up) when `max_side` is smaller. An animation gives its first frame. |
| `Player` | A received animation, decoded frame by frame: `open(bytes, max_side)` checks it with `probe`, `next_frame()` gives the next `Frame` and starts again at the end, for ever. Its pixels are only read when their turn comes, so a frame can still fail; that error is final, and the caller keeps the last frame. Scaling costs more than decoding: give no `max_side` when the canvas is about the size it is drawn at. |
| `Frame` | One composed frame: `pixels` (the whole canvas) and the `delay` until the next. |
| `preview_rgba(preview, side)` | The preview enlarged to `side` pixels (1 to 1024) on its longer side, blurred: the placeholder shown while the picture arrives. Draw it at the size of the message, not at the shape of the preview, which is rounded. A malformed preview gives one grey pixel. |

## Limits

`picture::limits` holds them all.

| What | Limit |
|---|---|
| Source | 40 MiB, 20 000 px a side, 144 megapixels, 768 MiB decoded, twice counted for progressive JPEG and 16-bit pictures, whose decoders hold a second copy. Checked on the header, before any allocation. Panoramas and long scrolling captures fit. |
| Prepared or received still | 2 MiB, 4 194 304 pixels, 8192 px a side. |
| Prepared or received animation | 8 MiB, 2 097 152 pixels, 8192 px a side, 2 to 2000 frames. A larger one is refused, not shrunk. |
| Preview | 16 px a side. |

## Preparing a still

1. `picture::source` decodes the first image to 8-bit RGB or RGBA and scales it down to the limits (never
   up).
2. `Raster::tidy` drops the alpha channel when every pixel is opaque; otherwise it clears the colour of
   the pixels that cannot be seen (alpha of 3 or less out of 255), so nothing erased in an editor, not even
   with a soft brush, travels hidden.
3. `picture::colour` converts pictures with a colour profile (Display P3 photos of many phones, Adobe RGB,
   captures of calibrated screens, scans in grey) to sRGB, because the profile itself does not travel. A
   profile that moves no colour of a 6 × 6 × 6 cube by more than 2 levels counts as sRGB; one that cannot
   be read, or a grey one on a picture in colour, is ignored: in all three cases the pixels stay as they
   are. Only embedded ICC profiles are read, not the `cICP`, `cHRM` or `gAMA` chunks of a PNG.
4. The picture is turned as its EXIF orientation says.
5. `picture::encode` writes a new file. It is always re-encoded, so EXIF (with its place and camera),
   XMP, ICC profiles, text and unknown blocks never leave the computer: a PNG holds only `IHDR`,
   `IDAT` and `IEND`, a JPEG only its JFIF header, tables, frame and scan.

### Container

- Opaque: JPEG at quality 88 (4:4:4) first, then a PNG with room for 1.25 times those bytes. The PNG
  wins when it fits: captures and drawings stay identical, photos and game scenes go out as JPEG.
- Over 2 MiB: JPEG at 80, 70 and 60; if none fits, the picture is scaled by the square root of what is
  over and tried again, always from the original.
- With alpha: PNG. When it does not fit in 2 MiB, a picture with at most a fifth of see-through pixels (a
  window with round corners and its shadow) is flattened on mid grey and goes the opaque way at full size;
  any other, a real cut-out, keeps its transparency and is scaled down.
- A PNG is written twice and the smaller one stays: unfiltered (deflate 6), where equal glyphs are equal
  bytes, which suits captures; and with adaptive filters (deflate 5), which suits gradients and smooth
  drawings, up to 30 times smaller there. `Sink` refuses the write that passes the limit (the room left,
  or the first PNG), so a hopeless one stops after a fraction of the rows. Only cut-outs are written to
  the end, to know by how much to scale.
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

In a release build a photo of 4 Mi pixels is ready in about 0.25 s, one of 50 megapixels in 0.8 s and the
worst cut-out in 1.4 s; the test `a_four_megapixel_photo_is_ready_in_time` watches 1.5 s (6 s in a debug
build).

## Preparing an animation

- `frames::survey` walks the file without decoding pixels: it counts the whole frames, finds the canvas
  (the declared one, enlarged to hold the first frame, as browsers do) and applies the limits. With one
  frame the GIF is a still and goes the way of the others.
- `picture::animation` then decodes every frame and writes it in a new file with the same palette,
  transparent index, delay, disposal, interlacing and loop count. `picture::lzw` reads the codes itself and
  finds the bit where the last pixel ends: the codes are copied up to there and closed, so the pixels are
  identical, nothing hides after them and the file never grows (encoding again makes GIFs compressed with
  loss up to 28 % larger, and takes five times longer). Only a frame that is cut to the canvas is encoded
  again. Comments, plain text, XMP, ICC and any other block are not written.
- A frame that is empty or lies wholly outside the canvas becomes a transparent dot that keeps its time.
- A source that ends early, or with other bytes after its last whole frame, is taken up to that frame, as
  browsers show it. A frame with fewer pixels than it claims makes the file damaged.
- The preview comes from the first frame of the rebuilt file, read back through the receiving side.
- Known differences with browsers: the loop count is kept only when a `NETSCAPE2.0` block gives it before
  the first frame (the chat always loops); disposal 4, which the format does not define, counts as keep; an
  unknown extension block ends the animation.

A GIF of 480 × 270 with 100 frames and 6.8 MiB is ready in 0.07 s; full HD costs about 4 ms a frame, so
the longest recording (2000 frames) takes about 8 s.

## Receiving

A received picture is hostile until decoded. `probe` accepts exactly the files that `prepare` writes, and it is
all the host runs on what guests upload; the decoders only see a file that it accepted:

- PNG: 8 bits, RGB or RGBA, not interlaced, with no chunk but `IHDR`, `IDAT` and `IEND`.
- JPEG: the JFIF header of 16 bytes, then whole tables of 8 bits, one baseline frame with three components
  without subsampling and one scan with all of them, in at most 1 KiB; no marker inside the scan and `FFD9` at
  the end. A decoder that took other segments, more frames or more scans panicked, or spent minutes on 2 MiB.
- GIF: `picture::film` reads it, for `probe` and for `Player` alike, so they cannot disagree: `GIF89a`, a global
  palette, at most one loop block, then 2 to 2000 frames, each a control block and an image inside the canvas,
  with whole data blocks and at most 2 bytes of codes for a pixel, and the trailer as the last byte.

Whatever a decoder refuses after that is `Corrupt`. Nothing panics on any input: the fuzz target
`codec_picture` checks it, and the tests `oddly_built_jpegs_never_panic` and
`a_frame_hidden_behind_the_first_one_is_never_decoded` keep the layouts that a blind fuzzer did not find. The
largest still takes about 30 ms to decode; the slowest file found, a PNG of 2 MiB made of empty deflate
blocks, 1.5 s.

`picture::canvas` composes as browsers do: a clear background, colours missing from the palette in black, and
a delay of 10 ms or less shown for 100 ms. The player keeps the canvas and, for frames that restore what was
under them, that part of it, and needs the pixels of one frame while it draws: at most 20 MiB, however long
the animation is, besides the frame it returns. A frame of 480 × 270 takes 0.4 ms (3 ms scaled to 472 px).

What a file asks of whoever plays it has a limit too, whatever its size (a few KiB hold two flat frames of the
largest canvas, and one MiB 2000 frames of one pixel on it). `Player` lengthens a delay so that no more than
24 Mi pixels of canvas go by in a second: up to 800 × 600 that is every delay GIF knows, 27 frames a second at
1280 × 720 and 12 on the largest canvas, which then costs from a tenth to half of a core, by what it shows and
by the size it is scaled to. And no delay is shorter than twice what the frame took to decode and scale, so an
animation never takes more than half a core: on a slow device, or one busy with a game, it slows down instead.

## Scaling

`picture::scale` resamples row by row with a separable filter: Catmull-Rom for the pictures that are
sent, triangle for thumbnails and previews, cubic B-spline for the blurred placeholder. Only the rows
under the filter are in memory, so scaling a photo of 12 megapixels takes 11 MiB and 0.11 s instead of
the 121 MiB and 0.65 s of the `image` crate, with the same result within one level (test
`scaling_matches_the_image_crate`). Colours are weighted by alpha: transparent pixels never bleed into
their neighbours. The preview is flattened on mid grey (128).
