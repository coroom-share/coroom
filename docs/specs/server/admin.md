# coroom-server: admin, admin::users, admin::invitations, admin::status, admin static UI

## admin

Administration: the `/admin` interface (HTML, CSS and JS embedded in the binary, no external dependencies) and the `/api/v1/admin/...` routes, which require an administrator session (the `/admin` web one, without a device, or the app's).

- `STATIC_FILES`: path -> content type and embedded body: `/admin`, `/admin/`, `/admin/index.html`, `/admin/admin.css`, `/admin/admin.js` (plus the split files `admin-views.css`, `admin-users.js`, `admin-panels.js` once merged). Only GET/HEAD; anything else 404.
- `STATIC_HEADERS`: nothing from outside (CSP `default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data: blob:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`), nosniff, no-referrer, DENY, `no-cache`, HSTS.
- Security review of `/admin` (`docs/development/security.md`, "Administration" layer): full headers, no cookies nor `innerHTML` in the UI, and the token lives only in `sessionStorage` and in `Authorization`, so there is no CSRF to exploit.
- `require_admin`: 403 `admin_required` for non-admin sessions.

Routes (`/api/v1/admin/...`): GET/POST `users`; PATCH/DELETE `users/{id}`; POST `users/{id}/password`; DELETE `users/{id}/avatar`; GET/POST `invitations`; DELETE `invitations/{id}`; GET `usage?month=YYYY-MM`; GET `rooms`; GET `settings`.

## admin::users

- `users`: `{ "users": [AdminUser] }` with online state and device count.
- `create_user`: 409 `username_taken`.
- `update_user`: display name / admin flag / disabled. Cannot disable oneself (400). 409 `last_admin` if it would remove the last enabled administrator. Disabling closes sessions and disconnects the user.
- `delete_user`: deletes an account forever: its sessions (and any open room) are closed and it disappears from friend lists. Not one's own: that way the requester, an enabled administrator, always remains.
- `set_password`: validates, stores and disconnects the user.
- `delete_avatar`: removes another user's avatar (moderation): everyone stops seeing it at once.

## admin::invitations

- `invitations`: `{ "invitations": [...] }` with state computed at now.
- `create`: 403 `invitations_disabled` with `COROOM_REGISTRATION=admin`. Empty body = defaults. Validity `1..=INVITATION_MAX_HOURS` hours (default `INVITATION_TTL_HOURS`). Note trimmed, control characters removed, at most 120 chars. Stores only the code hash and a 4-char hint (last chars of the code); the code is returned once.
- `revoke`: 404 `not_found` if missing or already used.

## admin::status

- `usage`: per-user relay bytes for a month (`month=YYYY-MM`, default current), merging unflushed quota bytes; sorted by bytes desc, then username.
- `rooms`: active rooms with guest count, relayed flag and relay counters.
- `settings`: version, protocol, source URL, public host/ports, TLS mode, certificate fingerprint and `notAfter`, registration, relay settings, max guests, UDP reachability and dev mode.

## admin static UI (`apps/server/static/admin/`)

Served by `admin::static_file`, embedded in the binary with `include_str!`; no external dependencies, no
frameworks, no CDN. Uses the system font and theme (light and dark).

| File | Content |
|---|---|
| `index.html` | Page skeleton (`lang="en"`): top bar, status toast, setup view, login view, app view (sidebar + 5 sections), password dialog, `<noscript>` note. No inline script or `style=` (CSP). |
| `admin.css` | Tokens (`:root`, `color-scheme: light dark`, `system-ui` stack, `AccentColor` when supported, dark palette), base elements, top bar, buttons, forms, errors. |
| `admin-views.css` | Cards, layout grid, sidebar, mask icons (inline SVG data URIs), content sections, tables, pills, usage bars, stats, created-code box, settings list, toast, dialog, reduced motion, narrow layout (≤760px). Must load after `admin.css`. |
| `admin.js` | Core: API client, token handling, helpers, view switching, boot, setup/login/logout. Starts `boot` on `DOMContentLoaded`. |
| `admin-users.js` | Users section: list, role/state toggles, password reset dialog, avatar removal (moderation), deletion, creation form. |
| `admin-panels.js` | Invitations, relay usage, active rooms, settings sections; section navigation (`loaders`, `select`, sidebar clicks and arrow keys). |

Scripts are classic `defer` scripts sharing the global scope, loaded in order `admin.js`, `admin-users.js`,
`admin-panels.js`; `boot` runs on `DOMContentLoaded`, i.e. after all three.

Behaviour:
- Talks to `/api/v1` with the web session token, kept in `sessionStorage` (`coroom.admin.token`; gone when the tab
  closes) and sent only in `Authorization: Bearer`. No cookies, no `localStorage`, no `innerHTML`/`outerHTML`: DOM is
  built with `createElement`/`textContent`, so there is no CSRF or HTML injection surface.
- `api()`: JSON in/out, `cache: no-store`; network failure → `ApiError(0, "network")`; non-2xx → server `message` or
  a generic text; a 401 while holding a token clears it and shows the login view.
- Boot: `GET /setup` fills host/version/title; `needed` → setup view; no token → login; else `GET /me` → app.
- Setup creates the first admin (`POST /setup`) then logs in (`POST /auth/login`).
- Players never log in here; they use `coroom login` in the app.
- Avatars need the token, so they are fetched and shown as blob URLs (revoked after load); a failed fetch leaves the
  row unchanged.
- Usage bars set their width via CSSOM because the CSP forbids `style` attributes. Months: last 12 UTC months.
- Rooms refresh every 5 s while the section is shown (timer cleared on section/view change).
- Sidebar: arrow keys move focus like GNOME/KDE lists.
- Settings: read only (changed via `COROOM_*` in `.env` + restart). The server is AGPL: the source URL
  (`COROOM_SOURCE_URL`) is always listed.
