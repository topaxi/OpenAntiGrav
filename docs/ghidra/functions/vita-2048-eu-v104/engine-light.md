# The engine light on 2048: the same vertex light, in its own executable and its own shader

Read 2026-11-16, lane `engine-glow-re`, on `/2048/eboot-vita-2048-eu-v104.elf` and on the base
package's `data.psarc`. The law, the constants' meaning and the cross-title table are on
[Omega's page](../ps4-omega-eu/engine-light.md); this page holds what was read on 2048 itself.
Static only. **Ported: wired from Omega's page (lane `engine-light-wire`)**, see "Wired" on
[Omega's page](../ps4-omega-eu/engine-light.md); the native `Ships\` roster is the 2048 era, the
`hdships\` one HD's. The receiving hull programs are at the end of the page.

## The functions

| Address | Name | Confidence | Evidence |
| --- | --- | --- | --- |
| `0x811b663a` | `Ship_LoadEngineLightData` | 85 | Formats `%s\EngineLightData.xml` (`0x81493988`) from `*(ship + 0x58e8) + 0x1b0`, or opens `Data\art\published\hdships\Zone\EngineLightData.xml` (`0x81493954`); reads `Distance` into `ship+0xfc` and `Radius` into `ship+0x100`. The same two offsets as HD's `Ship_LoadEngineLightData`. |
| `0x812726d6` | `EngineFlare_SubmitVertexLight` | 82 | Decompiled in full, below. The same branches and constants as Omega's `0x0173e350`; one caller, `0x811c69e8`. |
| `0x8103731c` | `VertexLight_AddCandidate` | 88 | `(range, &position, &colour, owner)`: returns 0 when the count `0x816aeee0` is 32 or `range <= 0`, else appends a `0x24` record at `0x816aea60`: position xyz, `1 / range`, colour rgb, `range`, owner. Omega inlines it into every producer with the same record. |

## `EngineFlare_SubmitVertexLight` (`0x812726d6`)

`flare+0x138` is the ship, `flare+0x34` the flare node's world matrix. Constants are immediates
(`movw`/`movt`), which is how the function was found: it is the only one in the flare's address range
that builds both `40.0` (`0x4220`) and `2.2` (`0x400c`).

```text
ship = flare+0x138
if ship+0x73fd:      base = (3.0, 0.5, 0.1); gain = 2.2; add = 5.0     ; Omega's ship+0x8ba1
elif ship+0x73fc:    base = (40, 10, 4);     gain = 10;  add = 40      ; Omega's ship+0x8ba0
else:                base = (4, 10, 40);     gain = 10;  add = 40

t     = flare+0x240;  tint = t > 0 || flare+0x2bc
strip = ship->vtable[0x3c](ship) && FUN_81000930(0x8153fc40, -1) == 0 && !tint
if strip:            base = (1.5, 0.1, 3.0); gain *= 0.2

if !tint:
    blend  = flare+0x148 + flare+0x154
    colour = base * (1 + gain * blend);  calm = 1 - blend
else:
    the transition tint, as on Omega;    calm = 1

anchor   = node.row3 - node.row2 * Distance          ; ship+0xfc
off      = flare+0x248                               ; vec4
VertexLight_AddCandidate(Radius + off.w * calm,      ; ship+0x100
                         anchor + off.xyz * calm, colour, -1)
```

`0x811c69e8` (`0x812726d6` `EngineFlare_SubmitVertexLight`), in the per-ship update `FUN_811c67a6` (re-read 2026-12-07, `ec-road-terms`): the call is
`if (ship+0x5614 != 0) { s = (ship+0x60a4 & 0x800) == 0 ? ship+0x5638 : (FUN_81174cb0(game, ship+0x58d4) ? ship+0x5638 : (ship+0x58dc is 0 or 2 ? ship+0x5638 : FUN_8122903c(ship+0x58d8))); if (s < 5) submit }`.
`FUN_81174cb0(game, slot)` is only `player_ship != NULL && player_ship->slot == slot` and **picks which state value is compared with 5**; it does not gate the
submit on being the player. With bit `0x800` of `ship+0x60a4` clear (not shown what it means) every ship with a flare and a state under 5 submits, opponents
included. The earlier reading here ("only the player's own craft submits", `player_only: true`) took the picker for a gate; **confidence in the corrected reading 70**,
and what `0x800` and `FUN_8122903c` mean is unread. Pair evidence, one frame each, with `player_only` false: `empire-climb` 16.36 -> 14.70 (`road_right`
-31.6/-13.0/-9.2 -> +11.6/+7.9/+4.9) and `mall` 20.34 -> 21.12, so it is not wired (it overshoots: the original sums at most six lights per draw, below).

**The per-draw selection** (`FUN_810373d4`, `FUN_81037524`, confidence 85, decompiled): a draw's bound (a box centre and half extents, or a sphere) is tested against
the candidate records of `VertexLight_AddCandidate` (`0x816aea60`, `0x24` bytes, in insertion order) whose owner is the draw's or `-1`; a record whose sphere
(its range, `+0x1c`) overlaps the bound is kept, **the first six in insertion order**, and a count of 3 or 5 gets a zero light appended (so a draw takes 1, 2, 4 or 6
lights: the `fc16` file's vertex programs come in `DiffuseVertexLight0..5` variants). Ours sums every light within range at each vertex, in list order, with no cap.
A first experiment that cut ours' list to six removed the opponents' contribution entirely (empire-climb 16.36 again), so the insertion order of the original,
which depends on the order the ships and the other producers submit, decides whose light reaches the road and is the open question.

**Which ships' lights reach the road, measured in ours (2026-12-07, `ec-road-terms`).** With the engine light of every ship on (`player_only` false) and one ship's light dropped
at a time, `empire-climb` (mean grey 14.70 with all) and `mall` (21.12 with all, 20.34 with the player's only) move only for three of the eight slots: slot 0 (the
player's: dropping it gives 15.78 and `road_left`/`road_bottom_l` -9.3/-24.5 red, `road_right` +1.3, `mall` 19.71), slot 7 (15.27, `road_right` -29.0, `mall` 20.44) and slot 6
(14.93, `mall` 20.95); slots 1-5 move the pair by under 0.1 (their lights are beyond the road in view). Dropping slots 6 and 7 gives the player-only picture (15.97, `mall` 20.30);
dropping 0 and 1, 15.79 and 19.71. So the candidates the original keeps decide the left (slot 0) and the right (slots 6, 7) of the road, and the first-six cut
(8 ships and the pads' and weapons' lights contend for 6 places in a draw whose bound overlaps them all) is what the original's order picks from; the order is
the unread part: `FUN_811c67a6` is reached through a vtable (`0x812d2dbc` is a stub with no reference), and 25 call sites of `VertexLight_AddCandidate` (ship flare, the
ship's `FUN_811c6486` red light `(100, 50, 50)` when `ship+0x60bc > 0`, and weapon, pad and effect producers) submit in the frame's update order. Not wired: no order reads at
70 and the all-ships picture regresses `mall` (21.12 against 20.34).

**The candidate list read live (2026-12-07, `ec-road-terms`; Vita3K at the Empire Climb grid, `/proc/<pid>/mem`, one boot, frames 0.18 s apart).** `0x816aeee0` is the count
(0 between the frame's submissions, 8 or 7 when read mid-frame), `0x816aea60` the `0x24`-byte records. On the grid the eight records are, in insertion order and
rounded: `(275, 6, 1356)`, `(295, 6, 1336)`, `(276, 6, 1316)`, `(295, 7, 1296)`, `(275, 7, 1276)`, `(296, 8, 1256)`, `(275, 8, 1235)`, `(296, 9, 1215)`; every one colour
`(3.00, 0.50, 0.10)` (the same as ours' `ERA_2048` base), range 29 to 31 (ours: 29.5 to 30.6), owner `-1`; the last is the player (pose `(295.9, 8.3, 1223.1)`, the
nozzle 8 behind). There is no second `(100, 50, 50)` light at rest. Ours renders the same eight lights at the same places (slot 0 the player `(296.0, 8.5, 1214.8)`, slot 1 `(275.1, 5.7, 1352.9)`
... slot 7 `(278.5, 8.3, 1235.4)`): **the original's order is the grid order, pole first, the player last, i.e. ours' slots 1, 2, ... 7, 0**; positions, colour and
range agree, so the lights are not the error, the selection is. After the start the cars leave and the list spreads out along the track (frames 17 to 38), so only the
countdown frames compare. With the first six kept per draw, a draw whose bound overlaps all eight spheres loses the last two, ours' slots 7 and 0 (the car 20 ahead and the player),
a draw overlapping seven loses slot 0, and a draw overlapping six or fewer loses none. Ours with those dropped on every draw (`empire-climb`, `mall`): none 14.70, 21.12;
slot 0 15.78, 19.71; slots 7 and 0 17.55, 19.18; slot 7 15.27, 20.44; neither the committed player-only 16.36, 20.34. The truth is a mixture by chunk, set by each draw's
bound, which is the render node's (the box `FUN_810373d4` reads as `param_1`, not decoded by us) and which ours has no per-draw light list to apply (the SPU sum is per vertex over
one frame list; `spu_light.wesl` records the missing per-chunk cull). Needed to wire it: the bound of each road draw (the rcsmodel's per-submesh box or the node's), a
per-draw light mask (a chunk id per vertex and a storage buffer of masks computed each frame from the boxes and the list `[1..7, 0]`). Not done, because without the bounds the
rule is not testable; the cheapest next test is the road submeshes' boxes against the eight spheres (a census over the rcsmodel, no emulator).
That census, partly run (`cargo run -p oag-rcs --example psp2_material_dump -- data/art/published/environments/tower/track.rcsmodel 296,1215,5 <data2, data, data1 psarcs>`):
the program-40 submeshes under the player are small, `fc16` #996 sub 3146 box `[256, 4, 1201]..[316, 5, 1252]` and #997 sub 3147 `[266, 4, 1201]..[306, 4, 1252]`, so with those boxes as the
draw bound only the lights of slots 0, 7, 6 and 5 overlap (their spheres reach `z` 1245 to 1282, slot 4's starts at 1264), four of them, no cap bites, and the first-six rule
reduces to ours' every-light sum (empire-climb 14.70, mall 21.12). The overshoot that remains (`road_right` +11.6/+7.9/+4.9) is therefore not the selection if the draw bound is the
submesh's box; if it is a node's (the combined mesh `nova_mesh_combine_tracksurface_6` spans hundreds of units) the last two lights are dropped on its draws (17.55, 19.18).
Neither fits both pairs, so the bound's source (`FUN_810373d4`'s `param_1`: caller and what it holds) is the next read, one Ghidra pass, no emulator.

**`param_1` read (2026-12-07, `ec-road-terms`), confidence 70 for what it is, 40 for where it comes from.** `FUN_810373d4` has four callers (`FUN_813b3fb0` at `0x813b516a`, `FUN_813b53f8`
at `0x813b6820`, `FUN_813b6b74` at `0x813b7d36`, `FUN_813b7fc4` at `0x813b90d4`) and the sphere variant `FUN_81037524` three (`FUN_813be044`, `FUN_813bb284`, `FUN_813bc964`): the
render list's draw loops. In `FUN_813b3fb0` the argument is `entry = *(model + 0x3c) + u16(submesh_runtime + 0x12) * 0x20`: a table of **`0x20`-byte bound records, one per draw group
indexed by a `u16` of the submesh's runtime struct**, laid out centre `xyz` at `+0x00`, a sphere radius at `+0x0c`, half extents `xyz` at `+0x10` (the offsets `FUN_810373d4` and
`FUN_81037524` read), after a frustum test (`FUN_81019790`) and, when a flag is set, a distance cull of the sphere. So the bound is an authored table entry, not a box the engine
computes from vertices. **It is not the file record's `u16` at `+0x12`**: over `tower/track.rcsmodel` (4,957 submeshes) that field takes 301 values whose submeshes span the whole circuit
(the group of #996/#997 under the player, value 171, covers x -828..1274, z 462..1687, 18 submeshes), which no bound would; the runtime struct is built by the loader from other fields. Not
read: the loader that fills `model+0x3c` and the runtime submesh's `+0x12`; that is the open step (the table's size would be the count of draw groups, and the entry's box compared with
the submeshes' own boxes would say whether a draw's bound is the submesh's or a mesh's). Until then the per-draw first-six selection is not wired: its inputs are unknown.

**The bound table read live (2026-12-07, `ec-road-terms`, one boot; confidence 85).** A scan of Vita3K's guest memory for the road submesh's box found the table at `0x866f0b28`..: `0x20`-byte
records `centre xyz, 0, half-extents xyz, sphere radius`, e.g. `(286.0, 4.2, 1226.4, 0 | 30.4, 0.6, 25.6 | 39.8)` = submesh 3146 (`fc16` #996, box `[256, 4, 1201]..[316, 5, 1252]`), the next
`(285.8, 3.9, 1226.4 | 20.2, 0.3, 25.6 | 32.6)` = sub 3147, then `(288.0, 4.7, 1033.2 | 31.6, 0.4, 87.5 | 93.0)`. **A draw's bound is its own submesh's box**, not a mesh's, so the first-six
selection tests a light against the submesh it lights. Census over `tower/track.rcsmodel` (245 submeshes within 150 units of the grid player, the eight grid lights, range 30, the original's
overlap test): 244 overlap six lights or fewer, 197 overlap none; the road's `fc16` submeshes overlap 0, 1, 4 or 6 (none loses a light to the cap) and only one `fc06_lambert_simple` building overlaps
all eight. So on the road the selection **reduces to the per-vertex falloff ours already has**: nothing to wire there, and the overshoot with every ship's light on (`empire-climb` `road_right` +11.6)
is not the selection. The same live read shows all eight ships' lights in the candidate list, so `player_only` is `false`: set so for 2048 (`empire-climb` 16.36 -> 14.70; `mall` 20.34 -> 21.12, a
pair whose other errors the correct light now exposes).

`FUN_81000930(0x8153fc40, -1)` is `GameMode_IsHdLineage` (mode id `< 0x17`, [ships-effects.md](ships-effects.md),
[particle-paths.md](particle-paths.md), confidence 85) with the same argument, so `== 0` is Omega's
`mode >= 0x17` test: a 2048-lineage mode, which is every event this port plays. The strip gate is
open on every 2048 circuit (`StripGate::EveryCircuit`).

Not read on 2048: who writes `ship+0x73fd` and `ship+0x73fc` (taken as Omega's two flags by their
place in the law, confidence 70), what `vtable+0x3c` returns (Omega tests the mag-strip predicate
there), the jitter's ranges (inherited from Omega), and whether the HD-derived `hdships` roster
carries `ship+0x73fd` clear on 2048 as it does on Omega. 2048's flare
init (`FUN_81270228`) loads `data/Tex/EngineFlare/Engine_Flare_Rich.gxt` only; the executable names no
red sprite.

## The shader: a per-vertex Lambert light with a linear falloff (80)

`scripts/vita-gxp.py grep <data.psarc> DiffuseVertexLight0position` lists 24,291 programs: every
circuit's materials (up to 2,208 per circuit), the shared object library, and 469 under
`Materials/Ships`. The smallest, vertex program #4 of
`DLC1/environments/Anulpha_Pass/materials/cf_alpha4glow.rcsmaterial` (uniforms
`DiffuseVertexLight0diffuse` at resource 38 and `DiffuseVertexLight0position` at 40), disassembled
with `scripts/vita-usse.py disasm`:

```text
17  add  pa2.xyz, -pa0.xyz, sa40.xyz        L = light.position - world
18  dot  pa0.x, pa2.xyz, pa2.xyz            d2
19  rsq  pa4.x, pa0.x                       1 / d
25  mul  pa0.xyz, pa2.xyz, pa4.xxx          L / d
26  dot  pa0.x, pa6.xyz, pa0.xyz            N . L
27  max  pa0.xyz, 0, pa0.xxx
28  mul  pa2.xyz, pa0.xyz, sa38.xyz         * diffuse
29  rcp  pa0.x, pa4.x                       d
30  mad  pa0.xy, pa0.xx, -sa40.ww, sa46.zz  1 - d * position.w
31  max  pa0.xyz, 0, pa0.xxx
32  mul  pa0.xyz, pa2.xyz, pa0.xyz          the vertex light colour, written to o4/o6
```

`position.w` is the record's `1 / range`, so the light is
`diffuse * max(0, N . L) * max(0, 1 - d / range)` per vertex. `sa46.z` is read as `1.0`: the same
register clamps the fog factor with `min` at instruction 33. One program was read; that the
six-light programs repeat the block per light is taken from the uniform names, not disassembled.

## The hull's own programs: the same family and the same combine (85)

Lane `engine-light-re`, 2026-11-16. `scripts/vita-gxp.py list
<data.psarc>:Materials/Ships/Diffuse_With_Specular_From_Alpha_N_Vcol` (the material Omega's
`feisar_c1` hull names, in 2048's own package) lists 26 programs. The vertex programs come by light
count as Omega's do: 9 parameters with no light, then 11, 13, 17 and 21 for one, two, four and six
(`#2`, `#4`, `#6`, `#7`, `#8`, and again `#12` to `#25` with the shadow inputs). Program `#4` binds
`DiffuseVertexLight0diffuse` at resource 38 and `DiffuseVertexLight0position` at 40 and carries the
block above (`add pa2.xyz, -pa0.xyz, sa40.xyz` at 22, `mul pa2.xyz, pa0.xyz, sa38.xyz` at 36,
`mad pa0.xy, pa0.xx, -sa40.ww, sa46.zz` at 38).

The fragment program after it, `#5` (`scripts/vita-usse.py disasm`, 32 instructions; uniforms
`constantAmbientColour` at 0, `liveLighting0specular` 2, `liveLighting0diffuse` 4,
`liveLighting0direction` 6, `SpecScale` 8, `fogColour` 10):

```text
18  mul  pa2.xyz, pa0.xyz, pa6.xyz        texture * vertex colour
20  add  pa2.xyz, pa4.xyz, sa0.xyz        vertex light + constantAmbientColour
21  mad  pa2, pa8.xxxx, sa4, pa2          + liveLighting0diffuse * N.L
22  mul  pa4.xyz, pa6.xyz, pa2.xyz        * texture * vertex colour
28  mad  pa2, pa0, pa2.xxxx, pa4          + specular
29  add  pa0.xyz, -sa10.xyz, pa2.xyz      fog
```

`(constantAmbientColour + vertexLight + liveLighting0diffuse * N.L) * texture * vertexColour +
specular`, the light unscaled: Omega's GCN combine instruction for instruction
([Omega's page](../ps4-omega-eu/engine-light.md), "The receiving programs on Omega"). Its unlit
twin `#3` (31 instructions) lacks line 20's add.

**Against Omega: checked, applies.** Same material, same family, same combine, same producer.
**Not checkable here: the live half.** Omega's hull is seen lit and flickering on the native port;
2048's own executable was not run in this lane, and its jitter sizes (the writer of `flare+0x248`)
are still unread: `FUN_812707dc` and `FUN_81271e94` are not it (the second reads `flare+0x248`'s
fourth component into the flare sprite's size and writes nothing there). Until it is read, 2048's
flicker is Omega's `0.2` and `1.0` by inheritance.

HD's SPU law at exponent `1.0` is the same expression (`crates/mesh-render/shaders/spu_light.wesl`), so the
record and the falloff need no new term; what differs from HD is the colour, the range and the
receivers.

## The per-draw selection measured in a scratch build (2026-12-08, lane `road-light-2048`)

Claim tested: with `FUN_810373d4`'s selection applied (candidates in the original's insertion order, the first six whose sphere overlaps the draw's bound kept, a count of 3 or 5 padded
with a zero light, which adds nothing to a sum), `empire-climb`'s `road_right` moves toward the original and `mall` stays at or under 21.12. **Result: `road_right` on Empire Climb does not move
(the selection is the identity there, as the census above said, confidence 85); `mall` improves strongly (pair mean grey 21.10 to 19.65, whole-frame bias +2.92 to +0.24). So the selection is real
and closes most of `mall`'s light error, and it is not what is wrong with `empire-climb`'s road.**

**What was built** (scratch, not in production, discarded; the recipe is reproducible from this section). In the circuit's `psp2` build, per static submesh (`place.xform == 0`, circuit model only,
as a hull is in node space), the box of its vertices against each of the eight engine lights' spheres (closest point of the box, range `D`, the original's overlap test), in the order
`[1..7, 0]`, the first six kept, written as a bit mask per vertex; `spu_light_sum` skips a light whose bit is clear. The lights are the frame's own (`hd_craft_engine_lights` at the pair's tick,
all eight active, `player_only` false). The mask is a scratch encoding in `GpuVertex::quake` (a negative value; the shader's lift only reads `> 0.5`).

**Pairs** (copies of `2048-vita/empire-climb` and `2048-vita/mall` re-rendered with the pair's recorded flags at `9470bdbe0`; mean grey per region of the 960x544 frame, BT.601 luma, ours / original, bias
ours minus original; regions `road_left` 0,300,330,440, `road_bottom_l` 60,430,320,500 (a mirror of the page's `road_bottom_r` 640,430,900,500, chosen here), `road_right` 620,300,960,440; the compare tool's
own pair metric in the last row):

| Pair | Region | Ours today | Ours with the selection | Original |
| --- | --- | --- | --- | --- |
| `empire-climb` | `road_left` | 62.43 (+1.69) | 62.43 (+1.69) | 60.74 |
| | `road_bottom_l` | 105.10 (+3.39) | 105.10 (+3.39) | 101.71 |
| | `road_right` | 139.16 (+7.40) | 139.16 (+7.40) | 131.76 |
| | whole | 82.48 (-1.73) | 82.48 (-1.73) | 84.20 |
| | pair mean grey | 14.00 | 14.00 | |
| `mall` | `road_left` | 64.51 (+9.47) | 59.82 (+4.77) | 55.05 |
| | `road_bottom_l` | 90.51 (+19.11) | 81.84 (+10.44) | 71.40 |
| | `road_right` | 51.09 (+5.54) | 46.15 (+0.60) | 45.55 |
| | whole | 63.81 (+2.92) | 61.14 (+0.24) | 60.90 |
| | pair mean grey | 21.10 | 19.65 | |

(Today's pair values are 14.00 and 21.10 where this page's earlier rows say 14.70 and 21.12: the tree moved between the two readings; this lane's before and after are the same binary and flags.)

**Why Empire Climb does not move, and why `mall` does.** A census of the tower circuit's submeshes within 250 units of the grid (372): 337 overlap no light, the road's overlap 0, 1, 2, 3, 4 or 6, and one
`fc06_lambert_simple` building overlaps all eight; no road draw loses a light to the cap (the scratch build changes no pixel of the frame). On `mall` (243 submeshes within 200 units of the grid
`(671, 1330)`, the eight lights from ours at the pair's tick: `(661/681, 260-262, 1266-1408)`, two columns 20 apart) 21 overlap all eight, among them the road's own `fc16_phong_alpha_normal_specpow`
and `fc16_phong_alphaspec_normal_emissive` submeshes `7021`-`7023`, `7107`, `7108` (boxes `x 646-697`, `y 257-265`, `z` 1121 to 1435): the long road pieces sit within range of the whole grid, so the cap drops the
car 20 ahead and the player's own light (slots 7 and 0) there. That is `road_left`'s and `road_bottom_l`'s +9.5 and +19 halving.

**The order matters on `mall`** (same build, other insertion orders for the cap; whole-frame bias / `road_right` bias / pair metric): grid order `[1..7, 0]` +0.24 / +0.60 / 19.65; slots ascending
`[0..7]` +1.42 / +0.76 / 20.51 (`road_bottom_l` stays +18.7); descending `[7..0]` +1.22 / +5.26 / 20.06. Grid order is the one measured live on Empire Climb (above); **`mall`'s own order is inherited, not
read** (confidence 60: the same eight-car grid order, pole first and the player last, and the best fit of the three tried, which is evidence for it but not a read). The order after the start is still unread and does not
matter for the countdown frames the pairs hold (`2048.toml` titles both "grid before GO").

**What remains on Empire Climb's `road_right`** (+7.40 grey, +10.5/+6.4/+4.3 RGB): not the selection, not the sun, `scale * lm`, the bias, the specular or the `s.w` lobe (earlier sections). The light's
colour or gain, its range, or a term of the receiver's combine are the next candidates; the selection cannot be one.

**Against Omega: checked, not read here.** Omega's selector is already read (`ps4-omega-eu/engine-light.md`, "The pick", 85): the same first-six, with the light's box against the draw's bounding sphere.
Wired under "The per-draw selection, wired" below.

Confidence: the selection law 85 (unchanged); that it explains `mall`'s road overshoot 75 (one frame, one pair, a scratch encoding; the order is inherited); that it is not the cause on Empire Climb 85 (the census and the identical render agree).

## The light's gain against the original, measured (2026-12-08, lane `ec-light-gain`)

Claim tested: "zeroing one grid car's light in the original drops Empire Climb's `road_right` by the same amount as dropping that slot in ours (within 10 %)". **Result: false by a
margin that is small per light and clear in sum. Ours' lights add about 15 to 20 % too much to the road: with every light off ours matches the original to 0.9 to 2.6 grey, with them
on ours is high, and the all-lights contribution original / ours is 0.76 to 0.93 in linear light (means 0.81 / 0.84 / 0.89 over `road_right` / `road_left` / `road_bottom_l`), the same on R, G
and B (0.87 / 0.84 / 0.83 on `road_right`). Both single lights are low by about the same: slot 7 (the car 20 ahead) 0.79 to 0.86 on `road_right`, the player's slot 0 0.81 to 1.04. The
residual of ours over the original (`road_right` +6.2 grey) is 76 % the lights' excess in linear light; `road_left` and `road_bottom_l` about half.** A uniform weight on the light
term, not a colour, range or order error (positions, colour and range agreed with the live read already). Confidence 65: one pair, two boots per cell, windows of ten countdown frames,
a hold that races the producers (below) with a leak check that could not be settled by a patch.

**Method.** Vita3K v0.2.1 (4285), the Empire Climb pair's pose (`--event "2048 - Event 1"`, Retry, a burst of frames every 0.16 s; the HUD's first frame is the countdown's tick 0; the
window is the last ten frames before `grid_frame_s`, about 2.4 to 3.0 s into the countdown, where the grid stands still and the hull shake is patched out). The candidate list
`0x816aea60` (records `0x24` bytes, colour at `+0x0c`) is rebuilt by its producers every frame, so a thread added to `scripts/vita-2048-pair.py` (`--ram-hold-zero ADDR:LEN`,
`--dismiss-popup` for a save that shows the "new ship" popup over the map) polls `/proc/<pid>/mem` as fast as Python can (about 19 million polls per run) and zeroes the span whenever
it reads it non-zero. **This is racing the producers: zeroing their output after they submit and before the road draws, not patching them.** Evidence the light is gone from the frame:
the thread found the span re-written 721 to 794 times per run for one record (5,590 to 5,855 for the whole list) over the 130-frame burst, so the producers wrote it at about the frame
rate and each write was undone; the held-record runs move the road by the amount below and (idx 6) hold `road_right` to +-0.3 grey where the control moves +-0.8 to +-3.7. One record:
idx 6 (`0x816aeb44`, ours' slot 7), idx 7 (`0x816aeb68`, the player, ours' slot 0); the whole list (`0x816aea60`, 288 bytes; count stays 8). Ours: the pair's recorded flags at `93b1c8387`,
`empire-climb`'s `pair.json` copied and re-rendered with `hd_craft_engine_lights` skipping slots from an environment list (a scratch edit, not kept: one `.filter(|&slot| ...)` line).
Regions on the 960x544 frame: `road_left` 0,300,330,440, `road_bottom_l` 60,430,320,500, `road_right` 620,300,960,440; grey is BT.601 on the final PNG, linear decodes it as sRGB.

**Leak check (a frame where a producer's write reached the road draw would show the light in a "zeroed" cell).** The per-frame series (`series.py`) of the held runs: `road_right` in
idx 6 and idx 7 is flat apart from a one-time 5 to 8 grey step in the first frames of z6b (125 falling to 110, the held record not yet the producer's idx 6 while the list settles; the
window drops it). `road_bottom_l` in idx 7 has short positive excursions of 3 to 8 grey (z7a 89 to 94 in 3 of 13 frames, z7b 89.5 in 2) over an 85 to 86 base, which is the signature of
a partial leak or of another light's wander; the all-lights `none` cells drift smoothly (zall `road_right` 100.7 to 107.7), with no spike of a light's size (+30). A leak would raise a
zeroed cell and lower the drops, so the cells are also reduced by the **median** (robust to a few leaked frames): the ratios barely move (all-lights 0.86 / 0.93 / 0.76 linear against 0.84 /
0.89 / 0.81 by mean), so the verdict does not rest on a leaked frame. **Not settled by a patch:** the clean alternative, overwriting the per-ship `bl EngineFlare_SubmitVertexLight` at
`0x811c69e8` with nops the way the pair script nops the hull shake, was written and not exercised: in five boots the script's hull-shake probe found its bytes 0 times (the same
pre-existing intermittent failure that stalled five of the original boots; the guest window is there, the probe is not), so the option was dropped from the commit. Command to try it
later: add the site to `patch_hull_shake`'s list with `bl_bytes(0x811c69e8, 0x812726d6)` as its probe.

Cells (mean over the window, two boots each; each boot in brackets):

| Region (mean grey) | original, all lights | original, idx 6 zeroed | original, idx 7 zeroed | original, none | ours, all | ours, slot 7 dropped | ours, slot 0 dropped | ours, none |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `road_left` | 60.4 (60.0, 60.8) | 63.3 (65.2, 61.4) | 53.7 (54.0, 53.5) | 52.3 (52.9, 51.7) | 62.43 | 61.45 | 55.54 | 53.20 |
| `road_bottom_l` | 101.5 (101.0, 102.0) | 105.2 (108.2, 102.1) | 86.7 (87.5, 86.0) | 83.4 (84.9, 81.8) | 105.20 | 103.89 | 87.88 | 85.99 |
| `road_right` | 133.0 (134.2, 131.7) | 109.7 (109.5, 109.9) | 126.0 (125.7, 126.2) | 103.8 (104.0, 103.5) | 139.16 | 113.39 | 132.71 | 105.05 |
| whole frame | 84.25 | 81.25 | 79.95 | 74.29 | 82.70 | 78.19 | 77.65 | 70.52 |

Per-light drop of the region (all minus the one zeroed), original / ours = ratio, by mean; grey, then linear luminance (ratio by median in the last column of each cell where it differs):

| Light, space | `road_left` | `road_bottom_l` | `road_right` | whole frame |
| --- | --- | --- | --- | --- |
| slot 7 (idx 6), grey | -2.9 / +1.0 (noise: z6a +4.7, z6b +0.6) | -3.7 / +1.3 (noise) | 23.3 / 25.8 = **0.90** (median 0.85) | 3.0 / 4.5 = 0.67 |
| slot 7, linear | noise | noise | 0.0799 / 0.0934 = **0.86** (median 0.79) | 0.69 |
| slot 0, the player (idx 7), grey | 6.7 / 6.9 = 0.96 (0.98) | 14.8 / 17.3 = 0.85 (0.94) | 7.0 / 6.5 = 1.09 (0.89) | 4.3 / 5.0 = 0.85 |
| slot 0, linear | 0.0126 / 0.0137 = 0.92 (0.93) | 0.0368 / 0.0453 = 0.81 (0.89) | 0.0261 / 0.0250 = 1.04 (0.83) | 0.85 |
| all eight, grey | 8.1 / 9.2 = 0.88 | 18.1 / 19.2 = 0.94 | 29.2 / 34.1 = **0.86** (0.82) | 10.0 / 12.2 = 0.82 |
| all eight, linear | 0.0149 / 0.0177 = **0.84** (0.86) | 0.0442 / 0.0496 = **0.89** (0.93) | 0.0975 / 0.1199 = **0.81** (0.76) | 0.80 |

In red, green and blue on `road_right` (display values) the lights add, original / ours: 48.1 / 55.3, 22.2 / 26.4, 15.3 / 18.5. The residual of ours over the original in linear light, with all
lights +0.0046 / +0.0114 / +0.0296 (`road_left` / `road_bottom_l` / `road_right`) and with none +0.0018 / +0.0060 / +0.0072: the lights carry 61 % / 47 % / 76 % of it. The whole-frame row is
not a clean comparison: dropping a slot in ours also drops that ship's light on the hulls (the player's own and the field's), where zeroing the road's list does not touch them; and
the unlit `none` whole frame differs by 3.8 grey for the same reason, hull and sky terms the road list does not carry.

**What it says.** (1) Colour (equal channel ratios), the candidate list and the lights' positions and ranges are right; the strength of the road's light sum is about 15 to 20 % too high in
ours on all three regions. (2) Weighted by signal, the two lights agree with each other (slot 7 on `road_right`, the player on `road_bottom_l`, the regions where each shows most:
0.79 to 0.90 and 0.81 to 0.94), so these cells do not separate a light's gain from its falloff: equal ratios for a near and a far light, for every channel, point at a **uniform weight
on the light term** (the receiver's combine, `engine-light.md` above and the thread's candidate 2), more than at a range or per-vertex falloff, which would hit the far light more. The
small regions' scatter (the player 0.83 to 1.09 on `road_right`) is as wide as the gap, so a falloff difference is not excluded. (3) The sun, the selection and the unlit road are not
the residual; the unlit road agrees to 0.9 to 2.6 grey.

**Not done, and why.** A third boot per cell and the nop patch (above): the machine's load average was 50 to 75 for half the session and about half the boots stalled before the guest ran
(a Vita3K start failure that predates this lane, five of the last seven), so the two-boot cells are what finished; the commands below repeat one in about two minutes on an idle machine.
Slots 1 to 5 were not zeroed (they move the pair by under 0.1 in ours). A range-only or gain-only change in ours was not tried: a measurement lane does not tune our build.

Reproduce: `python3 scripts/vita-2048-pair.py --out DIR --walk --autopilot off --event "2048 - Event 1" --node 190 25 --dismiss-popup --burst 130 --boot-timeout 400 --load-timeout 700 --ram-hold-zero 816aeb44:12`
(idx 7: `816aeb68:12`; all: `816aea60:288`), then the regions' mean over the last ten frames before `grid_frame_s`. The script refuses the pair as a reference by design (a memory write is a
probe); its frames are the evidence. The raw captures are not kept in the repository: regenerate them with the commands above and the region means in this section.

**Against Omega: not checkable here.** Omega's engine light is the same law on the page that this one cites, but a live per-light zeroing needs a memory readout of its light list,
which shadPS4 does not give (no memory readout). Ours' gain on Omega is not measured against the original; the 2048 DLC and HD hulls take the same sum in ours, so whether a fix applies to
all three waits on Omega's own check.

## The per-draw selection, wired (2026-12-08, lane `light-select-wire`)

**Wired for 2048 and Omega.** A circuit's static submeshes each carry the box of their vertices (`Model::light_bounds`, `mesh::LightBound`); a vertex names its box in
`GpuVertex::quake` (bit 0 the Quake lift, the rest the box index plus one: all sixteen vertex inputs were taken, so the lane is shared). Each frame `oag_raceplay::light_select` builds, from the
frame's light list, a table of 8-bit masks, one per box: the first `draw_cap.count` (6) engine lights, in the order below, whose sphere reaches the box. The vertex stage reads the mask
(`spu_light.wesl`, `light_select_mask`) and `spu_light_sum` skips an unselected light among the list's first eight. The count and the overlap test are `Title` data
(`EngineLightLaw::draw_cap`, `oag_title::flare::DrawCap`). A count of 3 or 5 padded with a zero light is not modelled: a zero light adds nothing to the sum.

**Order: the grid's, `[1..7, 0]`** (the live read on Empire Climb above), generalised as the other craft in slot order and the player's last (`Race::engine_light_cap_order`).
After the start the original's list order is unread; ours keeps the grid's, **chosen, not measured**. A weapon or detonator light (appended after the engines) is not in the candidate
set we read and always passes, also chosen.

**Bound: the loader's vertex box of a static submesh** (equal to the authored `0x20`-byte bound where checked, `fc16` #996/#997); a node-bound (moving) submesh has no box and keeps every light.

**Result** (copies of the `2048-vita` pairs, 960x544, the pair's recorded flags, debug build; pair mean grey, ours against the original): `mall` 21.10 to **19.65** (whole-frame bias +2.92 to
+0.24, `road_left` +9.47 to +4.77, `road_bottom_l` +19.11 to +10.44, `road_right` +5.54 to +0.60); `empire-climb` 14.00 unchanged (`road_right` +7.40), the scratch build's numbers to the digit.

**Against Omega: ported.** Omega's `FUN_0165b890` is the same selector (`ps4-omega-eu/engine-light.md`, "The pick", 85) with the other overlap test (the light's box `position +- range` against the draw's
bounding sphere, `LightOverlap::BoxAgainstSphere`), so Omega's `draw_cap` is `6` with that test; its circuits are 2048's re-shipped and go through the same loader. The bounding sphere is the
loader's own (the vertex box's circumscribed sphere, as `DrawCall::bounds`), not an authored one: **chosen**. Omega pairs (wipeout_pc native port, 1920x1080, `--ticks 100`), pair mean grey:
`empire-climb-2048` 35.99 to 35.96, `queens-mall-2048` 42.22 to **42.60** (0.38 worse: those frames are 100 ticks into the race, where the order is the unread one, and the pair's error is
dominated by something else, 20 and more grey against 2048's). Not a fit target, a law read off the executable.

Confidence: the law on 2048 85 (unchanged), on Omega 85; the grid order 70 at the start, unknown in the race.

## The receiver combine read against ours (2026-12-08, lane `ec-light-gain`)

Asked: does the road's receiver explain the uniform 15 to 20 % excess above? **No: the combine and the vertex program's light law agree with ours; the excess is not there (confidence 75).**
`scripts/vita-usse.py disasm <data.psarc>:fc16_phong_Alpha_normal_SpecPow 21` (the vertex program that feeds fragment `#22`, 58 primary words): words 22-37 are
`L = light.position - world` (`add`, 22), `d2` (`dot`, 23), `rsq` (24), `L/d` (30), `N.L` (`dot`, 31), `max 0` (32), `* DiffuseVertexLight0diffuse` (`sa38`, 33), `rcp d` (34),
`1 - d * position.w` (`mad` with `sa46.z`, 35), `max 0` (36), and the product (37) written as the interpolant `o4/o6` (39-40, f16 to f32). Words 25-29 and 38 are the exp2 fog
(`sa36.w`, squared, `exp2`, `min`), not the light. That is the law of "The shader" above for one light with no further scale, bias or clamp above 1 on the light colour; the fragment's
word 20-21 (`docs/formats/2048-material-params.md`, "The term: the vertex light of permutation #22") adds it to the sum before `* D^2`, which is `authored = prelit_road + sun_road + spu`
in `shade.wesl`. Ours' `spu_light_sum` is the same expression per vertex (its only extra is the `256/255` RGBE round trip, 0.4 %, HD's). So no factor is hiding in the receiver's arithmetic.
What the program cannot show is what the engine uploads into `sa38` (diffuse) and `sa40.w` (read as `1/range`): the uniform's content is written by the upload that follows
`FUN_810373d4`'s selection. If that scales the colour or the reciprocal range (for instance a `1/range` taken from a different radius than the candidate's `Radius + off.w * calm`),
it is a uniform weight of this size and is invisible to a program read. **Next (read plus one live read, about 2 hours):** read the upload of `DiffuseVertexLight0diffuse` and
`DiffuseVertexLight0position` (the writer of the six-light uniform block from the selected candidates) in Ghidra, and read the values it uploads for the Empire Climb grid from
guest memory (colour and `w` of the first record) against the candidate list's `(3.0, 0.5, 0.1)` and range 29 to 31. No one-line shader change is proven: nothing was edited in ours.

## The upload of the light's uniforms read, and read live (2026-12-08, lane `2048-light-upload`)

Asked: does the engine upload `DiffuseVertexLight0diffuse` and `DiffuseVertexLight0position.w` as a function of the authored colour, intensity and range that carries a factor
(the 15 to 20 % excess in ours' road light above)? **No: the upload is a verbatim copy of the candidate record, and the guest's own uniform memory shows it (confidence 90).**

**The registration binds names to ids** (`Render_RegisterEngineParams`, `0x8101d068`, `0x8101dad8`..`0x8101dbe0`, via `EngineParams_RegisterSlot` `0x812f3f8c`): `DiffuseVertexLight0position`
is id `0x13` (type `0x1004`, a float4) through `DiffuseVertexLight5position` `0x18`, `DiffuseVertexLight0diffuse` is `0x19` (type `0x2003`, half) through `5diffuse` `0x1e`. So a push of id `0x13` and `0x19`
is the uniforms the programs read as `sa40` and `sa38`.

**The push is in every draw loop and the same in all seven** (`FUN_813b3fb0` after `0x813b516a`, `FUN_813b53f8`, `FUN_813b6b74`, `FUN_813b7fc4`; the sphere variants `FUN_813be044`, `FUN_813bb284`,
`FUN_813bc964`; decompiled 2026-12-08 headless, `FUN_812f3712` first opens the draw's uniform list for `9 + 2 * count + (hull flag)` entries). For picked record `k` (the pointers the
selectors return at `0x816aea48`): `FUN_812f37a2(list, 0x13 + k, record, 0x10, 4)` copies the record's **first 16 bytes unchanged**, position `xyz` and `1 / range`, into the command arena, and
`FUN_812f37a2(list, 0x19 + k, &half3, 8, 4)` copies a half4 made from the record's colour `+0x10`, `+0x14`, `+0x18` by a plain f32 to f16 conversion (round to nearest, the `+0x2000` branch is the
rounding) with the fourth half zero. There is no multiply, no intensity term and no second range anywhere between `VertexLight_AddCandidate` (`1.0 / range`, `0x8103731c`) and the arena, in any of
the seven loops (a search of each decompilation between the select call and the `0x13` push finds only the half conversion and pointer arithmetic). So **F is the identity: `position.w = 1 / range`
of the record, `diffuse` = the record's colour, to f16 precision** (`0.1` becomes `0.09998`, 0.02 %). The padding record (`0x816aeee4`, a count of 3 or 5 gets one) is all zero: position
zero, `w` zero, colour zero, a light the program sums to nothing.

**Read live** (Vita3K, `scripts/vita-2048-pair.py` with `OAG_SCAN_LIGHT_UPLOAD=1` and `--ram-read` of `0x816aea60`, `0x816aeee0`, `0x816aea48`, the Empire Climb grid after Retry, frame 19 at 1.76 s, boot 4 of 4; boots 2 and 3 stalled on the
"Sony Computer Entertainment presents" card for 400 and 600 s with nothing in the log, boot 1 was stopped by hand, so one of four started the way the earlier lanes saw: the intermittent start failure).
The candidate list at the same grab (`0x816aea60`, count 8): positions `(274.9, 5.87, 1355.6)`, `(294.8, 6.22, 1335.8)`, `(275.7, 6.50, 1316.0)`, `(294.9, 6.78, 1295.9)`, `(275.1, 7.44, 1276.1)`,
`(295.8, 7.87, 1256.3)`, `(274.9, 8.06, 1235.1)`, `(296.4, 8.59, 1215.2)`; every colour `(3.000, 0.500, 0.100)`, `1 / w` (the range) 30.23, 30.71, 30.13, 30.04, 29.33, 29.35, 29.77, 30.96, owner `-1`
(so the earlier read stands, and the ranges are inside ours' 29.5 to 30.6 plus the jitter). The picked-pointer array `0x816aea48` held records `[6, 7, 7, zero pad, 4, 5]`' addresses, the last draw's
pick. A scan of the guest window for the three halves `0x4200 0x3800 0x2e66 0x0000` found 13,886 places, in the command arena from `0x702000e0`: each is `colour half4 (00 42 00 38 66 2e 00 00)`
next to a 16-byte `(x, y, z, w)`, e.g. `(294.98, 6.15, 1335.8, 0.03257)` beside the record of the second car `(294.8, 6.22, 1335.8, 0.032559)` (one frame apart: the flare's jitter moves a light by a few
tenths and its range by a few tenths), and a run of three lights followed by 16 zero bytes where the pad goes. The eight f32 colours at `0x816aea70` + 36 k are the records themselves. **The uploaded
colour is `(3.0, 0.5, 0.0999756, 0)` and the uploaded `w` is `1 / range` of the record: the same numbers ours uses** (`ERA_2048` base `(3.0, 0.5, 0.1)` times `1 + gain * blend`, blend zero at rest).

**What this rules out and what it leaves.** Out: a scale on the colour, a second range, a gain at the upload (candidate 2 of the thread, confidence 90). Not out of the 15 to 20 %: the program's own
arithmetic in its input, which is not the part both sides share. Two things in vertex program #21 that ours differs on and nobody has measured: **(1) the program never normalises `N`**: words 15 to 17
(`pa6`) are the attribute's transform by three rows (`sa48`, `sa44`, `sa36`), and word 31 is `dot pa6, L` with `L` normalised by the `rsq` (words 24 and 30), so the term is `|N| * cos` where ours'
`spu_light_sum` normalises (`normalize(normal)`). A road whose world normal is shorter than 1 (a stored normal of length under 1, or a world matrix with scale) is lit `|N|` times
as strongly in the original. **(2) the arithmetic is f16** (`add.f16`, `dot.f16`, `rsq`, `mul.f16`): the world position `pa0` is packed to f16 (word 21) and the light position `sa40` is packed to f16
(secondary word 3) before the subtraction, at a magnitude of 1,300 (spacing 1.0 in `z`) and 290 (0.25 in `x`), so `L = light - world` carries up to half a unit of rounding per axis against a distance of
10 to 30. That is noise that averages out in the sum over a draw's vertices rather than a bias (not measured: it needs the f16 evaluation of the program over the road's vertices). Ours' light is per vertex too
(`mesh.wesl` line 172, `out.spu_light = spu_light_sum(...)` in the vertex stage), so the thread's candidate 3 as worded (the original per vertex against ours per pixel) is void: both interpolate.

**Against Omega: checked, applies, not wired as a factor (there is none).** Omega's bind copies the first `0x20` bytes of each picked record into the constant block as `(position, 1 / range)`
and `(colour, range)` unchanged (`ps4-omega-eu/engine-light.md`, "The bind", 80), which is the same copy; the only difference is the colour's width (Omega keeps f32, 2048 f16) and the range
travelling a second time in Omega's second vector. A scale there would show on Omega's shader read, and the page records none. Confidence 75 (a read, no live read: shadPS4 gives no memory).

| Address | Name | Confidence | Evidence |
| --- | --- | --- | --- |
| `0x810373d4` | `VertexLight_SelectForBox` | 88 | Decompiled in full: walks `0x816aea60` in order, keeps records whose owner is the argument or `-1` and whose sphere overlaps the box (`param_1`: centre `xyz`, half extents `+0x10`), stops at six, pads a count of 3 or 5 with `0x816aeee4`, returns the pointer array `0x816aea48`. Four draw loops call it. |
| `0x81037524` | `VertexLight_SelectForSphere` | 88 | The same over a sphere (`param_1[3]`); three draw loops call it. |
| `0x816aea48` | `g_vertex_light_picked` | 85 | The returned array of record pointers, six slots, read live (all six pointers in the candidate list or the zero pad). |
| `0x816aea60` | `g_vertex_light_candidates` | 88 | `0x24`-byte records, 32 of them; read live on the grid (eight records, layout as `VertexLight_AddCandidate` writes it). |
| `0x816aeee0` | `g_vertex_light_count` | 88 | The count `VertexLight_AddCandidate` increments (limit 32); 0 outside the frame's submissions, 8 mid-frame on the grid. |


## The road's normal length measured: candidate (1) ruled out (2026-12-08, lane `2048-road-normals`)

Asked: are 2048's road vertex normals short (|N| 0.8 to 0.9), so that the original's un-normalised `dot pa6, L` in program #21 lights the road `|N|` times as strongly as ours' `normalize(normal)`?
**No: the stored road normals are 0.9945 long on average, 0.5 % short, and no road material has a normal under 0.987 (confidence 90).** The 15 to 20 % excess is not this (the effect is 0.5 points of it).

**Format.** The normal is three signed bytes `byte / 127.0` at `+0x0c` (`oag_rcs::rcsmodel::psp2::unpack_normal`, `rcsmodel/psp2.rs`). A byte-quantised unit vector is at most 1.0 long and a few tenths of a percent short
after rounding each axis, so the mean sits at 0.994 to 0.995 and the minimum at 0.987 on any model. Ours decodes the same bytes the vertex program sees; the original's attribute is the same three bytes.

**Census** (example `crates/rcs/examples/psp2_normal_census.rs`, over `data/art/published/environments/tower/track.rcsmodel` of the PCSF00007 base package, every submesh by material, raw |N|):

| Material (Empire Climb `track.rcsmodel`) | Vertices | Mean | Min | Max | below 0.97 |
| --- | --- | --- | --- | --- | --- |
| `fc16_phong_alpha_normal_specpow` (the road's) | 18,927 | 0.9945 | 0.989 | 1.000 | 0 |
| `fc16_phong_alphaspec_normal_emissive` (the road's) | 1,490 | 0.9941 | 0.989 | 0.999 | 0 |
| `fc18_phong_alpha_tintspec_normal_specpow` | 5,095 | 0.9947 | 0.988 | 1.000 | 0 |
| `fc12_phong_simple` | 40,099 | 0.9947 | 0.987 | 1.000 | 0 |
| `fc06_lambert_simple` | 416,945 | 0.9953 | 0.987 | 1.000 | 0 |

Every material of the file lies in mean 0.993 to 1.000, min 0.987; no vertex of the file is under 0.97 raw. Other circuits are the same: Altima, Arena, Bridge, Cathedral, Mall, Park (native) and the DLC1 circuits in the base package (Anulpha Pass,
Chenghou Project, Moa Therma, Vineta K) all mean 0.994 to 0.996, min 0.987. The DLC `dlc1.psarc` itself ships no `track.rcsmodel` (the DLC1 circuits are in the base package under `DLC1/environments/`).

**Through the node's matrix** (the program's `pa6` is the attribute times three rows of the draw's matrix, so a scaled node shortens or lengthens it): the same census with each submesh's node bind matrix applied leaves every
`fc16`, `fc18` and `fc12` road material of Empire Climb at 0.994 to 0.995 (rotation only); the matrices that scale (0.66 to 1.44 on the world `|N|`) sit on `fc06_lambert_simple` (380 of 416,945 vertices), `fc05_simplecolouremissive` (70) and
`fc06_effects_vscroll_emissive_alpha` (60): props and scrolling effects, not the road. A bind matrix is the file's own number, not necessarily the matrix the draw uses (`docs/formats/2048-animation.md`, "The bind matrices leave the pivot out"), so this is a bound on the static road, which is baked in world space (`SubMesh::node` is `None` for a static submesh).

**Ours** normalises twice and the original never does: `mesh/rcs/psp2.rs` renormalises after the bake's inverse transpose (`normalize_or_zero`), and `spu_light_sum` (`spu_light.wesl`) normalises again. Against 0.9945 that is a 0.55 % difference in the diffuse term, an order of magnitude under the 7 to 24 % gap; nothing was changed in ours
(dropping both would move the road 0.5 % and is not worth the title branch). Fragment #22 normalises nothing of the light, as the earlier read says.

**Against Omega: checked, applies (same reader), nothing to change.** Omega's re-cooked `data00.psarc` `Data/environments2048/{tower,mall}/track.final.rcsmodel` decode through the same `psp2` reader to the same 0.994 mean and 0.987 minimum on `fc12`, `fc16`, `fc18` and `crowd_diffuse_normal`. The Omega road program's own normalisation was not read here (not checked; it would move the term by 0.6 % at most).

**What is left of the 15 to 20 %**: candidate (2), the program's f16 arithmetic (world position and light position packed to f16 at |z| about 1,300 before the subtraction), is the next unmeasured term.

## The road program's f16 arithmetic evaluated over the road: candidate (2) ruled out (2026-12-09, lane `2048-road-f16`)

Claim tested: "the 2048 road program's f16 arithmetic (world and light positions packed to f16 at about 1,300 in `z`) accounts for N points of the 15 to 20 % road light excess on Empire Climb
`road_right`". **Result: on `road_right` N is about 2 to 3 points (R 0.982 share-weighted over its two lights, 0.974 with the un-normalised `N`) out of roughly 19 (all-eight linear 0.81), in the right direction (the
original dimmer than ours) but small; over the whole road's eight lights N is 0.0 +- 0.2. f16 is a minor contributor, not the cause: "not the main cause" confidence 85, "2 to 3 points on `road_right`" about 70
(share-weighted from the measured per-light drops, not projected through the camera).** Falsifier written before the run: R = sum(f16 law) / sum(f32 law) outside 0.80 to 0.90 (the excess's size) and inside 0.98 to 1.02 means
"not the cause"; R came out 0.9987 to 1.0003 combined.

**The program is the six-light variant, and the f16 block is the same as #21's.** The road's materials (`fc16_phong_Alpha_normal_SpecPow`, 86 programs) carry the light count in the program: #21 is the
one-light variant (secondary 4 packs), the six-light ones are #29 to #31. `vita-usse.py disasm ... 31` (101 primary words, 16 secondary): the world position `i1` (f32, matrix rows `sa0` to `sa12`, words 6-9)
is packed to f16 **once** (word 10, `pck.f16.f32 o6.xyz, i1.xyz`); each light's position is packed to f16 in the secondary (words 1, 3, 5, 7, `pck.f16.f32 ... sa40.xyzw, sa42.xyzw` and kin);
per light `L = light - world` is `add.f16` (words 22, 25, 31, 34, 40, 55), `d2` is `dot.f16`, then `rsq` and `rcp` (f16), `L / d` is `mul.f16`, `N . L` is `dot.f16` of `o16` (the f16
`N` through three f16 matrix rows, words 11-13, never normalised), `max.f16 0`, the falloff is `mad.f16 d * -w + c15.y` with `max 0` (word 44, 59), and the six products are summed by
`mad.f16` chains against the six f16 diffuse colours (words 75-80), then written as `pck.f32.f16`. That is the per-light law of "The shader" and "The receiver combine read against ours",
every operation rounded to f16 after a world position quantised to the f16 grid. `patch-v104`'s `data1.psarc` and `data2.psarc` ship their own copy of the material; program #31 disassembles
identically (md5 of the listing equal in base, `data1`, `data2`).

**Evaluation.** The road's triangles (`tower/track.rcsmodel` of the PCSF00007 base package, the `fc16_phong_alpha*` submeshes, 16,753 triangles, all static so already world space; `crates/rcs/examples/psp2_road_dump.rs`)
against the eight lights of the grid's live read (the positions and ranges of "The upload of the light's uniforms read, and read live"), each light evaluated alone, weight = triangle area / 3 per corner
(the interpolated vertex term integrates to that). Sanity: 142 to 196 road corners lie within each light's range, so the lights stand over this road in the model's own space. Three evaluations
(`scripts/vita-road-f16-eval.py`), each as R = sum(variant) / sum(ours' law: `normalize(N)`, f32):

- **A**: only the world and light positions (and `1 / range`) packed to f16, everything else f32 (the claim as worded).
- **B**: every operation above rounded to f16 (`numpy.float16`, round to nearest even; `dot` as three rounded products and two rounded adds): an upper bound on the f16 ALU, whatever Vita3K does with `.f16` results.
- **N**: B with the normal left un-normalised and stored as `byte / 127` (the program's actual `N`).

Each with the light at its read position (R at rest) and with 32 random offsets of +-0.5 on each axis (the flare jitters a light by tenths per frame and the pair averages ten frames; the position pack
is a fixed shift per light, not per-vertex noise). Per light, R at rest / mean over the jitter (sd), A and B differ in the fourth decimal:

| Light (grid idx) | A at rest | A, jittered | B, jittered | N, jittered |
| --- | --- | --- | --- | --- |
| 0 | 0.995 | 1.001 (0.008) | 1.001 | 0.993 |
| 1 | 1.000 | 1.001 (0.003) | 1.001 | 0.993 |
| 2 | 1.000 | 0.999 (0.002) | 0.999 | 0.991 |
| 3 | 1.000 | 1.000 (0.004) | 1.000 | 0.993 |
| 4 | 1.001 | 1.001 (0.001) | 1.001 | 0.994 |
| 5 | 1.005 | 1.004 (0.001) | 1.004 | 0.996 |
| **6 (ours' slot 7, the light that carries 23 to 26 of `road_right`'s 29 to 34 grey)** | **0.978** | **0.975 (0.003)** | **0.975** | **0.968** |
| 7 (the player) | 1.006 | 1.010 (0.006) | 1.011 | 1.004 |
| **all eight** | **0.9987** | **1.000 (0.002)** | **1.000** | **0.992** |

Two seeds of the jitter agree to 0.004 on every row (light 0 is the widest, 1.0009 against 1.0047). **Reading.** (1) The f16 packing and arithmetic move the road's light sum by 0.0 +- 0.2 points in total: rounding errors of the
quantised positions (1.0 in `z`, 0.25 in `x`) have both signs and cancel across the road's vertices. Whole-program rounding (B) adds nothing to A, so the f16 ALU is not a source however Vita3K
rounds. (2) Light 6 alone is 2.2 to 2.5 points low in the original: a deterministic shift of that light's quantised `z` against the road's grid. It is the same direction as the excess (ours too bright), and
it is the light that carries 23 to 26 of `road_right`'s 29 to 34 grey (the player's slot carries most of the rest): weighted 0.8 x 0.975 + 0.2 x 1.010 = 0.982, **about 2 points of `road_right`'s roughly 19
(all-eight linear original / ours 0.81)**. For that light the measured original / ours is 0.86 (median 0.79), so f16 is about 2.5 of its 14 to 21 points. (3) The un-normalised `N` costs a further 0.7 to 0.9 points, the earlier section's
0.5 %, and also dimmer. Together f16 and `N` give 1.000 x 0.992 = 0.992 on all eight lights (about 1 point of the 15 to 20 over the whole road) and 0.982 x 0.992 = 0.974 on `road_right` (about 3 points). The rest, 15 to 17 points, is unexplained. Not modelled: the sum's
`mad.f16` accumulation of six lights (rounding of a sum of up to three values near 3.0 at spacing 0.002, 0.1 %); which lights the draw picks per box (the evaluation takes each light on every vertex in its range).

**A clamp on the light sum is not it either.** Asked on the way, because the red colour `3.0` can push a vertex's sum above 1: summing the eight lights' f32 terms at each road corner, 12.1 % of the red
energy sits above 1.0 (12.4 % of the lit area), none above 2.0, and none of green or blue. A saturation at 1.0 would take 12 % off red only; the measured excess is equal in R, G and B (0.87 / 0.84
/ 0.83 original / ours), so a clamp does not fit that signature (and neither program writes one: `pck.f32.f16` of an unclamped f16 sum). Not read in fragment #22's words beyond the earlier section's.

**Against Omega: checked, differs (f32).** `gcn_dump data05.psarc data/environments2048/shared/objectlibrary/materials/fc16_phong_Alpha_normal_SpecPow.rcsmaterial --at 0x4484` (the one-light vertex program,
114 instructions, `DiffuseVertexLight0diffuse`/`position` in its constant buffers): `L = light - world` is `v_sub_f32` (`0xa8`, `0xb4`, `0xbc`), the sum of squares `v_mac_f32`, `v_rsq_f32` at `0x100`, 87
`_f32` instructions and no f16 operation or pack in the listing (`data00.psarc` carries the same layout). So Omega's road light has no half-precision position or arithmetic: the 2 to 3 points above are a
2048-only term, and Omega's own road light is f32 as ours is (confidence 80, one program read).

Reproduce (about 1 minute, under a memory cap):

```sh
cargo run -p oag-rcs --example psp2_road_dump -- <PCSF00007 base PSP2/data.psarc> data/art/published/environments/tower/track.rcsmodel fc16_phong_alpha road.bin
systemd-run --user --scope -q -p MemoryMax=8G -p MemorySwapMax=0 python3 -I scripts/vita-road-f16-eval.py road.bin --jitter 32 [--seed 7]
```

### Ours' light colour at the pair's tick read: candidate ruled out (2026-12-09, lane `2048-road-f16`)

Asked: is ours' per-light colour `base * (1 + gain * boost_blend)` above the original's `(3.0, 0.5, 0.1)` at the pair's frame (a factor 1.15 to 1.2 would be the whole excess)? **No: the factor is 1.0 (confidence 85, a code read, no run).**
`engine_light::record` (`crates/raceplay/src/engine_light.rs`) takes `boost_blend` from `Flame::boost_blend` (`crates/fx/src/exhaust/hd.rs`), which `Flame::advance` sets to 1.0 only when `boosting` is true and otherwise decays by
`(1 - THRUST_CHASE_RATE)^2` per tick from its initial 0.0. The pair's recorded flags (`--race --event "2048 - Event 1" --ticks 183`, no scripted input, no boost pickup on the grid) never boost, so `b` stays 0.0 and the colour is
the era base `(3.0, 0.5, 0.1)`, the wander is not calmed (`1 - blend = 1`), and the colour matches the original's live read to the digit. Not run: a print of the uploaded colour at tick 183 (it would show 3.0 / 0.5 / 0.1 by this read;
add a `tracing::debug!` in `record` to confirm).

Next candidates, still unmeasured, ranked against the signature (light only, equal in R, G, B, equal for near and far lights, unlit road agrees):
(1) the stage after the lit sum: `shade.wesl` near line 1790 ("the result is saturated, the stand-in for HD's exposure stage") and the pair's `--hold-exposure 1.15`: check whether exposure or the saturation sits on the sum with the light
in it for ours and where the original's tonemap acts on a vertex-lit road, read, about 1 hour; (2) a capture of the original's candidate list at the pair window (2.4 to 3.0 s, `0x816aea60`), whose colour and ranges were read only at 1.76 s, about 1 hour.
A first look at grey against grey (original vs ours on the pair's `road_*` regions, binned by the original's grey) is inconclusive: binning by one image's value regresses to the mean in both directions.

### The stage after the lit sum read: not the cause, but the earlier gain ratios used the wrong inverse (2026-12-09, lane `2048-road-f16`)

Asked: does the exposure or tone stage after the lit sum (`--hold-exposure 1.15`, `wo_composite`) make ours' light too strong? **No for the stage; yes for the earlier measurement's decode: the 0.76 to 0.93 ratios in "The light's gain against the original, measured" were taken through an sRGB decode, while the frame's
real encode is the composite's `out = sqrt(e * L / (1 + L) + ...)`, `e = E * main`. Inverted through it (confidence 55: region means of grey standing in for pixels, no per-pixel frames kept), the all-lights contribution original / ours is 0.845 on `road_right`
(0.823 by the sRGB decode), 0.873 on `road_left` (0.853), 0.932 on `road_bottom_l` (0.905): the excess is 2 to 3 points smaller than recorded, 15.5 / 12.7 / 6.8 % in `main` space.** Slot 7 on `road_right` 0.889 (0.860).

**The stage is the same on both sides.** `shade.wesl` near line 1790 only comments the gamma-target saturate on the HD path; 2048's race draws into `SceneStore::Squared` and the composite (`crates/post/shaders/wo_composite.wesl`, `fs_composite`) is the law of `exposure.md`
("The law") applied to the whole `main`, light included, so there is no per-term exposure to misplace. The original's frames are Vita3K's, where the hardware's adaptation does not run (`exposure.md`: "hardware adapts where Vita3K does not", 75), so `E` is the
same constant in the all-lights and zeroed cells, and the pair holds ours at 1.15: the unlit road confirms it (ours / original `main` luminance 1.014 to 1.036 over the three regions, 0.9 to 2.6 grey). A wrong `E` would show in the unlit road first.
Method: invert `out` per region mean grey `g`: `Lo = (g/255)^2`, `L = (Lo + sqrt(Lo^2 + 4 Lo)) / 2` (the grey case of `Lo = L^2 / (1 + L)`), contribution = `L(all) - L(none)`, on the table's cells (original 60.4 / 52.3, 101.5 / 83.4, 133.0 / 103.8; ours
62.43 / 53.20, 105.20 / 85.99, 139.16 / 105.05). Not modelled: the bloom term, the vignette (the road regions sit low in the frame where `w` is small), the mean of a nonlinear function over a region (a per-pixel inversion of regenerated frames would replace this).

What is left: 12.7 to 15.5 % excess in `main` on the two bright regions, light only, equal across channels, f16 and `N` taking 1 to 3 points of it. Next, ranked: (1) the original's candidate list in the pair window (colour and ranges at 2.4 to 3.0 s; capture, Vita3K, about 1 hour);
(2) per-pixel frames regenerated with the pair script's `--ram-hold-zero` cells, inverted through the composite, to replace the region-mean estimate (capture, about 2 hours).

## Node-bound and skinned draws never select (2026-12-23)

The box selector is not called for a circuit draw whose mesh object is node-bound (`+0x0b == 2`) or
skinned (`3`), so those draws take no engine light either. Addresses, confidence and what was seen:
[`weapon-lights.md`](weapon-lights.md), "Which draws take them".

## The blue lines along an HD-era hull's fins are this light (2026-12-24, lane `fin-lines`)

Wipeout 2048 shows pulsing blue lines along the inner fin edges of an HD-era craft (Feisar HD on `DLC1\Vineta_K`).
No hull material draws them: they are the HD-era engine light (`(4, 10, 40)`, `Distance 0.8`, `Radius 1.0`) on the
hull, and the pulse is its range wander, `Radius +- 1.0` redrawn each flare update. Confidence 90 (measured in ours
against the original's frames). Ours draws them through the law on this page; nothing is missing.

Pinning ours' wander with `OAG_DEBUG_ENGINE_LIGHT_D` on the posed speed-pad frame: `-1` (range 0) no lines, `0`
(range 1) faint, `1` (range 2) the original's lines. Bright blue pixels (`b > 0.35`, `b - r > 0.15`,
`b - g > 0.05`) in a 190x90 box at `+385+365` of a 960x544 frame, at tick 1: 184, 486, 1242.

| Frames | Counts |
| --- | --- |
| ours, ticks 1 to 30 | 125 to 1199, over 600 on 13 of 30 |
| original, 8 field frames 0.53 s apart | 180 to 1123, over 600 on 4 of 8 |

**One still can be dark**: at `--ticks 0` of the posed speed-pad frame ours draws a short range (188 pixels, and 1439
with the wander pinned at `1`), so compare this craft over several ticks. The hull's `emissive_bloom` triangles sit at
its trailing edge and cockpit, not along these lines.

The other titles, ours only (no original frames compared here). **Omega: ported.** Its Feisar shows the same lines in
a moving race on `01_vineta_k` with the wander pinned at `1`, and none at `-1`. **HD: checked, differs.** Its wander is
`0.1` ([renderer.md](../ps3-hdfury-eu/renderer.md)), and pinning it at `-1` or `1` leaves a faint blue on the same
edges that barely changes, so HD has no comparable on-off pulse in ours. Whether HD's original shows one is unread.
