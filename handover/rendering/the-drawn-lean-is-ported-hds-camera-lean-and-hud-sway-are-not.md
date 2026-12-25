---
status: re-first
titles: [hd, pulse]
updated: 2026-12-25
summary: "HD HUD y sway needs the body+0x1b0 and ship+0x6b00 writers read; lean direction and sideshift terms not captured"
---

# The drawn lean is ported: HD's HUD y sway and a few terms are not

Every title's hull leans, and HD's HUD slides in x. Evidence:
[camera.md](../../docs/ghidra/functions/psp-pulse-usa/camera.md), "The drawn lean",
[ship-lean.md](../../docs/ghidra/functions/ps3-hdfury-eu/ship-lean.md),
[psp-pure-usa/craft-physics.md](../../docs/ghidra/functions/psp-pure-usa/craft-physics.md),
[hd-hud.md](../../docs/formats/hd-hud.md) (safe area).

## Open

- **HD HUD y term is drawn as zero.** `body+0x1b0` (writer and meaning unread; it feeds the anchor
  and makes bumps up to about 20 px) and `ship+0x6b00`. The second rig's spring
  (`Ship_UpdateCameraRigs`) writes `+0x6a5c`; the original's lap hexagon sits about 15 px higher
  than ours on `hd-race/talons-pack`. The `InGame` pause screens are not drawn through `oag-hud`.
  The Safe Area setting's consumer is unread.
- **Lean direction fix not photographed:** a PPSSPP or RPCS3 capture of the hull under a held stick
  (`ROLL_DIRECTION` +1.0 rests on recorded rows).
- **Pulse's `+/-10.0` terms** (`entity+0x8a4`/`+0x8a8`, likely the sideshift in the cockpit lean)
  and whether `FUN_0883fab4` has HD's one-sided bound: not captured.
- **`<Tilt>` consumers** on Omega (parser `FUN_012d8e30`) and 2048 not located; both inherit HD's
  law.
- **Pulse `& 2` on `entity+0x860`** negates the stick term; no writer found, treated as clear
  (chosen).
- **HD pose pairs carry no lean:** `rpcs3-drive.py capture --field` does not read `ship+0x6a54`/
  `+0x6a90` (`rpcs3-hd-lean-display.py` does); add both, two `field.csv` columns and `--pose-lean`,
  then re-make `hd-race/talons-pack` from its state. The follower `ship+0x6a58` is read by no
  capture.
- The stick shape stays ours (linear deadzone, decided), so a partial stick leans less in the
  original.

## Next Steps

1. Read the writer of `body+0x1b0` and `ship+0x6b00`, then port `15 * ship+0x6a5c` beside the x term
   in `oag_hud::sway`.
2. An HD sideshift capture that raises `ship+0x6ac8`/`+0x6acc` (single tap) to fit the `0.5` term.
