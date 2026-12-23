# 2048's particle quad builders and the near-camera law

Patch 1.04, `eboot.elf`, ARM Thumb-2, read statically in Ghidra on 2026-11-25. The question
came from HD's law ([particle-render.md](../ps3-hdfury-eu/particle-render.md)): does 2048's CPU
build cull, fade and cap its particles by view depth?

**Yes, the same law with the same constants.** Two builders carry it, both called from
`FUN_8128e580` (`0x8128eb62` calls one, `0x8128f2cc` and `0x8128f546` the other). Which render
modes each serves was not read.

| Address | Name | What differs |
| --- | --- | --- |
| `0x8128ceca` | `Particle_PushScaledQuadBatch` | The particle's size (`particle + 0x68`) is multiplied by the instance's scale (`instance + 0x64`) before the cap |
| `0x8128e100` | `Particle_PushQuadBatch` | The particle's size is taken as stored |

Per live particle, `z` the view-space z of its centre (negative in front of the eye), both read:

1. **Cull.** The quad is written only when `z <= -1.0`: a particle nearer than 1 unit draws
   nothing.
2. **Fade.** When `z > -4.0`, `fade = (z + 1.0) * -0.33333334`, else `1.0`. The particle's alpha
   byte (`particle + 0x6f`) is multiplied by it.
3. **Cap.** With `cap = *(float *)(emitter + 0xc80)`, `emitter` at `instance + 0x28`: when
   `size / z < -cap`, `size = -(z * cap)`. The half width is the emitter's `+0x4c8` times `size`.

The constants are `vmov.f32` immediates (`-1.0`, `-4.0`) and a literal `-0.33333334`, so the
earlier scan for `1/3` as a data literal found nothing.

Confidence **88**: the three rules and their order are the same instruction shapes as HD's SPU
job and Omega's CPU twin, read here in two functions. Not seen live.

## The roll and the aspect

Read 2026-12-17 in the same builder and in the particle init, `Psys_InitParticle` (`0x812aa6ac`).

- **Quad** (`0x8128e100`): with `w = size * emitter[+0x4c8]` and `h = size`, the four corners
  `(+-w, +-h)` are turned by the particle's own angle (`particle + 0x28`) and added to the view-space
  centre: `(-w, h)` goes to `(-w cos + h sin, h cos + w sin)`. A true rectangle, as Pulse draws a sprite
  template; Pulse draws an emitter's own particle as a sheared square instead.
- **Start:** `U(-pi, pi)` under emitter flag `0x4`, else 0.
- **Rate:** the `+0x698` channel (mode at `+0x69c`), drawn once at spawn for a constant or random
  channel and 0 for a keyframed one; flag `0x8` negates it on half the particles.

Confidence 85 for the quad and the start, 80 for the rate: where the update adds it to the angle was not
read, and Pulse's per-tick step is used. **The stills agree:** the LeachBeam's `WO204_Spark_Mote` sprite
holds a mote stretched eight times in width, and its emitters author an aspect of `0.125`, so only with
the aspect are they round.

Wired as `oag_title::Effects::rolled_quads`, for every billboard emitter of 2048, because one builder
serves them all. **Omega: checked, applies, not wired.** Its `Particle_PushQuadBatch`
(patch 1.07 `0x0175f540`) takes the sine and cosine of `particle + 0x30` (calls `0x0175f8b9` and
`0x0175f8d5`) and multiplies them into `(-w, -h, w, h)`, with `w` the emitter's `+0x4c8` times the size
(`0x0175f90c`). Confidence 80; its start and rate were not read. **HD: the half width is the same
([particle-render.md](../ps3-hdfury-eu/particle-render.md)), the turn was not looked for**; next to read is
the SPU job on that page. Both draw upright squares here, and turning it on would move HD's paired frames.

## The data

Every billboard emitter (render modes 1 to 4) of 2048's `.pob` files authors a positive cap in
`+0xc80`: `0.2`, `0.3`, `0.5`, `0.6`, `0.8`, `1.0` and a few others from `0.02` to `4.0`
(`crates/fx/tests/psys_2048_ground_truth.rs`, every parsed effect of the five archives).

## Sprite templates

Read 2026-12-23 on `eboot-vita-2048-eu-v104.elf`, confidence 85. A template (the list at an
emitter instance's `+0x188`, next at `+0x98`) is drawn by `0x8128cc1e`, called from the
instance's draw at `0x8128f60a`. It needs view `z <= -1.0` (no near fade), and passes the quad
builder `0x8128c958` the particle's angle (`+0x7c`), size (`+0x50`), aspect (`+0x84`), colour
(`+0x54`) and **the negated record word `+0x8c8`**. The builder does
`if size / z < -cap: size = -z * cap`: the same law as an emitter's `+0xc80`, on the template
record's own factor. The half height is the size and the half width size times aspect.

The shipped factors run from `0.2` to `2.0`: `BANG_GLOW` of `WO_ROCKET_EXPLO` `1.0`,
`glow_longer` and `Glow` of the HD-inherited copy `2.0`, the muzzle and charge flashes `2.0`,
the shield and collision sparks `0.2`. So the `2.0` HD measured on its craft blast
([rocket-craft-blast.md](../ps3-hdfury-eu/rocket-craft-blast.md), "The cap") is those two
templates' own word, and `BANG_GLOW` is not capped at `2.0`. `oag_2048` states the law as
authored caps (`NearLaw::with_authored_template_caps`); the disc test
`the_2048_craft_blast_loads_under_the_near_law` pins `BANG_GLOW` at `1.0`.

- **Omega: ported (data only, confidence 60).** Every template that both ship in
  `particles2048` holds the same word; Omega's builder was not read for it.
- **HD: checked, applies, not wired.** HD stays on the measured fixed `2.0`; whether its
  builder reads this word was not read, and HD's own archives were not censused.

## Names

| Address | Kind | Name | Confidence |
| --- | --- | --- | --- |
| `0x8128ceca` | function | `Particle_PushScaledQuadBatch` | 75 |
| `0x8128e100` | function | `Particle_PushQuadBatch` | 75 |
| `0x812aa6ac` | function | `Psys_InitParticle` | 85 |

75 for both: each is read to its last submit call and builds four-vertex particle quads from
the pool with the law above; the names follow Omega's `Particle_PushQuadBatch`
([heat-haze.md](../ps4-omega-eu/heat-haze.md)), and the pairing of the two with 2048's render
modes is unread.

## What it means here

`oag_2048::TITLE.effects.near_law` carries the law as **measured**
(`oag_fx::psys`'s `near` module runs it). Cross-title: **ported** to Omega, which ships the same
law in its own executable.
