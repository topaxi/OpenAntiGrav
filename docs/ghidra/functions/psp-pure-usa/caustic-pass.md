# Pure's caustic pass: Pulse's, call for call, with the frames inside the circuit's `.vex`

**Binary:** `psp-pure-usa` `BOOT.BIN`, image base `0x08804000`, Ghidra `/pure/BOOT-psp-pure-usa.BIN`.
Read 2026-11-18 (lane `pure-caustics`): decompiles and a byte search for Pulse's constants, plus a
census of the EU disc's `.vex` files and a headless frame of ours. No PPSSPP run. Twin of
[Pulse's page](../psp-pulse-usa/caustic-pass.md), which gives the law step by step; the cross-title
picture is on [water.md](../../../rendering/water.md).

## Answer

Pure runs Pulse's caustic pass unchanged, on one circuit. **Vineta K's `track.vex` flags 352 of its
1,335 batches** (header byte 3 bit `0x04`, read with Pure's own mesh class `0x11e`); no other Pure
`.vex` flags any (Blue Ridge, Modesto Heights and the weapon and billboard files: 0). Reproduce:
`OAG_SWEEP=1 cargo nextest run -p oag-vex --run-ignored all --no-capture -E
'test(/water_caustic_sweep::/)'`, and `only_vineta_k_carries_the_caustic_bit_on_pure`
(`crates/vex/tests/caustic_pass_ground_truth.rs`). The sweep once read `0/0` on Pure because it walked
version 6's mesh class (`0x125`); it now picks the class by the file's version.

## Functions and data

| Address | Name | Pulse twin | Confidence | Evidence |
| --- | --- | --- | ---: | --- |
| `0x0886e460` | `Mesh_BeginCausticPass` | `0x0890dc64` | 80 | the same call sequence: `Gu_TexProjMapMode(0)`, `Gu_TexMapMode(1,0,0)`, `Gu_TexWrap(0,0)`, `Gu_Enable(10)`, `Gu_Disable(0xb..0xe)`, white colour, `Gu_AlphaFunc(1,0,0xff)`, `Gu_Disable(0)` |
| `0x0886e5d0` | `Mesh_SetCausticNodeState` | `0x0890ddd8` | 80 | `byte[mesh+0x0e]` times the three tint floats into `Gu_Ambient`; `Gfx_BuildBatchStateList(.., 0x202, 0, ..)`; pixel mask `0xff000000`; fog by `byte[mesh+0x0c] & 8`; the rotation literal `0x3fc90fdb`; texture matrix slot 3 |
| `0x0886e91c` | `Mesh_EndCausticPass` | `0x0890e0dc` | 80 | `Gu_TexMapMode(0,0,0)`, `Gu_DepthFunc(6)` |
| `0x0886e884` | `Mesh_SetCausticBatchState` | the loop body in `FUN_089307b4` | 75 | `sceGuDepthMask` and depth function by `pass_mask & 2` (mask 1, that is no write, and `GREATER` for a blended batch; else `EQUAL`) |
| `0x0886dfd4` | `Mesh_DrawCausticNode` | the group-`8` loop in `FUN_089307b4` | 78 | begin, per-node state, then every batch whose byte 3 `& 4` (or whose mesh `+0x124 != 0`), end |
| `0x0886d414` | `Texture_LoadEffectSurfaces` | `Texture_LoadEffectSurfaces` | 78 | sixteen `FUN_0886595c(.., 0x2453f0 + 0x20 * n)` lookups of the names at `0x08a493f0` ... `0x08a495d0`, `Data\Tex\caustics\save.01.tga` to `save.31.tga` (the odd numbers), the Pulse table's twin |
| `0x08a8f500` | `g_caustic_tint` | `0x08abf494` | 75 | bytes `cdcc4c3e cdcc4c3f 0000803f`: `0.2, 0.8, 1.0` |
| `0x08a8f50c` | `g_caustic_uv_scale` | `0x08abf4a0` | 80 | `0x3c656042` = `0.014`, read once, by `0x0886e5d0` (`0x0886e76c`); the only occurrence of the word in the binary |

Callers: `0x0886dfd4` from `0x0886f9ec` and `0x08870634`; `0x0886e5d0` from `0x0886dfd4` and
`0x0888473c`. The tint's channel order is Pulse's (`0.2` red, `1.0` green, `0.8` blue in the packed
word, read from the decompile). Not located: the `(int)(track_time * 30) & 0xf` frame binder (the 30
and the mask are Pulse's; the same sixteen frames and the same loader shape make it the same call).

## Where the frames are

Not in `Data.wad`: neither `Data\Tex\caustics\save.01.tga` (`0x94c3bc56`), the `.mip` name nor the
`.pct` name has an entry on the Pure EU disc. Vineta K's `.vex` embeds them as textures named
`Z:\data\Tex\caustics\save.NN.tga`, the odd `01` to `31`, and the loader's lookup by name finds
them there. Ours reads the sixteen from the circuit's own embedded textures
(`oag_raceplay::load::caustic`), by the name's last component.

## The pass's colour: tint times vertex colour

Read 2026-12-26 off a GE list of one frame (PPSSPP v1.20.4, software renderer, `UCUS-98612`, Time Trial,
Vineta K at 33 % of the lap, `scripts/psp-ge-dump.py`): 150 `PRIM`s in texture-matrix mapping, the pass.

| Register | Value at the pass's `PRIM`s | Meaning |
| --- | --- | --- |
| `LIGHTINGENABLE`, `LIGHTENABLE0..3` | 1, all 0 | lit, with no light |
| `MATERIALUPDATE` (`0x53`) | `7`, in the list's initial state, never rewritten in the frame | the vertex colour is the material's ambient, diffuse and specular |
| `AMBIENTCOLOR` (`0x5c`) | per node, `int(tint * byte)`, e.g. `(51, 255, 204)`, `(10, 51, 40)` | the tint |
| `MATERIALAMBIENT` (`0x55`) | white | overridden by the vertex colour |
| vertex type | 8888 colour on all 150 | |

So each fragment is the frame's texel times `tint * vertex colour`, alpha included, added by
`SRC_ALPHA` (`BLENDMODE 0xa2`, `FIXB` white) into the 8-bit target. The vertex colours are the batches'
baked light: the three batches of byte 51 over the dome at that place average `(44, 57, 161)` and
`(25, 32, 91)`, where the pass therefore adds about nothing. Confidence **90** (registers and vertex
bytes read; one frame).

## The texture level

The frame's bind emits `TEXLEVEL 0x2a0002` (slope mode, bias `42/16 = 2.625` levels), `TEXLODSLOPE`
`1/256`, `TEXMODE` max level 3, on all 150 `PRIM`s; an earlier capture at 33 % and 67 % read the same.
Confidence **90** on the register. **Unread:** where the value comes from. The frames' header float
at `+0x18`, from which [texture-level.md](texture-level.md) derives a circuit texture's bias, is 0 on
all sixteen, which by that law would give bias 0.

## Blended batches

The flagged batches in the blended list are redrawn too, with `GREATER` and no depth write, each set
right after the glass batches it lies on (seen in the same list). Vineta K flags 70 such batches.
Confidence **85**.

## What ours does

`oag_pure::effects::LOOKS.track_caustic` is on for the PSP, `Origin::Measured`, and Pure's
`water.original_differs` is `true`: `graphics.water = off` draws Vineta K's seabed plain,
`original` draws the moving ripple web. Of the 352 flagged batches 349 are drawn, 70 of them blended
and recorded after the circuit's blended list; 3 under an animated node are left out. The colour is
`tint * byte * vertex colour` (white where a batch authors none) and the frames take the register's
level bias (`oag_raceplay::load::caustic`). Tests: `oag_mesh::mesh::caustic_pass` and
`vineta_ks_seabed_caustics_and_open_sea_draw_and_follow_the_clock`
(`crates/game/tests/caustic_pass_ground_truth.rs`).

Not as the original: the depth tests are `LessEqual` for both lists (the original's `EQUAL` and
`GREATER`), and the blended redraws follow the whole blended list, not each glass set.

## Confidence

- **85** that Pure's pass is Pulse's law: four functions with the same call sequence and the same
  constants, one flagged circuit, the frame table the same sixteen names.
- **90** on the picture: the colour, level and blended batches are read off GE lists, and ours
  at the original's camera is within 2.1 and 4.9 mean grey levels of it at 33 % and 67 %
  ([water.md](../../../rendering/water.md), "Against the original's frames").
- **The pass's fog is the node's own**: `Mesh_SetCausticNodeState` takes the second fog in black
  where `byte[mesh+0x0c] & 8`, else turns fog off. Ours fades the pass of the other meshes to
  black with the circuit's fog instead (open).

## 2048 and Omega

Not applicable: Pure's pass is the PSP engine's, and 2048 and Omega share HD's lineage, which has no
caustic pass (`data/tex/caustics/` ships on HD with no consumer found,
[water.md](../../../rendering/water.md)). Checked, differs.
