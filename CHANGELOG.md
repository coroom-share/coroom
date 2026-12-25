# Changelog

Every version follows strict Semantic Versioning; the version lives in the workspace `Cargo.toml`.

## 1.5.0

Pictures in the room chat.

- Send pictures in the chat of a room: attach them with the button, paste them or drop them on
  the window, or pick them from the gallery on Android. JPEG, PNG and animated GIF, up to four at
  a time, with or without text. Click one to see it large and to save it. On Linux under X11
  pictures are attached with the button; pasting and dropping them need Wayland.
- Pictures are end-to-end encrypted like the text: the server and the relay only carry sealed
  bytes. Whatever you send is written again first, so its place, camera and any other metadata
  never leave your device.
- A picture never takes from the game: it travels at a quarter of what video uses and waits
  whenever video needs the link.
- Each person can send 8 pictures and 32 MiB a minute. A room keeps the pictures of its last 50
  messages while it is open, and nothing is written to disk unless you save it.
- From the command line, in a room: `image PATH [TEXT]`, `save-image ID PATH` and
  `cancel-image ID`.
- Android: the room screen stays open with the same mute when the host hands the room over,
  cancelling while joining really leaves, and the microphone opens at once when its permission
  is given inside the room.
- Desktop: Send works with a click while the chat field has the focus, a chat message sounds
  while the host is on another page, and letting go of the push-to-talk key behind a dialog
  stops talking.
- This version changes the room protocol: the server and everyone in the room need 1.5.0.

## 1.4.1

The server's relay keeps its full UDP buffers on any Linux host.

- Server: with the Compose file's new `cap_add: NET_ADMIN`, the relay gets its full 8 MB UDP
  buffers without raising `net.core.rmem_max`/`wmem_max` on the host by hand. Existing setups
  add those two lines to their Compose file; without them the server works as before.

## 1.4.0

Sound follows the system's default device on Windows, and the update check no longer depends on
GitHub's API.

- Windows: with output, microphone or the host's game sound on the system default, changing the
  default device (or unplugging the one in use) moves Coroom's sound to the new one within a
  second, without leaving the room. A device chosen by name stays where it is.
- The update check reads a small file the release publishes on the project's GitHub Pages, so a
  network that GitHub's API rate-limits no longer makes it fail. Every package in it carries its
  SHA-256, checked before installing.
- The server image is only published when the server changed; the release notes name the image
  that applies.
- owned_ttf_parser 0.25.3 and ab_glyph 0.2.33: the previous owned_ttf_parser was withdrawn for a
  memory safety fault.

## 1.3.0

Noise suppression costs far less processor, and the microphone test sounds as in a room.

- Standard and Advanced run the same models in int8 with `coroom-denoise`, our own runtime, on
  processors with AVX2 (most from the last ten years), using AVX-VNNI or AVX-512 where there are:
  Standard uses about a quarter of the processor it did and Advanced about what Standard used. The
  quality you choose is always the one used, with the same delay; processors without AVX2 keep the
  previous engine.
- The microphone test in Settings → Audio applies the same processing as a room, with the chosen
  noise suppression, and a quality change is heard at once.

## 1.2.0

Typing and the voices around you no longer reach the room.

- Noise suppression uses a model (FastEnhancer, run on this computer: nothing is downloaded and
  the voice never leaves the encrypted channel). It removes typing, clicks and people talking in
  the same room, not only steady noise. Settings → Audio → Noise suppression is always on, in one picker:
  Basic (the previous suppression, no delay), Standard (the default, about 18 ms) or Advanced
  (about 21 ms and much more processor). It changes at once, also in the middle of a room.
- Windows has the same voice processing as Linux: echo cancellation and automatic gain, which it
  lacked (it had a noise gate).
- Gain control now measures the voice after the noise is removed, so it no longer raises the
  background.
- serde 1.0.230 and serde_json 1.0.157: the previous versions were withdrawn and had security
  advisories (RUSTSEC-2026-0649, -0650 and -0659).

## 1.1.2

- A guest whose voice nobody heard (while still shown as talking) is heard again. If the guest
  joined the group while its microphone was still opening, its voice was sealed with the host's
  key and the host dropped it. Now a session sends only as its own member, learned once when it
  joins, and sends nothing before; the host logs voice that arrives sealed by another member.

## 1.1.1

- The host's source card shows only the codec and the encoder ("AV1 by NVENC") in one line, cut
  with "…" when it does not fit; the encoder's calibration and rate control go to the log.
- Windows: after "Restart and update" the window hides at once instead of staying blank while the
  update installs. If an update was left half done, the next start checks for versions at once and
  shows why it did not install, instead of saying this is the latest version.

## 1.1.0

Problems are caught before a room and said in a few words.

- Settings → Help and diagnostics checks whether this computer can share (remote control, screen
  capture, video encoder, virtual controllers, audio) and join (controller, video decoder, audio)
  without opening a room. Home shows "Pending items. Open diagnostics" when a check fails; Share
  and Join stay enabled. The same page copies a report and opens the log folder.
- Joining errors appear under the code field, with the code kept: no room with that code, a full
  room, a server that does not answer, a server whose identity changed.
- Inside a room each side sees only its own failures, in at most eight words: connection lost and
  given up, no video, the host's encoder restarting or failed, a controller unplugged, an audio
  device lost.
- The room keeps running when the server goes away, for guests on a direct link, and comes back
  with a new code. A failing video encoder restarts by itself. A lost audio device falls back to
  the system default.
- On Windows, Xbox controllers keep being read while Coroom is not the active window.
- Every error and warning is at most eight words, in English and Spanish, without file paths or
  advice about other software. Settings mark only what waits for the next room.
- The side panel sits beside the video. Buttons that open options point at their panel. One
  primary button per view. Numbers follow the language. Disabled controls say why. Contrast fixes.
- Android: the same messages, joining errors under the code field, two checks before joining.

## 1.0.0

First release.

- Remote play with friends: the host's video at 1080p60 by default (up to 4K and 120 fps, 4:4:4
  and HDR10 when everyone supports them) with hardware AV1, HEVC or H.264 and no CPU copies (Vulkan
  Video, NVENC, AMF, QSV, VA-API), game audio in sync with the video, and optional voice.
- Guest input: keyboard, mouse (desktop or immersive) and up to 8 gamepads, with per-guest
  permissions; each gamepad pass-through (its own VID/PID and HID descriptor) or converted to Xbox
  360; libei, uinput and UHID on Linux, `SendInput` and a user-mode gamepad driver on Windows.
- Connection: direct QUIC between peers when NAT allows it, otherwise through the server's relay;
  rate control that copes with loss and jitter, FEC and retransmissions.
- End-to-end encryption with MLS, SFrame and HPKE (X-Wing, post-quantum), with a safety number to
  compare.
- Self-hosted server in one binary and one UDP port (plus a TCP fallback): accounts, friends,
  invitations, a relay with quotas and web administration; with the operator's certificate or a
  self-signed one, on a LAN, a VPN or exposed.
- Desktop app with the system theme, accent and font, keyboard navigation, and English and Spanish
  texts; Android guest app.
- Packages: Flatpak with a signed repository, MSIX and portable `.zip`, Android APK, and a
  multi-architecture server image.
