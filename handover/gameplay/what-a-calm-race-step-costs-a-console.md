---
status: ready-to-wire
titles: [pulse]
updated: 2026-12-25
summary: "A fork circuit's step costs what any other's does; of the calm step's parts the collision cage is the one left with an idea"
size: S (40)
difficulty: easy (40)
---

# A calm race step could still cost a console a little less

The bursts of the step are fixed ([`docs/gameplay/ai.md`](../../docs/gameplay/ai.md), "The Turbo gate
reads the plan"), and so is the level on the fork circuits
([`docs/gameplay/lap-counting.md`](../../docs/gameplay/lap-counting.md), "Progress on the far side of
a fork"). Reset volumes ([`docs/architecture/workspace-layout.md`](../../docs/architecture/workspace-layout.md),
"Nearest-hit folds and batched walks") and the weapon flares nobody plays cost next to nothing now.

Instructions a tick, `hash` of `ports/n3ds/check` with `autopilot` under
`perf stat -e cpu_core/instructions/u`, ticks 600 to 3,600, eight craft with weapons, VENOM, before
and after those changes: `02_Track` 433,100 to 367,400, `03_Track` 424,800 to 359,400, `05_Track`
1,198,400 to 380,500, `07_Track` 1,125,200 to 363,900, `14_Track` 1,053,500 to 366,000. In PPSSPP the
PSP program's `rest` fell from 4,812 to 1,003 us a tick on `07_Track` and from 1,100 to 863 on
`03_Track`; PPSSPP does not count what a real PSP's cache costs.

## Open

| Part | Share of a step on `03_Track` | Idea, same bits |
| --- | --- | --- |
| Collision cage (`oag_gameplay::cage::pass`), eight craft | 5 % of the samples | `CageTrack::locate` measures every run's box twice, for its nearest face and its farthest corner; carry the last tick's run as the first bound, or skip along the path as `oag_race`'s `Road::nearest` does |

A real PSP has not measured any of this yet.

`Line::flight_strays` still runs where every other test of the Turbo gate passes and the flight
refuses. Of 24 races (twelve circuits, VENOM and PHANTOM, 7,200 ticks) none had a second of it that
stood out. Were one found, `Line::nearest` could leave out samples the same way.

## Next Steps

1. Read the `rest` column of the PSP program on a real PSP, `07_Track` against `03_Track`, eight craft.
2. Only if `rest` is still what holds a picture up: the cage, measured with the command above; the
   state hash must not move.
