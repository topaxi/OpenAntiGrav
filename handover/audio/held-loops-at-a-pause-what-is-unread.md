---
status: re-first
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-30
summary: "Air brake and Autopilot sounds follow Pulse's and Pure's originals; HD's, 2048's and Omega's pauses are unread"
size: M (50)
difficulty: medium (60)
---

# Held loops at a pause: what is unread

Pulse and Pure hold the air brake's and the Autopilot's sounds silent through a pause and drop them on a restart or quit, as
their originals do (`docs/ui/pause-menu.md`, "Sound"; `docs/ghidra/functions/psp-pulse-usa/air-brake-sound.md`,
`docs/ghidra/functions/psp-pure-usa/pause-and-leaving-sound.md`).

## Open

1. HD, 2048 and Omega: whether their pause holds a loop or ends it is unread, so `SoundBanks::pause_holds_loops` is false.
2. Pulse on the PS2 takes the PSP's pause and leaving by lineage. Only the end of its Autopilot was read there.
3. In one run of Pure's original the Autopilot's handle died after about 20 s with the Autopilot still on; the next run's
   lasted. Unexplained.
4. Where our world stands still under the end screens, both sounds are let go at once. That ending has no test on Pure.
5. The original was judged on its handler table and ours on data; nobody has compared the two by ear.

## Next Steps

Item 5 costs two minutes with the game running. Then read HD's pause for item 1: 2048 and Omega are checked against it.
