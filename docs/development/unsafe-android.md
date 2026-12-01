# Unsafe code: `coroom-android`

Part of the [unsafe record](unsafe.md).

## `coroom-android` jni (every `Java_coroom_android_Native_*` function)

`#[unsafe(no_mangle)]` exports each function under the name the JVM resolves for a native method
of `coroom.android.Native` (`Java_<package>_<class>_<method>`), with the signature of a static
native method (`JNIEnv*`, `jclass`, then the arguments). The `jni` crate validates every reference
it receives; references such as the `Surface` in `setSurface` are local references valid for the
duration of the call. Nothing else in the module uses `unsafe`.

## `coroom-android` surface::set (ANativeWindow_fromSurface)

`env` is the calling thread's `JNIEnv` and `surface` a local reference to an
`android.view.Surface` that is valid during the call. `ANativeWindow_fromSurface` takes its own
reference to the window, which `NativeWindow` releases when dropped.

## `coroom-android` surface::uptime_ms (clock_gettime)

`now` is a valid, writable `timespec` on the stack for the whole call.

## `coroom-android` log::logcat::Line::drop (__android_log_write)

`TAG` and `text` are NUL-terminated C strings that live for the whole call; `__android_log_write`
does not keep the pointers.
