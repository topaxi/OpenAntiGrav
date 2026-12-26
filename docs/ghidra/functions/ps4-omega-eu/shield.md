# Omega's Shield pickup: HD's law, a mode-gated colour rate, and the `ShieldColour` value decoded

**Binary:** `ps4-omega-eu` base `eboot.bin` (Ghidra `/omega/eboot-ps4-omega-eu.bin`, x86-64, 8-byte
pointers, image base `0x01000000`). Read 2026-11-03, lane `omega-2048-shield-read`: Ghidra decompile,
**static reading, no live capture** (Omega has no memory readout), so every claim here is capped at
**85** (HD's own page, [`shield.md`](../ps3-hdfury-eu/shield.md), is capped at 88 with a live leg).
The 1.07 patch `eboot.bin` was not searched for these functions.

**Verdict.** Omega's `Shield.cpp` is HD's `Shield.cpp` constant for constant, with one law difference
HD does not have: the colour-lerp rate depends on the game mode. The per-team `ShieldColour` is the
material parameter of the shell's `shipshield.rcsmodel`, **four little-endian `f32`**, and every team's
value is read below. Omega's palette is **not** HD's: the inheritance currently wired
(`ShieldPalette::Hd` for the colour set, HD's per-team table) is wrong for the colours that differ
(table below).

| Address (base) | Name | Confidence |
| --- | --- | --- |
| `0x0136f5f0` | `ShipShield_Construct` | 82 |
| `0x0136fda0` | `ShipShield_BindColourParam` | 85 |
| `0x0136fed0` | `ShipShield_Activate` | 85 |
| `0x0136e880` | `ShipShield_Update` | 85 |
| `0x0136ef30` | `ShipShield_DrawCockpit` | 65 |
| `0x01a15700` | `g_shipshield_activation_colour` (data) | 85 |
| `0x01a15710` | `g_shipshield_hit_colour` (data) | 85 |

`FUN_0136f3f0` writes the two colour blocks above, but in the same function body also a run of
unrelated 32-bit constants (the tail of a CRC table); it is left as `FUN_` rather than named for half
of what it does.

## How the class was found

`search_strings "Shield"` finds `C:\WOPS4\Wipeout\Code\Backend\Weapons\Shield.cpp` at `0x01816852`,
`%s\%sshield.vex` at `0x01816883` and `vr_shield_cockpit.vex` at `0x01816aa7`; all three are
referenced only from `FUN_0136f5f0`, the same way HD's page found its constructor. The `ShieldColour`
string itself is **not** in Omega's executable: the constructor and the bind hash it at build time
(the inlined CRC loop writes `-0x550acee7` = `0xaaf53119` = `~crc32("ShieldColour")`, the value HD's
page and `oag_fx::absorb_shell::SHIELD_COLOUR` carry).

## `ShipShield_Construct` (`0x0136f5f0`, 82)

Same skeleton as HD's `ShipShield_Construct` (`0x00126418`): tag `Shield.cpp` at object `+0x58`,
craft at `+0xb0`, then two model loads.

- **Cockpit sphere.** `snprintf("Data/Weapons/%s" or "Data/Weapons2048/%s", "vr_shield_cockpit.vex")`;
  `Data/Weapons/...` when `DAT_01f999e4 < 0x17` (the mode id, [`weapons.md`](weapons.md)), otherwise
  `Data/Weapons2048/...`. Stored at `+0xc0`. HD has one fixed path, so this is new.
- **Shell.** `snprintf("%s\\%sshield.vex", *(*(craft+0x6910)+0x220), team_model)` where `team_model`
  is the `FE_TeamModel` config value or the literal `"ship"` (read at `0x0183bbe8`: `ship`). Stored at
  `+0xc8`.
- Each model is bound with `FUN_0136fda0` (below).
- **Target alpha is a maximum.** After both binds: `if (shell_alpha < cockpit_alpha) target.a =
  cockpit_alpha` (`+0xdc`), where a model that failed to load counts as `1.0`. Each bind overwrites all
  of `+0xd0..+0xdc`, so the target RGB is the **shell's** (it loads last) and the alpha is the larger of
  the two. Consequences for the values below: in HD-content modes (`< 0x17`) the cockpit
  `Data/Weapons/vr_shield_cockpit` carries alpha `1`, so every HD-content shield targets alpha `1`
  even for Zone, whose own shell authors alpha `0`; in 2048-content modes both models author alpha
  `0`, so the target alpha is `0`.
  **HD's page does not record this compare** (it says only that the shell's value is the one left in
  `object+0x104`); the same compare is in Vita's constructor (see the 2048 page), so HD very likely has
  it too. Open on HD, not re-derived here.
- Defaults before any bind: `+0xd0..+0xdc` = `(1,1,1,1)` (`_DAT_017ecbd0`), `+0x80..+0x8c` =
  `(1,1,1,1)` (`_DAT_018078a0`). A shell with no `ShieldColour` therefore flies with white
  (`Detonator`'s `shipshield` and `VR_FURY_n1`'s carry none).

## `ShipShield_BindColourParam` (`0x0136fda0`, 85)

HD's `0x00125690`, inlined differently. For model slot `m` it walks the model's meshes
(`mesh+0x48` entry count, `mesh+0x50` entries), each entry `0x28` bytes: `+0x00` u32 hash, `+0x04` u16
kind (`1` = a uniform), `+0x10` pointer to the value. The first entry with hash `0xaaf53119` and kind
`1`:

1. copies **16 bytes** (four `f32`) from the value pointer to the shield's `+0xd0..+0xdf` (the target);
2. in a second walk, replaces the entry's value pointer with `shield+0x80` (the live colour), setting
   bit `0` of the byte at `entry+7` when `entry+0x1d & 0x20`.

So the live colour is bound as the shader's `ShieldColour` instance parameter on both models, exactly
as on HD. **The encoding on Omega is plain `f32`.**

## `ShipShield_Activate` (`0x0136fed0`, 85)

Takes the shield only (no colour argument, as HD's corrected page says). In order:

- both models get a per-submesh tint (`submesh+0xc4`) of the activation colour times 255, packed
  `R | G<<8 | B<<16 | A<<24` (HD's `FUN_002c32c8` equivalent);
- `+0x90..+0x9c` (the lerp target `Update` reads) `= +0xd0..+0xdc` (the target bound at construction);
- `+0x80..+0x8c` (live colour) `= g_shipshield_activation_colour` = **`(0.547, 0.1, 0.1, 0.0)`**
  (`0x01a15700`: floats `0x3f0c0831`, `0x3dcccccd`, `0x3dcccccd`, `0`; read statically);
- **`+0xa0` (colour rate) `= 0.15` (`0x3e19999a`) when `DAT_01f999e4 < 0x17`, else `0.05`
  (`0x3d4ccccd`).** HD's constant is `0.15`; the `0.05` is Omega's (and Vita's) 2048-content rate;
- `+0xa4` (swell) `= 0.7` (`0x3f333333`), `+0xa8` (swell target) `= 1.0`, `+0xac` (swell rate)
  `= 0.2` (`0x3e4ccccd`); `+0xb8` (active) `= 1`, `+0xb9` (fading) `= 0`, `+0xbc` (time) `= 0`.

HD's live read had the swell starting near `0.70`; here the constant is read.

Timing, from the per-step rate: the lerp `c += (target - c) * rate` runs once per 1/60 s step, so at
60 Hz the colour has covered 99 % of the distance after `ln(0.01)/ln(1-rate)` steps: **28 steps
(0.47 s) at `0.15`, 90 steps (1.5 s) at `0.05`**. HD's page quotes "about 2 s" off an RPCS3 run; the
step count is `int(dt * 59.999996)` per frame, so a frame slower than 1/60 s can run fewer steps than
elapsed time implies and that figure is emulator-rate dependent. Do not carry "2 s" over.

## `ShipShield_Update` (`0x0136e880`, 85)

`(dt, shield)`. Active flag `+0xb8`.

```text
steps = (int)(dt * 59.999996)
repeat steps: live.rgba += (target(+0x90) - live) * rate(+0xa0)      // whole vec4
repeat steps: swell(+0xa4) += (swell_target(+0xa8) - swell) * swell_rate(+0xac)
n     = _FSin(time(+0xbc))                                             // plain sin
alpha = live.a * (n * 0.25 + 0.75)
tint  = pack(live.rgb, alpha) * 255 on each model's submeshes (+0xc4)
draw  -> FUN_0136ef30 (cockpit/shell scale = (n * 0.012 + 0.012 + swell) * 1.8)
time += dt
if (!(0.1 < live.a) && fading(+0xb9)) active = fading = 0, hide both models
```

This **reads** the two items HD's page could only argue structurally: the flicker is a bare `sin`
(`_FSin`, one argument) and the alpha term is exactly `n * 0.25 + 0.75`. They corroborate HD's
`ALPHA_FLICKER`/`ALPHA_MID` and `flicker = sin` by lineage; they are not an HD measurement. The
fade-out threshold `0.1` and the swell numbers `0.012`, `1.8` also match.

The live **raw** colour (`+0x80`) is what the shader's `ShieldColour` parameter reads; the tint
channel carries `alpha * (sin*0.25+0.75)`. Two channels, as in HD's Update.

`FUN_0136ef30` (`ShipShield_DrawCockpit_q`, 65): carries the `0.012` / `1.8` scale and the model
transform; named at 65 on the constants alone because which of the two models it draws was not
traced, and the Vita twin (`FUN_812089e4`) is the one that reads the cockpit slot.

## `ShipShield_Hit` is inlined, not a function

Three sites write the hit colour and the swell `1.1`, each guarded on `shield+0xb8` (active):
`FUN_012f2be0` (`0x012f2f1a` region, the contact path), `FUN_012eaf20` (`lVar26 + 0x80 =
_DAT_01a15710`, `+0xa4 = 0x3f8ccccd`) and `FUN_01762e80`. They store `g_shipshield_hit_colour`
(`0x01a15710`) = **`(1.0, 0.2, 0.0, 1.0)`** (`0x3f800000`, `0x3e4ccccd`, `0`, `0x3f800000`) at `+0x80`
and `1.1` at `+0xa4`. None of the three is a Shield function, so none is named.

## The `ShieldColour` value, per team (4 x f32, little endian)

Read with `oag_rcs::rcsmodel::psp2` (the Vita container with 8-byte pointers) over every
`*shield*.rcsmodel` in `data00`-`data04` and the patch's `data05`/`data07`-`data09`: for each model
material, the parameter whose hash is `0xaaf53119`. All 12 base teams carry one. (The reader's
parameter pool cuts the last component off a value that ends exactly at the pool end; the game copies
16 bytes regardless. That affects only the 2048 magnetic shield below, whose fourth component is
read as `0` on Vita.)

HD-content shells, `Data/art/published/hdships/<team>/shipshield.rcsmodel` (the base ship; `_c1`/`_n1`
variants author their own values, 24 files, listed in the third column's note):

| Team | Omega `ShieldColour` RGBA | HD (for comparison) | Same as HD? |
| --- | --- | --- | --- |
| feisar | (0.9584, 0.9956, 0.0000, 1) | (0.0000, 0.0314, 0.9961, 1) | no |
| assegai | (0.2110, 0.6567, 1.0000, 1) | (0.2110, 0.6567, 1.0000, 1) | yes |
| piranha | (1.0000, 1.0000, 0.0000, 1) | (1.0000, 0.5333, 0.0000, 1) | no |
| qirex | (1.0000, 0.0417, 1.0000, 1) | (0.7294, 0.1843, 0.5490, 1) | no |
| goteki | (0.7490, 0.2039, 0.7725, 1) | (0.7490, 0.2039, 0.7725, 1) | yes |
| egx | (0.2196, 1.0000, 0.2196, 1) | (0.2196, 1.0000, 0.2196, 1) | yes |
| ag_systems | (0.2652, 1.0000, 1.0000, 1) | (0.2652, 1.0000, 1.0000, 1) | yes |
| triakis | (1.0000, 0.9327, 0.2793, 1) | (0.4078, 0.3804, 0.1137, 1) | no |
| zone | (1.0000, 0.3022, 0.0000, alpha unread) | (0.4078, 0.3804, 0.1137, 1) | no (HD's DATA00 copy matches) |
| auricom | (0.1050, 0.1050, 1.0000, 1) | (1.0000, 1.0000, 1.0000, 1) | no |
| harimau | (0.0000, 1.0000, 1.0000, 1) | (0.0000, 1.0000, 1.0000, 1) | yes |
| icaras | (0.0000, 0.0314, 0.9961, 1) | (0.0000, 0.0314, 0.9961, 1) | yes |
| mirage | (1.0000, 1.0000, 0.0000, 1) | (1.0000, 0.1142, 1.0000, 1) | no |
| tigron | (1.0000, 0.0417, 1.0000, 1) | not in HD | - |
| tigron_x | (0.0000, 0.3927, 1.0000, 1) | not in HD | - |
| detonator | none (default white) | none | - |

`_c1` / `_n1` variants (Omega `data01`/`data03`): feisar_c1/_n1 (0.0, 1.0, 0.6577), assegai_c1/_n1
(1.0, 0.8185, 0.2035), egx_c1/_n1 (1.0, 0.1594, 0.9965), icaras_c1/_n1 (0.9736, 0.2403, 1.0),
mirage_c1/_n1 (0.0, 1.0, 0.0938), goteki_c1/_n1 and piranha_c1/_n1 (1.0, 1.0, 0.0), triakis_c1/_n1
(1.0, 0.7831, 0.2280), auricom, harimau, ag_systems, qirex variants equal their base.

2048-content shells, `Data/art/published/ships/<team>2048/<1..4>/shipshield.rcsmodel` (ag_systems,
auricom, feisar, piranha, qirex x 4) and `ships/VR_2048/<1..4>`: **all carry
(0.0000, 4.5948, 4.5948, alpha not read by the reader)**, material `2048_Magnetic_Shield`. The
cockpit `Data/weapons2048/vr_shield_cockpit.rcsmodel` carries the same. The values are above `1.0`
(HDR cyan). Alpha is `0` on Vita (the pool is intact there, see the 2048 page).

Patch 1.07 (`data08`) overrides: `Data/weapons/vr_shield_cockpit.rcsmodel` becomes
(1.0, 0.0417, 1.0, 1) (the base is (0.2652, 1, 1, 1)), and `HDShips/VR_HD`, `HDShips/VR_FURY` shells
are (1.0, 0.0417, 1.0, 1). The cockpit's RGB never reaches the screen (the shell binds last), only its
alpha does.

## What the 2048 and HD checks say

- 2048: **ported (same code, same values)**. See [`../vita-2048-eu-v104/shield.md`](../vita-2048-eu-v104/shield.md).
- HD: **checked, differs** on seven of the thirteen teams' colours (table), and on the colour rate
  in 2048-content modes. The activation colour, hit colour, swell numbers, flicker, `0.1` fade-out
  and `59.999996` step count agree.

## Open

- The `2048_Magnetic_Shield` program's use of `ShieldColour` (alpha `0`, RGB above `1`) is unread on
  both titles: whether the program multiplies by `.a` decides if a 2048 shell is visible. Recipe:
  `cargo run -p oag-rcs --example gcn_dump -- <data00.psarc> data/art/published/ships/materials/2048_Magnetic_Shield.rcsmaterial`
  (its `.gcn` programs list the `ShieldColour` constant and what reads it).
- Whether `ship_dir` reaches `hdships/<team>_c1` or `ships/<team>2048/<n>` for each variant in a race
  is unmeasured here, as on HD.
- `0x0136ef30`'s model slot, the second draw routine, and the Omega 1.07 addresses.


## Raised by an Autopilot or a Leech Beam

2026-12-26, v1.07 `eboot.bin`, static, **confidence 85**: 2048's law
([its page](../vita-2048-eu-v104/shield.md#raised-by-an-autopilot-or-a-leech-beam)),
arm for arm. The mode word is `DAT_0201280c`; the slot is Vita's with its fields
moved (`+0x214` flags, `+0x1d8` Shield seconds, `+0x1dc` length, `+0x158`
Autopilot).

- `FUN_013a2cd0` (the weapon update): the Autopilot's fire calls
  `FUN_013a8650(time, ..., 0, 0, 0)` when `0x16 < mode`; the Leech Beam's does
  with `active_time` when the mode is the same and the new beam's `+0x80 == 1`;
  the Shield pickup calls it with `1, 1, 1`. The Autopilot's end stores `0` in the
  Shield's timer (`0x013a79bd`) outside any mode test.
- `FUN_013a8650` replaces a running Shield unless its fifth argument is `1`, the
  pickup's.
- `FUN_0136f140` (the beam update): a beam in state `7` stores `0` at its firer's
  `+0x1d8` (`0x0136fb81`); the target's Shield breaks the link only when
  `mode < 0x17`, the firer's stops the drain only then, and in an own event the
  target's stops the drain with the link held.

**Ported** on the 2048 circuits (`race::LINEAGES`); the HD circuits keep the two
ends alone (`WeaponShields::ENDED`).

## The lattice scrolls

2026-11-26, lane `shield-anim`. **The shader-side shield terms had never moved in a
race**: the shell and cockpit drawables kept a scene block nothing wrote, so
`scene.time` was zero, and the `2048_shipshield_old` lightning wired earlier drew
one frozen frame. They now read the clocked flame block (HD page, "The lattice
scrolls"). Also read and wired now:

- **`hd_shipshield_old`** (`Data/weapons/vr_shield_cockpit`): its unlit pixel
  program is the shell's, instruction for instruction (89, `3.0`, `0.8`,
  `0.16`, alpha `dmask:0x8`), so the sphere carries the same lightning layer and
  diffuse alpha.
- **`2048_Magnetic_Shield`** vertex program: `Uv1.u += time * Speed_multiplier`
  (`s_buffer_load_dwordx2` of `time, Speed_multiplier`, `v_mac_f32 v8, s0, v11`),
  wired as the plain scroll track; the multiplier is `1.0` here too
  (`omega_2048_shield_colour_ground_truth::omegas_magnetic_shell_scrolls_its_u_at_the_authored_rate`).
- **The Vita agrees** (its own page, "The lattice scrolls"). Its program squares
  the lightning tap; the PS4's program does not, and whether its `cf_plasma` is
  sampled through an sRGB view is not read, so our Omega lightning stays the raw
  tap.

## Wired (lane `omega-2048-shield-wire`)

- `oag_livery::shield` builds the shell through `psp2::build` and reads `ShieldColour` with `oag_rcs::rcsmodel::psp2` (a missing fourth component reads `0.0`, unread). Ground truth: `crates/raceplay/tests/omega_2048_shield_colour_ground_truth.rs` (every one of 13 teams' colours and a built shell).
- Target alpha is `max(shell.a, cockpit.a)` (`ShieldPalette::Omega`, `Palette::target_alpha_from_cockpit`, `Origin::Measured`); the cockpit is `Data\Weapons\vr_shield_cockpit` with alpha 1, so Omega's HD-content shells always target alpha 1.
- The colour rate is `Palette::colour_rate`: `0.05` (`CONTENT_2048_COLOUR_RATE`) in 2048's own events, `0.15` elsewhere. `roster::own_event` answers the original's mode test (`>= 0x17`) for the rate and for the cockpit sphere, `Data\Weapons2048\vr_shield_cockpit` (alpha `0`) there and `Data\Weapons\vr_shield_cockpit` (alpha `1`) elsewhere.
- Render-only: `ShipShield` is not simulation state; no hash or lone-craft gate moves.

## The `2048_Magnetic_Shield` program (read 2026-11-03, PS4 pixel shader, confidence 70)

`ShieldColour` is a 12-byte (three-component) constant in the pixel program's cbuffer: only `.rgb` is loaded. Output RGB is `ShieldColour.rgb * Texture1 * attr0.w * attr2.x`, lerped toward fog; output alpha is `tex.r * attr2.x`, where `attr2.x` is the vertex stream's `VertexColour1.w`. So `ShieldColour.a` never reaches a pixel through this program, and the alpha `0` authored on these shells does not by itself hide them. Drawn on 2048 (HDR cyan `(0, 4.59, 4.59)`): a cyan lattice around the hull. Not read on the Vita `.gxp` side (`checked, applies, not wired` for the Vita program itself: the same material name and the same constant name).

## The two shell programs (PS4 GCN, read 2026-11-03, confidence 70)

Per-team shells (`ships/materials/2048_shipshield_old`, Omega's `hdships/<team>` shell except Zone's own `zonebattle_shield`, state word `0x3d`, blended, culling) and the 2048-content shells (`2048_Magnetic_Shield`) run different pixel programs:

- **`2048_shipshield_old`** (read as above, then in full 2026-11-03 off the unlit pixel variant `@0xee4`, 89 instructions, and checked against the other six variants): alpha is `ShieldColour.a * diffuse.a(uv1) * VertexColour1.a` (`image_sample ... dmask:0x8`, unscrolled). Colour is `ShieldColour.rgb * constantAmbientColour * diffuse.rgb(u1 + 3 * time, v1)` (a second diffuse tap, `v_madmk_f32 .., 3.0, ..`, **the scroll is on the diffuse colour, not on the lightning**) **plus** `Lightning_RGB_Multiplier * lightning.rgb(uv2 + time + noise)`, where `noise = lightning.a(u2, 0.8 * v2 + 0.16 * time)` (the lightning picture's alpha, `cf_plasma`). The lightning term is **not tinted** by `ShieldColour`. Fog lerps the result as in every program. Lit variants add `liveLighting0` and `shCoeffs`; their three literals are the same. `3.0`, `0.8` and `0.16` are literals of the program, not parameters; the weight `Lightning_RGB_Multiplier` is the material's (Assegai authors 3, Icaras 1; per team in the `.rcsmaterial` instance). Reproduce: `cargo run -p oag-rcs --example gcn_dump -- data/extracted/ps4/omega-eu/uroot/data00.psarc data/art/published/ships/materials/2048_shipshield_old.rcsmaterial`. Where the compiler put the three literals differs across the seven Lightning pixel variants (their order is not stable); `oag_rcs::gcn::lightning_rates` finds each by data flow (a `v_madmk_f32` whose result addresses a diffuse sample is `A`, one that addresses a lightning sample is `B` and its addend was last written by the `v_mul_f32` that carries `C`), pinned by `gcn_ground_truth::the_shipshield_programs_carry_the_lightning_rates_in_every_variant`.
- **`2048_Magnetic_Shield`**: red channel as alpha, three-component `ShieldColour`.

**Vertex program (`@0xa84`) and the coordinate pairs (confidence 65, read off the programs):** the vertex inputs are `position`, `VertexColour1` and `Uv1_Uv2` (hash `0x1aefe524`, the declaration's 4-half entry at offset 20 on the shell's stride-28 layout; pinned by `gcn_ground_truth::the_shipshield_programs_carry_the_lightning_rates_in_every_variant`). Fetch slot 2 fills `v12..v15` from the halves at 20, 22, 24, 26; the program exports `param1 = (v12, v13)` and `param2 = (v14, v15)`, and the pixel program's `3.0` diffuse taps read `param1` (attr1) and its lightning taps `param2` (attr2). So **the diffuse (colour and alpha) is the first pair, offset 20 (a 0..1 unique unwrap), and the Lightning layer the second, offset 24 (tiled to about 2.4)**. This moves the shell's diffuse off the pair the generic reader took (the declaration's `Uv1` entry, offset 24), so the previous lane's diffuse and alpha coordinate changes for these shells only (`SubMesh::packed_texcoords`, used only where the material is `2048_shipshield_old`). The declaration's own `Uv1` and `Uv2` entries, **both at offset 24** (two names on the same four bytes), are unexplained, and this vertex program never reads them. The same container's other packed pair, `barsUV_blendUV`, is read first pair at `+0` (HD's `v[8]` order). The residual unknown: a non-identity component select in the vertex buffer descriptor the engine builds from the declaration would swap the pairs; the definitive answer is Omega's declaration-to-descriptor builder in `eboot.bin` or a live frame with a raised shield. Picture check (not evidence, a sanity look): the reverse assignment draws bolder arcs on Assegai, the program's own assignment draws a hex haze (Feisar) and faint arcs (Assegai).

Wired (lane `omega-shield-lightning`): the alpha channel of the first (`slots::alpha_channel(3)`), HD's `SRC_ALPHA`/`ONE` for the first material by equivalence with `hexagonalshield_rich` (`lineage_blend::EQUIVALENT`, census pinned in `hd_lineage_blend_ground_truth.rs`), and the Lightning layer: `psp2::shield_lightning` plans one glow-table entry (`PROGRAM_SHIELD_LIGHTNING`, tint `(weight, A, C)`, offset `B`), binds `cf_plasma` third, the diffuse on the first pair and the lightning on the second (`texcoord2`); `shade.wesl` scrolls the diffuse at `A * time`, adds the lightning after the `ShieldColour` multiply. Checks: `render::omega_shield_lightning_lit_path` (the scroll follows `A`, the weight scales the term), `raceplay::omega_2048_shield_colour_ground_truth` (every Omega team but Zone carries the entry, the picture and the program's literals; the 2048 magnetic shield carries none).

**Not wired / open:** `constantAmbientColour` (the program multiplies the diffuse colour by it; the scene's value is not read here, so the multiplier is the implicit 1), the lit variants' `liveLighting0` and `shCoeffs` terms (the shell takes the unlit reading), and Zone's `zonebattle_shield` program (unread; no lightning is drawn for it). The picture reads as blue-white crackle over the hull with a faint hexagon lattice, not HD's glassy hexagon shell; the dimness of the lattice is the unread ambient factor until a live Omega capture says otherwise (wipeout_pc is the Omega race original, `docs/reverse-engineering/`).

**2048/Omega cross-check (read through `oag_2048::open` and `read_name`, 2026-11-03; superseded by "The lattice scrolls" above, which reads the Vita program):** the Vita base package ships `data/art/published/ships/materials/2048_shipshield_old.rcsmaterial` (31,040 bytes) and every HD-derived team's `hdships/<team>/shipshield.rcsmodel` uses it (all teams but Zone, whose shell is `zonebattle_shield`); `ships/<team>2048/<n>/shipshield.rcsmodel` use `2048_magnetic_shield`. **Checked, applies, not wired:** same material name and shell geometry on the Vita, but its program is a `.gxp` nobody here has read for the Lightning literals, and the builder gates the layer on the PS4 container (`ps4`), so a Vita `hdships` shell still draws the diffuse alone. The 2048 magnetic shell is unchanged (the ground truth asserts no entry on it).

**Open from the lane:** the lightning term is added after the shader's fog (the program fogs the sum), so it escapes fog at distance; and the Omega-side look is unjudged against an original frame (a wipeout_pc capture with a raised shield, which the maintainer launches, would settle brightness, the pair assignment and `constantAmbientColour`).

The builder's default for every Vita/PS4 model reads the **red** channel as alpha; for the shield it is overridden (above). Other materials: unexamined beyond the census in the lane report.

## How long a pickup's Shield lasts

2026-12-26, static, **confidence 85**. `FUN_013a2cd0` on the request bit `0x20`: mode `>= 0x17`
loads the ship's `+0x4cc` (`0x013a5c33`), the craft's own `ManualShieldStats` `life_time`; any
other mode loads the weapon table's time (`+0x104`, or the slot's `+0x340` in modes `0xd` and
`0x15`). The parser is `FUN_012f1c50` (`0x012f42b7`). All 20 2048 craft author `3`, as on the
Vita, which has [the same test](../vita-2048-eu-v104/shield.md#how-long-a-pickups-shield-lasts).
**Wired** on the 2048 circuits (`WeaponShields::pickup_lasts_craft_time`); the HD circuits keep
the table's.

## The shell's look

2026-12-26. [2048's page](../vita-2048-eu-v104/shield.md#the-shells-look) holds the reading and the
measurement. **Ported**: the painted vertex alpha on the colour and the coverage (this pixel program,
85), `SRC_ALPHA`/`ONE` for `2048_magnetic_shield` (inherited from 2048's frame), the cull, the absent
flicker, and on the 2048 circuits the `0.05` rate, the `Data\Weapons2048` sphere and the light
(`0x0136ef30`). The PS4 program does not square the coverage.
