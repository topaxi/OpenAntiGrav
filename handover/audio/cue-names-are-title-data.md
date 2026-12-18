---
status: ready-to-wire
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-18
summary: "oag-sound's Cue::name spells title cues (NGP_DenyWeapon, flaps_l, ...); move every title spelling into the title crates' tables"
size: M (60)
difficulty: medium (60)
---

# A cue's name in a bank is title data, not `oag-sound`'s

`oag_sound::sfx::Cue::name` (`crates/sound/src/sfx/cue.rs`) is both this port's key for a cue and the
name the loader looks up in a bank. For Pulse's spellings that was one thing; every later title
needs a table that maps the key to its own spelling (`oag_title::HashedCues`, `WwiseCues`), and some
title spellings leaked into the key itself.

## Open

- Keys that are a title's spelling, not a neutral name: `NGP_DenyWeapon` (`PadRefused`),
  `NGP_CannonHeavy` (`CannonHeavy`), `flaps_l` / `flaps_r` (`FlapLeft` / `FlapRight`, 2048's),
  `HBEAT` (`StartBeat`). The 2026-12-18 cues (`SPEEDUPPAD_TEAM`, `WEAPONPAD_*`, `PICKUP_*`) already
  have neutral keys with 2048's spellings in `oag_2048` tables.
- The Pulse spellings (`SPEEDUPPAD`, `.COLLISIONS`, `ROCKET`, ...) double as keys and as Pulse's
  lookup names. Pulse, Pure and HD would each need an explicit table (or one shared lineage table
  in `oag-pulse` that Pure and HD inherit) before the keys can be renamed.
- `oag_title::HashedCues`, `WwiseCues`, `EmitterRanges::cues` and `ContactCues` all key on these
  strings: renaming a key moves rows in `oag-2048` and `oag-omega` too.

## Next Steps

1. Give each `Cue` a neutral key (`Cue::key`), distinct from any bank name.
2. Add Pulse's name table in `oag-pulse` (the names `Cue::name` holds today), point Pure and HD at
   it or their own, and have `Banks::load` look up through the title's table.
3. Rename the leaked keys and their rows in `oag-2048` / `oag-omega`; ground truths that match
   report lines by bank name (`sfx: <name> -> `) keep working, as the report spells the bank's name.
