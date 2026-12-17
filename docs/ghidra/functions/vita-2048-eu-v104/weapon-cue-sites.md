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

**Which races reach the named-mode path: none the original's UI starts (confidence 75).** 2048 ships no race box and no `CellMode_Definition.xml` ([2048-frontend.md](../../../formats/2048-frontend.md), "Two tiles the disc does not author"); its campaign and multiplayer events carry CRC ids ([ships-effects.md](ships-effects.md), live `0x8153fd24 = 0x026886dc`). The legacy path (`weapons.bnk` when `GameMode_Current` is null, otherwise `Weapons_NGP.bnk` with legacy names, both resolve) is HD-lineage code reached by a mode id the front end never sets. The race box of this build is our own tile, so there is nothing to measure against: it inherits the event path. Not read live: that no shipped screen sets a named id (`FUN_810a1e50`, `FUN_810a4ae2`, `FUN_810f041e`, `FUN_81077462` write named ids and their callers are unwalked).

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

**Correction (2026-12-16):** the Missile pool's endings (`0x811f981a`) post `ROCKEXPLSHIP` and `ROCKEXPLWALL`, which the event bank holds and the port now plays ([destroyed-sound.md](destroyed-sound.md), "The missile's explosion"); the `MISSILEEXPSHIP` and `SHURIKENEXPL` rows above mean those spellings only.

## What this means for the merged table

`oag_2048::race::ngp_cues::WEAPON_CUES` is the event path and `SOUND_BANKS.weapons` is `Weapons_NGP.bnk`: exact for every race the original starts. The named-mode rows (`PLASMAHITWALL` cue 29 and `MISSILEEXPWALL` cue 25 of `weapons.bnk` play; `MISSILE` plays its own cue) are recorded here and not wired.

## Omega check (2026-12-12)

**Checked, differs** on three points, read in the 1.07 executable: `NGP_PlasmaHitWall` is spelled clean
(`0x018789d5`, referenced at `0x0138c53b` and `0x0138c559`, `FUN_0138c410`) with no legacy
`PLASMAHITWALL`, no `MISSILEEXPSHIP`, `SHURIKENEXPL` or `REPULSORHIT` string anywhere, and the
Plasma launcher `FUN_0138ab50` has no mode-id branch ([wwise-cues.md](../ps4-omega-eu/wwise-cues.md)): Omega
posts the `NGP_` spelling in every mode, so the mode split is 2048's alone. The four silent names agree
with Omega (never posted); `MISSILEEXPWALL` is the one cue 2048 posts that does not resolve in its event
bank and Omega's does (`GAME_VR` through the `Weapons_NGP` Wwise bank).

## Which emitter (2026-12-17)

A weapon list guards its voices on cue variable 2, the listener's perspective. Every frame an emitter copies its
four variables (`+0x8c` to `+0x98`) into each of its voices, so the value is the emitter's that
`Sound_PostCue`'s second argument names. Static reading, v1.04; nothing captured live.

**Who writes variable 2** (confidence 85). `SoundEmitter_Init` (`0x81260924`) zeroes all four. A scan of every
`str`/`vstr` to an offset `0x94` finds three that store a perspective into an emitter: `0x812c8530` (the gearbox's,
[gearbox.md](gearbox.md)) and `0x812cd218` / `0x812cef56`, both into the craft's own, `ship+0x5580`. The value
is set at `0x812cd1dc` to `0x812cd206` (and again at `0x812cef2e`): `2`, then for the player's craft alone `0`
with the camera inside it (the same branch calls `0x81265064(1)`, the internal-view flag) and `1` otherwise. The
scan cannot show that no other `+0x94` store reaches an emitter through a differently typed pointer.
The one other store to an emitter's variables the sound layer makes, `0x81260378`, writes variable 0 alone.

The craft's per-frame write is gated (`0x812cd1c4`, `0x812cef16`): it needs `*(*(ship+0x5640)+0x564) == 1`
and `0x810016e8` false. What `+0x564` holds is **unread**. While the gate fails the emitter keeps the 0
`SoundEmitter_Init` wrote, for a rival too; the port takes the gate as passing whenever a weapon is fired.

The bomb and mine rows are cues this port does not play from 2048's table.

A post with no emitter (`Sound_PlayByName`, `0x81263db8`) copies variables only from a non-null pointer, and
the calls below pass none, so it reads `0`.

| Cue | Site | Emitter | Variable 2: own / another craft | Conf. |
| --- | --- | --- | --- | ---: |
| `NGP_Cannonfire`, `NGP_CannonHeavy` | `0x811dda50` (vtable `0x815121c8`) | the craft's ([emitter-range.md](emitter-range.md)) | 1, cockpit 0 / 2 | 80 |
| `SHURIKEN` | `0x8120923a`; its caller `0x81209bae` passes `ship+0x5580` | the craft's | 1, cockpit 0 / 2 | 90 |
| `QUAKELAUNCH` | `0x811c9f28`, `0x812cf948`; `0x811e841c` from `0x811e8eea` | the craft's at all three | 1, cockpit 0 / 2 | 90 |
| `MINELAUNCH` | `0x811f3754`, `r0` loaded at `0x811f35ae` | the craft's | 1, cockpit 0 / 2 | 90 |
| `QUAKEHIT`, `REPULSOR`, `NGP_LEACH`, `NGP_LEACHFAIL`, `~SHIELD`, `~SHIP_ONFIRE` | [emitter-range.md](emitter-range.md) | the craft's | 1, cockpit 0 / 2 | 80 |
| `NGP_Turbo`, another craft's | `0x81272bd4`, `0x81272ee8` | the craft's | - / 2 | 90 |
| `NGP_Turbo`, the player's | the same two, through `0x811b58cc` with a null variables word | none | 0 | 88 |
| `NGP_DenyWeapon` | `0x81196416` | none | 0 (player only) | 90 |
| `NGP_Absorb` | `0x811b59cc` ([handler-modulators.md](handler-modulators.md)) | none | 0 (player only) | 85 |
| `ROCKET`, `~ROCKETTVL` | `0x81203e52`, the object at `+0x50` | the rocket's own | 0 / 0 | 85 |
| `NGP_MissileFire`, `~NGP_MissileTravel` | `0x811f5992`, `+0x5c` | the missile's own | 0 / 0 | 88 |
| `NGP_Plasma` | `0x811fcb40`, `+0x60` | the bolt's own | 0 / 0 | 85 |
| the travel loops and hit cues of the shots, `~QUAKETRAVEL`, `~NGP_LEACHATTACH`, `NGP_LEACHENERGY` | [emitter-range.md](emitter-range.md), "Who uses which range" | their own | 0 / 0 | 80 |
| `EXPLBIG_PC` / `EXPLBIG` | `0x811bc2bc` | none / its own, `+0x5598` | 0 / 0 (neither list guards on it) | 88 |
| `NGP_BombExplode`, `NGP_BombExplode_PC` | `0x811db7f6`, `0x811fb30a` (object `+0x4c`) | the bomb's own, the `_PC` spellings too | 0 / 0 | 85 |
| `BOMBEXPL`, `BOMBEXPL_PC`, `MINEEXPL` | `0x811e2d36`, `0x811e6ebc` (object `+0x4c`, `+0x48`) | the object's own | 0 / 0 | 85 |

**Against HD's table** (`CueTables::variables`), which 2048 inherited until this reading: the two agree for every
outside camera. They differ from **inside the craft**, where the craft's emitter holds 0 and HD's table knows no
cockpit, and on the two explosion cues, whose lists do not guard on the variable. The port takes the emitter from
`oag_title::HashedCues::emitters`, 2048's own rows (`crates/2048/src/race/emitter_ranges.rs`).

**Omega: checked, differs.** Omega authors the player's version as separate Wwise events (`_PC`), so it has no
perspective variable to read off an emitter ([wwise-cues.md](../ps4-omega-eu/wwise-cues.md)).
