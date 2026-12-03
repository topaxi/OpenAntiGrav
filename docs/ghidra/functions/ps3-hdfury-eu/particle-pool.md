# The particle pool: how many particles, and what happens when it is full

2026-12-03, lane `hd-particle-pool`. The question: ours held `oag_fx::psys::MAX_PARTICLES` (256)
particles per effect instance and replaced the one nearest death, which removed the wreck's two big
streaks by tick 10 and the Detonator bomb's `streaks_fat` altogether
([pob.md](../../../formats/pob.md), "The wreck against the original";
[particle-fill.md](../../../rendering/particle-fill.md)). What is HD's own limit?

Static read in Ghidra, five executables. No live run.

## Summary

| Claim | Answer | Confidence |
| --- | --- | --- |
| A limit per effect, or per emitter, besides the authored live cap | **None.** | 85 |
| The limit | One pool of particle **blocks** shared by every instance of every effect, 32 particles a block | 92 |
| HD's size | **256 blocks, 8192 particles** | 92 |
| A full pool | **The new particle is not emitted.** The emitter returns at once, dropping the rest of its burst; nothing live is replaced | 90 |
| The same in Pulse PSP, Pure, 2048 and Omega | Yes, same allocator; only the block count differs (table below) | 85 |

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
particle stride differ.

| Title | Allocator | Constructor | Blocks | Particles | Outcome |
| --- | --- | --- | --- | --- | --- |
| Pulse PSP (USA) | `0x088f3d84` | `0x088f2f74` (`+0x74 = 0x40`, `0x50800` bytes) | 64 | 2048 | **checked, applies, not wired** |
| Pure PSP (USA) | `0x0893b784` | `0x0893ad24` (`+0x78 = 0x80`, `0xa1000` bytes) | 128 | 4096 | **checked, applies, not wired** |
| 2048 v1.04 | `0x812a6a84` (same `PARTICLE BLOCK` strings) | `0x812a60a0` (`+0x7c = 0x100`, `0x188000` bytes) | 256 | 8192 | **checked, applies, not wired** |
| Omega 1.00 | `0x016d6a40` | `0x016d3bf0` (`+0xdc = 0x100`, `0x1c8000` bytes; named `ParticleRenderer_Construct` in [heat-haze.md](../ps4-omega-eu/heat-haze.md), which also builds the manager) | 256 | 8192 | **checked, applies, not wired** |

Pulse's `ParticleSystem_EmitPoint` (`0x088fba30`) and 2048's emit loop at `0x812a4be6` return on null
as HD's do; Pure's and Omega's emit callers were not read (the allocators themselves never replace a
live particle). Pulse PS2 was not read. Pulse EU and Pure EU were not read.

## What ours does with it

`oag_title::Effects::particle_pool` (HD only: `256 * 32`) reaches `oag_fx::psys::Effect::pool`
at load. A pooled effect grows its own particle storage on demand, `psys::Stage` shares the budget
between its instances, and a particle with no room is not emitted. Every other title keeps 256 slots
an instance and replaces the one nearest death.

Not modelled, and where ours differs from the original:

- **Blocks.** HD gives a block of 32 to one emitter instance, so a half-empty block holds slots
  others cannot take: its effective capacity is below 8192. Ours counts particles.
- **One pool per `Stage`.** A race holds more than one (`stage`, the scenery's); each has its own
  budget.
- **Draw order.** HD walks each instance's chain from the newest block; ours draws in slot order.
- **The authored cap** is counted across every live instance of an emitter, stricter than the
  original's per-instance count (`System::live_for`).
- **Child emitter states** stay capped at `MAX_EMITTER_STATES` (64) per instance, against 1024
  handles over the whole manager. With 200 debris each starting a trail child, the Detonator bomb
  reaches it.

## Cost

Particle storage is 100 bytes a particle, allocated on growth and reused: a full 8192 is about
0.8 MiB against 1.7 MiB of fixed arrays before. Measured on a Radeon RX 7800 XT at 1920x1080,
Talon's Junction, `--race --opponents --force-wreck 40:7`:

| Tick | `exhaust, sparks, clouds, ghost` GPU span, before / after | Fragments |
| --- | --- | --- |
| 4 (no blast) | 3.3 / 3.3 us | 55,848 / 55,848 |
| 50 (10 after the blast) | 44.5 / 68 us | 1.72 M / 2.81 M |
| 58 | 20.4 / 29.3 us | 0.68 M / 1.12 M |

(`--features perf-probe`, `OAG_RENDER_GPU_BENCH=200`, two runs each, spread under 1 us.) The CPU
side, `Stage::advance` plus `extend_vertices` per tick, lowest of 25 runs on a loaded machine: one
collision spark unchanged (17 us), one wreck and its plume 43 to 73 us, a synthetic pile-up (two
wrecks, a Detonator bomb, a Quake, four rocket hits; 2,162 to 4,199 particles) 263 to 479 us, 1.3 %
of a 60 Hz tick. Not measured: an integrated GPU, where the extra fill costs more, and a Steam Deck.

Peak live particles per effect over 900 ticks and three seeds, one instance, authored caps alone:
`WO_SHIP_EXPLOSION` 696, `WO_QUAKE` 806, `WO_BOMB_EXPLO_DETONATOR` 1,270,
`WO_QUAKE_DETONATOR` 1,372, `wo_quake_detonator_trails` 3,330.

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
