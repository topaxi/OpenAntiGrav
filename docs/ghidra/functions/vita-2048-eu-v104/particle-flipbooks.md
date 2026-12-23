# 2048's particle flipbooks

2048 (Vita, v1.04, `/2048/eboot-vita-2048-eu-v104.elf`) walks a particle's sprite atlas as HD
does ([particle-render.md](../ps3-hdfury-eu/particle-render.md), "The atlas frame"). Read
statically on 2026-12-23.

## The two updates

| address | name | what it updates | confidence |
| --- | --- | --- | --- |
| `0x812a7edc` | `Psys_UpdateEmitterParticles` | an emitter's particles, on the CPU | 80 |
| `0x812ac2b4` | `Psys_UpdateEmitterParticlesJob` | the same as a job | 75 |

`0x812a8ff0` picks between them. `0x812ab114` (`Psys_UpdateParticle` in `names.tsv`) is neither:
it reads the sprite **template** record's layout (colour table `+0x470`, render mode `+0x874`,
grid `+0x880`, flags `+0x884`), so what it lacks says nothing about emitter particles.

## The law

The setup at `0x812a7bf0` sets two globals: advance is on where the record's rate (`+0x788`)
is above 0 and the frame count is not 1, and `top = count - 0.01`. Then, each update:

1. Without record flag `0x40`: `frame += rate * dt_ticks`, `rate` the particle's baked rate
   channel (`+0xa4`), `frame` at particle `+0x90`. With it: `frame = age * (top - 0.01)`.
2. Hold: if either of record `+0xc8f` / `+0xc94` is not 0 and `frame > +0xc94`, then
   `frame = +0xc8f` (`ldrb.w` at `0x812a8416` and `0x812a841a`; the job reads copies at
   `+0x6c0` / `+0x6c1` of its context, `0x812ac742` / `0x812ac746`).
3. Wrap: if `frame >= top`, `frame -= top`. The drawn cell is the integer part.

At spawn (`Psys_InitParticle`, `0x812aa6ac`), under resource flag `0x4000000`, the cell is
random in `[+0xc8d, +0xc8e]`, or over the whole grid where both are 0; without the flag it is
`+0xc8d`.

Every step matches HD's, so ours plays it through the same code (`oag_fx::psys`,
`Title::effects.flipbooks`). Confidence 90: the CPU and job bodies agree.

## What it shows on the Rocket's wall burst

`WO_ROCKET_EXPLO_TRACK`'s `BIG_BANGS` emitter (`WO2048_smoke_8x4`, 8 x 4) spawns on cells 0 to 6
(white), runs about one cell a tick through the fireball rows and holds on 31 (grey smoke) while
its alpha channel falls to 0. A renderer that keeps a random spawn cell shows a fixed white cloud
instead. `crates/raceplay/src/tests/flipbooks_2048.rs` holds the walk.

## Not read

- The job path also writes a light word, and where the colour mode is not 2 it can lerp table
  entry 0 toward it by the entry's alpha. For mode 3 `0x812738a6` samples a scene light. Neither
  is reconciled with the CPU path (which indexes the table by age for every mode but 2), and
  neither is wired.
- The colour walk the other way for 2048 and Omega
  ([ship-destroy.md](../ps3-hdfury-eu/ship-destroy.md)) was read off the template update
  `0x812ab114`; the two emitter updates above index the table forward.

## The other titles

- HD: the same law.
- Omega: **checked, applies, not wired**. `Psys_UpdateParticles` (`0x016ddf70`,
  `eboot-ps4-omega-eu.bin`) reads the hold bytes at record `+0xc97` / `+0xc9c` (`0x016de9ac`,
  `0x016de9b2`, `0x016dee47`, `0x016dee53`). Its record is 8 bytes longer, and `oag_pob` reads
  HD's offsets, so the range and hold it would hand Omega are not these bytes.
