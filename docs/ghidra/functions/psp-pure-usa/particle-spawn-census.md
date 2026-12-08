# Pure's particle spawn census: the four effects with no trigger

**Binary:** `psp-pure-usa` `BOOT.BIN`, image base `0x08804000`, Ghidra `/pure/BOOT-psp-pure-usa.BIN` (read
headless, read-only, no re-analysis). Read 2026-12-08 (lane `pure-fx-triggers`), live checks on PPSSPP 1.20.4
(software renderer, Pure USA UCUS-98612). Claim: each of Pure's 4 white, untriggered streak effects is spawned
by function F at address A when event E happens, or has no spawn site.

Which four: the streak census (`docs/formats/pob.md`, "The census") lists Pure's effects with class 6 or 7
emitters that draw white and have no `Trigger` entry: `WO_QUAKE_NEW_ROCKS` (2 class-6), `WO_QUAKE_VR` (1),
`WO_TRACK_ROCK_DEBRIS` (1) and `WO_VR_ENV_SPARK` (1). Pure's other four white streaks (`WO_SHIP_DEATH_SPARKS`,
`WO_QUAKE`, `WO_MISSILE_BOUNCE`, `WO_MISSILE_EXPLO`) have triggers
([`particle-bars.md`](particle-bars.md)).

| Effect | Spawn site | Event | Confidence |
| --- | --- | --- | --- |
| `WO_TRACK_ROCK_DEBRIS` | `Rocket_Update` `0x0885f464` and `0x0885f678` (`jal Psys_Spawn`) | a Rocket's swept move or fall probe hits track geometry | 92 (live) |
| `WO_QUAKE_VR` | `Quake_Update` `0x0887a330`, in place of `WO_QUAKE` (`0x0887a400`) | a Quake wave's per-span spawn, on a circuit that authors `<VrFx Type="1"/>` | 92 (live) |
| `WO_QUAKE_NEW_ROCKS` | none | none | 80 (negative) |
| `WO_VR_ENV_SPARK` | none | none | 78 (negative) |

## The spawn function: `FUN_08871e1c` (`0x08871e1c`) = `Psys_Spawn`

```c
int Psys_Spawn(int inst, name, tag, matrix, attach, flag) {   // 0x08871e1c
  FUN_08881824();
  *(inst + 0x3c) = vtable 0x08a8f428;
  res = FUN_0893b6f8(particleManager /*_DAT_002b0304*/, name);  // find the loaded effect by hash of its name
  FUN_08872894(inst, res, tag, matrix, attach, flag);
  return inst;
}
```

`FUN_0893b6f8` (`ParticleManager_FindResource`, `0x0893b6f8`) hashes the bare name (`FUN_088947f0`) and walks the manager's
table (`0x8c` stride, count at `+0x4690`) for an equal hash, returning `0` when none matches. Every call site
allocates `0x1c0` bytes first (`FUN_08894f34`), zeroes them, links the instance into the manager
(`FUN_08893acc`) and then spawns. It is Pulse's `Psys_Spawn_q` (`psp-pulse-usa/rocket-visuals.md`) with the
same shape (instance, name, 4-char tag, matrix, attach flag, 0); 27 call sites agree on it. Confidence 78.

`FUN_08871d90` is the same constructor taking an already resolved resource; its only callers are inside the
particle manager (`FUN_08937cb8`, `FUN_0893c450`), not game code.

## The census: every `Psys_Spawn` call site

`jal 0x08871e1c` appears 27 times (Ghidra's xref list for the function is empty, the `jal` wart of
[`rocket-and-collision-fx.md`](rocket-and-collision-fx.md); the sites were found by scanning instructions).
The decompiled name arguments, all constants resolved against the string table:

| Function | Names spawned (tag) |
| --- | --- |
| `DisruptorPool_Fire` `0x0884fc14` | `WO_DISRUPTOR_LAUNCH` |
| `Mine_SpawnExplosion` `0x08851f98` | `WO_MINE_EXPLO` |
| `Missile_SpawnExplosion` `0x08852ebc` | `WO_MISSILE_EXPLO` |
| `Rocket_SpawnCraftExplosion` `0x088561f0` | `WO_ROCKET_EXPLO` |
| `Bomb_Init` `0x088580d8`, `BombBlast_Construct` `0x08858710` | `WO_BOMB_GLOW`, `WO_BOMB_SMOKERING` |
| `Disruptor_Init` `0x08859010`, `DisruptorExplo_Construct` `0x0885a2c8` | `WO_DISRUPTOR_HEAD`, `WO_DISRUPTOR_EXPLO` |
| `FUN_0885b2a0` | `WO_PLASMA_FLASH` |
| `Missile_Init` `0x0885c884` (twice), `Missile_Update` `0x0885cf30` | `WO_MISSILE_HEAD`, `WO_MISSILE_BOUNCE` |
| `FUN_0885df98` | `WO_PLASMA_HEAD` |
| `Rocket_Init` `0x0885ee0c` | `WO_ROCKET_FLARE` |
| `Rocket_Update` `0x0885f28c` (twice) | `WO_TRACK_ROCK_DEBRIS` |
| `Quake_Update` `0x08879d54` (twice) | `WO_QUAKE`, `WO_QUAKE_VR` |
| `ShipCollisionFx_Trigger` `0x0888e340` (three) | `WO_WEAPON_ABSORB`, `WO_SHIP_COLL_SPARK_DAMAGE`, `WO_SHIP_COLL_SPARK_NODAMAGE` |
| `Ship_SpawnExplosionSmall` `0x08923db4` (two), `FUN_089258b8` (three) | the wreck: `WO_SHIP_FXNODE_EXPLO`, `WO_SHIP_DEATH_SPARKS`, `WO_SHIP_FXNODE_BIGEXPLO`, `WO_SHIP_EXPLOSION_DEBRIS`, `WO_SHIP_EXPLO_SMOKE` |

No call names `WO_QUAKE_NEW_ROCKS`, `WO_SHIP_ENGINESMOKE`, `WO_MODESTO_STEAM_*`, `WO_VR_ENV_SPARK` or any other
effect of the census's "nothing: no trigger wired" rows. The weather (`EnvPsys`, `ScreenPsys`) and placed effects
(`.bin` circuit lists, `WO_MODESTO_STEAM_A`, `WO_BLUE_WELDER`) are not spawned here: the track loader
(`FUN_08848bf8`, which parses `TrackStartup.xml`) reads their paths from data.

## `WO_TRACK_ROCK_DEBRIS` - the Rocket on the track

Both calls sit in `Rocket_Update` (`0x0885f28c`): the forward sweep (`FUN_08824a9c`, `Collision_RaycastWorld`, on
`param_2+0xc0 -> +0xb0..`) and, after the rocket has been moved, the downward probe of one step. Condition at
each site: the cast hit (`!= 0`), `local_4b8 == 1` (the hit kind), and the hit object's `+0x6c == 0` (the
track, not a craft; a craft takes the `Rocket_SpawnCraftExplosion` path). Effects of the branch: the rocket's
state word `+0x40 |= 0x14` (it dies) and the spawn:

```
Psys_Spawn(inst, "WO_TRACK_ROCK_DEBRIS" /*0x08a48a48*/, tag "RODB" (1st) or "ROD2" (2nd),
           &matrix, attach 0, flag 0)       // 0x0885f464, 0x0885f678
matrix = 4x4 identity (copied from 0x08aafa40, 16 words), translation = hit point, w = 1
```

No parent, no velocity: world-space at the hit point with identity orientation. The `_DAT_002b0304 != 0` guard
is the manager's presence. Callers of `Rocket_Update`: `FUN_08856cfc` (`0x08857068`, `0x08857218`, `0x088573d4`)
and `FUN_088564f0` (`0x08856564`), the per-weapon update loops: this closes the "no caller verified" gap of
[`rocket-and-collision-fx.md`](rocket-and-collision-fx.md).

**Live (PPSSPP, Vineta K time trial from `time-trial-vineta-vector-feisar-tunnel.ppst`):** weapon 1 written into
the holder and fired (`psp-pure-weapon-fire.py`'s writes), breakpoint at `0x0885f464`. First stop after the shot:
`a0 = 0x09a87ce0` (the fresh instance), `a1 = 0x08a48a48` reading `WO_TRACK_ROCK_DEBRIS`, `a2` low half `DB`
(`RODB`), `a3 = 0x09fefd80` pointing at the matrix
`identity | (-847.647, -146.585, 257.944, 1.0)`. The straight-road state (`...restart.ppst`) did not hit a wall
in 120 s; the tunnel state did. Confidence 92 (site, condition and arguments read live; the second site's live
stop and the `+0x6c` test's meaning are decompiler-only, 80).

**Wiring note:** ours already fires `Trigger::TrackBlast` at the rocket's track hit point
(`crates/raceplay/src/weapons/visuals.rs`, `Rocket` track hit), and Pure's table says `.without(TrackBlast)`
(`crates/pure/src/effects.rs`). Ready to wire: `.with(Trigger::TrackBlast, EffectSpec::new("WO_TRACK_ROCK_DEBRIS",
Origin::Measured))`, no attach, identity frame. Its emitters: root `WO_TRACK_ROCK_DEBRIS` (shape 7, 8 additive
streaks, class 6, the white one), `ROCK_DEBRIS` (shape 3, 16 billboards) and `trail`. The class-6 bar is not
decided: it wants a matched frame (`psp-pure-weapon-fire.py 1 ... --skip 150` in the tunnel state, ours with
`--give rocket`). On a craft hit Pure plays `WO_ROCKET_EXPLO` instead (`Rocket_SpawnCraftExplosion`).

## `WO_QUAKE_VR` - the Quake on a circuit with `<VrFx>`

`Quake_Update` (`0x08879d54`) spawns, per authored span of the wave (`Quake_SampleSpan`) that has no instance
yet, one effect at `pauVar27` (the span's frame, attach `1`):

```c
if (DAT_0028b604 == 0) Psys_Spawn(inst, "WO_QUAKE"    /*0x08a499f8*/, 'QUAK', frame, 1, 0);  // 0x0887a400
else                   Psys_Spawn(inst, "WO_QUAKE_VR" /*0x08a499ec*/, 'QUVR', frame, 1, 0);  // 0x0887a330
```

`DAT_0028b604` is the byte at `0x08a8f604` (`Track_VrFxFlag`, data): `FUN_08848bf8` (the `TrackStartup.xml` parser)
stores `1` there (`0x08849204`, `sb`) when the `LevelFx` element holds a `VrFx` child (string `0x08a47848`
referenced at `0x08848d80` and `0x08849190`); about 20 other reader sites in 11 functions (the VR sound banks, the VR hull and mine, the
effect node's draw `FUN_08872690`). It is a substitution, not an extra spawn: same loop, same frame, same
attach flag, only the name and tag differ.

**Live:** with the byte poked to 1 on the tunnel state, weapon 3 (Quake) fired, breakpoint `0x0887a330` stopped
with `a1 = 0x08a499ec` reading `WO_QUAKE_VR`, `a2` `QUVR`, `a3` the wave's identity frame. The same run with the
byte 0 stopped `0x0887a400` with `a1` reading `WO_QUAKE`. Confidence 92.

**Wiring note:** the data differ: `WO_QUAKE_VR.POB` (21,984 bytes) has the same `bits` and `bobs` emitters as
`WO_QUAKE` (shape 1, extent 50) but its root is `shape 1`, **extent 40**, class 3 (a billboard, `render 2`,
`per_emission 2`, flags `0x100019`) against `WO_QUAKE`'s class-6 root (extent 50, `per_emission 4`), and the
textures are `snow_hit1` / `bolt_yellow_red` / `mattrock`. So on a `<VrFx>` circuit (the four `ClassicsNS` and
four Zone circuits; `TrackStartup.xml` already parsed by `oag_tables::trackstartup`, the flag drives the sound
banks) the Quake's `extents` and `quake_look` lists need `WO_QUAKE_VR` beside `WO_QUAKE` or the wave draws as
the blob again, and the white-streak census row for it is the `bits` emitter (class 6, still white, wants the
same capture as `WO_QUAKE`'s). Capture that decides it: Quake fired on `Karbonis`/`Sagarmartha`
(Classic) with `psp-pure-weapon-fire.py 3`, paired with ours. **Wired 2026-12-08** (`Effects::quake_vr`; the swap, the dropped lift and `extents` are unit-tested, and `pure_race_ground_truth::a_circuit_that_authors_vrfx_loads_the_classic_sound_banks_and_no_other_does` pins which circuits swap); the PPSSPP pair stays open.

## `WO_QUAKE_NEW_ROCKS` - loaded, never spawned

Negative, confidence 80. `Data\Psys\WO_QUAKE_NEW_ROCKS.POB` is in two path tables (`0x08a47bec`, `0x08a50148`).
The first (22 entries at `0x08a8e394`, count at `0x08a8e3ec`) is the preload list `FUN_0884cbbc` walks once
(`FUN_0893b3a4` on each path, flag `0x08a8a390`): the file is loaded into the manager's table. The second
(`0x08aac614`, a boot-time load list walked by `FUN_08899698`) is the same kind. A spawn needs the bare name's
hash: no bare string `WO_QUAKE_NEW_ROCKS` exists (`strings`), no `lui`/`addiu` pair builds a pointer into the
path at `+10` (`0x08a47bf6`, `0x08a50152`: no xrefs), and the 27 spawn sites above name 24 distinct effects, none of them this one. Where it
is not: not in `Quake_Update`, not in any other spawn function, not by an alternate name. A name can still be
assembled from data (`Data\Psys\%s.POB` at `0x08a4594c`/`0x08a498cc`, read by `FUN_08871eb8`, no direct callers,
virtual); no `.xml`/`.bin` blob of `Data.wad` holds the text `QUAKE_NEW_ROCKS` (`grep -a` over all 841 blobs)
nor the WAD path hash `635738c0` of its file. It is a cut variant of the Quake (same names, `bobs` blend 1, one
emission, rock debris texture). Next if ever needed: a live watch on `FUN_0893b6f8` for a matching hash during
a Quake (not done: the hash of `WO_QUAKE_NEW_ROCKS` is not known to be reachable).

## `WO_VR_ENV_SPARK` - not referenced by anything

Negative, confidence 78. The effect is in `Data.wad` (`00605`, path hash `0xefafab1e` of
`Data\Psys\WO_VR_ENV_SPARK.POB`; one class-6 emitter `WO_VR_ENV_SPARK`, shape 7, 5 ticks, 2 per emission) but:
no string `VR_ENV_SPARK` in `BOOT.BIN` (USA and EU, `strings -a | rg -i`, both empty), no spawn site (census above), not in either path table
(neither preload list carries it), no `.xml`, `.bin` (circuit placed-effect lists, where `WO_MODESTO_STEAM_A` and
`WO_BLUE_WELDER` are named) or `.vex` blob holds its name (`grep -ai` over all 841 blobs), and neither the path
hash `efafab1e` nor the bare-name hash `49f3f050` (`oag-wad hash`, a file-table form; the executable hashes names at run time) occurs in any blob or the executable. Not found because it is not used (a leftover of the VR
(Classic) set's authoring tool), unless a name is built at run time from a format string the strings do not show.
Not wired; nothing to wire.

## Where data-named effects do spawn (the next address to try)

Not all spawns go through `Psys_Spawn`. `FUN_08871d90` (the same constructor on an already resolved resource) has two
callers, both read: `FUN_08937cb8` (`0x08937cb8`), called once from `FUN_08848bf8` (`0x08849150`, the `TrackStartup.xml`
parser), is the **weather**: it spawns the resource its caller resolved from the XML's `EnvPsys` path (tags `FXW1`,
`FXW2`); and `FUN_0893c450` (`0x0893c450`), called from `ParticleSystem_UpdateParticles` and `FUN_0893c7cc`, is the
**child-emitter spawn** (tag `DEAT`: a particle's trail child). A data-named effect therefore comes from a circuit's
`TrackStartup.xml` (`EnvPsys`, `ScreenPsys`) or a parent effect's children; `WO_VR_ENV_SPARK` is named in neither (the
weather lists are `WO_RAIN` and `WO_SNOW`, and its own file has one emitter and no children). The consumer of the `.bin`
placed-effect lists (`WO_MODESTO_STEAM_A`, `WO_BLUE_WELDER`) is not among the `jal` callers of either constructor and
was not found; next address to try: what `FUN_08848bf8` does with that blob. `FUN_08848bf8` walks the `LevelFx`
element only when `*(char *)(_DAT_0028a960 + 0x5ded) == 0` ([`ship-models.md`](ship-models.md), "A second, separate
consumer of VR"), so the `<VrFx>` byte stays 0 in a mode where that test fails and the Quake then plays `WO_QUAKE`.
The wreck's `local_3c` and `local_40` in `Ship_SpawnExplosionSmall` are `0x2763e8` and `0x276400`, the strings
`WO_SHIP_FXNODE_EXPLO` and `WO_SHIP_DEATH_SPARKS` (file offsets `0x276468`, `0x276480` less `0x80`).

## Names

`names.tsv`: `Psys_Spawn` (78), `ParticleManager_FindResource` (72), `Track_VrFxFlag` (85, data).
Confidence rubric: `docs/reverse-engineering/confidence-rubric.md`.

## Cross-title check

The 2048/Omega check does not apply: Pure's own executable and its own `Data\Psys` files. `WO_TRACK_ROCK_DEBRIS` is a Pulse-PS2
name that Pure also ships (`rocket-and-collision-fx.md`); the Pulse PSP rocket's track trigger
(`Trigger::TrackBlast`) is a different file. 
