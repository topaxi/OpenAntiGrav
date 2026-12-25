---
status: measure
titles: [hd, 2048, omega]
updated: 2026-12-25
summary: "HD and 2048 final composite and target format unread; one RPCS3 session for the HD curve and craft-tint tests"
---

# HD and 2048: does the original render HDR and tone-map it?

Omega does, and it is wired (`oag_post::omega_tonemap`, bloom included;
[tonemap.md](../../docs/ghidra/functions/ps4-omega-eu/tonemap.md)). Ours draws HD and 2048 into a
saturating 8-bit target. No title's textures are HDR
([gtf.md](../../docs/formats/gtf.md), [gnf.md](../../docs/formats/gnf.md)).

## Open

- **HD and 2048 final composite and target format** are unread. A title that renders LDR keeps our
  8-bit path.
- **"HD's track textures feel a bit off"** (player report, 2026-10-05), as a measurement: same
  team and circuit as an RPCS3 capture (RPCS3's frame dump), luminance and saturation of road and
  walls region by region. A missing tone curve is a systematic remap that fits every region; a
  lighting or texture defect is regional. Do not tune to match.
- **Does a craft take on a surface's local colour** (some circuit parts are dyed red)? HD sums an
  SPU point-light list into vertex colours, with one producer wired and 23 unwired
  (`docs/rendering/README.md`, "SPU vertex lights"). Falsifier: an RPCS3 capture of a craft
  driving through a red section, hull RGB before, inside and after. A red shift means a local
  light whose producer is to be found; no shift means the red is baked in the lightmap. Check
  Omega and 2048 only if HD says yes.
- **Omega:** which level of the 256x256 luma chain `ToneMap_UpdateCoefficients` (`0x0178c490`)
  samples, what image starts the chain, and the Pro checkerboard resolve `0x19685a0` (same
  `m_abcd` constants).

## Next Steps

1. One RPCS3 capture session on HD that answers both the curve test and the red-section test,
   same circuit and team.
2. Read HD's and 2048's final composite only if step 1 shows a systematic curve.
