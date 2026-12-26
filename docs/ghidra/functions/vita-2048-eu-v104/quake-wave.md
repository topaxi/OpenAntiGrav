# The Quake wave on 2048, and where 2048 lays its Mine and Bomb

Read statically off `eboot-vita-2048-eu-v104.elf`, image base `0x81000000`, on 2026-12-23. No live
run. The Omega addresses are `eboot-ps4-omega-eu.bin`.

## Functions

| Address | Name | Confidence | What it does |
| --- | --- | --- | --- |
| `0x81201d84` | `Quake_Init` | 80 | a launch: start node, speed, age, lifetime |
| `0x812929f4` | `Quake_Update` | 80 | walks the wave's node forward, builds its frame ([weapon-lights.md](weapon-lights.md)) |
| `0x8129264e` | `Quake_SampleSpan` | 80 | the two ends of the wave across the road, shifted along travel |
| `0x812934f2` | `Quake_SpanIntensityAt` | 80 | the wave's height at a craft, Mine or Bomb |
| `0x81010868` | `WeaponStats_ParseQuake` | 90 | the Quake's XML attributes |
| `0x8120f9f8` | `Weapon_BuildAnchors` | 85 | the three anchor matrices of a pickup record |
| `0x81214808` | `Track_FindSiblingSection` | 70 | the other successor of a path's entry junction, as a cursor |
| `0x81214898` | `Track_SpansAreNeighbours_q` | 60 | whether two paths' spans are neighbours |

## The centre's lead

`Quake_SampleSpan` (called only by `Quake_Update`, `0x81292d9c`) reads the age `a` (`0x81948c98`)
and the lifetime `b` (`0x81948c9c`, `5.0`). At `0x812927f2`..`0x81292814` it computes
`a * 50 / b + 25` (`50.0` is `0x42480000`, `25.0` is `0x41c80000`). `b` is always `5.0`
(`Quake_Init` stores `0x40a00000`), so this is **the one law, `25 + 10 * age`**, the wave's own half
width. Ours writes it that way (`quake::half_width`); `25 + 50 a / b` elsewhere is the same law. It interpolates the node's position, tangent and lateral, then moves the position
by that distance along the tangent: added when the speed (`0x81948cac`) is positive (`vmla`,
`0x812929ce`), subtracted when not (`vmls`, `0x81292822`). The offset is a straight line along the
tangent, not a walk along the track. The ends are `position - lateral * [node + 0x44]` and
`position + lateral * [node + 0x48]`, and their midpoint is the centre `Quake_Update` stores.
Node records are `0x60` bytes: position `+0`, tangent `+0x10`, lateral `+0x30`. Confidence 85.

`Quake_Init` starts the node distance at `0` (`0x81948cc8`) on the craft's track node
(`craft + 0x6e68`), so there is no extra lead on top of the half width. That the node is the
craft's nearest one, by straight distance (`0x81214808`), is confidence 70. Ours leaves from the nearer of the two
nodes the craft is between.

HD runs the same law, constants included, and there it matches the running original
([quake.md](../ps3-hdfury-eu/quake.md), "Where the wave stands").

## Who reads the centre

`Quake_SpanIntensityAt` computes the same `25 + 50 a / b` with the same sign, draws the line between
the two ends at the wave's node and returns `amplitude * (1 - (d / 50)^2)` for a point within `50`
of that line and between its ends. Its callers are the craft (`0x81293950`, position
`craft + 0x6e70`) and two weapon bodies that trip above `0.1` (`0x811f453e`, `0x811dbb5a`; which is
the Mine and which the Bomb is not identified). So hits, Mine trips, the drawn road and the lights
all stand on the shifted centre. Confidence 80.

## Speed and direction

`Quake_Init` sets the speed `0x81948cac`:

- Outside an Eliminator (`GameMode_IsEliminatorFamily_q` false): `270.0` times the Quake's
  `WeaponStats` float for the speed class (`0x8153fd18`, `0` to `4`): offsets `+0x8c`, `+0x90`,
  `+0x94`, `+0x98`, `+0x9c`. It is positive whatever way the craft faces: the wave only goes
  forward. Confidence 85.
- In an Eliminator: `270.0` with no factor, negative when the craft's forward axis points against
  the node's tangent. Confidence 80.

`WeaponStats_ParseQuake` reads those five offsets as `venomspeed`, `flashspeed`, `rapierspeed`,
`phantomspeed` and `superphantomspeed` (the attributes before them: `damage` `+0x7c`, `radius`
`+0x80`, `slowdown_time` `+0x84`, `absorb` `+0x88`; after them `screen_shake_amount` `+0xa0`,
`screen_shake_time` `+0xa4`). The disc's tables author them
([weapon-stats.md](../../../formats/weapon-stats.md)): the port reads them and writes none down.

The lifetime stays `5.0` (the age is advanced and the wave retired at `0x8120205c`).

## Omega: ported

- `Quake_Init` (`0x01366150`) has the same switch over `+0x8c`..`+0x9c` times `270.0`, stored at
  `0x020e43a8`, positive outside the signed branch. Confidence 85.
- The height query (`0x0171cb00`, `Quake_SpanIntensityAt`, confidence 80) computes
  `age * 50 / lifetime + 25` and shifts both ends by it along the tangent, signed by the speed. The
  large sampler at `0x0171a100` (read only at that step) does the same. Confidence 80.
- One difference, unresolved: Omega takes the signed, no-factor branch in modes `8` and `0x14`
  (`0x01f999e4`) and also when `[0x01e31910] + 0x21c` is `1` or `4`. What that second word is was
  not read. 2048's `Quake_Init` has no such condition. Ours tests the Eliminator mode alone on both.

## What ours does

`QuakeHit::WaveRise` on HD, 2048 and Omega is one law: the wave leaves from the craft's node, walks the
nodes, and its line stands the half width ahead along the tangent; the class factor and forward only
hold outside an Eliminator. Pulse and Pure have no `WaveRise`.

Against the earlier travel (`270 t + 28.1`), the centre now stands at `270 k t + 25 + 10 t`:

| Class factor `k` | at launch | 1 s | 5 s |
| --- | --- | --- | --- |
| `1.0` (Venom) | `-3.1` | `+6.9` | `+46.9` |
| `1.1` (Flash) | `-3.1` | `+33.9` | `+181.9` |
| `1.3` (Rapier) | `-3.1` | `+87.9` | `+451.9` |
| `1.5` (Phantom) | `-3.1` | `+141.9` | `+721.9` |

The firer's own wave now lifts it by `1.12` from a standing start (`quake_orientation_ground_truth`,
ours, not measured on the original; HD's law gives `0.73`).

## Forks

Read statically off `Quake_Init` (`0x81201d84`), `Quake_Update` (`0x812929f4`) and
`Quake_SpanIntensityAt` (`0x812934f2`). Confidence 85. No live run at a fork.

The wave has **up to two fronts**: a count (`0x81948cb4`), and per front a path
(`0x81948cb8[2]`), a node index (`0x81948cc0[2]`) and a distance past the node
(`0x81948cc8[2]`). Both share the age, the lifetime and the speed.

- **Launch.** Front 0 starts on the craft's own path and node (`craft + 0x6e60`..`0x6e6c`). A
  second front starts at once on the sibling route when `0x81214808` finds one, its node lies under
  30 units (`900.0` squared) from the craft's track position and `0x81214898` accepts the pair of
  path indices.
- **Walk.** Each front spends the same distance. Past a path's last node (forward) it goes to the
  exit junction's first successor at node 0; if this is front 0 and the junction has a second
  successor, front 1 starts there with the distance front 0 had left. Backward (an Eliminator,
  speed below zero) mirrors it through the entry junction. Only front 0 splits.
- **Join.** When front 1's path equals front 0's, front 1 ends. A later fork can split again.
- **Lift and hits.** A front counts only for a craft whose own path is that front's path.
- **Look and sound.** `Quake_Update` loops over both slots: each front has its own `WO_QUAKE`,
  its own `~QUAKETRAVEL` emitter and its own road registers (`0x81032b7e`, `0x81032b92`), and
  drops them when it ends.

**HD: ported, identical** (`ps3-hdfury-eu`: `Quake_Init` `0x001560b0`, `Quake_Update`
`0x002d2a78`, `Track_FindSiblingSection` `0x000a96d8`, the `900.0` vector at `0x007858c0`).
**Omega v1.07: ported** (`0x01393850` launches, `0x01765480` walks: same two slots, same split on
front 0 only and same join on front 1; `0x013b1f30` finds the sibling, `< 900.0`). Confidence 85.
Pulse and Pure run a different law, span records with forward neighbours
([cannon-quake-leachbeam.md](../psp-pulse-usa/cannon-quake-leachbeam.md)); ours walks them on the
same two fronts ("Forks: what this project walks").

Ours: `Wave::fronts` (`oag_weapons::projectile::quake::fronts`) carries the two cursors on a
circuit whose graph forks; a circuit with one ring keeps the single course-progress wave. The
neighbour test is taken as always true, as the detonator placement takes it. The road shader reads
one register set per front (`quake.wesl`).

**The road's registers (2048, static, confidence 75).** `Quake_Update` fills a slot per front
(`0x816a4e00 + i * 0x58`, `0x81032b92`), but `Environment_UploadLightingParams` (`0x81018792`)
uploads `quakeOffset`, `quakePointA`, `quakePointB` and `quakeTrackUpNormal` (parameter slots
`0x20`..`0x23`, one element each, `Render_RegisterEngineParams` `0x8101d068`) once, from slot 0's
base through `0x81032cf4`, `0x81032d00`, `0x81032d0a` and `0x81032d16`. No reader of slot 1 was
found, so the original's road lifts under front 0 alone. HD's and Omega's uploads were not read.
Ours lifts under both fronts, so a craft lifted on the side route has road under it (**chosen**);
where both reach a vertex the higher lift is taken.

**Which craft a front reaches is chosen, not measured.** The original compares the craft's own
tracked path with the front's. Ours asks whether the craft stands on the front's road (across it
within the authored half widths, within 20 units of its height), because the nearest sample of the
whole track names the sibling for 5 to 20 per cent of positions near a split on the 2048 circuits.
Where two routes share road, both fronts reach it.

The circuits whose track forks: 2048's `altima`, `arena`, `bridge`, `mall`, `park`, `sol`,
`square`, `subway`, `tower`, DLC1 `zone_3`, `anulpha_pass` and `ubermall`; HD's `zone_3`,
`05_ubermall` (both directions) and `15_anulpha_pass`. Every fork of each splits the walk and
joins again (`crates/raceplay/src/tests/quake_forks.rs`).

## Where the Mine and Bomb are laid

The pickup record holds three anchor matrices and `record + 4` points at the one the held weapon
fires from. `Weapon_BuildAnchors` (`0x8120f9f8`, run every tick by the ship update `0x812d3fb0`,
also from `0x812d32ba` and `Ship_TestWeaponPad`) copies the craft node's matrix into all three:

| Offset | Translation | Weapons (the press's case, `0x8120f7f8`) |
| --- | --- | --- |
| `+0x18` | `t + 6.5 * row2` | `0`, `1`, `2`, `7`, `10`, `12` |
| `+0x58` | `t` | `4`, `5`, `6`, `11` |
| `+0x98` | `t - 6.5 * row2` | `8`, `9`, `15` |

The constant is `0x40d00000` (`vmov.f32 q0, #6.5` at `0x8120fab6`; `vmla` onto `+0x18` at
`0x8120fac4`, `vmls` onto `+0x98` at `0x8120fad2`). The local drop fire (`0x811dbf92`) passes row
`+0x30` of `record + 4` to `Bomb_Drop`, and its record is one the press pointed at `+0x98`.
Which of cases `8` and `9` is the Mine was not read, and both are on the rear anchor.
Confidence 85.

The node's rows carry `g_craft_scale` (`0.75`, [camera.md](camera.md); the drawn hull's matrix is
composed with it at `0x812caf1c`), so the offset is `4.875` world units, Pure's and Pulse's number.
That the node matrix the builder reads is the scaled one is confidence 75: not watched live.

**Omega: ported.** `WeaponPads_TestCraft` inlines the same builder (`0x01304cbe`..`0x01304d97`):
`6.5` at `0x017e9720` times row `+0x20`, added for `+0x50` and subtracted for `+0xd0`, off the
ship node's matrix. Confidence 85. Omega's press was not read. **HD** was not read.

Ours: `Looks::laid_from_rear` is measured on 2048 and Omega, so `REAR_ANCHOR_BACK` (`4.875`)
applies. Ours steps back from the body's position where the original steps from the drawn node.

## Open

- No live run of 2048 or Omega has timed the wave.
- ~~Ours adds the lead to the course progress, so it follows a bend.~~ Closed 2026-12-24: the lead is a
  straight line along the tangent on every `WaveRise` title.

- The incoming-warning gap (`field/opponent_weapons.rs`) still measures from the wave's path
  position, not its centre; what 2048 measures it from was not read.
- `FUN_812924e8` (a ring of 16 slots dropped along the wave) is unread.
