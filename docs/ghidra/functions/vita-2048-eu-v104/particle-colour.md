# 2048's particle colour walk

2048 (Vita, v1.04, `/2048/eboot-vita-2048-eu-v104.elf`): an emitter's particles index their
256-entry colour table (`record+0xc4`) **forward** by age. The walk from the table's end belongs
to sprite templates, and no shipped template uses it. Read on 2026-12-23, against a Vita3K frame.

## The functions

| address | name | what it does | confidence |
| --- | --- | --- | --- |
| `0x812a8ff0` | `Psys_DispatchParticleUpdate` | picks the CPU update or the job path for one emitter | 75 |
| `0x812a7edc` | `Psys_UpdateEmitterParticles` | an emitter's particles, on the CPU ([particle-flipbooks.md](particle-flipbooks.md)) | 80 |
| `0x812a8556` | `Psys_FillParticleUpdateJob` | copies the record into the job's context | 75 |
| `0x812ac2b4` | `Psys_UpdateEmitterParticlesJob` | the same update as a job | 75 |
| `0x812ab114` | `Psys_UpdateTemplateParticle` | one sprite template's update | 80 |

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
`BIG_BANGS` table is white in all 256 entries, so the walk's direction cannot change it: its
late smoke being darker than the original's is not a colour-order fault.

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

## Templates: from the end, and unused

`0x812ab114` reads a template record (colour table `+0x470`, colour mode `+0x870`) and walks from the
end where the mode is neither 0 nor 2 ([ship-destroy.md](../ps3-hdfury-eu/ship-destroy.md),
"2048"). All 36 template records in 2048's archives have mode 0, and so do all of Omega's
(`psys_2048_ground_truth.rs`, `psys_omega_ground_truth.rs` hold the census), so ours plays one
forward walk. A template of another mode would need the second one.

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
- HD: unchanged; its mode 3 blends toward the scene light.
