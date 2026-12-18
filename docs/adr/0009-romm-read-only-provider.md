# ADR-0009: RomM is a read-only remote library provider, not a ROM source

**Status:** Accepted · 2026-12-18

## Context

RomM is a self-hosted ROM manager and emulator frontend. A collector who runs
RomM already has a curated catalogue there: platforms, titles, metadata, cover
art, collections and play state. Vitrine should be able to show that catalogue
as a remote library without importing files or turning into a downloader.

RomM's API (5.4.1) offers browser sessions, HTTP Basic, OAuth2 bearer tokens and
long-lived **Client API Tokens** (`rmm_…`). Tokens are scoped per user and
recommended for companion apps; ROM content is served by authenticated content
endpoints, while cover resources live under `/assets/romm/resources/`.

Vitrine's own scope is explicit: it does not bundle, download, or link ROMs,
BIOS/firmware or keys. A connection to the user's own RomM server is different
from fetching content from third parties, but it still must not silently pull
ROMs into Vitrine.

## Decision

Add RomM as a **read-only remote library provider** (`vitrine_core::romm`).

- **Connection configuration.** A normalized server URL is stored in the local
  `settings` table (`romm.server_url`); the Client API Token is stored only in
  the OS keychain under service `app.vitrine.launcher`, account
  `romm.client_api_token`. Tokens never enter SQLite, logs, error messages or
  the repository. The token field is write-only in the UI.
- **API client.** `RommClient` talks to `GET /api/heartbeat`,
  `GET /api/platforms` and paginated `GET /api/roms` with
  `Authorization: Bearer <token>`. It only reads metadata and artwork URLs; it
  never calls `/api/roms/{id}/content/...`, `/api/roms/download` or any write
  endpoint.
- **Mapping.** RomM platforms are mapped onto seeded Vitrine `systems.id`s where
  identifiers match (for example `ps2`, `gamecube`/`gc`, `snes`, `gba`, `switch`,
  `psx` → `ps1`, `gbc` → `gba_v2`). Unknown platforms still appear as shelf
  cases with PC fallback geometry.
- **Artwork.** Cover URLs point at RomM's public library-resource route
  (`/assets/romm/resources/<path>`), using the large cover first and falling
  back to the small cover or an external HTTP(S) `url_cover`. If an image fails
  to load, the shelf falls back to its local generated spine/case art.
- **Local cache and offline state.** Each successful sync stores a snapshot in
  `settings` (`romm.library_cache`). At startup the UI shows the cached snapshot
  immediately and refreshes in the background. A failed refresh keeps the cache,
  marks it stale and surfaces a typed error (offline/timeout vs 401 vs 403 vs
  setup wizard vs server error). Changing servers clears the old server's cache.
- **Interaction.** Remote titles appear in the same shelf alongside local
  sources. Selecting a remote title offers **Open in RomM**, which opens
  `<server>/rom/<id>` in the system browser. No ROM file is transferred.

## Consequences

**Positive**

- The whole metadata/auth/cache path is testable in `vitrine-core` with a local
  mock HTTP server and an in-memory secret store, with no Tauri or GUI toolkit.
- Token handling follows the existing blueprint rule: secrets live in the OS
  keychain, not SQLite.
- A RomM outage does not empty the shelf: the last snapshot remains legible and
  is labelled stale.
- The provider is additive: local discovery and launch paths are untouched.

**Negative**

- Remote cover art is loaded from the configured server, so it is unavailable
  offline until the artwork cache milestone; generated spine/case art covers the
  gap.
- Platforms not present in Vitrine's `systems` table fall back to PC geometry
  until that system is added as data.
- Client API Token creation is a manual RomM administration step; username and
  password are deliberately not stored.

## Scope boundary and next milestone

ROM transfer and launch remain **out of scope for this slice**. A later,
separate milestone may add an explicit, user-initiated "Download to my library"
action that writes into a user-configured emulator/library path using RomM's
authenticated content endpoint. It must never auto-download, bundle or upload
ROMs to third parties, and it must keep the same scope rule: the source is the
user's own RomM server. BIOS/firmware files are never fetched by Vitrine.

See [`docs/romm.md`](../romm.md) for setup and API details.
