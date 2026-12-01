# coroom-codec: ffmpeg::fingerprint, ffmpeg::fingerprint::text, ffmpeg::fingerprint::linux, ffmpeg::fingerprint::windows, ffmpeg::fingerprint::windows::registry, ffmpeg::scale, ffmpeg::scale::reducer, ffmpeg::scale::view

## ffmpeg::fingerprint

Fingerprint of what the codec probe (`Capabilities::probe`) decides on this machine, stored on disk
so the probe is not repeated at every start. The probe opens every hardware encoder and decoder and
creates a GPU device per open; on an NVIDIA GPU under Linux that is about 15 Vulkan devices of
~0.7 s each, which the driver does not allow in parallel, so the probe takes about 13 s, and whoever
opened a room right after start waited for all of it. The result only changes if something below
changes, and that is the fingerprint (computed without opening anything on the GPU, so a broken
Vulkan loader cannot take it down):
- All platforms: the coroom executable (path, size, mtime), FFmpeg version and directory, and the
  environment variables that choose drivers (`VK_ICD_FILENAMES`…).
- Linux: GPUs (PCI `vendor`/`device` of each `/sys/class/drm` card), kernel, NVIDIA module version;
  Vulkan drivers (each `icd.d` manifest and the library it points to), the `libvulkan.so.1` loader
  and VA-API drivers (`*_drv_video.so`), with size and mtime; under Flatpak, `/.flatpak-info` with
  the commits of the app, the runtime and its extensions (the `GL` drivers), since files there have
  mtime 0.
- Windows: OS version (`CurrentBuild`, `UBR`, `DisplayVersion` from the registry); every DXGI
  adapter (description, `VendorId`, `DeviceId`, `SubSysId`, `Revision`, `Flags`) with its user-mode
  driver version (`CheckInterfaceSupport`, which creates no device); driver packages of the display
  adapter class (`DriverVersion`, `DriverDate`); Vulkan driver manifests from the registry
  (`HKLM\SOFTWARE\Khronos\Vulkan\Drivers` and each adapter's `VulkanDriverName`) and the DLL they
  point to; and the DLLs the probe opens (`vulkan-1.dll`, `nvEncodeAPI64.dll`, `nvcuvid.dll`,
  `nvcuda.dll`, `amfrt64.dll`, `libmfx64-gen.dll`, `libmfxhw64.dll`, `libvpl.dll`, `d3d11.dll`,
  `d3d12.dll`), with size and mtime, looked up in `System32` and in the Vulkan DLL directories;
  missing ones are noted as absent. The adapter LUID is excluded: it changes at every boot and
  would make the cache useless.

If a part fails (no DXGI, missing registry key) the fingerprint records the error and continues:
it never prevents startup. On other platforms `current()` is `None` and the probe always runs.

- `pub fn current() -> Option<String>`: fingerprint of this machine (Linux, Windows), else `None`.
- `write_header`: first lines, identical on all platforms: `coroom <file_id of current exe>` and
  `ffmpeg <version> <library dir>`.
- `write_env(out, vars)`: one `env VAR=value` line per defined variable.
- `file_id(path)`: `path size mtime_ns` (following links), `path -` if missing, `-` without a path.
- `icd_library(manifest)`: `library_path` of a Vulkan driver manifest (`{"ICD": {"library_path": …}}`).
- `resolve_library(manifest, library, by_name)`: library a manifest points to: absolute as is,
  relative to the manifest's directory if it contains a separator, otherwise looked up by name.
- `env_manifests()`: Vulkan manifests from the loader variables (`VK_ICD_FILENAMES`,
  `VK_DRIVER_FILES`, `VK_ADD_DRIVER_FILES`), split like `PATH`.

## ffmpeg::fingerprint::text

Compiled for tests and Windows.
- `umd_version(v)`: user-mode driver version as returned by `IDXGIAdapter::CheckInterfaceSupport`
  (a `LARGE_INTEGER` of four 16-bit words, e.g. `32.0.15.6094`).
- `utf16_until_nul(text)`: UTF-16 text up to the first NUL (a DXGI `Description` or a `REG_SZ`).
- `utf16_units(bytes)`: UTF-16 units of registry value bytes, dropping a trailing odd byte.
- `reg_multi_sz(bytes)`: strings of a `REG_MULTI_SZ` (each NUL-terminated, plus a final NUL).

## ffmpeg::fingerprint::linux

- `ENV`: variables that change which driver is loaded: `VK_ICD_FILENAMES`, `VK_DRIVER_FILES`,
  `VK_ADD_DRIVER_FILES`, `LIBVA_DRIVER_NAME`, `LIBVA_DRIVERS_PATH`, `LD_LIBRARY_PATH`,
  `__EGL_VENDOR_LIBRARY_FILENAMES`, `COROOM_PROBE_IN_PROCESS`.
- `LIB_DIRS`: directories where libraries are looked up by name (manifests with a bare
  `library_path`, the Vulkan loader and VA-API drivers).
- `current()`: header, `kernel`, `nvidia`, `flatpak`, `gpu` lines, env, `icd`/`icd-lib` per manifest,
  `loader` per `libvulkan.so.1`, `va` per VA-API driver.
- `gpus()`: sorted, deduplicated PCI `vendor:device` of each card.
- `vulkan_manifests()`: `icd.d/*.json` from `XDG_CONFIG_DIRS`/`XDG_DATA_DIRS`,
  `~/.local/share/vulkan/icd.d`, standard dirs and the environment, sorted and deduplicated.
- `manifest_library(manifest)`: absolute, manifest-relative, or found by name in `LIB_DIRS` and
  `LD_LIBRARY_PATH`.
- `lib_dirs()`, `find_libs(matches)`; `va_drivers()`: `*_drv_video.so` from `LIBVA_DRIVERS_PATH` or the
  standard `dri` dirs, sorted.

## ffmpeg::fingerprint::windows

Windows fingerprint: DXGI (no devices created), registry and driver DLLs. Win32 calls are `unsafe`
with their invariant; none opens the GPU or loads a driver.
- `ENV`: `VK_ICD_FILENAMES`, `VK_DRIVER_FILES`, `VK_ADD_DRIVER_FILES`, `VK_LOADER_DRIVERS_SELECT`,
  `VK_LOADER_DRIVERS_DISABLE`, `COROOM_PROBE_IN_PROCESS`.
- `DLLS`: DLLs the probe opens: Vulkan loader, NVENC and NVDEC (with CUDA), AMF, QSV (new and old
  Intel runtime and the VPL dispatcher) and Direct3D.
- `WINDOWS_VERSION_KEY` (`SOFTWARE\Microsoft\Windows NT\CurrentVersion`): OS version.
- `VULKAN_DRIVERS_KEY` (`SOFTWARE\Khronos\Vulkan\Drivers`): legacy-registered Vulkan manifests; each
  value name is a manifest path and its `REG_DWORD` data is 0 when active.
- `DISPLAY_CLASS_KEY` (`SYSTEM\CurrentControlSet\Control\Class\{4d36e968-…}`): one `0000`, `0001`…
  subkey per adapter with the installed driver package and, in modern drivers, `VulkanDriverName`.
- `current()`: header, `windows`, `gpu` (or `gpu-error`), `driver`, env, `icd-reg`/`icd-reg-error`,
  `icd`/`icd-lib`, and `dll <file_id>` per found DLL or `dll <name> -`.
- `system32()`: `%SystemRoot%\System32` (fallback `windir`, then `C:\Windows`), where NVIDIA, AMD and
  Intel install their DLLs.
- `windows_version()`: `CurrentBuild.UBR (DisplayVersion)` or the error.
- `gpus()`: each DXGI adapter: description, PCI ids, flags and UMD version.
- `display_drivers()`: `subkey version date` per display driver package.
- `vulkan_manifests(out)`: registry manifests (with state), each adapter's `VulkanDriverName`, and
  environment ones, sorted and deduplicated; registry errors are written to `out`.
- `manifest_library(manifest)`: absolute, manifest-relative, or by name in `System32`.

## ffmpeg::fingerprint::windows::registry

- `wide(text)`: NUL-terminated UTF-16 for Win32.
- `Key`: read-only registry key, closed on drop. `open(path)`: `HKLM\path` in the 64-bit view.
  `subkeys()` (names up to 255 chars + NUL), `value_names()` (up to 16 383 chars + NUL), in registry
  order. `value(name)`: type and bytes, `None` if missing, Win32 error on failure, error
  `"<name>: the value changed while being read"` if it grew between size query and read.
  `value_text(name)`: `REG_SZ`/`REG_EXPAND_SZ` as is, `REG_MULTI_SZ` joined with `;`, `REG_DWORD` in
  decimal, other types as `type:hexbytes`; `-` if missing, `error …` on failure.
  `value_strings(name)`: strings of a `REG_MULTI_SZ` or the single one of a non-empty `REG_SZ`.
- `utf16_bytes(bytes)`: UTF-16 bytes (a `REG_SZ`) up to the first NUL.

## ffmpeg::scale

CPU downscaling with libswscale (`Scaler`): when the capture delivers a frame larger than the
resolution cap (`EncoderConfig`), it is reduced to what fits (`coroom_proto::video::fit`) **in the
same pass** as the format conversion (BGRA → NV12, I420, I444 or NV24; I420 or NV12 → NV12…), so it
replaces the crate's own conversion (`crate::convert`) instead of adding to it. Only for HDR from
RGB (BGRA or floating-point RGBA → 10-bit BT.2020 PQ) the conversion stays the crate's own, at
capture size, and the reduction follows as a second pass, P010 → P010 (or three 10-bit planes).

Uses libswscale's frame API (`sws_scale_frame` on a `sws_alloc_context` context, FFmpeg ≥ 7.1): the
context reconfigures itself only when input or output size or format change, and matrix and range
come from each frame's colour tags (full-range RGB → limited-range BT.709 in SDR, same as
`crate::convert` and what the encoder's VUI signals). Each reduction is timed (`Scaler::last`,
`Encoder::cpu_scale`) so the cost shows in the log.

- `FLAGS = SWS_AREA | SWS_ACCURATE_RND`: "area" filter (average of the source pixels covering each
  destination pixel). When reducing it uses the fewest coefficients in libswscale (two per axis at
  2:1) and leaves no aliasing on screen text and thin lines; bilinear uses twice the coefficients
  when reducing and smooths less evenly. Exact rounding.
- `MAX_THREADS = 8`: libswscale threads at most (rows are split; more does not help at these sizes).
- `Scaler`: libswscale context plus a zero-copy view (`src`) of the input frame's planes (pointers
  borrowed only during a call) and the last reduction with its cost.
  - `new()`: allocates the context (configured with the first frame); error
    `"out of memory for the scaling context"`. Threads = available parallelism capped at 8.
  - `scale(frame, dst)`: reduces CPU `frame` into `dst`, an allocated writable CPU `AVFrame` with the
    output format, size and colour tags (`tag_color`); conversion happens in the same pass. The
    borrowed view is cleared after the call.
  - `scale_frame(src, dst)`: same, from an already converted CPU `AVFrame`.
  - `run` asserts (debug) that something changes (size or format), since sws would otherwise return
    references to the input. Errors: `"CPU scaling (libswscale): <FFmpeg error>"`.
  - `last()`: last reduction with its cost; `clear_last()`: forget it (a frame arrived that did not
    need scaling).

## ffmpeg::scale::reducer

- `I420Planes<'a>`: scaled 8-bit I420 planes borrowed from the reducer's destination frame: `y`,
  `u`, `v`, `y_stride` (Y bytes per row), `chroma_stride` (U and V bytes per row, equal in a
  `yuv420p` `AVFrame`) and the `CpuScale` that produced them.
- `I420Reducer`: reduction to 8-bit I420 (limited-range BT.709) for encoders that take CPU planes
  without FFmpeg (OpenH264); keeps the destination `AVFrame`, reallocated only when the size changes.
  `reduce(frame, size)`: reduces a BGRA or I420 `frame` to `size` and lends its planes. Errors:
  `"scaling buffer"`/`"writable frame"` allocation failures, `"the scaling measured nothing"`,
  `"the scaled frame does not have three planes"`.
- `planes(frame, rows)`: read-only planes of an allocated CPU `AVFrame` as `(plane, stride)`, each
  with its row count; stops at the first null/empty plane.

## ffmpeg::scale::view

- `tag_color(frame, hdr, rgb)` (`pub(crate)`): tags `frame` with the colour space of its pixels,
  which libswscale uses to pick matrix and range: full-range RGB (`rgb`), or limited-range Y′CbCr
  with BT.709 (SDR) or BT.2020 non-constant-luminance with PQ (`hdr`). Primaries and transfer are the
  same on input and output (BT.709, or BT.2020 with PQ in HDR) so libswscale inserts no separate
  colour conversion: the HDR one is done by `crate::convert` before scaling.
- `view(view, frame)`: builds in `view` a zero-copy view of `frame`'s planes (format, size, pointers,
  strides and colour). Pointers are borrowed from `frame`; `clear_view` removes them afterwards.
  Input pointers are only read (`sws_scale_frame` takes the input as `const AVFrame *`). Errors:
  `"frame buffer shorter than its size"`; `Rgba16F` and `Gpu` frames are refused
  (`"CPU scaling does not read … (the HDR conversion runs first)"`).
- `clear_view(view)`: nulls the borrowed pointers and strides and zeroes the size.
