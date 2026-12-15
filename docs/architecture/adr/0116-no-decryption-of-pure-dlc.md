# ADR-0116: The engine does not decrypt Wipeout Pure's DLC

## Status

Accepted (2026-12-15). Supersedes [ADR-0033](0033-external-key-material-for-decryption.md).

## Context

Wipeout Pure's seven PSN DLC packs ship `pi.wad` encrypted. ADR-0033 had the
engine decrypt them in process, with a user-supplied key table under
`data/keys/`. On 2026-12-15 the project decided that it does not break or decrypt
any copy protection or DRM ([legal.md](../../overview/legal.md), "No circumvention"),
the same day the PS3 disc decryption was removed. The Pure packs were the last
place the engine applied a cipher to a player's files.

## Decision

- No code in the workspace decrypts a Pure pack or reads its key table.
  `oag_formats::pure_dlc` (the cipher, the key parser, `decrypt_pack`), the `keys`
  parameters of `oag_source::dlc` and `load_pure_dlc_keys` are removed.
- A pack the player supplies already decrypted still mounts, for Pure only. A pack
  is Pure's when one of its archives is named `pi.wad` (`oag_source::dlc::is_pure_pack`);
  every other plain pack is Pulse's. The name is used because Pure and Pulse
  manifests share a schema. Evidence: `docs/formats/dlc-pack.md`, "Pure's packs
  are encrypted".
- An encrypted pack is a zip with a member named `pi.wad` that is not a WAD. It is
  skipped, the game starts, and one `warn` line per zip per start says: "`<zip
  name>`: This Pure DLC pack is encrypted. OpenAntiGrav needs a decrypted pack from
  your own copy." The names are also returned as data (`Scan::encrypted`).
- The recovered format facts and function names stay in `docs/`. Instructions for
  decrypting, and key sources, do not.

## Consequences

- A player who owns Pure DLC gets none of it from the zips as downloaded. They need
  a decrypted pack from their own copy, which this project does not explain how to
  make.
- Packs decrypted by an earlier version sit under `<cache>/dlc/pure/` and are no
  longer walked, so they do not mount. Nothing is deleted from a player's cache.
- A Pure pack renamed away from `pi.wad` is not recognised as Pure's and would
  mount behind Pulse.
- Ground truth for Pure's DLC reads a folder of decrypted packs the maintainer
  supplies and skips without one.
