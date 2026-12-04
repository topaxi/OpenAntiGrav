---
status: measure
titles: [2048, omega]
updated: 2026-12-04
summary: "2048/Omega sun flare wired; Omega's occlusion scale (-60 grey at r<50), flicker and 2048's leftover haze deficit open"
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
  Empire Climb (sun clear) still sits at -60 / -57 / -53 / -16 grey by radius (0-50 / 50-100 / 100-200 / 200-300 px);
  the stale reading would close it to -17 / -11 / -23 / +2. One of the two is missing a factor. **Check that pair's
  alignment before using its bias:** it was never checked, and 2048's Empire Climb pair sits 18 px off, which alone was
  most of its 0-50 px figure.
- **Our probe is the frame's own depth**, not the original's depth-only pass toward the sun, so off-screen means
  covered. That is why subway cannot tell covered from off-screen.
- **`Lens Flare Flicker`** is not wired: Modesto Heights (1), Amphiseum (0.04), `environments2048/bridge` (0.04).
- **2048's Empire Climb deficit after the squaring was confirmed** (confidence 84, no code change): -42 at 0-50 px is
  mostly the pair's 18 px misalignment; shifted onto the original it reads -15 / -21 / -29 grey. Cause unread; the
  original's frame is hazier round the sun. See the 2048 page, "What is left of the Empire Climb gap".
- **2048's query primitive** shape and the GXM depth-function enum values, both unread.

## Next Steps

1. **Settle Omega's `Texture1` (a capture, about two hours).** Read the 1x1 `Scale` target in a shadPS4 GPU capture at
   the Empire Climb pose, or run `wipeout_pc` there and read it. About 2.0 means stale (then find why subway shows
   nothing); about 1.0 means empty (then find Empire Climb's missing factor, starting with the original's bloom on
   the flare). Re-measure with `scripts/compare-decompose.py --rings 931,168`.
2. **2048's haze round the sun (about two hours).** Retake the `2048-vita/empire-climb` pair with the heading
   matched, then compare the original's bloom over the flare with ours (draw order and what bloom reads).
3. **Flicker (about an hour of RE, an hour of wire).** Dump `DAT_02051e7c` and `0x01804e98`, read the
   `DAT_01f998e8` flag, then wire the jitter on the ring size render-side (never through the simulation's `Rng`).
4. **A sun-view depth pass (half a day, its own lane).** Render scene depth in the 0.75 degree cone toward the sun, as
   the original does (`FUN_015c63a0`, 64x64), in place of the frame-depth probe, for both titles' occlusion. It also
   answers whether subway's sun ray is blocked, which the scale choice assumes.
