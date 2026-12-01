# Security review: code and devices

Part of the security review of Coroom; the entry point, summary and threat model are in
[`security.md`](security.md). This file holds §2.10–§2.13 of the review by layer. The rest of §2 is
in [`security-review.md`](security-review.md) (§2.1–§2.6) and
[`security-review-server.md`](security-review-server.md) (§2.7–§2.9, §2.14).

### 2.10 Post-quantum signatures (ML-DSA)

`ml-dsa` 0.1.1 from RustCrypto (final FIPS 204, published in June 2026, Apache-2.0 or MIT license;
its README warns that it has no independent audit) was evaluated with the `pq-sign` feature of
`coroom-crypto`, **disabled by default**:

- `Identity::pq_signing_key()`: ML-DSA-65 key derived from the Ed25519 seed (nothing more to
  store); `Identity::hybrid_public_key()` publishes it bound to the identity with an Ed25519
  signature.
- `Identity::sign_hybrid` / `verify_hybrid`: Ed25519 and ML-DSA-65 over the same message with the
  prefix `0x01 ‖ "coroom hybrid signature v1" ‖ 0x00` (and FIPS 204 context
  `"coroom identity v1"`); **both** halves are needed, and the Ed25519 half is not valid as a
  classical signature of the same message.
- Tests: `the_pq_key_is_derived_deterministically_from_the_identity`,
  `hybrid_signatures_need_both_halves`, `a_pq_key_not_bound_to_the_identity_is_rejected` (in CI
  with `cargo test -p coroom-crypto --features pq-sign`).

No protocol uses it: doing so changes the MLS `KeyPackage` (the `openmls` suite is still Ed25519),
the device challenge and the safety number. It is ready for use once there is a stable MLS suite
with ML-DSA and the protocol version is raised.

### 2.11 `unsafe` code

Count with `grep` (`cargo-geiger` is not used: it also counts the dependencies, which are not
audited here) and `cargo clippy -W clippy::undocumented_unsafe_blocks -W clippy::missing_safety_doc`
without warnings in the crates that use it:

| Crate | `unsafe` | Where |
|---|---:|---|
| `coroom-codec` | 63 | FFmpeg (`rsmpeg`) and Vulkan (`ash`) in zero-copy import |
| `coroom-capture` | 30 | PipeWire (DMA-BUF) and Windows.Graphics.Capture |
| `coroom-render` | 14 | Import of Vulkan images into `wgpu` (`as_hal`, `texture_from_raw`) |
| `coroom-input` | 10 | `SendInput` and the client of the Windows gamepad driver (cfgmgr32, `CreateFileW` and `DeviceIoControl`); on Linux, `HIDIOCGFEATURE` over `hidraw` (feature reports of the raw gamepad). The Windows guest reads the gamepad with `hidapi`, without `unsafe` of its own |
| `coroom-audio` | 10 | WASAPI audio sessions (COM) and real-time priority (`sched_setscheduler`, `RLIMIT_RTTIME`, `gettid`; MMCSS on Windows) |
| `proto`, `crypto`, `transport`, `session`, `ui`, `coroom`, `coroom-server` | 0 | `unsafe_code = "deny"` in the workspace |

Everything that parses data from the network is in crates without `unsafe`.

### 2.12 Raw gamepads (raw HID)

With the **raw** gamepad, the guest sends its gamepad's HID descriptor, its feature reports and each
input report, and the host creates an identical device (same VID/PID and descriptor): with UHID on
Linux, with the Virtual HID Framework on Windows (Coroom's driver, §2.11). That lets the guest
define **any** HID device on the host's machine, so:

- **The host decides, per guest.** There is only a raw gamepad with a granted slot and the "Raw"
  mode (`Permissions::gamepad_raw`, on by default when granting the slot; "Converted to Xbox 360"
  removes it at once). Without a slot nothing is created, as before.
- **The descriptor is validated before creating anything** (`proto::hid::parse`): 4 KiB at most,
  Push and Pop and collections paired, reports of 512 bytes at most; it has to declare a gamepad
  (Game Pad, Joystick or Multi-axis), and if it also declares a keyboard, mouse, *system control* or
  *consumer control* the keyboard and mouse permission is needed (otherwise it goes converted and
  the card says why). So a "gamepad" cannot type on the host without the keyboard permission.
- **Limits**: name of 128 characters, 32 feature reports of up to 8 KiB in total, input reports of
  512 bytes at most and only for the guest's own slot (what belongs to another slot is discarded
  and counted); on pause the device is removed, and when kicking, removing the slot or
  disconnecting the gamepad, too.
- **Towards the guest** only the output reports (rumble, lights) of its own gamepad go back and,
  with the converted one or a wired Xbox, the state of its two motors (`GamepadRumble`, two
  numbers), encrypted like the rest of the control. The system's `GET_REPORT` requests are answered
  with the feature reports the guest sent when connecting, without a round trip over the network.
- The fuzzing target `proto_hid` covers the parser ([§3](security-findings.md#3-fuzzing)).

- **On Windows**, the driver's control device is exclusive (one program at a time) and only SYSTEM,
  the administrators and the user with the logged-in session open it; when Coroom's handle closes
  (or Coroom dies), the driver removes its gamepads. The driver checks the limits of each request
  again (sizes of the descriptor, of the reports and of the features) before touching anything.
  Anyone opens the Xbox 360 gamepads (the games), but their private commands are only valid for the
  handle that activated them.

What it does not cover: a raw gamepad with a valid descriptor can lead the kernel down the paths of
specific HID drivers (`hid-playstation`, `hid-nintendo`… on Linux; the Windows HID class drivers)
depending on the VID/PID it declares. It is the same surface as plugging that gamepad in over USB; a
host that does not trust a guest leaves it on "Converted" or without a gamepad.

### 2.13 Dependencies

`cargo deny check` (RustSec advisories, licenses, banned and duplicate crates) in CI; all versions
pinned with `=`. Those reviewed explicitly: `ml-dsa` (optional), `fluent-bundle`, `fluent-syntax`
and `unic-langid` (Project Fluent, Apache-2.0 or MIT), `libfuzzer-sys` (only in `fuzz/`), `hidapi`
(MIT, only on Windows and with its Rust backend, no C: the guest's raw gamepad), `image` (MIT or
Apache-2.0, only PNG, JPEG and WebP, in Rust: the image chosen as avatar in the client; the server
only uses `png`).
