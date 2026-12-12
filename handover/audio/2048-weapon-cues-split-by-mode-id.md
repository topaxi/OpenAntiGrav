---
status: re-first
titles: [2048]
updated: 2026-12-12
summary: "2048 posts legacy weapon names in a named mode, NGP_ names in an event; the table models events only, a race box's bank is unmeasured"
difficulty: medium (45)
---

# 2048's weapon cues: the named-mode path

[weapon-cue-sites.md](../../docs/ghidra/functions/vita-2048-eu-v104/weapon-cue-sites.md) reads 2048's own call sites. Every weapon site asks `GameMode_IsHdLineage` (mode id below `0x17`) and posts the legacy spelling (`PLASMA`, `PLASMAHITWALL`, `MISSILE`, `CANNON`, `TURBO`, ...) for a named mode, the `NGP_` spelling for a CRC-id event. `oag_2048::race::ngp_cues::WEAPON_CUES` is the event path, applied to every race.

## Open

- **Which bank a named-mode race loads (measurement).** `weapons.bnk` when `GameMode_Current` (`0x812b5890`) is null, `Weapons_NGP.bnk` when the race box sets an event object. Read `0x81965b58` in a Vita3K race-box race, or break on the bank write in `0x8121bce2` (`0x8121c3d2` / `0x8121c106`). About an hour with Vita3K running.
- **Wire the named-mode path** once the bank is known: a mode axis on `oag_title::HashedCues` the way `CountdownVoice.event` does it, legacy rows per cue, tests and break-its. There `PLASMAHITWALL` (`weapons.bnk` cue 29, `Weapons_NGP` cue 16) and `MISSILEEXPWALL` (`weapons.bnk` cue 25) play and `MISSILE` plays its own cue beside `NGP_MissileFire`.
- **The seven field-named posts** (`0x8129beec`, `0x8121e4a8`, `0x811c5c3a`, `0x812cd154`, `0x812cec3e`, `0x812d3876`) are unread; the hit cues' "never posted" is 75 because of them.
