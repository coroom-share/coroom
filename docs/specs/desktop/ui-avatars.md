# coroom desktop: avatars in the UI (`ui::avatars`)

## overview

Avatars in the UI: the ones in memory (by version), which are still to request, changing or
removing the own one from Settings, and the backend jobs that fetch and upload them. Items carry no
doc comments: documentation lives in this spec.

- Each avatar's version arrives with whoever carries it (the account, friends, the room's guests
  and the members of the room one is in). After each event `requests` asks for what is missing
  (`Effect::FetchAvatars`) and the backend looks in the disk cache (`crate::avatar::DiskCache`) or
  downloads it. Until it arrives (or if it cannot be read) the initials show.
- `Store`: images by version, requested ones, `Unavailable::Unusable` (cannot be read, or the
  server no longer has that version: never requested again) and `Unavailable::Unreachable` (the
  server could not be reached: no session, down, no answer). Unreachable ones are requested once
  more with the next sign that there is a server (`retry_trigger`: signed in, signaling back,
  friends or room list arrived, the own avatar changed), checked before the app processes the
  event: no timers, and not every event asks again. After uploading the own avatar, if its new
  version did not arrive, the later "change saved" event asks again. `Store::insert` adds a decoded
  avatar (screenshots and tests).
- `wanted`: every `(user, version)` the UI can show now. `of`, `of_user` (from the friends list
  with requests: invitations and join requests come from friends), `of_member` (whoever is in the
  room with a guest id, 0 the host, seen from this computer, as host or guest; `own` the own one).
  Someone sharing a room without being a friend also shows their avatar and its change live.
- `view`, `ringed_view` (with the "talking" ring in Members), `settings_row` (Settings → Account:
  the own avatar large, "Change image…" and "Remove"; `SETTINGS_SIDE`, the icon side of the other
  rows). `Msg` covers picking an image (the system file picker) and removing it.

## backend jobs (`fetch`)

- `fetch`: brings `wanted` from the disk cache or the server (saved to the cache) and reports an
  `Event::AvatarLoaded` for each. `upload` prepares the image at a path, uploads it and fetches the
  version the server stored. `image_of`: a PNG ready to draw, `None` if unreadable.
- `pick_image`: the file picker for PNG, JPEG or WebP; `Ok(None)` when cancelled; blocks until the
  dialog closes, so it runs in a backend job. Linux: the `FileChooser` portal (GNOME and KDE show
  their own dialog, also in Flatpak). Windows: `IFileOpenDialog` in a COM apartment of its own
  thread, filtered to the accepted images.

## store and cache entry points

Tests are under `ui::avatars::tests`.

| Item | What it does | Test |
|---|---|---|
| `Store::missing` | of the wanted `(user, version)` pairs, those neither loaded, requested, unusable nor unreachable (user 0 never); marks them requested | `each_version_is_asked_for_once` |
| `Store::loaded` | records a fetch result: the image, or the version as unusable or unreachable | same; `more::cached_avatars_are_loaded_without_a_session` |
| `Store::retry_unreachable` | forgets the unreachable versions so the next `missing` asks for them once more | `what_did_not_arrive_over_the_network_is_asked_for_again_once_per_retry` |
| `disk_cache` | the `DiskCache` under the data directory (`avatars/`) | `more::the_disk_cache_lives_in_the_data_directory` |
