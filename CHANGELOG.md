# Changelog

Every version follows strict Semantic Versioning; the version lives in the workspace `Cargo.toml`.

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
