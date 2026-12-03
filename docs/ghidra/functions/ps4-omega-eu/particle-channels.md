# How Omega steps a particle's size over its life

2026-12-03, lane `omega-effects-sync`. Static reading of `eboot.bin`
(`/omega/eboot-ps4-omega-eu.bin`, patch-free EU base). It answers the row HD's
page left at "checked, applies, not wired"
([particle-channels.md](../ps3-hdfury-eu/particle-channels.md), "The other
titles"). **Not checked live**: shadPS4 has no guest memory readout and its
race frames are not trusted.

## Summary

| Claim | Answer | Confidence |
| --- | --- | --- |
| The bake | The same merged timeline as HD's, the same `0.01` merge, the same terminators, written at the same record offsets | 90 |
| The seed | A newborn holds the value at the first time, the rate from there, segment 0 and the second time as the segment's end | 85 |
| The update | One `age > next` test (no loop), then the held size drawn, then `rate * d` added | 88 |
| Which emitters step | A keyframed size block only; a random one is off, a constant one depends on the record's flags and `+0xc8c`/`+0xc90`, as on HD | 80 |

So Omega's law is HD's term for term, and `oag_title::Effects::stepped_size` is
set for Omega. It is one function for every emitter, whichever of
`Data\particles` and `Data\particles2048` the effect came from, unlike 2048's
own executable, which walks the keys at the age
([HD's page](../ps3-hdfury-eu/particle-channels.md), "The other titles").

## `Psys_BakeChannels` (`0x016d6f40`)

Recursive over the record's child, death-child and sibling records
(`+0x94c`, `+0x944`, `+0x948`), called from `FUN_016d7af0`.

- Gives up if any of the alpha (`+0x5b8`/`+0x5bc`), size (`+0x4d8`/`+0x4dc`),
  roll (`+0x698`/`+0x69c`) or frame-rate (`+0x778`/`+0x77c`) blocks has mode 0
  and a period above 0.
- Gathers every key time of the four blocks (mode ignored), `qsort`s them, and
  keeps a time only if it is more than `0.01` from the one kept before it.
  HD's `Psys_BakeChannels` (`0x0028e958`) does the same.
- Writes the times at `+0x9f0` with `FLT_MAX` (`0x7f7fffff`) after the last, the
  value vec4 (alpha, size, roll, frame) at the first time at `+0xc70`, and per
  segment `(v[k+1] - v[k]) * (1 / (t[k+1] - t[k]))` at `+0xa70`, with
  `(0, 0, 0, 1)` after the last.
- A keyframed block with fewer than two keys, or a time past its last key,
  reads `0`; before the first key the first segment's line extends. A constant
  block takes `hi`, a random one a draw later overwritten with `0`.
- Sets bit `0x10` of the byte at `+0x22`, which is HD's flag `0x100000`.

## `Psys_InitParticle` (`0x016da7e0`)

At the tail (`0x016db0b6`-`0x016db0e7`): particle `+0xd0` (segment) = 0,
`+0xd4` (next time) = `record + 0x9f4`, `+0xb0` (values) = `record + 0xc70`,
`+0xc0` (rates) = `record + 0xa70`. HD's seed (`0x00289b20`-`0x00289b54`) is the
same four writes at its own particle offsets (`+0xc0`, `+0xc4`, `+0xa0`,
`+0xb0`).

## `Psys_UpdateParticles` (`0x016ddf70`)

Two loops with the same body: a plain one (`0x016de6ff`-`0x016dea88`) and a
batched one reading a context copy of the record (`0x016df02a`-`0x016df3ad`;
the context is built at `0x016ded76`-`0x016dedce`, times at `+0x420`, rates at
`+0x4a0`). Per particle, with `d = dt * rate(+0x9c)` and
`age(+0x98) = min(age + d, 1.0)`:

| Step | Plain loop | Batched loop | HD (`0x0028cc10`) |
| --- | --- | --- | --- |
| `age > next` once: segment `+0xd0` + 1, next = `times[seg + 1]`, rate = `rates[seg]` | `0x016de81b`-`0x016de85c` | `0x016df1cf`-`0x016df207` | `0x0028cfc8`-`0x0028d010` |
| Size drawn: `+0x70` = held `+0xb4` * instance scale * `+0x10` | `0x016de89e`-`0x016de8bf` | `0x016df239`-`0x016df25e` | `0x0028d058`-`0x0028d07c` |
| After the draw values: `+0xb0` += rate (`+0xc0`) * `d` | `0x016dea02`-`0x016dea1a` | `0x016df380`-`0x016df396` | `0x0028d1c0`-`0x0028d1e8` |

Two sites agree on every term, as HD's PPU and SPU do. Confidence 88, not
higher: nothing was run.

**The size gate** is the global at `0x020517cf`, set per emitter by
`FUN_016dc7e0`: on, unless the size block's mode (`+0x4dc`) is non-zero, flag
`0x4000` is clear and `+0xc90 == 1.0`, in which case it is `+0xc8c != 1.0`; off
for mode 3. HD's gate reads `+0xc84` where this reads `+0xc8c`/`+0xc90`, the 8
bytes Omega's record is longer by from `+0xc84`
([pob.md](../../../formats/pob.md), "The 2048 and Omega check"). Only a
keyframed block is stepped in ours, so the constant case does not matter.

## Names applied

| Address | Name | Confidence |
| --- | --- | --- |
| `0x016d6f40` | `Psys_BakeChannels` | 90 |
| `0x016da7e0` | `Psys_InitParticle` | 75 |
| `0x016ddf70` | `Psys_UpdateParticles` | 85 |

`Psys_InitParticle` is lower because only its tail was read for this page; its
name rests on that seed and on the draws before it (rand per size, alpha, roll
and the child spawn).
