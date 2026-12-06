---
status: ready-to-wire
titles: [pulse]
updated: 2026-12-06
summary: "PCSX2 Pulse pack: 726 of 771 names reproduced (the rest are runtime-rewritten strips), model textures wired; open: the other PS2 texture consumers"
categories: [tooling]
size: M (30)
difficulty: medium (50)
---

# PCSX2 texture pack

Law, evidence and census: `docs/formats/pcsx2-texture-pack.md`. Wired: model textures
(`Ps2TextureSet`), pack discovery in folders and whole zips (`docs/tools/mods.md`, "Pack
collections").

## Open

- **45 names are runtime variants of nine disc textures** (`docs/formats/pcsx2-texture-pack.md`,
  "Not reproduced"): the game rewrites those strips' texels, so no disc bytes name them. Naming
  them needs the texels the game writes (the text draw), found by tracing what writes the
  textures, not by a PCSX2 dump; low value (45 of 771 names, text strips).
- **A pack for a game that is not Pulse or Pure** (the download's Fusion PCSX2 pack) is
  recognised and listed, and never opened; decide whether the MODS page should hide it.
- **Mipmaps**: PCSX2 hashes the mip chain into the texture hash when mipmapping is on. The pack
  asks for it off and no Pulse PS2 texture authors a level; unchecked beyond that.

## Next Steps

1. Look at the PS2 front end (menus, garage) with the pack on; wire any art that still draws the disc's.
