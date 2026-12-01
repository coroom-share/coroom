# Product and UI guidelines

What Coroom does and how it looks and behaves. Code rules are in
[`CONTRIBUTING.md`](../CONTRIBUTING.md); colors, typography and components in
[`development/design.md`](development/design.md).

## Brand
- The name is "Coroom" in prose and in every user-visible text; "coroom" only for the binary, the
  packages and identifiers (`coroom`, `coroom-server`, `io.github.coroom_share.coroom`).

## Who it is for
- **The host** has the game on their computer (Linux or Windows) and wants friends to play it with
  them: they open a room and decide what they share and what each guest may do.
- **The guest** is a friend with an account on the same server, on a desktop or an Android phone or
  tablet, with keyboard and mouse, a gamepad or the touch screen.
- **The operator** is usually one of the group: they run `coroom-server` on a LAN, a VPN or exposed,
  and hand out invitation codes.

## Principles
1. The game comes first: in a room the interface steps aside and only interrupts for something the
   user must know.
2. The connection is shown where it matters, in words: latency, path (direct or relay) and quality;
   its failures always. In fullscreen or immersive play nothing is shown while it is fine.
3. Who can do what is seen and changed in one place: per-person permissions, clear and reversible.
4. Of its system: each platform with its conventions, its theme and its accent.
5. Privacy can be checked, not only promised: safety number, certificate fingerprint, connection
   path.

## Data and formats
- **Every value is explicit**: formats store all their fields, and the loader rejects a file that
  lacks one, naming the field. No values hidden in code for user data.
- **One version in the code**: no aliases for old paths, no readers for old formats, no two models
  in parallel. A breaking change is a major version and brings no migration code.
- **One way to write each value** in formats and specifications.

## Reach
- **Everything the user can do can also be done from the command line**, and a test verifies it:
  `coroom doctor`, `probe`, `login`, `whoami`, `logout`, `friends`, `invite`, `host`, `join`;
  `coroom-server backup`, `admin`, `migrate`.
- **Offline first**: the server and the app work the same on a LAN, a VPN or exposed, without
  outbound internet. Nothing that depends on internet or complicates deployment (automatic
  certificates, third-party services) is added without asking the owner, and it is never on by
  default. The operator provides the certificate.
- **The one exception: updates.** The app checks GitHub releases every 24 hours and installs
  updates automatically, both on by default; Settings can turn each one off. Everything else
  works without internet, and a failed check never blocks anything.

## Latency
- The added overhead stays within the budget of architecture §2: at most 70 ms for "good"
  (about RTT + 25 ms typical, RTT + 7 ms tuned at 60 Hz), with RTT up to about 50 ms; 1080p60 AV1
  at 8–13 Mbit/s; 4 players and 4 spectators per room, voice for up to 16.
- The app measures the RTT and shows the expected quality before entering a room.
- Latency and connection indicators (direct or relay, milliseconds) are visible where they matter
  (principle 2).

## Messages and errors
- **G1. A message only when something fails**, at most 8 words, in every language ("The server
  isn't answering."). Nothing is said while things work; the only exception is the confirmation
  of a pressed action ("Copied" after "Copy report").
- **G2. Errors are caught as early as possible and where they belong**: the host's permission to
  let others control this computer is checked before a room, in Settings → Help and diagnostics,
  not when the room opens or when control is granted.
- **G3. As few errors as possible**, preferably before entering a room.
- **G5. Host errors on the host, guest errors on the guest**: each side sees its own failures;
  nothing is reported to everyone.
- **Nothing blocks.** Warnings are only warnings: Share and Join stay enabled when a check fails
  (audio-only rooms exist). A user who ignores a warning gets almost silent failures, by choice.
- **No external fix advice.** Coroom never explains how to fix things outside Coroom: no commands,
  no system instructions, no other app or store named, in the UI, the catalogs, the docs or the
  log lines shown to users. A message offers only Coroom's own actions ("Allow", "Choose",
  "Check again").
- Raw error text goes to the log, never to the screen; no message carries a path. The log is
  reached from Settings → Help and diagnostics ("Copy report", "Open log folder"). An unknown
  error says only what failed.

## Efficiency
- Zero work when nothing changes; no memory allocation per frame or per hot iteration.
- What the user configures is always respected.

## Product privacy
- No telemetry and no network traffic except what the user sets up (their server, their friends,
  the update check above); consent at the moment of use; everything that affects privacy is shown
  to the user.
- Media is end-to-end encrypted; the server and the relay never see it in clear.
- Every packaging permission (Flatpak, Android, MSIX) is documented with its reason.
- Example data in screenshots, tests and docs is always fictitious ("Ana", "Bea",
  `coroom.example.com`).

## Controllers
- **G4. Controllers are chosen outside a room**, in Settings → Controllers; a room does not ask.
- A controller connected here is forwarded as if it were connected to the other PC: the guest sees
  every controller this computer has, whether it is being sent, and as which player.
- When a controller is not seen or cannot be opened, its row says so within G1, with only
  Coroom's own action at hand ("Detect again"); no reasons or fixes outside Coroom.

## UI
- **D1. One primary button per view.**
- **D2. The side panel sits beside the video**, over it only when the video would get narrower
  than 640 px.
- Confirm only what is irreversible; offer "Undo" for the rest.
- State in words with an icon ("Direct", "Relay · 61 ms"), never color alone.
- No ids, paths or hashes in the main view or in any message.
- A guest's controller is a player ("player 2", "jugador 2"), never a slot: "slot" is the protocol's
  word, not the user's.
- A disabled control shows its reason next to it; Share and Join are never disabled.
- Settings marks only the fields that take effect in the next room ("Next room"); fields that
  apply at once carry no label.
- Keyboard focus always visible and never covered.
- Empty states and errors in the user's language, errors within G1.
- Short animations, clear visual hierarchy, no unstyled default widgets.
- Every new screen is designed before implementation (sketch approved by the owner) and every
  visual change is compared against a real screenshot.

## Accessibility
- AA contrast for all text with any accent color.
- Full keyboard navigation.
- The system's reduced-motion preference is respected.
- Android: 48 dp touch targets and text sizes in `sp`.

## Desktop look and feel
- Feels native on Linux, following GNOME and KDE conventions: the system light or dark theme and
  accent color, the desktop's typography and spacing, the usual keyboard shortcuts, native
  Wayland, HiDPI, and dialogs and notifications through the XDG portals.
- On Windows, the same interface with the system theme.
- On Android, Material 3 with the system's dynamic color.

## Design guide
[`development/design.md`](development/design.md) decides colors, typography, components, do's and
don'ts. What it settles is not asked to the owner; what it does not settle goes to the owner with a
recommendation and a sketch, and the answer is written into the guide.
