---
status: re-first
titles: [2048]
updated: 2026-12-22
summary: "2048: the rest of an HD-lineage race's sounds, medal lines, and the roll's Turbo report"
size: M (55)
difficulty: medium (55)
---

# 2048's HD-lineage sounds and the last announcer lines

The lap lines, the Zone verdict bank and the unreachable hardcore line are done
([race-voices.md](../../docs/ghidra/functions/vita-2048-eu-v104/race-voices.md),
[pickup-voice.md](../../docs/ghidra/functions/vita-2048-eu-v104/pickup-voice.md)).

## Open

- **An HD or Fury campaign race swaps more than the lap lines** (race-voices.md, "HD-lineage races"): the
  original loads `ShipHD.bnk`, `weapons.bnk` and HD's speech bank, so our pickup (`NGP_PICKUP_*`), complete,
  place and weapon sounds there are probably not what it plays. Unread: what `WeaponPickup_DrawPerson`
  (`0x8120d732`) posts for a lineage race, `RaceManager_Update`'s `RACE_COMPLETE` switch (`0x8117174a`), the
  HD results screen's posts (`0x8111e31a`), and whether the campaign event launch leaves no `GameMode`
  object (only `FE3DCanvas_AddHDCampaignEventButtons` was read).
- **The verdict of an HD-campaign race.** The port still raises `RACE_Pass`/`RACE_Elite_pass` through the
  2048 summary; the original's summary reads a `GameMode` object a lineage race does not have.
- **The other version-4 banks** of the package (the circuits' `DLC1` banks among them) may carry hashed
  name tables we read as spelled ([2048-audio.md](../../docs/formats/2048-audio.md), "Version 4 banks").
- **Medal, Combat Start and ContElim lines**: posts listed with addresses on race-voices.md, conditions unread.
- **Omega** posts the same race lines; conditions unread, not wired (race-voices.md, "Omega").
- **The roll's Turbo**, reported 2026-12-18 as too long and "a bit off". Not doubled by the port: one post,
  one 4.46 s pair. In an HD or Fury campaign race the original posts `TURBO` out of `weapons.bnk`, about
  2.2 s, and we play `NGP_Turbo` ([pad-sounds.md](../../docs/ghidra/functions/vita-2048-eu-v104/pad-sounds.md)).
  Which kind of race the report came from is unknown.

## Next Steps

1. Read the pickup and results posts of a lineage race, then wire `TURBO` and the rest.
2. If the report was from a native event, capture the original's roll.
