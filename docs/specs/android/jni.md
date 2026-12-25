# coroom-android: jni

Part of [coroom-android](../android.md). The native functions of `coroom.android.Native`
(Kotlin), with the names the JVM looks for. Each converts its arguments and calls the logic;
nothing of the session happens here. A panic or a JNI error becomes a Java `RuntimeException`
instead of crossing the boundary, which would abort the process.

| Kotlin signature | Behaviour |
|---|---|
| `init(filesDir, secret, device): String?` | `null` when the logic started; otherwise why not. The secret is held in a buffer that is wiped when dropped |
| `call(method, args): String` | `{"ok": …}` or `{"error": "…", "code": …}` (see [app.md](app.md)) |
| `nextEvent(timeoutMs): String?` | The next event as JSON, or `null` if none arrived in time |
| `addImage(key, source): String` | The bytes of a picked file, prepared and left in the tray under the key the interface chose; answers as `call`, with `code` `image_undecoded` when the platform has to decode it |
| `addPixels(key, pixels, width, height): String` | The same from RGBA pixels with premultiplied alpha in a direct `ByteBuffer`, which is used as scratch space |
| `openImage(id, maxSide, moving): LongArray?` | Opens an image of the queue or of a message, at most `maxSide` px a side: `[handle, width, height]`, or `null` when it is not here or does not decode. `moving` plays an animation; without it, its first frame |
| `nextFrame(handle, pixels): Long` | Writes the next frame as premultiplied RGBA (what `Bitmap.copyPixelsFromBuffer` takes) in a direct `ByteBuffer` of `width × height × 4` bytes and returns how long it lasts in ms; `-1` when there is none, also after the only frame of a still |
| `closeImage(handle)` | Forgets an open image |
| `imageBytes(id): ByteArray?` | The encoded file of an image, to save it; `null` when it is not here |
| `setSurface(surface, width, height)` | The video view's `Surface` (`null` when it is destroyed) and its size in pixels |
| `touch(actionMasked, actionPointerId, ids, xs, ys, eventTimeMs): Long` | A touch `MotionEvent` on the video; when to call `touchTick` (clock of `getEventTime()`) or `-1` |
| `touchTick(timeMs): Long` | Decides the gesture with a still finger; the next deadline or `-1` |
| `key(deviceId, keyCode, scanCode, down, fromPad, eventTimeMs): Boolean` | A keyboard key or gamepad button; `true` if the room took it |
| `text(text): Boolean` | On-screen keyboard text that is no key (ñ, á, emoji); `true` if something was sent |
| `mouseMove(dx, dy)` | Relative motion of the captured mouse (`SOURCE_MOUSE_RELATIVE`); remainders below one unit are kept for the next event |
| `mouseButton(button, down): Boolean` | A captured mouse button (`MotionEvent.BUTTON_*`); `false` if not a mouse button or not in a room |
| `mouseWheel(h, v)` | The wheel in Android detents (`AXIS_HSCROLL`, `AXIS_VSCROLL`) |
| `mouseRelease()` | Releases the mouse buttons (pointer capture lost, room lost focus, a panel opened, leaving) |
| `padMotion(deviceId, axes, eventTimeMs): Boolean` | A gamepad's axes (`axes[i] = getAxisValue(i)`) |
| `padAdded(deviceId, vendorId, productId, name, descriptor)` / `padRemoved(deviceId)` | Gamepad hot-plug |
| `cursor(): LongArray?` | The host cursor in view pixels, `[change, x, y, visible (0/1), shape]`, or `null`. Read on every display frame (`Choreographer`); redraw only when the first value changed |
| `cursorShape(shapeId): IntArray?` | `[width, height, hotspot x, hotspot y, scale × 1000, ARGB pixels…]`, or `null` if it has not arrived; the scale is the video's in the view |

The `Instant` of an input event is derived from its `getEventTime()` through `surface::uptime_ms`.
