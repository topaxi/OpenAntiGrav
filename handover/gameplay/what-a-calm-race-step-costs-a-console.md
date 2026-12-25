---
status: ready-to-wire
titles: [pulse]
updated: 2026-12-25
summary: "The race step's bursts on the consoles are gone; four parts of a calm step could still cost less with the same bits"
size: M (40)
difficulty: medium (35)
---

# A calm race step has four parts that could cost a console less

The bursts of the step (opponents waiting with a Turbo, mines under a Quake wave) are fixed:
[`docs/gameplay/ai.md`](../../docs/gameplay/ai.md), "The Turbo gate reads the plan", and
`Course::nearest_global`. What is left is the level the step stands on when nothing happens.

"Rest" is a whole step less physics, driver and collision (`oag_physics::tick_span`): about 4.7 ms
of a 10 ms step on a PSP at 333 MHz. Measured on a desktop by `perf` samples over ticks 5700 to 6000
of a Single Race on `03_Track` (VENOM, Elite, weapons on, eight craft): 16.2 us of a 46.5 us step.
The savings are estimates from what each part does, not measurements, and a console's cache may
weigh the parts differently.

## Open

| Part | Now, us (share of rest) | Idea, same bits | Estimated saving, us |
| --- | --- | --- | --- |
| Collision cage (`oag_gameplay::cage::pass`), eight craft | 2.8 (17 %) | 1.2 of it is `CageTrack::locate`, which looks at every control point of every path; leave out runs of points by their reach, as `Course::nearest_global` does | 1.0 |
| Reset volumes (`oag_physics::reset::contact`) | 1.8 (11 %) | build the hull's probes only where a box round the swept hull meets a reset volume's box | 1.5 |
| Standings (`Standing::update`, `Course::nearest_within`) | 1.6 (10 %) | 129 distances a craft; leave out the blocks the hint's own distance rules out | 1.1 |
| Weapon flares of a race without `view` (`PortWeaponFx::advance_flares`) | 1.1 (7 %) | return at once while `set_weapon_effects` was never called; nothing is played then | 1.0, until a port draws weapon effects |

`Line::flight_strays` still runs where every other test of the Turbo gate passes and the flight
refuses. Of 24 races (twelve circuits, VENOM and PHANTOM, 7,200 ticks) none had a second of it that
stood out. Were one found, `Line::nearest` could leave out samples the same way.

## Next Steps

1. Take the reset volumes first. Fly the race headless on the consoles branch (`hash` of `ports/n3ds/check`,
   `autopilot`, 7,172 ticks) under `perf stat -e instructions:u`, before and after; the state hash
   must not move.
2. Check on a console with the PSP program's `rest` column.
