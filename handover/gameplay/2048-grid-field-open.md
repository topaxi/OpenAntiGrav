---
status: re-first
titles: [2048, omega]
updated: 2026-12-17
summary: "2048 grid field leftovers: HD rivals' engine light colour, unwatched picks, the unread grid draw, AI skins, Omega's Tigron"
size: M (35)
difficulty: medium (35)
---

# 2048 and Omega grid field: what was not read

Left by lane `2048-grid-field` (2026-12-04). The measured law is
[2048-grid-field.md](../../docs/gameplay/2048-grid-field.md).

## Open

- **Engine light.** On 2048's HD Campaign frames the original's rivals on the plain variant show an
  orange engine light where ours show blue. Visible on the compare pairs `anulpha-pass` and
  `ubermall` (`2048-vita`); a forced `Harimau` render of ours on `anulpha-pass` has the same hull as
  the original's near rival and the other light.
- **Unwatched picks.** A `_n1` pick and an HD-derived pick in an Elimination were not read.
- **Unread code.** The draw for the HD and Fury grid cells (no authored craft list), and Omega's
  `Ship_Construct`; Omega's rule rests on its frames alone.
- **AI skin.** The Auricom rival on `grid0_5_1` read the `SKIN2` livery where every other rival read
  its team's default.
- **A short field loses its pilots (ours).** `Race::start` stores `ai_pilots` under the grid-pose
  index (`slot_index + 1`), and `field.rs` reads them by ship index, so a field of one rival (and
  Head to Head) flies `Pilot::BALANCED` while the drawn pilot's digest is in the ship. Seen in the
  code, not fixed: it would move Head to Head's replays.
- **Omega's `Tigron`.** It is in ours' HD-era draw; whether the original draws it was not looked at.

## Next Steps

1. Engine light: compare the engine light colour source of an HD-derived hull's AI craft against the
   player's on the original, then ours' for the same `modellocation`.
2. Picks: `python3 scripts/vita3k-mem.py serve --display 9N --socket wayland-oag9N`, walk into the
   race, `python3 scripts/vita3k-mem.py grid-craft`.
3. Draw: start at `GameModeBase_Apply` (`0x812b0d52`, `vita-2048-eu-v104`).
4. Omega: watch several HD-circuit Race Box fields on shadPS4 for a Tigron hull.
