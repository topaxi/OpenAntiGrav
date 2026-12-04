---
status: measure
titles: [2048, omega]
updated: 2026-12-04
summary: "2048/Omega sun flare wired; Omega's occlusion scale (-66 grey at r 50-100), flicker and 2048's haze deficit open"
size: M (40)
difficulty: medium (60)
---

# The 2048-lineage sun lens flare: what is left after the wire

2026-12-04, lanes `empire-climb`, `flare-read`, `flare-wire`. The flare draws on every 2048 and Omega race
(`Title::sun_flare`, `oag_fx::sun_flare`). The law, the measurements and what ours does differently:
[`ps4-omega-eu/lens-flare.md`](../../docs/ghidra/functions/ps4-omega-eu/lens-flare.md) ("Omega's scale on the pairs",
"What our code has") and [`vita-2048-eu-v104/lens-flare.md`](../../docs/ghidra/functions/vita-2048-eu-v104/lens-flare.md).

## Open

- **Omega's occlusion scale.** We ship the empty-slot term (`0..1`, `stale: 0.0` in `crates/omega/src/race.rs`),
  chosen, confidence 50. `subway-2048` (sun just off the frame, original draws nothing) contradicts the
  stale-`SunMask` reading (`1..2`) only if the sun ray is blocked there, which is assumed, not checked.
  Empire Climb (sun clear), on the aligned pair, sits at -30 / -66 / -41 / -20 grey by radius (0-50 / 50-100 /
  100-200 / 200-300 px); the stale reading closes it to -2 / -14 / -13 / -2 (but +13 outside 300 px). Alignment did not
  flip it. One of the two is missing a factor. One original frame, seen once.
- **Our probe is the frame's own depth**, not the original's depth-only pass toward the sun, so off-screen means
  covered. That is why subway cannot tell covered from off-screen.
- **`Lens Flare Flicker`** is not wired: Modesto Heights (1), Amphiseum (0.04), `environments2048/bridge` (0.04).
- **2048's Empire Climb deficit after the squaring was confirmed** (confidence 84, no code change): on the aligned pair
  -16 / -22 / -30 / -7 grey, the same on a second boot of the original. Cause unread; the original's frame is hazier
  round the sun. Ours also draws a dark dome upper left that the original does not. See the 2048 page, "What is left of
  the Empire Climb gap".
- **The posed Empire Climb pairs draw no rivals** (a pose override spawns no grid). Both re-pose once ours' grid
  heading matches the original's (2.05 degrees off, `docs/tools/compare-page.md`, "Empire Climb posed for the flare measurement, not on the page").
- **2048's query primitive** shape and the GXM depth-function enum values, both unread.

## Next Steps

1. **Settle Omega's `Texture1` (a capture, about two hours).** Read the 1x1 `Scale` target in a shadPS4 GPU capture at
   the Empire Climb pose, or run `wipeout_pc` there and read it. About 2.0 means stale (then find why subway shows
   nothing); about 1.0 means empty (then find Empire Climb's missing factor, starting with the original's bloom on
   the flare). Re-measure with `scripts/compare-decompose.py --rings 931,168`.
2. **2048's haze round the sun (about two hours).** Compare the original's bloom over the flare with ours (draw order
   and what bloom reads) on the aligned pair, and find what the dark dome upper left is (a scenery draw of ours).
3. **Flicker (about an hour of RE, an hour of wire).** Dump `DAT_02051e7c` and `0x01804e98`, read the
   `DAT_01f998e8` flag, then wire the jitter on the ring size render-side (never through the simulation's `Rng`).
4. **A sun-view depth pass (half a day, its own lane).** Render scene depth in the 0.75 degree cone toward the sun, as
   the original does (`FUN_015c63a0`, 64x64), in place of the frame-depth probe, for both titles' occlusion. It also
   answers whether subway's sun ray is blocked, which the scale choice assumes.
