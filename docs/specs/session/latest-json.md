# coroom-session: the `latest.json` update feed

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
