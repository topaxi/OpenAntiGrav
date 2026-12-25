---
status: re-first
titles: [omega, 2048]
updated: 2026-12-25
summary: "Gantry cards play on 2048 and Omega with no black board; left: FINAL LAP and the flag against 2048 on Vita3K, and the Zone ticks"
categories: [rendering]
---

# Omega's and 2048's start gantry countdown cards

2026-11-10, `omega-gantry`. Landed: the `.gxt`/`.gnf` spellings, HD's card pass as both titles' `Title::adverts`
(inherited), and `321Go_2048.vex` playing on every native circuit that authors a `billboard8` surface, with
`Clock::assembled_at_release` over the authored `GO` frame (73 ticks, chosen). Evidence and numbers:
[start-gantry.md](../../docs/rendering/start-gantry.md), "Omega and 2048".

## Open

- **The native board's phase is measured on 2048** (tick 93, HD's windows; `start-gantry.md`, "2048's original
  countdown"). Its lap windows, `FINAL LAP` and the flag are HD's, not read or captured on 2048. Omega inherits.
- **Park's screen-quad board rests on the executable read alone** ([start-gantry.md](../../docs/rendering/start-gantry.md),
  "2048's Park board is its screen quad"); a Vita3K capture of the Park grid would measure it.
- **Zone modes rebind the board mid-race** (`FUN_812c4408` and its siblings write `0x81519384`'s slot when
  `+0x6e50` reads 1: the Zone texture, or none on a native circuit). What that state is, and so when the board goes,
  is unread; ours shows it for the whole race.
- The mode boards' 210 ticks are still chosen.

## Next Steps

1. A Vita3K capture of a 2048 race's last lap and finish, for the board's `FINAL LAP` and flag (the countdown walk
   is `vita-2048-pair.py --walk --burst`; a lap needs Pilot Assist Extreme and held R1).
