---
status: re-first
titles: [pulse, pure, 2048, omega]
updated: 2026-11-29
summary: "Pulse and HD Zone ladders wired; Pure's and Omega's ladders and every non-Pulse Zone speed law unread"
---

# Zone handling needs a speed law per title and the ladder as data

2026-10-12, lane `speed-class`. Zone's escalating speed steps are names over one
scale, not handling classes (evidence and confidence:
`docs/gameplay/race-modes.md`, "What Zone's escalating speed steps are").

## Open

- Pulse: the speed law is `34.0 + 4.4 * zone` (`Environment::auto_speed`, wired);
  the HUD name ladder (`FUN_0881ad10`, thresholds 2/3/5/7/12/14/20/22/35, ten names
  Sub-Venom .. Zen) is read and not wired: `oag_title::ZoneSpeedClasses` is `None`
  for Pulse, Pure, 2048 and Omega and only HD carries one.
- Pure, Omega: ladder unread. 2048: seventeen records wired for the grade only.
- Zone craft (`Zone_01`, HD `/data/ships/zone`, 2048 `Zone`/`Zone Battle`/`Detonator`)
  author no `<Class>`; Pulse flies the player's team class, the other titles' Zone
  handling source is unread (the physics question in `zone-races-run-on-all-three-titles-now.md`).

- HD's race box XML was not read for its own SPEED CLASS row
  (`docs/formats/race-setup.md`, "The speed class in Zone").
- Ours leaves the `Zone` number and the class name blank until zone 1 (the original writes `0` and
  `MSC_SVENOM` at zone 0 as far as the static reading goes; no zone-0 frame of the original was read,
  `docs/ghidra/functions/psp-pulse-usa/zone-speed-class.md`). `Score` is drawn from the first tick.

## Next Steps

1. Read Pure's and HD's actual Zone speed law and whether either takes handling
   from the class-less block; only then give Zone a handling source.
