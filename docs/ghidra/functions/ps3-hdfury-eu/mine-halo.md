# Wipeout HD / Fury: the laid Mine - its halo, its light, its spin, its lay point

**Binary:** `EBOOT.elf` (`/hdfury/EBOOT-ps3-hdfury-eu.elf`), PowerPC, big endian, TOC `0x008ad4d8`.
2026-12-23, lane `hd-mine-glow`. Read by disassembly (the decompiler stops at the AltiVec blocks) and
checked against live memory on RPCS3 0.0.38: Racebox Single Race, Talon's Junction, Venom, one press on
a fresh grid, five mines, eight paused frames. Drawn by `oag_raceplay::mine_halo`.

The Detonator's mine is another class ([detonator-mine.md](detonator-mine.md)) and wears no halo.

## Names

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x00140b80` | `Mine_Construct` | 88 | Source string `Mine.cpp`; vtable `0x008644d8`; built by `MineManager_Construct` (`0x0011b8e8`), `0x100` bytes. Loads `HD_Mine` to `+0xcc` and `HD_Mine_halo` to `+0xd0` (record flag `0x400`), and binds the halo material's `Speed` (`~crc32`, `0x31182e0d`) by pointer to `+0xf0` |
| `0x00140078` | `Mine_Update` | 90 | Vtable `+0x38`. The clock and the light below |
| `0x0013fe48` | `Mine_PoseModels` | 92 | `(mine, last_second)`. Both matrices below, equal to live memory |
| `0x001402e8` | `Mine_PlaceAt` | 85 | Vtable `+0x44`. Copies the lay matrix to `+0x50`, normalises its rows, adds the life step |
| `0x0011a6b8` | `MineManager_DropNext` | 85 | Counts slot `+0x1f0` (the 0.1 s interval) and `+0x1ec` (mines left, seen falling live), lays the next mine by the matrix at slot `+4` with the manager's live count (`+0x398`) as the life argument |
| `0x0012e068` | `BombManager_Drop` | 80 | Empties the held slot (`+0x204 = -1`) and lays a bomb by the same matrix at slot `+4` |

`BaseMine_Update` ([detonator-mine.md](detonator-mine.md)) runs first: age `+0xc0 += dt`, life
`+0xa8 -= dt`.

## The law

While the mine is not triggered (bit `0x80` of `+0x40` clear), with `left` its life and `age` its age:

```text
left >= 1:  Speed = 1.5 age,   scale = 3 fmod(Speed, 1) + 0.7
left <  1:  Speed = 10 age,    scale = 3 * 0.35 + 0.7 = 1.75
halo = the matrix it was laid with, rows normalised and scaled, at the mine's position
body = Rot(up, -4 left), at the mine's position, scale 1
```

- The shell swells from 0.7 to 3.7 and snaps back every two thirds of a second. In the last second it
  holds one size and its ramp runs ten times a second.
- `up` (`+0xe0`) is the up row of the laid matrix. The heading is not in the body's matrix, and on
  a bank the body's own up circles the craft's: Omega's update writes the same bare axis and angle matrix.
- Nothing turns to the camera, and no particle effect rides it. `WO_MINE_EXPLO` plays at the end only.
- The constants are one table at `0x008c1a5c`: `0.35, 1.0, 3.0, 0.7, 10.0, 1.5, 10.0, 1.0, 0.6`.

**Live** (40 mine samples, 5 mines by 8 frames): `Speed` at `+0xf0` equals `1.5 age` to four places;
the halo node's row length equals `3 fmod(Speed, 1) + 0.7`, and the body node equals `Rot(up, -4 left)`
to `0.001`, either for the age read or for the age one tick before, one or the other for a whole frame
(the pause falls between the age pass and the pose pass). Confidence **95** for the running law. The last second
is static on HD, and Omega's own update (below) holds the same branch with `1.75` folded: **85**.

## The program

`hd_mine_halo.rcsmaterial`, block `@0x19c0` (vertex `@0x1860`), is `hd_bomb_halo`'s program with `10`
where that one has `50`:

```text
ramp = tex(u, v + Speed)          4x16, pulse_mineflash_glow, colour decoded on fetch
rim  = sat(1 - N.V)
a    = 10 ramp.a * rim^(10 - 10 ramp.a) * ramp.a * 0.1
out  = (ramp.rgb, a)              SrcAlpha / One, no depth write
```

The mesh's `v` is `-0.033` at every vertex, so the whole shell reads one row of the ramp at a time:
near `Speed` 0 the row is white with `a` near 1 and the shell is filled, and from there it greens and
thins to a rim. The material authors `Speed` 0.

**The colour decode is measured.** In a dumped live frame, the two draws matched to this program carry
address word `0x60710101` on unit 0, gamma nibble 7. The same goes for the Bomb's halo, which shares the
branch and drew its ramp raw before. Confidence **85** (one frame, matched by program bytes, which do
not tell the two halos apart).

It earns `slots::MINE_HALO` (`BOMB_HALO | RIM_GLOW`); `Speed` arrives as the draw's `model_clock`.

## The light

`Mine_Update` submits one point light a tick for every mine, triggered or not (`0x001401f8`): range
`10`, exponent `1`, colour `(2.0, 2.0, 0.4)`, at the mine's position. The colour is written by a static
constructor (`0x0013fde8`) to `0x009944c0` and read there live. An offset along the mine's up is
multiplied by `0x009944d0`, which has no writer and reads `0.0` live. Confidence **90**. Drawn by
`weapon_light::mine_record`.

## The life

`Mine_PlaceAt` adds `0.6` (table entry 8) times its count argument to `timetodie`, and
`MineManager_DropNext` passes the number of mines live on the track. Live, age plus life of one volley:
`7.0, 7.6, 8.2, 8.8, 9.4`, and on a run left laying, each mine up to the 25th `0.6` longer still. So a volley does not
expire at once. Confidence **95**. Wired as `Looks::laid_mines_outlive_the_last`.

## The lay point

Both drop handlers place the charge by the matrix slot `+4` points at. Live, after a real press, that is
slot `+0xa0` for state 8 (Mine) and state 9 (Bomb) alike: `4.85` to `4.91` behind the body along its
forward, `0.1` or less across (one press each, five reads). The laid mines' own positions are `4.86` to
`4.91` behind the craft that laid them. That is Pulse's and Pure's rear anchor, `4.875`
([mine.md](../psp-pulse-usa/mine.md#a-real-press-lays-at-the-rear-anchor)). Confidence **92** (mine),
**88** (bomb); one hull. Wired as `Looks::laid_from_rear`.

**It decides whether the layer trips its own mines.** At `4.9` the resting craft stood by its five mines
for 3.1 s unharmed. Laid at the body, where this engine put them before, they go off under it half a
second later. The Bomb's wider `trigger_radius` (6) still reaches its layer, as the original's does.

## The pair

Ours at the original's pose and camera, shot at the first mine's age. The paused picture is three ticks
behind memory (`HUD_LAG_TICKS`), which the eight frames show by themselves: the shell fills white
only where `Speed` less `0.075` is just past a whole number.

Mean difference per channel in the 900 x 600 box round the mines, 1920 x 1080:

| Build | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | mean |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| before | 79.4 | 52.2 | 56.0 | 64.1 | 70.4 | 34.2 | 49.5 | 49.4 | 56.9 |
| all of this page but the halo | 46.7 | 24.9 | 27.3 | 39.6 | 48.3 | 21.2 | 38.0 | 42.5 | 36.0 |
| with the halo | 29.4 | 25.8 | 28.2 | 34.2 | 31.1 | 21.9 | 33.6 | 35.1 | 29.9 |

Before, the mines had blown up. The halo alone lowers five frames by 4 to 17 and raises three (1, 2 and
5) by 0.7 to 0.9; in 1 and 5 the shells are thin outlines. The likely cause is outlines that do not lie on
the original's (the drop times differ by up to 0.03 s): not isolated.

**What still differs:** the white beam up from the mine's spike is longer in ours and does not fade
towards its tip, and the spikes are brighter at their roots. That is `HD_Mine`'s own body, whose
program this page did not read. The craft behind the mines is another livery.

## 2048 and Omega

- **2048: checked, applies, not wired.** `Mine_Update` (`0x811f329a`) and its pose (`0x811f30d6`) are the
  same code on the same table (`0x81520088`: `0.6, 3.0, 1.0, 0.7, 0.35, 10.0, 1.5, 1.0`), and the
  constructor (`0x811f2e2c`) builds the halo in an HD-lineage mode only. 2048's own events play
  `WO_MINE_HALO` and `WO_MINE_HALO_FAST` instead
  ([bomb-and-hit-effects.md](../vita-2048-eu-v104/bomb-and-hit-effects.md)). No light is submitted in its update.
- **Omega: checked, applies, not wired.** `FUN_013797a0` builds the halo below mode `0x17` and binds the same
  `Speed` hash; its update `FUN_01377500` carries the law with the last second's scale folded to `1.75`,
  and submits no light. The model and material ship; the recompiled pixel program is unread.
- The rear lay point and the life step are unread on both.
