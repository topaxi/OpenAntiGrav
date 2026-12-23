# The Turbo a lap gives: the HD and Fury campaigns, not 2048's own events

2026-12-22. `/2048/eboot-vita-2048-eu-v104.elf`, the game's own HUD files, and one run in Vita3K.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x811844e2` | `SPTimeTrial_Update` | 80 |
| `0x811842be` | `SPTimeTrial_UpdateRacing` | 80 |

## The law

| Race | On a line crossing | Pickup slot in its HUD file | Confidence |
| --- | --- | --- | --- |
| 2048's own Time Trial | nothing | none (`SpeedLap_TimeTrial_HUD.xml`) | 90 |
| 2048's own Speed Lap | nothing | none (`SpeedLap_HUD.xml`) | 85 |
| HD and Fury campaign Time Trial, Speed Lap | a Turbo | `HUD_pickups.xml` (`TimeTrial_HUD_HD.xml`) | 85 |

## Static

`ship+0x6641` is the byte that is set for the tick of a forward line crossing, and
`*(ship+0x557c)+0x1f8` the held weapon ([detonator-pads.md](detonator-pads.md)); `4` is the Turbo.

- `GameModeSpeedLap_UpdateRacing` (`0x812c0a6e`, [speed-lap-end.md](speed-lap-end.md)), which runs 2048's
  own time trials and speed laps, reads the crossing byte, restarts the lap's ghosts and records, and writes
  no weapon.
- `SPTimeTrial_UpdateRacing` (`0x811842be`), racing state `2` of the campaigns' manager
  (`SPTimeTrial_Update`, constructor `0x81183e50`, modes 5 and 10), writes `held = 4` whenever the crossing
  byte is set. It is HD's and Pulse's law
  ([gantry-clock.md](../psp-pulse-usa/gantry-clock.md#the-free-turbo-granted-on-the-line-crossing-not-on-the-release)).

## Live: 2048's own Time Trial

Vita3K, EU v1.04, a fresh private profile, Feisar, Queens Mall (`2048 - Event 3-1`, two laps, opened by
writing `2` to the event's progress word `+0x2d8`). Two logging runs read the player's ship
108,427 and 51,825 times, over one crossing each:

- the crossing byte went to `1` at both, the start of lap 1 and of lap 2;
- **`ship+0x557c` stayed null throughout**: the craft has no weapon slot at all in this event;
- Cross (`FIRE/USE PICKUP` on the loading screen's own controls card), pressed repeatedly, started no Turbo
  (`ship+0x264 & 0x20` never set);
- the HUD showed the speed bar and the Pilot Assist icon at the bottom right, and no pickup.

**Not measured live:** the campaigns' own Time Trial and 2048's Speed Lap. Every load of either
hung at 56 %, so those rows are static, and no run here saw the slot filled.

## Ours

`oag_title::Title::free_lap_turbo` answers per race: the circuit family, else the add-on campaign, else the
title. It is `false` for 2048's own events and `true` for both campaigns. A Racebox Time Trial on 2048
follows 2048's own events, whose HUD it draws, on a HD or Fury circuit too (chosen: the original has no such
race). Tests: `the_pickup_slot_is_authored_where_a_lap_gives_a_turbo` and the two time trials of
`race_voices_2048_ground_truth`.

## Omega

**Ported.** v1.07 keeps 2048's class with the same handler (`0x015e0730`, in the same vtable as its update
`0x015e04b0`): it reads the crossing byte (`ship+0x7d21`) and writes no weapon
(80, static). So a race on one of Omega's 2048 circuits, which draws the same two HUD files, gives none; its
HD and Fury circuits keep HD's law.

## Open

`SPTimeTrial_UpdateRacing` has a second grant, in mode 10 (Speed Lap) alone: with an empty slot, one of two inputs
held for 1.5 s (a button, or control `0x12` below `-0.97`) gives another Turbo, at most every 2.5 s, and raises
the lap clock to at least 600 s. Neither input is identified (55), and it is not wired.
