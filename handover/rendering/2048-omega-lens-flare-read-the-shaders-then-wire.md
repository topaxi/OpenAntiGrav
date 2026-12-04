---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-04
summary: "2048/Omega sun flare: law, programs, both occlusion paths and the H ray gates read; settle Omega's 1..2 occlusion scale, then wire"
size: M (45)
difficulty: medium (55)
---

# The 2048-lineage sun lens flare: wire it on 2048 and Omega

2026-12-04, lanes `empire-climb` then `flare-read`. The law, addresses, programs, both occlusion paths and the census:
[`ps4-omega-eu/lens-flare.md`](../../docs/ghidra/functions/ps4-omega-eu/lens-flare.md) (shared law, Omega) and
[`vita-2048-eu-v104/lens-flare.md`](../../docs/ghidra/functions/vita-2048-eu-v104/lens-flare.md) (2048's visibility).

**Why it matters.** It is the largest error shared by Omega's `empire-climb-2048` pair and 2048's `2048-vita/empire-climb`
pair: inside 300 px of the sun the original is 92 to 127 grey brighter on Omega (r < 200) and 44 to 116 on 2048 (r < 200),
about 29 % and 23 % of each pair's low-frequency error. `Use Lens Flare=1` on every race circuit of both titles (census
on the doc page), so the wire moves every 2048 and Omega race pair with the sun in view.

## Open

- **Omega's occlusion scale.** The `Scale` reduce pass computes `Texture1 + 1.3077 * mean(visible * SunMask)` into an
  R32 float texel. Slot 1 is not bound by that pass and statically still holds `SunMask` (centre 1.0). That gives a term
  of 1..2 (about 2.0 with the sun clear), confidence 55. An empty slot gives 0..1, confidence 40. Either way the sun-clear
  value differs by 2x. Falsifier: an Omega original frame with the sun inside the view but fully behind scenery. The
  flare at half brightness means 1..2; no flare means 0..1.
- **2048's query primitive** shape (`FUN_81297020`'s mesh kind) and the GXM depth-function enum values, both unread.
  They change the edge fraction, not the clear or covered value.
- **2048's fragment program squaring the texel RGB** (confidence 50, `vita-usse.py` decode); Omega's does not.

## Next Steps

1. **Settle Omega's scale on the Empire Climb pair (about an hour inside the wire).** The sun is clear there, so the
   two readings differ by 2x. Render the pair at both scales (term 2.0 and 1.0 with the sun clear) and compare each
   with the ring-bias table on the Omega page (-127 / -119 / -92 / -38 grey by radius). The scale that closes the bias
   wins; record it on the page as measured against the pair, capped at about 70 because bloom and tonemap confound it.
   If neither closes it, report that as a finding; do not pick a scale. No compare-page Omega original shows the sun
   behind scenery (24 checked), so a covered-sun frame needs a new shadPS4 capture.
2. **Wire as `Title` data (about a day with re-renders).** Add a second law beside Pure's `Looks::lens_flare` and do
   not reuse Pure's ring table. Pure must re-render byte-identical; that is the regression gate.
   - **Shared:** the ring table and size cycle (byte-identical in both executables), the glow quad, the ten rings, the
     `acos(c)^4` intensity, and the chromatic split. Each quad samples red at `uv - (0, split)`, green and alpha at `uv`,
     blue at `uv + (0, split)`.
   - **Omega:**
     - Read the five keys from `.EnvSettings`. Omega has no H ray and no fan.
     - Occlusion is a per-frame scalar from a depth-only render of the scene in a 0.75 degree half-angle cone round the
       sun (far 10000). It is masked by `Data/tex/SunMask.gnf` (BC7 sRGB, play it from the disc) and averaged.
     - Multiply the flare's RGB by it, never alpha. The sun quad is attenuated too.
     - Ours can take the fraction from a small depth render or a depth-buffer probe in the same cone; say which in the
       loader report.
   - **2048:**
     - Occlusion is a visible fraction of a primitive of size 120 at `camera + 2000 d`, smoothed per frame: an instant
       drop, then `0.3 r + 0.7 old` on the way back.
     - It enters `A = vis * intensity * 0.85` and gates the H ray (`vis > 0.15`, width weight
       `min((vis - 0.15) / 0.35, 1) * Max Brightness`) and the fan (`vis > 0.6`).
     - The H ray flag comes from `.EnvSettings`: 1 on the ten base circuits, 0 on DLC (HD) circuits.
     - Take 2048's constants from its code, never Omega's file values.
     - The sun quad is depth-tested at 0.9, not occluded.
   - The smoothing is per rendered frame in the original; ours runs it per draw frame, outside the simulation.
3. **Measure.** Re-render both Empire Climb pairs (the ring table above is the yardstick), then every other 2048 and
   Omega race pair with the sun in view. Each needs a "no worse" number.
