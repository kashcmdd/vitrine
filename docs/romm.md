# RomM remote library

Vitrine can show a **read-only** view of a self-hosted [RomM](https://romm.app)
library alongside local games. This slice fetches platforms, titles, metadata
and cover-art URLs from your RomM server and caches the catalogue locally. It
does **not** download ROMs or BIOS/firmware files. See
[ADR-0009](adr/0009-romm-read-only-provider.md).

## Setup

1. In RomM, open **Administration → Client API Tokens** and create a token for
   Vitrine with these scopes:
   - `roms.read`
   - `platforms.read`
   - `assets.read`
2. Copy the `rmm_…` token (it is shown once).
3. In Vitrine, open the **RomM** panel from the header, enter your RomM base URL
   (for example `https://romm.example.com` or a tailnet URL) and paste the
   token.
4. **Test connection** checks the server version and token. **Save & sync**
   stores the connection and refreshes the library.

A bare host or `host:port` defaults to `https://`. A trailing `/api` and
trailing slashes are stripped, so pasting the base URL RomM advertises works.

## What is stored where

| Data | Location |
|---|---|
| Server URL | Local SQLite `settings` key `romm.server_url` (app data `vitrine.db`) |
| Cached library snapshot | Local SQLite `settings` key `romm.library_cache` |
| Client API Token | OS keychain, service `app.vitrine.launcher`, account `romm.client_api_token` |

The token is never stored in SQLite, written to logs, returned to the webview,
or included in error messages. The settings panel treats the token field as
write-only; leaving it blank while editing the URL keeps the stored keychain
entry.

## API surface used

All requests send `Authorization: Bearer <token>` and only read:

- `GET /api/heartbeat` — server version and whether the setup wizard is active.
- `GET /api/platforms` — platform names, slugs and counts.
- `GET /api/roms?limit=100&offset=…` — paginated ROM metadata, stopping when the
  reported total is reached or pages empty.

Cover art URLs are built from `path_cover_large` / `path_cover_small` under
`/assets/romm/resources/…`, with `url_cover` as an HTTP(S) fallback. "Open in
RomM" opens `<server>/rom/<id>` in the browser. This slice never calls
`/api/roms/{id}/content/…`, `/api/roms/download`, or any write endpoint.

## Offline and error states

- The cached snapshot is shown immediately on startup; a background sync then
  refreshes it. Remote titles sit on the same shelf as local ones.
- If a refresh fails, the cached library stays visible and is marked stale. The
  panel distinguishes:
  - unreachable / timeout (offline),
  - 401 rejected token (re-enter the Client API token),
  - 403 missing scope (`roms.read`, `platforms.read`, `assets.read`),
  - setup wizard still active,
  - invalid URL/configuration, keychain failure, rate limiting and server
    errors.
- Cover images are fetched by the webview from the configured server; if an
  image fails to load, the shelf keeps its generated spine/case art.
- Changing the server URL clears the cached snapshot so another server's library
  is never shown under the new URL.

## Platform mapping

RomM platform identifiers are mapped onto Vitrine's seeded systems where
possible (for example `ps2`, `gamecube`/`gc`, `snes`, `gba`, `switch`, `n64`,
`nes`, `genesis`/`md`, `dreamcast`/`dc`, `gb`, `gbc` → `gba_v2`, `psp`, `nds`,
`wii`, `saturn`, `psx`/`ps1` → `ps1`). Unknown platforms remain visible with PC
fallback case geometry until they are added to the `systems` table.

## Deliberately out of scope for this slice

- Downloading a ROM into a local emulator/library path or launching it. A
  future opt-in milestone may add this using RomM's authenticated content
  endpoint, strictly on explicit user action and only from the user's own RomM
  server (ADR-0009).
- BIOS/firmware downloads.
- Push/pull save-state synchronisation and playtime write-back.

## Verification

```bash
cargo test -p vitrine-core --all-features
cargo clippy -p vitrine-core --all-targets --all-features -- -D warnings
npm test
npm run typecheck && npm run build
```
