# A 2048 race's field, read out of memory for a compare pair

`/2048/eboot-vita-2048-eu-v104.elf` (EU v1.04), read statically in headless Ghidra and live in Vita3K through
`/proc/<pid>/mem` (guest address + `0x400000000`, the reader a parent of Vita3K, inside one `SIGSTOP`), 2026-12-10 (lane
`2048-pair-field`). It is what `scripts/vita-2048-pair.py --field` reads (`scripts/vita_2048_field.py`) so that ours draws the
original's rivals with `--field-from` and its HUD with `--hud-state`. Method and results of the pairs: `docs/tools/compare-page.md`,
"2048 field pairs".

| Address | Kind | Name | Confidence | Evidence |
| --- | --- | --- | --- | --- |
| `0x8189d8d8` | data | `g_RacerTable` | 85 | Stride `0x990`, 8 rows ([ai-controls.md](ai-controls.md)). `+0x0` is the craft: on six live boots (two circuits) all 8 rows hold a craft whose `modellocation` is a ship directory and whose body moves with the picture. `+0x96c` is the place: the 8 rows read 1..8 once each at every stop read, and the player row's place is the HUD's POS on every boot (below) |
| `0x8189d8c8` | data | `g_PlayerRacer` | 80 | A pointer to one row of `g_RacerTable`. On every boot the row it names is the only one whose craft has the AI flag (`craft+0x5578`) 0, and its craft is the one the walk's teleport writes and reads back |
| `0x8189bf3c` | data | `g_RaceManager` | 75 | A pointer; `+0x10e3c` is the race time in seconds ([ai-controls.md](ai-controls.md) reads the same manager). At every stop it equals each craft's `+0x6654` to the bit, and the HUD's TOTAL prints it less a constant lag (below) |
| `0x812bbeb2` | function | `Race_SortPlaces` | 72 | Named on [xp-award.md](xp-award.md). Bubble-sorts the race object's pilot list (`race+0x294`, count `race+0x188`) by `craft+0x6e58` once the phase `*(race+4)+0x11d50` is past 1; the race object is a heap object reached through the thunk `0x812bdc4a`, not a static |
| `0x811c2ad6` | function | `Pilot_UpdateLapProgress` | 72 | Named on [xp-award.md](xp-award.md). Per pilot per frame: `+0x6654 += dt`; on a lap `+0x665c` takes the lap time, `+0x6664` its hundredths and `+0x6670[lap - 2]` the lap time |

The static array at `0x818a6bf8` is filled by the ship constructor (`0x811b91a0`) and is not the sort's pilot list; `0x818a6964`
is a hash table. Neither is used.

## The craft's words

| Offset | What | Confidence | Evidence |
| --- | --- | --- | --- |
| `craft+0x5f84` | the body | 85 | Rows at `+0x08`, `+0x18`, `+0x28` (w 0), position `+0x38` (w 1), velocity `+0x90`. **Row 0 is ours' `left` as it stands**, row 1 up, row 2 forward: written negated, ours' `--field-from` refuses the basis (`the recorded basis is not the one this reading describes`), and as read it draws every rival on the original's (below) |
| `craft+0x58e8` then `+0x1b0` | the `PI_TeamModel` record and its `modellocation` | 85 | `Data\art\published\Ships\<Team>2048\<n>` on 2048 craft, `Data\art\published\hdships\<Team>` on an HD-mode race ([team-grid.md](team-grid.md)); ours' team id is `<Team>2048\<n>` or `<Team>`. On every boot the player's id is the team the walk picked |
| `craft+0x5578` | AI flag | 85 | 0 on the player, 1 on the seven others, every boot ([vita3k-capture.md](../../../reverse-engineering/vita3k-capture.md), "The teleport that works") |
| `craft+0x6654` | the pilot's race clock, s | 85 | Equals `g_RaceManager+0x10e3c` at every stop; `Pilot_UpdateLapProgress` adds `dt` to it |
| `craft+0x6658` | the clock at the last line crossing | 45 | 0 on every stop read; only lap 1 was read, so CURRENT = `+0x6654 - +0x6658` is unverified past it |
| `craft+0x6e50` | line crossings | 60 | 1 on every stop of lap 1, and the HUD prints LAP 1/3: LAP is taken as `max(1, crossings)`, untested past lap 1 |
| `craft+0x5634` | shield health | 40 | Falls when the craft is hit. The HUD's percentage is not `health / max` with a known max: against the value at the hold's start the original printed 98 where this gives 97.4 (Queens Mall boot 4) |

## The frame and its HUD lag the stop

A `SIGSTOP` stops the guest between frames; the presented frame is older than the memory.

- **The HUD clock (confidence 80).** TOTAL against `g_RaceManager+0x10e3c` at the same stop, Queens Mall: boot 1, five stops,
  3.39/3.4995, 3.69/3.7945, 3.98/4.089, 4.30/4.4056, 4.60/4.7057; boot 2, 3.33/3.433. The lag is 0.103 to 0.110 s on all ten
  (`vita_2048_field.HUD_LAG_S = 0.105`). Corrected by it, ours' TOTAL and CURRENT print the original's digits on all four later
  pairs (two Queens Mall, two Vineta K).
- **The craft (confidence 65).** The renderer keeps a drawn-hull matrix (rows scaled by the hull scale `0.75`) per frame in flight:
  near a moving craft the scan finds copies at about 0.033, 0.064 and 0.095 s back along its velocity. With every rival placed on
  one copy age in turn (Queens Mall boot 3), the NCC shift of the high-passed gradient (`scripts/frame-shift.py`'s feature)
  between the original's rival and ours' was:

  | Rivals placed at | Left rival dx, dy (NCC) | Right rival dx, dy (NCC) |
  | --- | --- | --- |
  | the body (stop) | -52, -39 (0.20) | -1, -1 (0.26) |
  | copy 0.033 s back | -14, +11 (0.20) | +10, +6 (0.30) |
  | **copy 0.064 s back** | **-2, +8 (0.45)** | **-7, +3 (0.39)** |
  | copy 0.100 s back | +15, +4 (0.29) | -24, -1 (0.22) |

  Only the two-frame copy gives a clear peak on both. The player is held, and its body read at every stop is the pose to
  0.05; its hull's own shift on this boot is -6, +21 in every row (NCC 0.46), +2, -4 on boot 4. Ours' camera is the rigid
  chase camera at the pose, not one read from the original, so the player control carries the camera's error. Where no copy is within
  0.02 s of two frames, the body moved back two frames along its velocity stands in: the copies found agree with that to
  0.03 to 0.47 units on Vineta K (seven craft) and to 0.23 to 0.47 on Queens Mall's two near craft; one Queens Mall copy was
  2.3 units off along the velocity (a craft on a speed pad). Seen on one boot as a sweep and confirmed on a second (below).

POS was not checked for its own lag: the place did not change between the frame and the stop on any pair kept.

## Results (`scripts/vita-2048-pair.py --field`)

Each pair: the walk, the player teleported and held, five stops 0.3 s apart, the stop with the most rivals in view kept. On Vineta K the pack passes the pose at about 17.2 s, so a 4 s settle leaves it 20 s up the road and no settle puts it in view.

| Circuit | Boot | Field | HUD (original / ours) | Rivals in view, NCC shift dx, dy |
| --- | --- | --- | --- | --- |
| Queens Mall (2048, Event 2) | 3 | 8 teams `AG_Systems2048\1..3`, player `Feisar2048\3`, places 1..8 once | LAP 1/3, TOTAL 0.03.50, CURRENT 0.03.5, POS 8/8 both | two: table above |
| Queens Mall | 4 | as above | LAP 1/3, TOTAL 0.03.33, CURRENT 0.03.3, POS 8/8 both; shield 98 / 97 | slot 6, 14 units ahead (its two-frame copy): +1, +3 (NCC 0.38, next peak 0.32); player hull control +2, -4 (0.68). Slots 2, 4 and 5, 70 to 140 units on, are a few px across and not measured |
| Vineta K (DLC, HD mode) | 1 | 8 `hdships` teams, player `Feisar` | LAP 1/3, TOTAL 0.22.53, POS 8/8 both; shield 100 / 100 | none: the field is 20 s ahead. Ours-only check: slot 6 (`hdships\Mirage`) moved 45 units in front of the player draws its HD hull and exhaust |
| Vineta K | 2 | as above | LAP 1/3, TOTAL 0.22.63, POS 8/8 both; shield 99 / 99 | none |
| Vineta K, `--place-settle 0.5` | 3 | as above | LAP 1/3, POS 8/8 both; TOTAL 0.19.15 / 0.19.16 (one hundredth: the 0.105 s lag is a mean) | one, 67 units ahead: -2, -3 (NCC 0.68, flat: the trail dominates) |
| Vineta K, `--place-settle 0 --field-every 0.15` | 4 | as above | LAP 1/3, TOTAL 0.17.36, CURRENT 0.17.3, POS 8/8 both | slot 4, 71 units ahead: by eye within 2 px (NCC flat, the trails dominate); slot 5 beside the player (4 ahead, 9 left): its team mark within about 3 px by eye, but ours' far hull edge about 20 px higher, a difference in the hull's tilt or model not resolved here; player control +3, +1 |

## Omega

**Checked, applies, not wired.** Omega's patch eboot has a racer table of the same shape: `0x01a07390`, stride `0x9b0`, 8 rows
whose first words are heap pointers, `+0x00` the craft ([ps4-omega-eu/ai-controls.md](../ps4-omega-eu/ai-controls.md),
[ps4-omega-eu/patch-v107-addresses.md](../ps4-omega-eu/patch-v107-addresses.md)), and the `wipeout_pc` port's row 0 already gives the
player's pose live. The place, clock, team and the other rows' poses are not traced on Omega, and `wipeout-pc-omega-pair.py` writes
no field; the 2048 craft offsets above are this executable's and are not assumed for Omega's.
