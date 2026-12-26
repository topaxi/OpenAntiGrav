---
status: ready-to-wire
titles: [pure]
updated: 2026-12-26
summary: "Both console ports frame a Pure Zone race with the team's cameras; the desktop reads Zone_01's"
size: S (60)
difficulty: easy (60)
---

# A Pure Zone race on a console frames from the team

## Open

The desktop's `oag_raceplay::load::zone_cameras` takes the five camera blocks of
`Data\Ships\Zone_01\handlingstats.xml` for a Pure Zone race
([`docs/gameplay/race-modes.md`](../../docs/gameplay/race-modes.md), "Pure's Zone cameras are
`Zone_01`'s own"). Both ports build their chase view from the player team's file instead: the 3DS
reads the converter's `handling/<team>.xml`, the PSP reads the team's file off the disc. Pulse is
not affected (`ports/n3ds/drive/tests/offer.rs`,
`a_pulse_zone_race_frames_from_the_file_the_ports_read`).

## Next Steps

Have both ports take the camera blocks from the loaded race's stats (`SimLoad::stats`) instead of
the team's file, or ship `Zone_01`'s file in the 3DS folder.
