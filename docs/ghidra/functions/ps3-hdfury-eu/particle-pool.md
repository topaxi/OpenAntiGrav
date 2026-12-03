# The particle pool: how many particles, and what happens when it is full

2026-12-03, lane `hd-particle-pool`. The question: ours held `oag_fx::psys::MAX_PARTICLES` (256)
particles per effect instance and replaced the one nearest death, which removed the wreck's two big
streaks by tick 10 and the Detonator bomb's `streaks_fat` altogether
([pob.md](../../../formats/pob.md), "The wreck against the original";
[particle-fill.md](../../../rendering/particle-fill.md)). What is HD's own limit?

Static read in Ghidra, five executables. No live run of any original.

## Summary

| Claim | Answer | Confidence |
| --- | --- | --- |
| A limit per effect, or per emitter, besides the authored live cap | **None.** | 85 |
| The limit | One pool of particle **blocks** shared by every instance of every effect, 32 particles a block | 92 |
| HD's size | **256 blocks, 8192 particles** | 92 |
| A full pool | **The new particle is not emitted.** The emitter returns at once, dropping the rest of its burst; nothing live is replaced | 90 |
| The same in Pulse PSP, Pure, 2048 and Omega | Yes, same allocator and the same drop on null at every emit site; only the block count differs (table below) | 90 |

## The block, and the two constructors

`ParticleManager_Construct` (`0x0027ff58`) and `ParticleManager_ConstructAlt` (`0x00280290`)
allocate `0x1a8000` bytes (`256 * 0x1a80`), link the 256 blocks into a free list and set
`manager+0x70 = 0x100` (free count), `+0x68` the free list head, `+0x74` the used count.

A block is `0x1a80` bytes: a 32-bit occupancy mask at `+0`, an index at `+8`, 32 particles of `0xd0`
bytes from `+0x10`, `next` at `+0x1a10`, `prev` at `+0x1a14` (`0x10 + 32 * 0xd0 = 0x1a10`).

Both also create `0x400` instance handles (`FUN_0027c488(0x400, ..)`, `manager+0x78`), a separate
limit this page does not read further.

**A correction.** [engine-trail.md](engine-trail.md) ("The two leads were not the draw") read the same
constructors as allocating "256 `0x1a80`-byte instance slots", and
[particle-render.md](particle-render.md)'s summary as "the pool is 256 instances". The 256 are blocks
of 32 particles, not instances.

## `ParticleManager_AllocParticle` (`0x0027fac8`)

`r3` the manager, `r4` the instance; returns a particle pointer or 0.

1. The instance's block chain (`instance+0x80`) is empty: take the free list head
   (`manager+0x68`), or return 0 if there is none.
2. Walk the chain for a block whose mask is not `0xffffffff`; set the first clear bit from the top,
   clear the particle's `+0x91` byte, return it.
3. All full: take another block off the free list and put it at the **head** of the instance's chain
   (`instance+0x84` counts them); return 0 if the free list is empty.

Under the `+0x40c` debug flag of the global at `*(r2+0x5428)` it prints `PARTICLE BLOCK %d added to
ParticleSystem %s %d`, and `ParticleManager_FreeParticle` (`0x0027efe0`) the matching `removed`
string, which fixes the identification. The latter clears the bit and, on an empty mask, unlinks the
block and returns it to the free list. `ParticleManager_FreeBlockChain` (`0x0027eea0`) releases an
instance's whole chain.

## The five emit shapes drop on null

All five callers test the return and leave their loop: `0x002927e0`, `0x00292ad8`, `0x002933d0`
(`0x002934e8: beq` to the epilogue), `0x002936c8` (`0x002937cc: beq`), `0x002939d0`
(`0x00293a78: beq`). So a full pool costs the rest of that burst, and nothing live moves.

The per-instance authored cap is separate and still applies: `ParticleInstance_UpdateEmission`
(`0x002869b0`) skips a burst when `count + instance+0x150 > record+0xa0`, with `+0x150` the
instance's own live count (incremented in `Psys_InitParticle`, `0x00289aa0` and `0x00289ea0`).

## The other titles

Same structure (32-particle blocks, a global free list, null when empty); only the count and the
particle stride differ. Each title's emit call sites were read in its own executable
(2026-12-03, lane `particle-pool-titles`): every one tests the allocator's return and leaves the
function on null, so a full pool drops the newborn and the rest of its burst everywhere.

| Title | Allocator | Constructor | Blocks | Particles | Emit call sites that drop on null (confidence) | Outcome |
| --- | --- | --- | --- | --- | --- | --- |
| Pulse PSP (USA) | `0x088f3d84` | `0x088f2f74` (`+0x74 = 0x40`, `0x50800` bytes) | 64 | 2048 | 8: `0x088fbaf4`, `0x088fbddc`, `0x088fc120`, `0x088fc764`, `0x088fcc40`, `0x088fd0d0`, `0x088fd4b4`, `0x088fd950` (`beq v0,zero`) (90) | **ported** |
| Pure PSP (USA) | `0x0893b784` | `0x0893ad24` (`+0x78 = 0x80`, `0xa1000` bytes) | 128 | 4096 | 7: `0x08943864`, `0x08943a20`, `0x08943c4c`, `0x089441cc`, `0x089445c8`, `0x08944878`, `0x08944b80` (90) | **ported** |
| 2048 v1.04 | `0x812a6a84` (same `PARTICLE BLOCK` strings) | `0x812a60a0` (`+0x7c = 0x100`, `0x188000` bytes) | 256 | 8192 | 8: `0x812a4c0c`, `0x812a4e42`, `0x812a522c`, `0x812a55e4`, `0x812a57c8`, `0x812a5a50`, `0x812a5da4`, `0x812a5f1c` (`beq`) (90) | **ported** |
| Omega 1.00 | `0x016d6a40` | `0x016d3bf0` (`+0xdc = 0x100`, `0x1c8000` bytes; named `ParticleRenderer_Construct` in [heat-haze.md](../ps4-omega-eu/heat-haze.md), which also builds the manager) | 256 | 8192 | 8: `0x016d26ca`, `0x016d2d6a`, `0x016d88aa`, `0x016d8a7a`, `0x016d8f3a`, `0x016d93da`, `0x016d992a`, `0x016da0da` (`TEST; JZ`) (90) | **ported** |

Pulse PS2 was not read: it **takes the PSP's pool, inherited from PSP**, with no PS2 confidence.
Pulse EU and Pure EU were not read; their builds are played with the USA's numbers.

## What ours does with it

`oag_title::Effects::particle_pool` (every title: Pulse `64 * 32`, Pure `128 * 32`, HD, 2048 and
Omega `256 * 32`) reaches `oag_fx::psys::Effect::pool` at load. A pooled effect grows its own
particle storage on demand, `psys::Stage` shares the budget between its instances, and a particle
with no room is not emitted. An effect of a title with no pool (a mod's own) keeps 256 slots an
instance and replaces the one nearest death.

Not modelled, and where ours differs from the original:

- **Blocks.** HD gives a block of 32 to one emitter instance, so a half-empty block holds slots
  others cannot take: its effective capacity is below 8192. Ours counts particles.
- **One pool per `Stage`.** A race holds more than one (`stage`, the scenery's); each has its own
  budget.
- **Draw order.** HD walks each instance's chain from the newest block; ours draws in slot order.
- **The authored cap** is counted across every live instance of an emitter, stricter than the
  original's per-instance count (`System::live_for`).
- **`Stage::pre_age`** on a freshly claimed instance runs before `Stage::advance` has handed it the
  stage's remaining room, so it is bounded by the pool size alone.
- **Child emitter states** stay capped at `MAX_EMITTER_STATES` (64) per instance, against 1024
  handles over the whole manager. With 200 debris each starting a trail child, the Detonator bomb
  reaches it.

## What it changes

Quads a seed, four seeds, one instance, the named emitter alone drawn (the others still emit),
256 slots against the pool:

| Effect, emitter | Ticks | 256 slots | Pool |
| --- | --- | --- | --- |
| `WO_BOMB_EXPLO_DETONATOR` `streaks_fat` | 1, 4, 6, 8, 10, 12 | 0 at every tick | 10, 10, 10, 10, 9, 6.5 |
| `WO_QUAKE` `FIRE_STREAKS` | 60, 200, 344, 365, 385 | 0 at every tick | 27.5, 24.25, 23.75, 27.5, 24.75 |
| `WO_SHIP_EXPLOSION` `FIRESPIKES` | 4, 6, 8, 10 | 34.25, 15.75, 3.5, 0 | 40, 35.75, 25.5, 18.75 |
| `WO_SHIP_EXPLOSION` `FIRE_TRAILS_ONEQUAD` | 4, 6, 8, 10 | 4, 3, 1, 0 | 4, 4, 4, 4 |

The original's films hold 11 `FIRESPIKES` and 3 `FIRE_TRAILS_ONEQUAD` quads at tick 10
([pob.md](../../../formats/pob.md), "The wreck against the original"). The film frames themselves are
not a picture comparison: they are whited out and flown at 480 km/h, ours is posed on the grid.

The pool is title-wide, so every effect that passed 256 now draws more. Peak live particles of one
instance over 900 ticks and three seeds, the pool in place of the 256 (authored caps still apply):

| Effect the title loads | Peak |
| --- | --- |
| `WO_QUAKE_DETONATOR` (the Detonator EMP) | 1,372 |
| `WO_BOMB_EXPLO_DETONATOR` | 1,270 |
| `WO_QUAKE` | 806 |
| `WO_SHIP_EXPLOSION` | 696 |
| `WO_BOMB_SMOKERING` | 660 |
| `WO_BOMB_RAYS`, `WO_MISSILE_EXPLO` | 600 |
| `WO_ROCKET_EXPLO_TRACK` | 517 |
| `WO_ROCKET_EXPLO` | 445 |
| `WO_MISSILE_BOUNCE` | 280 |
| `WO_PLASMA_HEAD` | 257 |

On the disc but loaded by no list of ours: `wo_quake_detonator_trails` 3,330,
`wo_ship_explosion_lightshafts` 1,240, `stesparkstest` 601, `wo_lightbarrier_explo` 510,
`wo_dustmotes` 324. Only the wreck, the bomb's `streaks_fat` and the Quake's `FIRE_STREAKS` were
checked above. **The other pictures were not looked at**, and the HD compare pairs that hold one of
these effects (the Rocket, Missile, Bomb and Detonator blasts) were not re-rendered or scored.

### Pulse, Pure, 2048 and Omega

Whether one instance ever passed 256 depends on the title's own files. Peak live particles of one
instance (900 ticks, three seeds, the loader's effect set):

| Source | Heaviest single instance | Effects past 256 |
| --- | --- | --- |
| Pulse PSP (USA) | `WO_MISSILE_HEAD`, 152 | none |
| Pure PSP (USA and EU) | `WO_QUAKE`, 230 | none |
| Pulse PS2 (EU) | `WO_ROCKET_EXPLO`, 278 | `WO_ROCKET_EXPLO` |
| 2048 v1.04 | `WO_QUAKE_DETONATOR`, 1372 | `WO_QUAKE_DETONATOR` |
| Omega | `WO_QUAKE_DETONATOR`, 1372 | also `WO_ROCKET_FLARE` 374, `WO_MISSILE_EXPLO` 304, `WO_SHIP_EXPLOSION` 259 (`particles2048`) |

So on Pulse's PSP disc and on Pure the pool only bounds a stage's total. Eight headless eight-craft
autopilot races of 10,800 ticks (Pulse default circuit, `14_Track` and `07_Track`, Pure's default,
each in single race and Eliminator, one forced wreck) held at most 1,136 particles at once on Pulse
and 601 on Pure, and no instance ever reached 256: nothing was dropped or replaced either way. Their
wreck frames (`--force-wreck 40:7`, ticks 50, 58, 66, and Pulse PS2's) are pixel-identical before
and after. On 2048 and Omega the Detonator EMP (`--race --mode detonator --detonator-emp-charge 12
--press flip`, 8 and 24 and 45 ticks after the launch) keeps its far wall and more lingering sparks
than before; there is no frame of either original to compare against.

A real three-Rocket blast (`--force-rocket-hit-at 290:<point>:3`, ticks 296 and 310) is
pixel-identical before and after on the PS2 disc and on Omega.

**The pool does fill under a volley that never stops.** `--race --give rocket --press square`
rearms and fires on every other tick, which no race does: on the PS2 disc about 30
`WO_ROCKET_EXPLO` instances (1,790 particles) were alive at tick 310, the stage stood at the pool's
2048 and the newest blast's fire was not emitted, a dark cloud where the picture without a pool
showed a bright fire column. That is the original's rule for a full pool, but the number is ours:
the PS2's own pool is unread. Eight-craft PS2 races (default circuit and `14_Track`, single race
and Eliminator, 10,800 ticks, autopilot) peaked at 1,062 particles and never came within 64 of
2048. A scripted comparison that floods one weapon this way will differ from one made before.

The standalone pools (weather, lens, contact sparks) draw from the title's pool each on its own,
not from the stage's, where the original has one manager. Fort Gale's rain (32), Outpost 7's snow
(64) and every contact spark seen stayed far below 256, so nothing there moved.

## Cost

**Memory.** A particle is 100 bytes. Each of a `Stage`'s 64 instances keeps the 264 slots it had
(1.7 MiB); a pooled effect grows its own in steps of 256 and gives them back when it finishes or its
instance is reclaimed. In the pile-up below the stage held at most 20,992 slots against 16,896 before
(2.0 MiB against 1.7), with 4,199 particles live, and 17,664 once only a looping effect was left. The
bound in theory is higher, 64 instances each keeping a pool's worth while still running (about 52 MB);
nothing measured comes near it.

**GPU.** Radeon RX 7800 XT, 1920x1080, Talon's Junction,
`--race --opponents --force-wreck 40:7`:

| Tick | `exhaust, sparks, clouds, ghost` GPU span, before / after | Fragments |
| --- | --- | --- |
| 4 (no blast) | 3.3 / 3.3 us | 55,848 / 55,848 |
| 50 (10 after the blast) | 44.5 / 68 us | 1.72 M / 2.81 M |
| 58 | 20.4 / 29.3 us | 0.68 M / 1.12 M |

(`--features perf-probe`, `OAG_RENDER_GPU_BENCH=200`, two runs each, spread under 1 us.) The race
pass total was 933 to 1,009 us in every run.

**CPU.** `Stage::advance` plus `extend_vertices` a tick, lowest of 25 runs on a loaded machine (before
the storage release above, which acts only on a finished instance): one collision spark unchanged
(17 us either way); a wreck and its plume 43 us to 73 us; a synthetic pile-up (two wrecks, a Detonator
bomb, a Quake, four rocket hits; 2,162 to 4,199 particles live) 263 us to 479 us. The pile-up's
**increase** of 216 us is 1.3 % of a 60 Hz tick, its total 2.9 %. Not measured: an integrated GPU,
where the extra fill costs more, and a Steam Deck.

The heavier cases (240 ticks, lowest of 10 runs, machine load about 27), `advance` plus
`extend_vertices` a tick:

| Scene | 256 slots | Pool | Peak live | Peak vertices |
| --- | --- | --- | --- | --- |
| one Detonator EMP | 47 us | 171 us | 256 to 1,363 | 1,536 to 8,178 |
| two EMPs and a Detonator bomb | 111 us | 396 us | 768 to 3,278 | 4,608 to 19,668 |
| synthetic worst: also 2 wrecks, Quake, 4 rockets and the two unloaded heavy effects | 346 us | 931 us | 3,439 to 8,143 | 20,634 to 48,858 |

One EMP costs 0.7 % of a 60 Hz tick more, the worst case 3.5 % more (5.6 % in all). The vertex peaks
stay inside `psys::MAX_VERTICES`. **The EMP's GPU fill, five times the quads, was not measured.**

Peak live particles per effect over 900 ticks and three seeds, one instance, authored caps alone:
`WO_SHIP_EXPLOSION` 696, `WO_QUAKE` 806, `WO_BOMB_EXPLO_DETONATOR` 1,270,
`WO_QUAKE_DETONATOR` 1,372, `wo_quake_detonator_trails` 3,330.

### The other titles' cost

RX 7800 XT, release `perf-probe` build, 1920x1080, `exhaust, sparks, clouds, ghost` GPU span
(`OAG_RENDER_GPU_BENCH=200`, two runs, before / after), the EMP pose above:

| Title | 8 ticks after launch | 24 ticks | 45 ticks |
| --- | --- | --- | --- |
| 2048 | 67.2 / 67.5 us | not measured | 5.8 / 28.5 us |
| Omega | 81.7 / 81.6 us | 19.5 / 34.1 us | 4.3 / 31.9 us |

CPU, `Stage::advance` plus `extend_vertices` a tick, lowest of 25 runs of 120 ticks, load about 25:

| Scene | Before | After | Peak live |
| --- | --- | --- | --- |
| Pulse PSP, 2 wrecks, a Quake, 4 missile heads, 4 rocket blasts | 78.2 us | 78.2 us | 1,052 both |
| Pulse PS2, 4 rocket blasts, 2 wrecks, a Quake | 118.9 us | 120.4 us | 1,461 to 1,481 |
| Pure, 2 Quakes, 4 missile blasts | 42.3 us | 42.4 us | 701 both |
| 2048 or Omega, one EMP | 44 us | 108 us | 256 to 1,178 |
| Omega, 2 EMPs, 2 wrecks, 4 missile blasts, 4 rocket flares | 297 us | 464 us | 3,040 to 4,766 |

The stage reads its pool room each tick off each instance's own live counter
(`System::live`, kept by every birth and death). On a Pulse stage with all 64 slots used and
nothing alive, a tick took 11.80 to 11.85 us with the pool and 11.08 to 11.75 us without it (three
rounds, lowest of 400 runs of 100 ticks, load about 25); counting by walking the slots had cost
22.3 us. Only the synthetic Omega pile-up costs more than 0.1 ms more a tick; an integrated GPU, a
phone and the Deck were not measured.

## Names

| Address | Name | Confidence |
| --- | --- | --- |
| `0x0027ff58` | `ParticleManager_Construct` | 82 |
| `0x00280290` | `ParticleManager_ConstructAlt` | 70 |
| `0x0027fac8` | `ParticleManager_AllocParticle` | 92 |
| `0x0027efe0` | `ParticleManager_FreeParticle` | 80 |
| `0x0027eea0` | `ParticleManager_FreeBlockChain` | 75 |
| `0x088f3d84` | `ParticleManager_AllocParticle` (Pulse PSP USA) | 85 |
| `0x088f2f74` | `ParticleManager_Construct` (Pulse PSP USA) | 85 |
| `0x0893b784` | `ParticleManager_AllocParticle` (Pure PSP USA) | 82 |
| `0x0893ad24` | `ParticleManager_Construct` (Pure PSP USA) | 82 |
| `0x812a6a84` | `ParticleManager_AllocParticle` (2048) | 90 |
| `0x812a60a0` | `ParticleManager_Construct` (2048) | 82 |
| `0x016d6a40` | `ParticleManager_AllocParticle` (Omega) | 80 |
