---
status: re-first
titles: [hd]
updated: 2026-12-25
summary: "Under HD's glass floor ours draws white-grey where the original draws green ground (Amphiseum) or a darker road (Talon's)"
size: S (25)
difficulty: medium (30)
---

# What shows through HD's glass floor draws white in ours

2026-12-25, lane `talons-glass`, seen on fresh RPCS3 cold-boot pairs; not touched.

## Open

- The Amphiseum, craft teleported to `262,-47,121` (Harimau, Time Trial): under the craft the original shows green
  ground through the glass, ours white-grey. Mean RGB of the box `(850,900)-(1050,1060)`: original `(61,64,38)`,
  ours `(127,128,125)`.
- Talon's Junction, teleport `76.9,-46,148`: a white blob on the left glass lane that the original lacks. It stays
  with the glass slot (417) skipped, so it is not the glass.
- Neither is the glass's reflection term (`docs/formats/rcsmaterial.md`, "The glass floor's reflection"): both are
  there without it.
- **Not checked:** whether the two are one cause, and which chunk draws the white.

## Next Steps

Re-take the two poses, find the chunk with `OAG_SKIP_SLOT`, and read its program.
