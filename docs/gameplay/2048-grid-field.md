# 2048's grid field: which craft the opponents fly

Wipeout 2048 carries two rosters: its own five 2048-era teams (four numbered
craft each) and the twelve HD-derived teams (`normal`, `_c1`, `_n1`). This page
is how the original fills the seven opponent slots, and what ours does.

**The law (confidence 90 on 2048 for HD-derived picks, 90 for authored
events).** A grid never mixes the rosters:

- a **2048-era** pick: the campaign event authors every rival, all 2048-era;
- an **HD-derived** pick (HD and Fury Campaigns): seven distinct HD-derived
  teams, never the player's, each on the **player's variant**.

## Evidence

### Read live out of the original (2026-12-04)

Vita3K v0.2.1 4285-885f9168, `PCSF00007` EU v1.04. Mid-race, each racer's craft
record names its model directory: racer table `0x8189D8D8` (stride `0x990`,
`+0` the craft), `*(craft + 0x58e8) + 0x1b0` a pointer to the
`PI_TeamModel` record's `modellocation`
([zone-craft.md](../ghidra/functions/vita-2048-eu-v104/zone-craft.md),
[team-grid.md](../ghidra/functions/vita-2048-eu-v104/team-grid.md)).
Reproduce on a Vita3K the tool launched:
`python3 scripts/vita3k-mem.py serve --display 9N --socket wayland-oag9N`, walk
into a race, then `python3 scripts/vita3k-mem.py grid-craft`.

| Event | Player | The seven rivals |
| --- | --- | --- |
| `2048 - Event 1` (Empire Climb), boot A | `Feisar2048\3` | Feisar2048 `1`, `2`, `2`, `3`, `3`, `1`, `3` |
| `2048 - Event 1`, boot B | `Feisar2048\3` | Feisar2048 `3`, `3`, `2`, `1`, `2`, `3`, `1` |
| HD `grid0_3_1` Vineta K Race | `Feisar` | EGX, Qirex, Goteki, Harimau, Triakis, Mirage, Piranha |
| HD `grid0_5_1` Anulpha Pass Race | `Feisar` | Piranha, Qirex, Assegai, AG_Systems, Harimau, Auricom, EGX |
| Fury map, first Race node, FURY tab picked | `Feisar_c1` | piranha, harimau, EGX, Goteki, Icaras, Mirage, Assegai, **all `_c1`** |

The Event 1 multiset is exactly `SP.xml`'s authored grid (three speed, two
combat, two agility), and the slot order differs between the two boots: the
event sets `M_BSHUFFLEGAMEMODEGRID` ("The shuffle" below). **A compare pair
therefore cannot match craft slot for slot**, only the field.

On Anulpha Pass the Auricom rival read an alternate skin (`livery3`, `SKIN2`)
where every other rival read its team's default; which skin an AI wears is not
read.

### The disc's own data

`data2.psarc`'s `data/xml/SP.xml`, 141 events:

| Typedef | Events | Authored grid |
| --- | --- | --- |
| `GameMode_ArcadeRace` | 42 + 10 | 42 author seven; the other 10 are `MP_*_Race_flash` |
| Elimination | 15 + 11 | 15 author seven; the other 11 are multiplayer |
| `GameMode_SpeedLapRace` | 53 | none: speed laps and Time Trials |
| Zone | 10 | none |

**Every single-player event that races opponents authors them**, all 2048-era
(`combat`, `agility`, `speed`; no `prototype` anywhere). The player's own team is
among them (Event 1 is all Feisar). The HD and Fury grid cells
(`data/plugins/grids/grid_00..15.xml`) author `AICount` and `ShipChoice` and no
craft list, so there the executable draws; the function that draws was not read.

## The shuffle

**The law (confidence 85,
[grid-shuffle.md](../ghidra/functions/vita-2048-eu-v104/grid-shuffle.md)).** An
event that sets `M_BSHUFFLEGAMEMODEGRID` swaps `grid[i]` with
`grid[rand() % n]` for `i` in `0 .. n`, `n` the number of authored craft. The
player is not in the list and keeps the last racer index. The original's `rand`
is seeded by the clock, so only the algorithm is matched.

The flag is true on 25 of the 57 events with an authored grid: 21 whose order
can change, 2 that author one craft, 2 that author seven identical ones. It is
false on 13 and absent on 19 (absent is false: the constructor clears it). The
files also carry a misspelled `M_BSUFFLEGAMEMODEGRID`, which the executable
does not register.

**Ours** (`oag_race::roster::shuffle_grid`, called where the roster is built):

- the same swap, drawn from `Rng::new(seed ^ ROSTER_SALT)`, `seed` the race's
  own world seed, so a title or an event without the flag draws nothing new;
- a restart or RACE AGAIN takes a fresh seed, so it deals a new order, as a
  Retry does in the original (static, confidence 75; not watched live, and kept as a
  decision of 2026-12-17). The drawn hulls are held
  per slot, so **a restart of a flagged event reloads the race** where other
  races start over without a load;
- a replay records the event's name (`[setup] campaign_event`) and the seed,
  and rebuilds the same order; a watched replay takes the event's terms and no
  progress, so it grades and banks nothing;
- a network race is not a campaign event, so there is nothing to agree on.

The original permutes its event object in place, so a second race in one session
permutes the first one's order; ours deals from the authored order each time.
Carrying that would be state from one race into the next.

**Omega: ported.** The same loop (`FUN_015c3660`, confidence 85,
[grid-shuffle.md](../ghidra/functions/ps4-omega-eu/grid-shuffle.md)) and the
same flags in its `SP.xml`; ours goes through the same load
(`load::campaign::tests::omega_deals_the_same_authored_grids`).

**Open: the two one-craft events.** `GameModeBase_Apply` sets the racer count to
the authored count plus one, so `2050 - Event 3-4` and `6-4` would field **one
rival** in the original (static, confidence 75), where ours fills the other six.
Watch one of them live, or read `+0x188` there.

## What ours does

`oag_title::GuestRoster::grid_split` is the title's data; `None` on Pulse, Pure
and HD, whose draws are unchanged (pinned slot for slot by
`crates/raceplay/src/load/family/tests.rs`). An event's authored grid and a
seated player's pick still override the draw.

| Case | Ours | Provenance |
| --- | --- | --- |
| HD-derived pick | HD-derived teams, the player's excluded, Pulse's roster draw | measured (the three boots above) |
| ...its variant | the player's (`GUEST_TEAM_VARIANTS.opponents_match_player_variant`) | measured for `_c1` and `normal`; `_n1` not watched |
| 2048-era pick with no authored grid (Race Box, `--race`) | craft `1`-`3` of the five teams: slots 1-4 are the four other teams, one each; slots 5-7 come from a second round over all five (the player's included), each on a craft its team is not yet flying, never the player's own | **chosen, not measured**: the original has no such race on 2048. Distinct teams first is a ruling |

The draw is `oag_race::roster::craft_for_slots`, off the same seeded stream as
Pulse's; a mod's team that belongs to neither roster joins it as a team of one
craft. The two events that author only their first slot
([2048-campaign.md](../formats/2048-campaign.md)) fill the other six from this
draw: none takes the authored craft, and its team counts as flying already
(chosen, not measured).

Before this, the front end passed only the twelve HD teams (a bare 2048-era
id names no craft), and `--race` drew bare ids such as `Piranha2048` that load
no hull, so those slots wore the player's.

## Omega: ported

Omega's 2048-era craft are its guest roster and its HD-era twelve its own, so
the same field splits it the other way round, and a 2048-era pick takes the
same distinct-teams-first draw
(`load::family::tests::a_2048_era_pick_meets_only_2048_era_craft` runs it on
both titles). The split itself is **read off the picture only**
(shadPS4, Race Box, the compare page's pairs; no memory read), confidence 70:

- ten 2048-circuit originals with a `Feisar2048` pick show 2048-era hulls only,
  and one of them (`capital-reach-2048`) a Feisar2048 rival;
- the HD-circuit originals with a `FEISAR_C1` pick show HD-era hulls with
  Fury's red engine light, and `metropia`'s nearest rival is `EGX_c1` (the
  cyan, yellow-dotted pods and recessed centre channel; the plain EGX hull has a
  round turbine; a field forced to `EGX_c1` on ours renders the same hull, one forced
  to `EGX` does not), so Omega's HD-era grid wears the player's variant too
  (`oag_omega::race::TEAM_VARIANTS`). Omega's `Ship_Construct` was not read.

Omega keeps `Tigron` in its HD-era draw, as before; whether the original does
was not looked at.

## Not read

- The executable's draw for the HD and Fury grid cells.
- A `_n1` pick, and an HD-derived pick in an Elimination.
- Why the HD-derived rivals' engine light is orange in the original's 2048
  frames where ours draws the plain hulls' blue.
