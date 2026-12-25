# coroom-android

The Android guest's logic in Rust (account, friends, waiting room and, inside a room, network,
video, audio and input) under the Kotlin and Jetpack Compose interface of `packaging/android`,
which loads it as `libcoroom_android.so`.

The bridge is deliberately small: the interface calls an operation by name with JSON arguments
(`app::App::call`) and reads JSON events (`app::App::next_event`) from a thread of its own.
Everything else is tested on the development machine without Android.

| Module | Contents |
|---|---|
| `jni` | The native functions of `coroom.android.Native` ([jni.md](android/jni.md)) |
| `app` | Process state and the JSON operations ([app.md](android/app.md)) |
| `events` | The events the interface receives ([events.md](android/events.md)) |
| `guest` | The session inside a room: video, audio, touch, keyboard, gamepads, cursor ([guest.md](android/guest.md)) |
| `images` | Chat images: the queue waiting to be sent, open images and their frames ([images.md](android/images.md)) |
| `mouse` | A mouse or touchpad attached to the phone, and on-screen keyboard text ([guest.md](android/guest.md)) |
| `store` | Credentials and identity sealed with the key kept by the Android Keystore ([storage.md](android/storage.md)) |
| `avatars` | The disk cache of avatars ([storage.md](android/storage.md)) |
| `update` | The new version: find, download and verify the APK ([update.md](android/update.md)) |
| `sentence` | What the interface says about an error, as a string resource and its arguments ([sentence.md](android/sentence.md)) |
| `readiness` | The guest checks before a room: video can be decoded, controllers can be read ([readiness.md](android/readiness.md)) |
| `log` | Logging to logcat and to `<filesDir>/logs/coroom.log` ([storage.md](android/storage.md)) |
| `surface` | The video view's `Surface` for MediaCodec and the event clock |

`init` starts the logic once per process: logging (logcat and `files_dir/logs`), the sealed store
in `files_dir` with the key derived from `secret`, and the device name. Later calls change
nothing; `app()` returns the logic once `init` ran.

`surface::set(env, surface, devices)` turns the view's `Surface` into the `ANativeWindow` that
MediaCodec draws to and keeps it in `Devices`; a `null` surface clears it. Errors: the view has no
window, or (off Android) any non-null surface. `surface::uptime_ms()` is `CLOCK_MONOTONIC` in ms
(`None` off Android). Neither has a host test: `set` needs a JVM `Env`, reached only through
`Native.setSurface` on the device.

## Cargo.toml

- `crate-type = ["cdylib", "rlib"]`: `cdylib` is `libcoroom_android.so`, loaded with
  `System.loadLibrary`; `rlib` lets the tests run on the development machine.
- Android-only dependencies: logging goes to logcat (`__android_log_write`); the view's `Surface`
  becomes an `ANativeWindow` for MediaCodec; `CLOCK_MONOTONIC` is the clock of
  `SystemClock.uptimeMillis()` used by input events.
- `build.rs` adds a development `rpath` to the FFmpeg libraries for this package's tests on the
  development machine, where `coroom-session` carries FFmpeg; Android has no FFmpeg and needs none.

Unsafe code is recorded in [`unsafe-android.md`](../development/unsafe-android.md).
