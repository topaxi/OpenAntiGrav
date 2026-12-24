---
status: re-first
titles: [omega]
updated: 2026-12-25
summary: "Omega leftovers: lighting chosen values, PVS pads, race sound cues beyond the start, unread Wwise parts, patch censuses"
---

# Omega Collection: lighting, sound and census leftovers

Omega races, collides, culls and plays music. The record is
[omega-status.md](../../docs/formats/omega-status.md); the executable's pages are under
[ps4-omega-eu](../../docs/ghidra/functions/ps4-omega-eu/README.md). Program path in Ghidra:
`/ps4-omega-eu/eboot.bin`.

## Open

- **Prelit lighting** ([lightmap-prelit.md](../../docs/ghidra/functions/ps4-omega-eu/lightmap-prelit.md)):
  the vertex-colour variant (`NOVAColor`) is not wired; it needs role bits the PS4 `.rcsmaterial`
  container does not yet provide. 24 of 4,664 nova shaders do not match the census pattern. The
  shadow-light factor is unsettled in the record: omega-status.md says both "left at 1" (chosen, not
  measured) and "wired since `omega-2048-road`" (the road materials); check which programs get it.
- **PVS**: `CHUNK_PAD` and `CHUNK_TRUST_RADIUS` are HD's (12-unit cells), Omega's cells are about
  5.6 apart ([hd-pvs.md](../../docs/formats/hd-pvs.md), chosen, not measured). The four `zone_N`
  circuits ship no binary `.pvs` and draw every chunk.
- **Race sound effects**: only the start plays its Wwise events. Every other cue waits on
  [wwise-sound.md](../../docs/ghidra/functions/ps4-omega-eu/wwise-sound.md)'s "Open" list.
- **Unread Wwise** ([wwise.md](../../docs/formats/wwise.md)): parts of `HIRC` (base parameters,
  switch values, bus and state definitions), `smpl` loop points, and the 1,450 `Play` actions
  naming an object no shipped bank defines.
- **Mount order**: `oag_omega::EXTRA_CANDIDATES` puts the patch ahead of the base (chosen, not
  measured; settle with a capture).
- `omega_declaration_ground_truth.rs` and `omega_animation_ground_truth.rs` (`crates/rcs/tests/`)
  read `data00`-`data04` only, not the patch's `data08`.
- `data03.psarc` (the smallest base archive) was never checked for content outside the known roster;
  the patch's four were ([source-images.md](../../docs/reverse-engineering/source-images.md)).

## Next Steps

1. Add `data08` to the declaration and animation censuses.
2. Wire the next race cue once its switch groups are read.
