---
status: blocked-maintainer
titles: [all]
updated: 2026-10-16
summary: "Head to Head records: does a two-person race write a profile best place? A modern-saves decision"
---

# Head to Head: what to port, per title, against what the originals do

2026-10-14, `h2h-re`, for the queued `h2h-port-titles` lane. The RE is done; everything
below is either measured (address and capture on the evidence pages) or labelled ours.
Evidence: [`docs/ghidra/functions/ps2-pulse-eu/head2head.md`](../../docs/ghidra/functions/ps2-pulse-eu/head2head.md)
(the two-person mode, PCSX2 live), [`docs/ghidra/functions/psp-pulse-usa/head2head.md`](../../docs/ghidra/functions/psp-pulse-usa/head2head.md)
(single player, the grid places measured on PPSSPP), [`docs/ghidra/functions/ps3-hdfury-eu/head2head.md`](../../docs/ghidra/functions/ps3-hdfury-eu/head2head.md)
(HD, and the Pure / 2048 / Omega census).

## Which originals have it

| Title | One person | Two people |
| --- | --- | --- |
| Pulse PSP | Racebox `Head to Head` and 23 campaign cells | none (mode `0xf` is the ad-hoc network race, not ported) |
| Pulse PS2 | the same | **yes**: SPLIT SCREEN VERTICAL / HORIZONTAL -> RACEBOX `RACE TYPE` `Head to Head` (mode 9, the split flag) |
| Pure | none (no mode, string or race manager) | none |
| HD/Fury | in the executable, offered nowhere (`<aEntry>` in every menu, no cell) | none |
| 2048 | inherited name only, offered nowhere | none |
| Omega | HD's case | none |

So only Pulse has anything to measure against. Everything on Pure, HD, 2048 and Omega is
this project's own extension: label it **chosen, not measured**, and mirror the closest
relative (Pure from Pulse, Omega from HD, 2048 from HD via Omega).

## Open

1. **Records.** PS2's `Race_RecordResult` writes each person's place into one profile's best-place
   record; this build has no such record. Decide whether a two-person race writes anything (modern
   saves: no per-person profile exists).
2. HD and Omega: a live mode-9 look (forced on RPCS3) for the gap bar's drawn rectangle and the
   `DistanceApart` label placement (HD head2head page). The readout on Pure, HD, 2048 and Omega is
   chosen, not measured ([split-screen.md](../../docs/rendering/split-screen.md)).
3. The left and right cut's leader row at `y = 49` (this build keeps the authored place) and the
   one-person player row's profile tag.

Still unread in the original: the opponent's team rule (three samples, three teams), the
finish of a two-person race watched live, and the bar's height at a gap inside the clamps.
