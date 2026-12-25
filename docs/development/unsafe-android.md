# Unsafe code: `coroom-android`

Part of the [unsafe record](unsafe.md).

## `coroom-android` jni (every `Java_coroom_android_Native_*` function)

`#[unsafe(no_mangle)]` exports each function under the name the JVM resolves for a native method
of `coroom.android.Native` (`Java_<package>_<class>_<method>`), with the signature of a static
native method (`JNIEnv*`, `jclass`, then the arguments). The `jni` crate validates every reference
it receives; references such as the `Surface` in `setSurface` are local references valid for the
duration of the call. Apart from these exports, only `images::direct` uses `unsafe`.

## `coroom-android` jni::images::direct (GetDirectBufferAddress)

`address` and `capacity` come from the JVM for the same direct `ByteBuffer`, whose memory lives at
least as long as the local reference; the slice borrows that reference, so it cannot outlive the
call, and the exclusive borrow allows only one slice at a time. A buffer that is not direct has no
address and is an error. Kotlin (`ImageReel`, `RepositoryImages`) allocates each buffer, passes it
from one thread at a time and does not touch it during the call; any byte is a valid `u8`.

## `coroom-android` surface::set (ANativeWindow_fromSurface)

`env` is the calling thread's `JNIEnv` and `surface` a local reference to an
`android.view.Surface` that is valid during the call. `ANativeWindow_fromSurface` takes its own
reference to the window, which `NativeWindow` releases when dropped.

## `coroom-android` surface::uptime_ms (clock_gettime)

`now` is a valid, writable `timespec` on the stack for the whole call.

## `coroom-android` log::logcat::Line::drop (__android_log_write)

`TAG` and `text` are NUL-terminated C strings that live for the whole call; `__android_log_write`
does not keep the pointers.
