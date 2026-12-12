# 2048's weapon cue call sites: which name each event posts, in which bank

2026-12-12 (`2048-cue-call-sites`). WipEout 2048 EU v1.04 `eboot.elf` (image base `0x81000000`), static,
headless Ghidra; the bank censuses are `Bank::cue_by_hash` / `cue_named_or_hashed` over `data.psarc`'s
`Weapons_NGP.bnk` and `weapons.bnk`. No frame or sound of the original was heard.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x812609a4` | `Sound_PostCue` | 80 |

`0x81000930` is `GameMode_IsHdLineage` (mode id below `0x17`, [ships-effects.md](ships-effects.md)) and
`0x812b5890` is `GameMode_Current` ([ai-controls.md](ai-controls.md)); both are read here, not renamed.

## The headline: every weapon site posts two spellings, and the mode id picks

`Sound_PostCue(volume, emitter, bank, 0, name, handle, slot, flag)` (`0x812609a4`, 104 callers, every
weapon site passes a string literal as the fifth argument) fills a request from the pool
(`0x81264268`, then `0x812619f4`, which **stores the name pointer raw at request `+0x48`**: it copies
the string only when its last argument is set, still untrimmed). The name is hashed and looked up as
`Scream_FindCueByName` does (`0x81352b9c`: `h = h * 0x01000193 ^ byte` over every byte up to the NUL,
then `0x813529f2` compares hash **and** `strcmp`), so a trailing space is part of the name.

Each launcher or impact site calls `GameMode_IsHdLineage(&DAT_8153fc40, -1)` and posts:

| Mode id | Names posted | Bank (`DAT_818c4df0`, set by the track loader `0x8121bce2`) |
| --- | --- | --- |
| `< 0x17` (named mode: race box, Eliminator, Zone Battle, ...) | the legacy spelling: `PLASMA`, `PLASMAHITWALL`, `PLASMAHITSHIP`, `~MISSILETVL`, `CANNON`, `TURBO`, ... | `GameMode_Current()` null: `weapons.bnk` (HD's; `weapons_nitro.bnk` Zone Battle `0xd`/`0x15`, `weapons_det.bnk` Detonator `0xe`). With a current event object: `Weapons_NGP.bnk` (pack ids `0..4`) |
| `>= 0x17` (a CRC id: 2048's own campaign and multiplayer events) | the `NGP_` spelling: `NGP_Plasma`, `NGP_PlasmaHitWall `, `NGP_MissileFire`, `~NGP_MissileTravel`, `NGP_Cannonfire` / `NGP_CannonHeavy` | `Weapons_NGP.bnk` |

Bank writes (`0x8121bce2`, `data/audio/sound/weapons.bnk` at `0x8121c3d2`, `0x8121c44a`, `0x8121c55e`;
`Weapons_NGP.bnk` at `0x8121c106`, `0x8121c610`, `0x8121c6c0`, `0x8121c754`). Confidence 80 for the gate
(two sites, `0x811fca44` and `0x811fd212`, agree, and the Plasma, Missile, Cannon and Plasma-hit-ship
sites share it), 85 for the hash law.

**Not read: which bank a named-mode race loads.** `GameMode_Current` is null only when no event object
was selected; whether the race box sets one was not read live (`zone-audio.md` assumes every menu pick
does). So a named mode loads either `weapons.bnk` with legacy names (`GameMode_Current` null) or
`Weapons_NGP.bnk` with legacy names (it is set). `Weapons_NGP.bnk` spells the legacy names too (cues 13 to
46 below), so both resolve; they are different waveforms. Settling it takes one Vita3K break on the
bank write or a read of `0x81965b58` in a race-box race (a measurement, not a read).

## The six cues

Name hashes against `Weapons_NGP.bnk` (100 cues, `Weapons_NGP`) and `weapons.bnk` (`weapons`):

| Cue | Site (address, function) | Event path posts | Resolves in `Weapons_NGP.bnk` | Named-mode path posts | Resolves in `weapons.bnk` | Conf. |
| --- | --- | --- | --- | --- | --- | ---: |
| `PLASMAHITWALL` | `0x811fca44` call `0x811fcab0`/`0x811fcb20`; `0x811fd212` call `0x811fd378` (two copies of the plasma bolt's wall hit, same branch) | `"NGP_PlasmaHitWall "`, **trailing space, hashed raw** | **no**: `0x6444d1cd` is no cue; the clean spelling (`NGP_PlasmaHitWall`, cue 92) is in the bank and never posted | `"PLASMAHITWALL"` | yes (cue 29; `Weapons_NGP` cue 16) | 85 |
| `MISSILEEXPWALL` | `0x811f5ef6` `Missile_Update`, movw/movt at `0x811f60d8`, call `0x811f60e0`, ungated | `"MISSILEEXPWALL"` | **no** (`0x0e9f4c51` no cue) | the same literal | yes (cue 25) | 85 |
| `MISSILEEXPSHIP` | none: the string is in no part of the executable (`FindStr`, no hit) | never posted | not in the bank | never posted | the bank has it (cue 24), nothing posts it | 85 |
| `SHURIKENEXPL` | none: the literal at `0x814a4b50` is referenced by one rodata pointer at `0x814a4b60` and by no code (no word, `movw`/`movt` or literal-pool reference to the string or to that pointer) | never posted | in the bank (cue 26) | never posted | in the bank (cue 43) | 75 |
| `SHURIKENHIT` | none: `0x814a4608`, pointer at `0x814a4614`, same | never posted | in the bank (cue 25) | never posted | in the bank (cue 42) | 75 |
| `REPULSORHIT` | none: `0x814a2c14`, pointer at `0x814a2c20`, same | never posted | in the bank (cue 22) | never posted | in the bank (cue 35) | 75 |

**The specific question (trim or raw): raw.** Nothing between the call site and the lookup trims:
`0x812619f4` stores the pointer, the hash loop runs to the NUL, the compare is `strcmp`. In 2048's own
events the original plays **nothing** for the plasma bolt's wall hit, and so does this port. The
clean `NGP_PlasmaHitWall` is a cue of the bank that its own executable never reaches (a typo in the
original, not a cue of ours to rescue).

The three hit cues' confidence is 75, not 85, because absence is read. Seven of the 104 `Sound_PostCue`
call texts name the cue from a record field or a local, not a literal: `0x8129beec` and `0x8121e4a8`
(a record at `+0x1c`), `0x811c5c3a`, `0x812cd154` (`ShipTeam_UpdateEngineCrossfade_q`), `0x812cec3e` and
`0x812d3876`; none sits in a weapon function and their sources were not read, so a hit cue arriving that
way is not excluded. `0x811f981a` (no decompile; its three posts were read as `movw`/`movt` pairs) posts
`ROCKEXPLWALL` and `ROCKEXPLSHIP`. The four direct callers of `Scream_StartCueByName` (`0x81263db8`,
`0x8125eab2`, `0x8125d4b6`, `0x81261e9c`) sit inside the sound layer.

## The census: every literal `Sound_PostCue` posts

`QUAKELAUNCH`, `~RADIOCHAT`, `BOMBEXPL`, `NGP_BombExplode`, `BOMBEXPL_PC`, `NGP_BombExplode_PC`,
`TURBO`, `NGP_Turbo`, `~SHIP_ONFIRE`, `~ship_idle`, `ROCKET`, `QUAKEHIT`, `PLASMAHITWALL`,
`NGP_PlasmaHitWall `, `~magstrip01`, `LBARRIER_HIT[_PC]`, `INT_gearchange`, `WEAPONPICKUP`,
`SHURIKEN`, `~SHURIKENTRAVEL`, `Ship_Gear[_up]`, `~SHIP_DESTROYED`, `~SHIELD`, `ROCKEXPLWALL`
(`FUN_811f981a`, `0x8149fa0c`), `ROCKEXPLSHIP` (`0x8149fa24`), `~ROCKETTVL`, `~REPULSORTRAVEL`,
`REPULSOR`, `~QUAKETRAVEL`, `~PLASMATVL`, `~NGP_Plasmatvl`, `PLASMA`, `NGP_Plasma`, `PLASMAHITSHIP`,
`NGP_PlasmaHitShip`, `NGP_MissileFire`, `~NGP_MissileTravel`, `MISSILE`, `~MISSILETVL`,
`MISSILEEXPWALL`, `NGP_LEACH`, `NGP_LEACHFAIL`, `NGP_LEACHENERGY`, `~NGP_LEACHATTACH`, `LEACH`,
`LEACHFAIL`, `LEACHENERGY`, `~LEACHATTACH`, `NGP_Cannonfire`, `NGP_CannonHeavy`, `CANNON`,
`CANNONEXPLWALL`, `CANNONEXPLSHIP`, `~NGP_ShipDeath`, `~NGP_GridTannoy`, `MINEEXPL`, `EXPLBIG`,
`~MAGPULSETRAVEL`, `~LBARRIER_RADAR`, `LBARRIER_LAUN`, `~BOMBRADAR`.

`MISSILE` is posted on every missile launch ungated (`0x811f5992`, beside the gated
`NGP_MissileFire`/`~NGP_MissileTravel` or `~MISSILETVL`): on an event it hashes to nothing in
`Weapons_NGP.bnk` (`0x4cf43168`), on a named mode it is `weapons.bnk` cue 21.

## What this changes in the merged table

`oag_2048::race::ngp_cues::WEAPON_CUES` reads **the event path** for every named-mode race too, and
`SOUND_BANKS.weapons` there is `Weapons_NGP.bnk`. The original's event path is what the table spells (its
rows are bank cues and event-site literals, checked here per site for Plasma, Missile and Cannon), so
campaign and multiplayer events are right. A race-box race posts the legacy spelling instead
(`PLASMA` cue 13 of `Weapons_NGP.bnk`, or `weapons.bnk` cue 26): which bank is the open measurement
above; either way `PLASMAHITWALL` and `MISSILEEXPWALL` play there and are silent in the table, and
`MISSILE` plays its own cue as well as `NGP_MissileFire`.

## Omega check (2026-12-12)

**Checked, differs** on three points, read in the 1.07 executable: `NGP_PlasmaHitWall` is spelled clean
(`0x018789d5`, referenced at `0x0138c53b` and `0x0138c559`, `FUN_0138c410`) with no legacy
`PLASMAHITWALL`, no `MISSILEEXPSHIP`, `SHURIKENEXPL` or `REPULSORHIT` string anywhere, and the
Plasma launcher `FUN_0138ab50` has no mode-id branch ([wwise-cues.md](../ps4-omega-eu/wwise-cues.md)): Omega
posts the `NGP_` spelling in every mode, so the mode split is 2048's alone. The four silent names agree
with Omega (never posted); `MISSILEEXPWALL` is the one cue 2048 posts that does not resolve in its event
bank and Omega's does (`GAME_VR` through the `Weapons_NGP` Wwise bank).
