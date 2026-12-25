# 2048's particle colour walk

2048 (Vita, v1.04, `/2048/eboot-vita-2048-eu-v104.elf`): an emitter's particles index their
256-entry colour table (`record+0xc4`) **forward** by age. The walk from the table's end belongs
to sprite templates, and no shipped template uses it; nine templates have a mode that takes no colour
from the table at all. Read on 2026-12-23, against a Vita3K frame; the templates again on 2026-12-24,
against live memory.

## The functions

| address | name | what it does | confidence |
| --- | --- | --- | --- |
| `0x812a8ff0` | `Psys_DispatchParticleUpdate` | picks the CPU update or the job path for one emitter | 75 |
| `0x812a7edc` | `Psys_UpdateEmitterParticles` | an emitter's particles, on the CPU ([particle-flipbooks.md](particle-flipbooks.md)) | 80 |
| `0x812a8556` | `Psys_FillParticleUpdateJob` | copies the record into the job's context | 75 |
| `0x812ac2b4` | `Psys_UpdateEmitterParticlesJob` | the same update as a job | 75 |
| `0x812ab114` | `Psys_UpdateTemplateParticle` | one sprite template's update | 80 |
| `0x812a9b64` | `Psys_InitInstance` | starts an instance; walks the record's template list and pushes one particle per record on instance `+0x188` | 85 |
| `0x812a648a` | `Psys_AllocTemplateParticle` | takes a slot off the template pool's free list and initialises it | 80 |
| `0x812abbf4` | `Psys_InitTemplateParticle` | a template particle's fields from its record | 80 |
| `0x8128cc1e` | `Psys_DrawTemplateParticle` | depth cull, depth mode, then the quad | 82 |
| `0x8128c958` | `Psys_PushTemplateQuad` | the size cap, the four corners, the RGBA8 vertex colour, one batch record | 82 |
| `0x812a6556` | `Psys_RegisterSpriteBatches` | registers one `g_SpriteBatcher` batch per emitter and per template of a file | 85 |

`0x812a9f0e` updates an emitter instance: it runs `0x812ab114` over the template list at
instance `+0x188` and `0x812a8ff0` for the instance's own particles.

## Emitters: forward

CPU path, colour step, `0x812a80b4`-`0x812a80e4`:

```text
idx = trunc(age * 255.999) & 0xff            0x812a80c2..0x812a80d4, age at particle +0x88
rgb = record[0xc4 + idx*4] bytes 0..2        ldr.w 0x812a80da, ubfx #0,#24
particle+0x6c = (particle+0x6c & 0xff000000) | rgb
```

The step is skipped only where `record+0xbc == 2`. Modes 0, 1 and 3 take the same forward index,
and no light is read.

## The frame that decides it

`WO_ROCKET_EXPLO`'s root (mode 3) authors this table: entry 0 white, **entries 1 to 31 black**,
32 to 40 a grey ramp, white from 41. Forward, its smoke is black in the first eighth of its life;
from the end, black in the last eighth. The original's Rocket craft hit at 0.2 s
(`data/reference/2048-weapon-pairs/rocket-hit`, Vita3K r4095) has a black smoke core. The walk
from the end drew a white ball there; the forward walk draws the black core. Confidence 90 for
forward on emitters (instruction, table and frame agree).

The same pair's error over its effect region fell from 39.1 to 36.4. The Rocket wall burst's
`BIG_BANGS` table is white in all 256 entries, so the walk's direction cannot change it.

## Which path runs, and what the job path does

`0x812a8ff0` takes the job path where the byte at `0x81524ef0` is 1 (its initial value; the only
references found are reads) and the emitter holds a job slot, taken from a pool of 256 at
`0x819643b4`. What fills that pool was not found, so **whether a race runs the job path is not
established**. `0x812a3648` returns 0, so where it does run it runs in line.

The job body's colour step, from `0x812ac374`, in the file's byte order (`b0..b3`, which the
CPU path reads as R, G, B, alpha):

```text
skip where record+0xbc == 2
idx = trunc(age * 255.999) & 0xff
L = word at context+0xafc: record mode 3 -> 0x812738a6(1.0, position), else 0xffffffff
                                                          0x812a85de..0x812a8798
(L & 0xff) == 0 -> store entry idx's b3, b2, b1           0x812ac684..0x812ac6a4
else          t = entry idx's b3 / 255
              store entry 0 lerped toward L by t, per byte 0x812ac3ac..0x812ac49c
```

Both branches store the three bytes in the reverse order to the CPU path. On the file's bytes
that would put the alpha column into red (a green Mine debris table would not come out green),
and it would blend every mode 0 table toward white. The shape is HD's light blend
([ship-destroy.md](../ps3-hdfury-eu/ship-destroy.md), "`colour_mode` 3 is a blend toward the
scene light") written for a big-endian word. **Not wired**: the frame above shows the CPU
path's result, not this one's. Confidence 75 for the arithmetic, 40 for what it does in a race.

`0x812738a6` samples a scene light at the emitter's position from the object at
`0x8151c580`, scales it by `0.95 + 0.95 * x` and packs four bytes. The two calls it makes
(`0x81020dcc`, `0x81020dd4`) are not read.

## Templates: which walk

`0x812ab114` reads a template record (colour table `+0x470`, colour mode `+0x870`). Mode 0 walks forward,
mode 2 writes no colour, any other mode walks from the end
([ship-destroy.md](../ps3-hdfury-eu/ship-destroy.md), "2048"). Counted over 2048's archives, patch
included: mode 0 on 62 template records, mode 2 on 9, no other mode; Omega: 54 and 4 in the base, 52 and
4 in the patch (`psys_2048_ground_truth.rs`, `psys_omega_ground_truth.rs`). So the walk from the end is
never used. An earlier version of this page gave every template mode 0: the reader wrote a constant 0
there and the census read that constant.

### Templates of mode 2

2048's nine: `CENTRALGLOW` of `WO_BOMB_HALO` and `_FAST`, `FLASH` of `WO_MISSILE_BOUNCE`, `RING` and
`FLASH` of `WO_MISSILE_EXPLO`, `GLOW` of `WO_PLASMA_CHARGING`, `FLASH` of `WO_PLASMA_LAUNCH`, `BANG_GLOW` of
`WO_ROCKET_EXPLO` and `_EXPLO_TRACK`, all in `particles2048`. Omega's four: the two Bomb halos and the two
Plasma ones. HD: none.

**Such a template draws in the colour its pool slot's last occupant left** (confidence 88). The update
skips the RGB write at mode 2, and neither the allocator `0x812a648a` (free list head at manager `+0x70`,
128 slots of `0xa0` bytes, last freed first used) nor the initialiser `0x812abbf4` writes the colour word,
particle `+0x54`. The record's own table is not read. Live, Vita3K r4095, 2026-12-24, one Plasma each:

| run | `FLASH`'s RGB, constant over its life | where it comes from |
| --- | --- | --- |
| 1 | `(51, 8, 229)`, and `WO_PLASMA_CHARGING`'s `GLOW` the same | the last table entry of `WO_WEAPON_ABSORB`'s `glow`, the only file on the disc with those bytes |
| 2 | `(255, 174, 0)` | another effect's |
| `+0x870` overwritten with 0 | `(219, 233, 255)` falling to `(161, 197, 255)` | `FLASH`'s own table |

**What ours does: it plays the record's own table**, a blue-white from `(212, 225, 255)` to
`(161, 197, 255)` for `FLASH`. The original's colour depends on which effects ran before in the session, so
no file and no single frame gives one. This is a choice, not a measurement, and it is why the original's
flash can be a deeper blue than ours at its edge, and its charge glow with it.

## The program on a running draw

`scene = texel^2 * min(colour * kColourScale, 1)`, alpha `texel.a * colour.a`. Confidence **95**: read
statically, then measured on Vita3K (v0.2.1, 4285-885f9168) on 2026-12-25.

- **The gain.** `SpriteBatcher_Flush` (`0x8128aa8c`) writes `kColourScale` as `2.0` where the batch's flag
  is set and `1.0` otherwise (the words at `0x814d3024` and `0x814d3020`), and vertex program #25
  multiplies the vertex RGB by it, not the alpha. `0x812a6556` sets the flag where an emitter's
  `+0xbc == 3` (`0x812a6574`..`0x812a657c`, stored at `0x812a65ac`); a template's batch never has it
  (`0x812a65dc`).
- **The clamp.** The product leaves the vertex program as `COLOR0`, which the Vita's hardware clamps to
  `0..1` before it is interpolated.
- **The texel alone is squared.** `psys_normal_fp` (`0x8152ab74`, program #54):

  ```text
  1  mul.f16 pa0.xyzw, pa2.xyzw, pa0.xyzw     texel * colour
  2  mul.f16 pa0.xyzw, pa2.xyz1, pa0.xyzw     times the texel's rgb again, alpha untouched
  ```

- `Particle_PushQuadBatch` (`0x8128e100`) packs the particle's `+0x6c` bytes into the vertex colour R, G, B
  as they are (only alpha takes the near fade).

**Live.** The sprite material of `g_SpriteBatcher` binds #25 and #54. On a frozen frame of a Rocket's hit
(Photo Mode), `0x814d3024` moved from `2.0` to `1.0` dims the fire, `0` blacks it, and back at `2.0` no
pixel differs. Then one particle's colour byte and the gain were poked together. Green on the display, and
the two candidate laws through the composite ([exposure.md](exposure.md), `sqrt(c * L / (1 + L))`), each
scaled to the last column:

| `min(colour * gain, 1)` | 0.125 | 0.251 | 0.376 | 0.502 | 0.627 | 0.753 | 1.0 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| live | 0.098 | 0.186 | 0.267 | 0.345 | 0.420 | 0.492 | 0.631 |
| scene linear in it | 0.103 | 0.196 | 0.282 | 0.361 | 0.435 | 0.505 | 0.631 |
| scene linear in its square | 0.013 | 0.053 | 0.115 | 0.197 | 0.293 | 0.400 | 0.631 |

The free fit is the power `1.06`. Byte `0x80` at gain 2 and at gain 3, and byte `0xff` at gain 1 and at
gain 2, all give `0.631`: nothing above `1` shows. The composite takes a root of a product that is itself
quadratic in a dark scene, so a display value that looks linear in the colour is a scene linear in it.

**A capture taken on Vita3K 4095 is too bright here.** Vita3K clamps `COLOR0` and `COLOR1` since its
change #4306 (`c5f7c750`, 2026-10-23, for a game whose colours reach `255.0`). The stored weapon pairs are
from 4095, which passed `2.0` through, so their white mode 3 emitters are drawn at twice the light. The same
moment on both: the grey smoke of a Rocket's hit at 0.77 s has a median of 57 on 4095 and of 38 to 41 on four
shots on 4285.

**Wired** as `Effects::particle_program`: ours' shader squares its `texel * colour` product, so each table
entry is held as the root of `min(entry * gain, 1)`, templates with gain `1`. It moves every 2048 effect. The
Mine's halo, mode 0 throughout, is a check on the colour's power that no gain touches: green over red over its
ring goes from 0.45 to 0.54, the original's 0.54. Six mode 3 emitters are loaded by a race: the roots of
`WO_ROCKET_EXPLO` and `WO_SHIP_EXPLOSION`, `BIG_BANGS` of `WO_ROCKET_EXPLO_TRACK`, `launch_smoke` of
`WO_ROCKET_FLARE`, `smoke` of `WO_DAMAGE_MODERATE` and `WO_ROCKET_SMOKE` of
`WO_SHIP_DEATH_DAMAGE_PLUME`.

**Open: the olive smoke.** `WO_ROCKET_EXPLO`'s `BANG_GLOW` is a mode 2 template 60 units wide, so in the
original it keeps the colour its pool slot last held (violet in the session above, which is why the road
turns purple). Ours plays the file's own yellow over the black smoke. The next read is the order in which
`Psys_AllocTemplateParticle` (`0x812a648a`) hands slots back out.

## Census

Colour modes over 2048's emitters: 0 (367), 2 (127), 3 (31); no mode 1. The mode 3 tables that
are not one colour are the roots of `WO_ROCKET_EXPLO`, `WO_SHIP_EXPLOSION` and
`WO_SHIP_EXPLOSION_PLAYER`, `WO_MINE_EXPLO`'s (near constant) and the `trail` of
`WO_NITRO_SHIP_DEATH_NEW3`. Modes 0 walked forward before this reading too.

## The other titles

- Omega: **ported**. `0x016dfae0` (and `0x016db410`) calls the template update `0x016e06b0` over
  the list at `+0x230` and `Psys_UpdateParticles` (`0x016ddf70`), the plain forward walk, for the
  emitter's own particles. There is no separate emitter update for `Data\particles2048`.
  Confidence 75: static, and no Omega frame was matched.
- Omega, the fragment program: **checked, differs**. `psys_normal_fp` is the plain product there
  ([heat-haze.md](../ps4-omega-eu/heat-haze.md)).
- Omega, the gain: **checked, applies, not wired**. Omega's vertex program also multiplies by
  `kColourScale`, and it sets the flag the same way; its CPU value is read only as far as
  [heat-haze.md](../ps4-omega-eu/heat-haze.md) says.
- HD: unchanged; its mode 3 blends toward the scene light.
