# What 2048 plays when a craft is destroyed

2026-12-16 (`2048-explosion-sounds`). `/2048/eboot-vita-2048-eu-v104.elf`, read statically (decompile of
`Ship_PlayDestroyExplosion` `0x811bc2bc` and `Ship_SetState` `0x811c711e`, both already named in
[ship-destroy.md](../ps3-hdfury-eu/ship-destroy.md)); banks read with `Bank::cue_named_or_hashed`. **Nothing was
heard on a running original.** Confidence 85 for the cue names and their gates (the decompile names them), 80 for
the ranges (the call writes the row index, the names are the file's order).

## What `Ship_PlayDestroyExplosion` posts

State 4 of `Ship_SetState` calls it for every mode but Zone and Detonator (modes 6 and 14 play `shipdestroy`
instead). It makes an emitter (`ship+0x5598`) that rides the hull node, then:

| Craft | Event race (`GameMode_IsHdLineage` is 0) | Named mode (it is not) | Emitter, row |
| --- | --- | --- | --- |
| the local player | `EXPLBIG_PC` to the manager (`0x81263db8`), then held `~NGP_ShipDeath` | `EXPLBIG_PC`, then held `~SHIP_DESTROYED` | `EXPLBIG_PC`: none, full level and centred; the held cue: `ShipExplode2048PC` 300/600 (event) or `ShipExplodePC` 75/400 (named) |
| any other craft | `EXPLBIG` | the same | its own, rides the hull, `ShipExplodeNPC` 300/700 |

The row indices `0x1c`, `0x1d`, `0x1e` are the file's own order (`GlobalAudioConfig.xml`): `ShipExplodePC`,
`ShipExplode2048PC`, `ShipExplodeNPC`.

`Ship_SetState` case 4 then posts `~SHIP_ONFIRE` on the craft's main emitter (`ShipEngine` 35/125) unless the mode is
8 or `0xd` or `FUN_810006fc(&DAT_8153fc40, 0)` is set (HD's multiplayer gate, not modelled). State 6 and state 8
stop the held cue and free the emitter.

## The banks

`Weapons_NGP.bnk` (the event bank) holds `EXPLBIG` (cue 35), `EXPLBIG_PC` (36), `~SHIP_DESTROYED` (37),
`~SHIP_ONFIRE` (38) and `~BLOWUP` (30); `weapons.bnk` (the named-mode bank) holds them too. **No bank holds
`~NGP_ShipDeath`**: the player's held loop is silent in an event race, and the port names it `Unplayed` in
`ngp_cues.rs` so the loader report says so. `~BLOWUP` is named by no code in the executable (`search_strings`, no
hit): the player's `~BLOWUP` the port played before this change was HD's inheritance via Pulse and is gone.

`EXPLBIG_PC` is a list of five `0x05` children named **by hash alone** (cues 45, 46, 46, 33, 33), 23 waveforms in
all; the by-index reader finds none, so the destroyed cues read their children by hash
(`load_cue`, `children_by_hash`).

## In the port

`DestroyedCraft::HD_VITA` takes `DestroyedSound::Ship`, so `raise_destroyed_cues` raises `ShipExplosionPlayer`,
`ShipExplosion`, `ShipDestroyed` and `ShipOnFire` on the edges HD's do. Which of them sound is the title's table
(`ngp_cues.rs`, `emitter_ranges.rs`): `ShipDestroyed` is `Unplayed`; `ShipExplosionPlayer` carries
`CueEmitter::Manager` (dry, whatever the camera has cut to); `ShipExplosion` carries `CueEmitter::CraftOwn(
"ShipExplodeNPC")`.

Level of one blast every 100 ms from the disc's banks (`emitter_ranges_2048_ground_truth.rs`,
`a_destroyed_craft_is_heard_exploding_the_players_dry_and_a_rivals_in_its_range`):

| Blast | Length | Peak |
| --- | --- | --- |
| the player's, craft 5 units from the ear | 3327 ms | 0.3465 |
| the player's, craft 5,000 units from the ear | 3327 ms | 0.3465 (sample for sample) |
| a rival's at 20 units | 3801 ms | 0.345 |
| a rival's at 500 units (half way from 300 to 700) | 3801 ms | 0.172 |
| a rival's at 800 units (outside 700) | silent | 0 |
| the same rival at 500 units without the emitter table (the 200 default) | silent | 0 |

Each play loads its own banks: a bank remembers what it last drew. In a race capture of a wrecked player
(`--force-wreck 100:0`, `RUST_LOG=oag_sound=trace`): `ShipExplosionPlayer` on slot 0, 6 voices, and
held `ShipOnFire`, 2 voices.

Before this change nothing was raised for a rival and the player's craft played `~BLOWUP`, dry.

## Not settled

- `FUN_810006fc`'s meaning (the `~SHIP_ONFIRE` gate): read as HD's multiplayer gate, unread.
- The rival's emitter follows the craft's position in the port; the wreck's own motion is the body matrix's.

## The missile's explosion (`0x811f981a`)

Read from the disassembly (the decompiler fails on it, "Overlapping input varnodes"); confidence 85. It is the
Missile pool's per-frame update: it calls `Missile_Update` (`0x811f5ef6`) on each round, then ends the dying ones.
Each ending is posted on the round's own emitter at row 3, **`MissileHit` 150/900**, with no mode gate (no
`GameMode_IsHdLineage`), so the names are the same on the event and the named paths:

| Ending | Name (pointer cell, string) | Site |
| --- | --- | --- |
| a round with flag `0x20` (a craft hit) | `ROCKEXPLSHIP` (`0x8149fa24`) | `0x811f9be6` |
| a round with flag `0x10` (a wall), setter unread | `ROCKEXPLWALL` (`0x8149fa0c`) | `0x811f9b4c` |
| the fuse: `+0x50` (age) over 5.0 with the round live | `ROCKEXPLWALL` | `0x811f9c78` |

`MISSILEEXPWALL` is posted by `Missile_Update` itself, on a bounce, and is in no event bank, so it stays `Unplayed`
there. `ROCKEXPLWALL` and `ROCKEXPLSHIP` are in `Weapons_NGP.bnk`. The port's `MissileHitShip` and `MissileExpire`
(Pulse's fuse, `3.0` s there against `5.0` here) therefore play those two with `MissileHit`; the final wall detonation has no
cue in the port (its setter is unread) and stays silent. [emitter-range.md](emitter-range.md) was right about the
row and [weapon-cue-sites.md](weapon-cue-sites.md) about the names; its table row for `MISSILEEXPSHIP` ("never posted")
means that spelling, not the ending. Not checked: the fuse length the port uses against `5.0`.

Omega: **not checkable** (2026-12-16): its program was not open in the shared Ghidra, which this read was not to
open or switch. Recipe: with `/omega-ps4-eu/eboot.elf` open, find the Missile pool's update from the callers of the
missile events in [wwise-cues.md](../ps4-omega-eu/wwise-cues.md) and read which event each ending posts.

## Omega (2026-12-16)

**Checked, differs.** Omega's `Ship_PlayDestroyExplosion` (`0x012f7a60`) names `ShipDestroyed_Player`,
`ShipDestroyed_NPC`, `EXPLBIG`, `EXPLBIG_PC`; its sound is Wwise events and its `~BLOWUP` is `_NGP_ShipDeath`
([wwise-cues.md](../ps4-omega-eu/wwise-cues.md)). The shared `ShipExplode*` rows are the same file; Omega's table is
not touched and its `HD_BLOWUP` stays.
