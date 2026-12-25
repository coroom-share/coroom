# Packaging

How each package is built and signed, every permission it asks for and why, and the host setup the
packages need. CI builds them in `.github/workflows/` (`flatpak.yml`, `windows.yml`, `android.yml`,
`driver.yml`, `server-image.yml`); `release.yml` signs them with the secrets of the `release`
environment. The server image is built only in releases that change the server (see "Continuous
integration" in `CONTRIBUTING.md`); `latest` points to the newest one.

## Signing

| Package | Secret (environment `release`) | Published public part |
|---|---|---|
| Flatpak repository and bundle | `COROOM_FLATPAK_GPG_KEY` (ASCII-armored OpenPGP private key, no email in its identity) | `coroom.gpg` on GitHub Pages and as a release asset; inside the `.flatpakref` and `.flatpakrepo` |
| MSIX | `COROOM_MSIX_CERT` (base64 PFX with subject `CN=Coroom`), `COROOM_MSIX_CERT_PASSWORD` | `coroom.cer` as a release asset |
| Android APK | `COROOM_ANDROID_KEYSTORE` (base64 PKCS#12), `COROOM_ANDROID_KEYSTORE_PASSWORD`, `COROOM_ANDROID_KEY_ALIAS`, `COROOM_ANDROID_KEY_PASSWORD` | the certificate digest in the job summary |
| Windows gamepad driver | none: a one-time self-signed certificate whose key CI deletes | `coroomvhid.cer` inside the driver package |
| Checksums | none: Sigstore keyless signing in CI | `SHA256SUMS.sigstore.json` |

A release fails when a secret it needs is missing; nothing is published unsigned. Builds outside a
release (pull requests, manual runs) are unsigned or use a local test certificate
(`packaging/msix/build.ps1 -TestCertificate`, subject `CN=Coroom`, exported as `coroom.cer`).

## Icons

The source is `packaging/icons/coroom.svg`; the other files are rendered from it and carry no
metadata.

| Where | File | How |
|---|---|---|
| Windows executable (Explorer, taskbar, shortcuts) | `packaging/icons/coroom.ico` (16–256 px) | Embedded as a resource by `apps/desktop/build.rs` with `winresource` when the target is Windows |
| Window icon at run time (Windows, X11) | `packaging/icons/coroom-256.png` | `coroom_desktop::icon::window_icon`, set on the window attributes; Wayland takes the icon from the `.desktop` file matched by the app id |
| Flatpak | `coroom.svg` | Installed as `share/icons/hicolor/scalable/apps/io.github.coroom_share.coroom.svg` |
| MSIX | `packaging/msix/Assets/*.png` | Referenced by `AppxManifest.xml` |
| Android launcher | `res/mipmap-anydpi/ic_launcher.xml` (adaptive: foreground, background, monochrome) | Declared in the manifest |
| Server `/admin` | Inline SVG favicon in `index.html` | Allowed by the page's CSP (`img-src data:`) |

The server is shipped only as a Linux container image, so it has no Windows icon. The
`apps/desktop/tests/icons.rs` test checks that every file exists, that the ICO carries the Windows
sizes, that the build script declares the resource and that the window icon decodes. The same
build script adds a development `rpath` to the FFmpeg libraries for this package's binaries and
tests.

## Flatpak

Built with `flatpak-builder --user --install-deps-from=flathub --force-clean build-dir
packaging/flatpak/io.github.coroom_share.coroom.yml`; `tools/flatpak-repo.sh` turns the build into
the signed repository for GitHub Pages and the `.flatpak` bundle (which carries the repository URL
and key, so installing it subscribes to updates).

- **Id**: Flathub's convention for GitHub projects, `io.github.<owner>.<repo>`, with `_` for `-`.
- **Runtime** freedesktop 26.08: its Platform already has FFmpeg 8.1, SVT-AV1, dav1d, libva, the
  Vulkan loader, PipeWire, Wayland, libxkbcommon, libopus 1.6.1 and WebRTC Audio Processing 2.1.
  libei is not needed (`reis` speaks EI in Rust).
- **FFmpeg** is the runtime's: Coroom links the SDK's (the same n8.1.3 tag as `tools/ffmpeg.lock`),
  and at run time the `org.freedesktop.Platform.codecs-extra` extension comes first with the same
  base configuration and every codec (the Platform alone lacks the Vulkan encoders and the `hevc`
  decoder). The extension installs with the runtime; it is GPL (x264, x265) and Coroom uses it
  without distributing it. If it is masked, Coroom picks another encoder. The binary carries no
  `rpath` to `/usr/lib` (`emit_rpath` in `crates/codec/build/ffmpeg_dirs.rs`): one there would win
  over the extension. Pregenerated FFmpeg bindings (`packaging/flatpak/ffmpeg-binding.rs`, the same
  n8.1.3) are used because `bindgen` with the SDK's libclang 22 leaves the structs opaque.
- **Offline cargo**: `cargo-sources.json` (from `flatpak-cargo-generator.py` and `Cargo.lock`)
  vendors the crates.io crates; `vendor/` ships with the source. libopus and WebRTC audio
  processing build from their crates; abseil-cpp arrives as a Meson package (the same files as
  `tools/fetch-meson-wraps.sh`), and `packaging/flatpak/pkg-config-without-abseil` hides the SDK's
  C++20 abseil, which `webrtc-audio-processing` (C++17) cannot include, from Meson and `bindgen`.
- **Compiler flags**: the SDK's `CFLAGS`/`CXXFLAGS` are overridden because the `cc` crate appends
  them and they would override the `-O0` that `aws-lc-sys` requires for jitterentropy.
- **Cache**: with `--ccache` (CI) cargo's `target/` lives in flatpak-builder's ccache directory,
  kept between runs; `tools/prune-cargo-target.py` deletes what the build no longer uses.
- The bundle also installs `coroom-vhci-attach` in `/app/libexec` and `tools/setup-vhci.sh` in
  `/app/share/coroom`: they run on the host, outside the sandbox (see [host setup](#host-setup)).

### Flatpak permissions

| Permission | Why |
|---|---|
| `--socket=wayland`, `--socket=fallback-x11`, `--share=ipc` | The window: native Wayland, X11 only as a fallback, with shared IPC for X11 (MIT-SHM) |
| `--device=dri` | The GPU: Vulkan, Vulkan Video, VA-API and NVENC/NVDEC |
| `--share=network` | The Coroom server, direct peer connections (QUIC over UDP) and the relay |
| `--filesystem=xdg-run/pipewire-0` | Game audio, microphone and output through native PipeWire |
| `--device=all` | Gamepads: the guest reads its own in `/dev/input` and, pass-through, in `/dev/hidraw*`; the host creates virtual gamepads in `/dev/uinput` and pass-through ones in `/dev/uhid`. `--device=input` covers neither hidraw nor uhid, and no portal offers virtual or raw HID devices yet |
| `--filesystem=xdg-run/coroom-vhci` | Pass-through gamepads as virtual USB: `/sys` is read-only in the sandbox, so Coroom asks the host helper `coroom-vhci-attach` to attach through its socket, and only that directory is exposed |

Not requested, because a portal covers it: screen capture (`ScreenCast`), host input
(`RemoteDesktop`, libei), the keyring (`Secret`: identity and credentials are sealed with its key in
the sandbox's data directory, without `--talk-name=org.freedesktop.secrets`), choosing and saving
files (`FileChooser`), files pasted or dropped from other programs (`FileTransfer`), opening links
and notifications.

## Host setup

Virtual gamepads on a Linux host need device access that no package can grant itself.
`tools/setup-vhci.sh` (also installed by the Flatpak as
`$(flatpak info --show-location io.github.coroom_share.coroom)/files/share/coroom/setup-vhci.sh`)
does it once, with `sudo` from the user who plays; `--remove` undoes it:

- `/etc/udev/rules.d/60-coroom-input.rules`: `uaccess` on `/dev/uinput` (converted Xbox 360
  gamepads) and `/dev/uhid` (pass-through gamepads) for the logged-in user. Without it, gamepads
  fall back and the app explains why.
- `vhci-hcd`: loaded at boot (`/etc/modules-load.d/coroom-vhci.conf`), its `attach` file owned by
  the user (`/etc/udev/rules.d/61-coroom-vhci.rules`), and the user socket `coroom-vhci.socket`
  with `coroom-vhci-attach` (`/etc/systemd/user`). It lets a gamepad whose driver only accepts a
  real USB device enumerate as one. Without it, those gamepads stay on the virtual HID bus with
  `hid-generic`.

From the repository, build `cargo build --release -p coroom-vhci-attach` first. On a Linux guest,
reading a gamepad raw needs access to its `/dev/hidraw*`; Steam's `steam-devices` rules cover most
gamepads. A Windows host needs the gamepad driver instead (`drivers/windows-vhid/README.md`).

## MSIX and portable zip

`packaging/msix/build.ps1` builds `coroom.exe`, stages it with the FFmpeg DLLs (LGPL, dynamically
linked) and their license and origin, and produces `coroom-X.Y.Z-windows-x64.zip` (portable, it
updates itself) and `coroom-X.Y.Z-x64.msix` with the workspace version and the publisher
`CN=Coroom`. `-CertificatePath` signs with a PFX whose subject must be the publisher and exports
`coroom.cer`; `-TestCertificate` creates a local self-signed one.

| Capability | Why |
|---|---|
| `internetClient` | The Coroom server, direct peer connections and the relay |
| `runFullTrust` (restricted) | A full desktop (Win32) app: capture, input injection and audio work as outside the package |

## Windows installer

Windows marks a zip downloaded with a browser as coming from the internet, and SmartScreen (or
Smart App Control) then blocks the unsigned `coroom.exe`. `packaging/windows/install.ps1`, published
as the release asset `coroom-install.ps1` with the release version filled in by
`packaging/msix/build.ps1`, installs without that mark:

- `irm https://github.com/coroom-share/coroom/releases/download/vX.Y.Z/coroom-install.ps1 | iex`
  downloads `coroom-X.Y.Z-windows-x64.zip` and `SHA256SUMS` of the same release with
  `Invoke-WebRequest` (which adds no mark), and refuses a zip whose SHA-256 differs. `-From <url>`
  takes the files from another place, such as a mirror on the LAN.
- Offline: `powershell -ExecutionPolicy Bypass -File coroom-install.ps1 -Zip <zip>` installs a
  downloaded zip, checked against a `SHA256SUMS` next to it when there is one.
- It extracts to `%LOCALAPPDATA%\Programs\Coroom`, removes any mark from the files, creates the
  Start menu shortcut (with the icon embedded in `coroom.exe`) and registers a per-user uninstall
  entry in Settings, Apps. No administrator, no certificate, nothing sent anywhere.
- Running it again replaces the install, so it is also the update path; it refuses while Coroom
  runs from that folder. The installed app is the portable zip, so it also updates itself.

The README pins the one-line command to the current version, and `scripts/release.sh check` fails
when it does not match. The Windows packages job lints the script with PSScriptAnalyzer and
installs, reinstalls and uninstalls the built zip, running `coroom --version` after each install.

Limit: with Smart App Control on, Windows runs only apps signed through Microsoft or a certificate
authority, so it still blocks Coroom. It is in Windows Security, App & browser control, Smart App
Control settings; once turned off, Windows may not let it be turned on again without a reinstall.

## Update feed

The app finds new versions in `latest.json` on the project's GitHub Pages, not through the GitHub
API (no rate limit, no 403 on shared networks). `scripts/latest-json.sh` writes it in the release
from the built packages (sizes and SHA-256 of the files); the `pages` job deploys it together with
the signed Flatpak repository after the release is public, and fails rather than deploy a site
without that repository. Format: [`docs/specs/proto/update.md`](../specs/proto/update.md).
Versions up to 1.3.0 still ask the GitHub API, so the releases keep their assets as they are.

## Android

| Permission | Why |
|---|---|
| `INTERNET` | The Coroom server, peer connections and the relay |
| `ACCESS_NETWORK_STATE`, `ACCESS_WIFI_STATE` | Detect network changes to reconnect (`NetworkWatcher`) |
| `RECORD_AUDIO` | Voice in the room; asked when joining or turning the microphone on, and it can be denied |
| `POST_NOTIFICATIONS` | Invitation notices while the app stays open in the background |
| `VIBRATE` | Gamepad rumble sent by the game |
| `REQUEST_INSTALL_PACKAGES` | Hand a verified release APK to the system installer for updates (Android asks first; the app explains why before) |

Chat images need no storage or media permission: the system's photo picker hands over only the
images the user picks, and its "create document" dialog the file where one is saved.

Touchscreen, microphone, gamepad and Wi-Fi are declared as optional features, so TVs, tablets
without a microphone and phones without a gamepad can install it. The version is read from the
workspace `Cargo.toml`; the signing secrets are the ones above.
