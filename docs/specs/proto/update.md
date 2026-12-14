# coroom-proto: update, update::version, update::release

## update

The update feed: the `latest.json` a release publishes and the versions it compares. No IO: the
download and the HTTP query live in `coroom-session` (`docs/specs/session/update.md`), which
re-exports these items. Fuzzed by `proto_update`.

| Item | Meaning |
|---|---|
| `RELEASES_PAGE` | Releases page, used when there is no specific link. |
| `DOWNLOADS` | Prefix of accepted download links (the project's own releases). |

### `latest.json`

Written by `scripts/latest-json.sh VERSION DIR` from the built packages of a release (sizes and
SHA-256 computed from the files, never from the GitHub API) and deployed to GitHub Pages together
with the Flatpak repository, after the release is public. Every field is required; fields a client
does not know are ignored, and an incompatible change raises `format`.

```json
{
  "format": 1,
  "version": "2.1.0",
  "url": "https://github.com/coroom-share/coroom/releases/tag/v2.1.0",
  "assets": [
    {"name": "coroom-2.1.0-windows-x64.zip", "url": "https://github.com/coroom-share/coroom/releases/download/v2.1.0/coroom-2.1.0-windows-x64.zip", "size": 63963136, "sha256": "<64 lowercase hex digits>"}
  ]
}
```

| Field | Meaning |
|---|---|
| `format` | `FORMAT` (1). A client refuses any other value. |
| `version` | `X.Y.Z`, the published release. |
| `url` | The release page with notes and packages. |
| `assets` | Every file of the release, sorted by name: `name`, download `url`, `size` in bytes, `sha256` in hex. |

`scripts/latest-json.sh` prints the file; it fails on a version that is not `X.Y.Z`, a folder
without packages, or a package name outside `[A-Za-z0-9._+-]` (nothing is escaped). The repository
comes from `GITHUB_REPOSITORY` (`coroom-share/coroom` by default).

## update::version

`Version { major, minor, patch, pre: Vec<String> }`: SemVer `MAJOR.MINOR.PATCH[-PRE][+BUILD]`; build
metadata is ignored; `pre` is empty for a release (`beta.2` → `["beta", "2"]`).

- `Version::parse(text)`: accepts `1.2.3`, `v1.2.3`/`V1.2.3`, `1.2.3-rc.1`, `1.2.3+abc`. `None` if not
  SemVer: exactly three numeric parts, no leading zeros, pre-release identifiers non-empty and
  `[0-9A-Za-z-]`.
- `Display`: `X.Y.Z[-pre.joined.by.dots]`.
- `Ord`: SemVer 2.0 precedence (§11): numbers first; a pre-release sorts before its release; between
  identifiers, numeric ones by value and before alphanumeric ones (ASCII order); a longer pre-release
  list wins when all shared identifiers are equal. Example chain (§11.4): `1.0.0-alpha < -alpha.1 <
  -alpha.beta < -beta < -beta.2 < -beta.11 < -rc.1 < 1.0.0`.

## update::release

- `Package`: the self-installing packages, each with a fixed name in the release.
  `WindowsZip` (portable Windows zip, `coroom-X.Y.Z-windows-x64.zip`), `AndroidApk`
  (`coroom-X.Y.Z-android.apk`). `asset_name(version)` builds the name for `version` (`2.1.0`).
- `Asset { name, url, size, sha256: Option<[u8; 32]> }`: one package of a release; `url` always
  from the project's releases; `sha256` from `latest.json` (always present there; `None` only in
  hand-made assets, which `download` refuses).
- `Release { version, url, assets }`: a release newer than this version (`version` like `2.1.0`, `url`
  the release page with notes and packages).
  - `Release::new(version)`: a release with no packages (tests and screenshots); url
    `RELEASES_PAGE/tag/v<version>`.
  - `asset(package)`: that package of this version, if present.
- `FORMAT`: the `latest.json` format this version reads (1).
- `newer_than(current, body)`: parses a `latest.json` body and returns its release if newer than
  `current`. Errors: invalid own version, invalid JSON or a missing field (named), a `format` other
  than `FORMAT`, a version that is not one, a `sha256` that is not 64 hex digits (`hex::decode_array`). A `url` outside `RELEASES_PAGE` is
  replaced by `RELEASES_PAGE`. Security: only assets whose link starts with `DOWNLOADS` are kept;
  nothing is downloaded from anywhere else.
