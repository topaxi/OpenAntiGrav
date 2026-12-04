---
status: re-first
titles: [2048, omega]
updated: 2026-12-04
summary: "2048/Omega sun flare: CPU law read on both, shared ring tables; occlusion and splitOffset sit in the unread flare shaders"
size: M (40)
difficulty: medium (55)
---

# The 2048-lineage sun lens flare: read the two flare programs, then wire it on 2048 and Omega

2026-12-04, lane `empire-climb`. The law as read, the addresses and the ring table:
[`ps4-omega-eu/lens-flare.md`](../../docs/ghidra/functions/ps4-omega-eu/lens-flare.md).

**Why it matters.** It is the largest error shared by Omega's `empire-climb-2048` pair and 2048's `2048-vita/empire-climb`
pair: inside 300 px of the sun the original is 92 to 127 grey brighter on Omega (r < 200) and 44 to 116 on 2048 (r < 200),
about 29 % and 23 % of each pair's low-frequency error. Every circuit with `Lighting.Use Lens Flare=1` on either title gains
it (census not run).

## Open

- **Occlusion:** a fragment-program sampler named `occlusion`, not a CPU probe. Unread.
- **`IN.splitOffset`:** each ring vertex carries `(0, split)` from the table; the vertex program's use is unread.
- **2048's visibility writer** (`g_LensFlare + 0x40`, `+0x44`) and which factor gates the H ray (`> 0.2`) and the six-ray
  fan (`> 0.6`).
- **Census (2026-12-04, `track.EnvSettings` read out of every archive):** `Use Lens Flare=1` on every race circuit of both
  titles (2048: the ten base circuits and the four DLC1 ones; Omega: all 28 circuits in both copies), `0` only on Omega's
  `zone_1`..`zone_4` and the front end `fe.fury`. So the wire moves every 2048 and Omega race pair with the sun in view;
  each needs a "no worse" number. The H Ray flag per circuit was not tabulated.

## Next Steps

1. Read `LensFlare_fp` and `LensFlare_vp` on Omega (engine shader pack; follow `FUN_01703d10`'s lookup at `0x01703f38`)
   and on 2048 (`scripts/vita-gxp.py` on a Vita3K shader log of a flare frame): the `occlusion` source and `splitOffset`.
   Decompile Omega's `FUN_015962c0` (`0x01596e03`, the other `g_LensFlare` reader) and 2048's `FUN_811466a6`
   (`0x8114679a`). Check whether the depth-0.9 sun quad (`LensFlare_DrawSunQuad`, Omega's `Sun Scale * 0.2`) feeds the
   `occlusion` sampler: Omega Empire Climb's `Sun Scale 0` makes it zero-area while the original shows the glow. About half a day.
2. Wire as `Title` data: a second law beside Pure's `Looks::lens_flare` (not Pure's ring table), the shared ring table
   and size cycle read from the executables (both identical), Omega's five keys from `.EnvSettings`, 2048's H ray from its
   keys and its own constants. Pure must re-render byte-identical. About a day with the pair re-renders.
3. Measure on both Empire Climb pairs (the ring table above is the yardstick) and every other 2048 and Omega race pair.
