# Zone Battle's bar effects: the material law and the HUD that drives it

2026-12-22. Program `/hdfury/EBOOT-ps3-hdfury-eu.elf`, TOC `r2 = 0x008ad4d8` for every
function here (Ghidra often picks another; literals were resolved with `scripts/ps3-toc.py`
and by reading the ELF). Static reading, checked against the frames and the boost film of
the one-boot set in [rpcs3-capture.md](../../../reverse-engineering/rpcs3-capture.md), "Zone
Battle". Widgets and layout: [hd-hud.md](../../../formats/hd-hud.md#zone-battle).

## Functions

| Address | Name | Confidence | What it does |
| --- | --- | ---: | --- |
| `0x0004af20` | `ZoneBattleHud_BindEffects` | 85 | hands each effect model's `Colour`, `Flow_Speed` and `Brightness` a pointer into the HUD object, through `Material_BindInstanceParamPointer` (`0x00677018`) |
| `0x0004d680` | `ZoneBattleHud_Update` | 78 | the HUD's frame: steps the bar by one of the two below, then writes the end effects' alpha |
| `0x0004a058` | `ZoneBattleHud_StepSpend` | 88 | while `+0x174` says a spend plays: the bar runs out into its end |
| `0x0004a8d8` | `ZoneBattleHud_StepBar` | 88 | every other frame: the bar's length, the hold, the fade and the full bar's pulse |
| `0x001ba398` | `ImageModel_RenderToTexture` | 80 | draws the widget's model into a picture of its own |
| `0x001ba6e8` | `ImageModel_Draw` | 80 | lays that picture over the HUD |

## The material: `nitrogauge_new`

Fragment block `#2` (`Ambient`; `scripts/ps3-microcode.py fp-file <file> 2`), read instruction
by instruction, confidence **88**. `t` is `time`, `C` is `Colour` (`0x02ab9f07`), `f` is
`Flow_Speed` (`0xe09f52a1`), `p` is `0x0bccf172` (authored 1.0, name unread), `G` is unit 1
(`nitro_gauge_glow`), `M` unit 0 (`nitro_gauge_mask`):

```text
s   = 0.05 f t
n0  = G(u - 0.05 t, 4 (v - s)).a
n1  = G(u, v + s).a
n   = G(0.18 (u + n0), v + 0.15 n0 + n1).g
rgb = C < 0.5 ? 1 - (1 - n) / (2 C) : n / (2 (1 - C))      per channel (a vivid light)
a   = M(u, v - 0.32 p).r
```

So the texture's grey is stretched by the colour's **headroom**: a channel at 0.98 multiplies the
noise by 25, one at 0.92 by 6.25. That is why BOOST's near-white `(0.92, 0.98, 0.98)` reads as
cyan and ABSORB's `(0.92, 0.98, 0.94)` as green.

Block `#5` is the same law with fog; the others light it. Which block the original picks was not
watched; `#2` is the one whose colours the frames show (70 for the pick).

## The rays: the HUD's `lightbarrierframeglow`

Block `#2`, confidence **85**. `T` is the one picture (`lightbarrier_glow_hud_new`), `uv0`/`uv1`
the two halves of the vertex's `float4`:

```text
c   = T(uv0.x + Speed t, uv0.y).rgb
rgb = Brightness * (c < 0.5 ? 1 - (1 - C) / (2 c) : C / (2 (1 - c)))
a   = Brightness * c.r * |N.V| * T(uv1).a                 blended SRC_ALPHA, ONE
```

The Amphiseum's scenery ships another file of this name whose block `#2` declares the same
parameters and picture. **Checked, applies, not wired**: this engine draws the law only on a model
made of these two programs alone, which is every HUD effect file and no circuit. That chunk keeps
its present draw until it is paired against the original on its own.

### What `V` is in the original: vertex block `#2`

Read from the same file (`scripts/ps3-microcode.py vp-file <file> 2`, 13 instructions),
2026-12-22, confidence **88** for the instructions. The rays' `N.V` is taken in **object space**:
`o[TC2]` is the vertex normal untouched, `R0 = v[0] * c[210] + c[211]` the object-space position,
and `o[TC1] = c[209] - R0`. Only `POS` goes through the matrix (`c[0..3]`). `c[209]` is parameter
`0x3466fc0e`, `eyePositionWorldSpace`. No model matrix touches `N` or `V`.

`V` is normalised before the `N.V` (fragment `@0x11`..`@0x12`, `DP3` and `DIVSQ` on `f[TC1]`), so a
far eye does not saturate it.

**The picture's draw binds its own eye; it is not left over from the race.**
`ImageModel_RenderToTexture` draws through `FeModel_DrawAtOrigin_q` (`0x003be688`, call at
`0x001ba55c`), which points engine parameter 4 (table `+0x98`) at its own buffer
(`stw r6,0x98(r9)` at `0x003bec74`, `r6 = state+0x310`, count 1), beside `viewProj` (`0x003bec34`)
and `view` (`0x003bec54`). The value is the inverse translation of the view matrix on top of the
view stack, `w = 1`. A widget with no camera of its own pushes a copy of the previous view and only
replaces the projection, so the eye is the origin if that view is the HUD's identity. Confidence 85
for the binding; 70 for the origin (the model is placed in front of the origin and is visible, the
matrix under it was not read).

What is **unread** is whether the per-node draw (`0x003e9ea0`, the compiled ops) moves that eye into
the node's object space. Neither answer fits every frame:

| `c[209]` as the rays see it | Spend frames (film 28, frame 30) | Full bar (frame 06) |
| --- | --- | --- |
| The origin, unmoved | outline gone, as the original | rays mesh flat in `z = 0` with normals `(0, 0, 1)`: `\|N.V\| = 0`, no rays, but 06's beads stand past the panel edge and a render without rays has none |
| Moved by the node's transform (a true view vector, what this engine does) | white outline, which the original has not | matches |

- Mean `|N.V|` with the origin, unmoved: BOOST and ABSORB meshes 0.39, the hex 0.02, the full bar 0.
- Over a grid of eye positions from -800 to 800 on each axis, the mean `|N.V|` of the full bar's
  mesh exceeds the spend meshes' by at most about 0.4 (0.87 against 0.48).
- A live read did not get there: three RPCS3 frame dumps of a Zone Battle full bar with
  `hd-draw-dump.py` held neither this program nor `nitrogauge_new`'s.

## The widget

`ImageModel_RenderToTexture` draws the model into an off-screen picture through a camera of one
radian vertical field of view (`2 atan(tan 0.5)`, `0x008ad704` = 0.5), and `ImageModel_Draw` lays
it over the HUD with `Prim_SetBlendMode(widget+0x254)` and the colour word at `+0x1ec`.
`BlendMode="add"` is mode 1, `ONE`, `ONE` (handler table `0x005e5e04`), so **an `add` widget's
alpha does nothing**: the full bar, the hex and every ray ignore it. A widget with no `BlendMode`
is mode 4, `SRC_ALPHA`, `ONE_MINUS_SRC_ALPHA`: the BOOST and ABSORB bodies, which therefore cover
the label under them and fade by alpha. Confidence **85**; film 28 shows both.

## What the HUD binds

Constants written by the constructor (`0x0004b870`..`0x0004b9e4`, floats
`0x008a651c`..`0x008a6534`), confidence **90**:

| Models | `Colour` | `Flow_Speed` | `Brightness` |
| --- | --- | --- | --- |
| Full, its rays, Trigger (hex) | `+0x50` = (0.753, 0.839, 0.843) | `+0x48` | `+0x88` |
| Absorb and its rays | `+0x60` = (0.92, 0.98, 0.94) | `+0x44` | `+0x88` |
| Boost and its rays | `+0x70` = (0.92, 0.98, 0.98) | `+0x40` | `+0x88` |

## The update

`W` is `AttackBarLeft`'s width (`+0x160`, 470), `cap` its end's (`+0x164`, 80). Constants from
the TOC: `0x008a64c4` = -0.05, `0x008a64dc` = -10, `0x008a64d0` = 0.64375 (a double).
Confidence **88**.

**At rest** (`ZoneBattleHud_StepBar`), `frac` the fill:

- length `d` (`+0x170`) eases: `d += 0.05 (10 cap frac - d)` a frame; past the cap the body is
  `0.64375 (d - cap)` wide and the cap follows it;
- `Flow_Speed` = `2 frac`;
- hold (`+0x8c`) runs down; over 1 s left, rise (`+0x84`) counts up to 1; from 1 s on the end
  effects' alpha is the hold itself, and at 0 they are hidden;
- a full bar shows Trigger and Full, and `Brightness = 2 cos(phase) + 3`, one turn a second;
- a part bar hides Full, shows Trigger from the spend threshold (0.1) up, and `Brightness` falls
  by `dt` to 1. While an end effect fades it is **multiplied by the hold every frame** instead, so
  the rays are gone well before the body;
- the strip's tint is `0x64ffffff` below the threshold, `0xffffffff` at it.

**A spend** (`ZoneBattleHud_StepSpend`; `+0x174` at least 1 is an absorb, else a boost):

1. Trigger and Full are hidden, both ends' `Flow_Speed` freeze at the bar's, and the strip turns
   `0xff10e0f9` (boost) or `0xff64ff64` (absorb).
2. The strip's tip slides to its end at `2 W` a second.
3. There, the end's effect is shown and its rise counts up; the far half's body, then the near
   half's, runs out at `2 W` a second.
4. With both gone the hold is set to 2.0 s and the bar is at rest again.

A full bar takes 1 s to run out, so its effect stands about 3 s; the body's alpha is
`min(4 rise, 1)`.

## The strip's geometry

`+0xcc` is `AttackBarLeftEnd`, `+0xc8` `AttackBarLeft`, `+0xd0` `AttackBarRight`, `+0xd4`
`AttackBarRightEnd`. Width is `+0xac`; x is set by vtable slot `0x68` and read by `0x6c`, in layout
units from the bar's middle. Confidence **88**, static, and the frames below agree.

- **At rest** the bodies are `0.64375 max(d - 80, 0)` wide and meet at the middle, the left one
  turned. Each cap is `min(d, 80)` wide and shows that much of the pointed (tip) end of its cell.
- **A spend moves all four as one.** The left body's x is handed straight to the right body
  (`0x0004a68c`..`0x0004a6cc`, a register the decompiler loses). For a BOOST the left cap runs to
  `-(470 + 80)`; for an ABSORB the right cap's x runs to `+470`.
- There the far body runs out, its cap following it, then the near one; the near one steps in the
  same frame the far one reaches 0. Neither cap is cropped, so both stand back to back at the end
  for the last frame.
- `Image_SetVertexColours` writes `+0x94` to these four sprites every frame (`0x0004d680`).
- **The BOOST and ABSORB labels are written by `ZoneBattleHud_StepBar` alone**, so they hold their
  old figures while a spend plays and are rewritten on the first frame at rest. Below the threshold
  both read 0 (`0x0004a954`); from it up BOOST is `frac^2 * MaxZoneIncrease` and ABSORB
  `100 frac`. `Effects::labels` holds them.

## What this engine runs

`oag_mesh::mesh::rcs::hud_glow` binds both materials, `shade.wesl` programs 46 and 47 are the two
laws, `oag_hud::zone_battle::effects::Effects` is the state above (one for the strip and the end
effects, one per viewed seat) and `Preview::write_hud_glow` the binding. The strip reaches the HUD
as `Effects::strip` in the readout. The HUD's image models also slide with the drawn lean now
([ship-lean.md](ship-lean.md), "The HUD sway"): they are widgets of the screen it moves. The end
effects' models are still drawn for the first view only.

### The strip against the original

1920x1080, Talon's Junction, the bar held at the original's fill. The original frames' HUD is about
6.8 % wider than ours (BOOST to ABSORB text 1120 px against 1050 px), a layout difference of its
own, so lengths are compared in layout units.

| Moment | Original | Ours |
| --- | --- | --- |
| frame 05 (bar 1850), strip end to end | 546 px (511 rescaled) | 508 px |
| frame 30 (ABSORB, bar 650), the hex at the ABSORB end | about 115 px | about 118 px, 30 ticks after the press |
| film 28 (BOOST, bar 1850), strip gone | between 1.00 and 1.03 s of film after the press, about 0.70 to 0.73 s of game | 43 ticks, 0.72 s |

**Film 28 runs slow and is read on the game clock.** In `telemetry-boot-b-race1.csv`, over the
1850 spend, `gclock` advances 0.71 s in 1.02 s of wall time and 1.10 s in 1.52 s, so the film's
slide looks 25 to 35 % slower than `2 W` a second. Paired at the converted times, frames f17, f20,
f25, f29, f39 and f43 against ours 0, 4, 11, 18, 35 and 38 ticks after the press agree. The film
and the telemetry are aligned by the press alone, so the tail carries about 0.1 s.

Tests: `the_strip_eases_to_its_length`, `a_spend_slides_the_strip_and_drains_the_far_body_first`,
`an_absorb_mirrors_a_boost` and `the_strip_takes_each_states_tint` (no disc), `each_effect_draws_its_own_colour_law` (the two laws, no disc),
`hd_zone_battle_rules_on_the_disc` (materials, blends, colours, timing), and the unit tests beside
`Effects`.

Mean RGB in one box of 1920x1080 frames. The pattern flows with the clock, so the hue is what
compares, not the level:

| Effect, box | Original | Before | Now |
| --- | --- | --- | --- |
| BOOST, 90x60 at (380, 905) | 160 214 213 (frame 09) | 59 47 35 | 68 172 172 |
| ABSORB, 100x70 at (1475, 885) | 35 138 46 (11), 43 98 46 (31) | 120 99 105 | 81 163 94 |
| Full bar, 700x50 at (610, 910) | 238 236 236 (06) | 253 254 254 | 247 249 249 |

The full bar's flatness had the **same** cause: without the colour law the added glow was even,
so nothing of the pattern showed. The additive blend was right.

## Omega and 2048

- **The strip on Omega: ported.** Its `Duel_HUD.xml` authors the four `AttackBar*` sprites and they
  draw by the same law (`an_omega_zone_battle_loads_its_own_files`). Whether Omega's executable
  steps them with these constants is unread.
- **The labels on Omega and 2048: ported.** Both layouts author the two labels and hold them the
  same way (`an_omega_zone_battle_loads_its_own_files`,
  `a_2048_zone_battle_loads_the_fury_packs_files`). 2048 draws no strip, and its hold releases when
  the unseen spend has run out. Neither executable's label writer is read.
- **The strip on 2048: checked, differs.** `ZoneBattle_HUD_HD.xml` authors none, so nothing is drawn
  (`a_2048_zone_battle_loads_the_fury_packs_files`).
- **The material on Omega: checked, differs.** Its `Duel_HUD.xml` authors the seven widgets, but none of the
  `zone_battle_hud_*` models ship, so nothing carries the material.
- **The material on 2048: checked, differs.** Its Zone Battle loads `ZoneBattle_HUD_HD.xml`, which authors no
  `<ImageModel>`.
