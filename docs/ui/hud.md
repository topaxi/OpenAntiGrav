# The in-race HUD

**Status: the layout is understood, confidence 95.** Pulse's HUD geometry is
**authored data, not code**, and it decodes with the front-end XML machinery this
project already had. Every rectangle, atlas sub-rectangle, colour, font role and
alignment is read off the player's own disc. Implemented in
[`oag_hud`](../../crates/hud/src/lib.rs); pinned against all five shipped
layouts by `crates/raceplay/tests/hud_layout_ground_truth.rs`.

95 rather than higher because the *geometry* is read directly from shipped data
and closes on independent counts, while **what drives each widget** - which are
visible when, how a bar's fill maps to a value - is still inference. Those are
scored separately below.

**Split screen** draws one of these per view, each from its own slot, and reads
HD's own two-player layouts where the title ships them: see
[split-screen.md](../rendering/split-screen.md#hud).

## The correction that produced this page

The first pass concluded the HUD was drawn from code and planned to recover
element rectangles by measuring emulator screenshots and reading the decompiler.
That was wrong, and the way it was wrong is worth keeping:

- [`fexml.md`](../formats/fexml.md)'s known-element table has no HUD, gauge,
  meter or bar element.
- [`frontend-boot.md`](../architecture/frontend-boot.md) has no in-race screen in
  the `Skin.xml` tree.

Both true, and the conclusion drawn from them was false. **A table of what a
parser happens to model is not evidence about the format.** The layouts were in
`Data.wad` the whole time, one directory away from files this project already
read. The cheap check that would have caught it - grep the archive listing for
`HUD` - was never run, because the negative evidence felt sufficient.

## Where it is

| Asset | Location | Notes |
| --- | --- | --- |
| 5 layout XMLs | `Data.wad`, `Data\XML\*_HUD.xml` | shortened front-end XML; expand with the file's own `<code>` dictionary |
| Atlas | `Data\HUD\Textures\PulseHUD.mip` | 256x256, 8 bpp. **84 of 100** `Src=` references across the five layouts. Ships **twice**, in `FE.wad` and `Data.wad`, byte-identical at 66,576 bytes |
| `HUD` font | `Data\FE\Fonts\PulseHud.fnt` | 25 px line height. See [fnt.md](../formats/fnt.md) |
| `HUDSmall` font | `Data\FE\Fonts\small.fnt` | 10 px line height |
| `Default` font | `Data\FE\Fonts\pulse_text.fnt` | 13 px; used only by the eight opponent name tags |

### The PS2's `<Mode3D>` models take their picture from the entry before them

A PS2 `.vex` embeds an empty texture block, so the HUD's models (the lock-on
reticle's `missile_sight_outer`, `missile_sight_inner` and `leachbeam_sight`,
and the cockpit view's `Cockpit_321GO`) decoded with no texture and drew
nothing on the PS2 pressing. `oag_raceplay::hud::build_model` now reads the
texture set from the archive entry before the model, the same
directory-position rule the hull, gantry and shield use, and only when every
slot is empty. `crates/raceplay/tests/ps2_hud_sights_ground_truth.rs` fails
without it (2026-10-16, confidence 90: the files are on the disc and decode,
the rule is the shared one). Checked against the PSP: the three sight models
there are 32x32 additive too. **Measured on PCSX2 against the original (2026-10-16, v2.9.39, a GS dump of
the real HUD code driven with a pinned target, so the pickup chain is not
exercised):** the PS2's `HudSight_Update` is `FUN_00138008` (Missile) and
`FUN_00138d78` (LeachBeam), the PSP's law with every slot shifted +8. It
projects and tests on-screen in a **512x512 buffer** (`DAT_00284fe0/e4`), writes
its widgets one unit to the pixel of it, and waits at the literal `(240, 136)`
applied there (so about `(300, 119)` in the 640x448 grid). The outer quad is
8x8 and the inner 12x12 of those pixels at every state and distance, which is
10x7 and 15x10.5 grid units; the brackets close to `+-6.0` of them. Idle draws
nothing, and **the reticle is white** in seeking and locked alike: no code reads
the tint words outside the function (confidence 80). The angles sit a quarter
turn short of the PSP's because the PS2's bracket art has its corner top-left
where the PSP's has it bottom-left, and two of the four pieces swap their
scales. Confidence 88 on the span, 75 on the 0.8 / 1.1429 grid mapping (one HUD
sprite matched by size). `oag_race::sight::Sight::in_span` runs the law in that
square and stretches pieces into the grid; `oag_hud::sight_draw` draws each
model at its authored quad times the stretch. A frame of ours matches the
original's locked reticle. **Not obtained**: the PS2's held-weapon craft field,
a lock on a real AI craft, the LeachBeam's reticle (its law shares the span, its
art and angles are unmeasured) and the widescreen scale path (`DAT_0027e7e8/ec`).

### PS2 Pulse takes the PSP's circuit effects, wreck and destroy camera (2026-10-16)

The PS2 disc authors the same circuit nodes as the PSP (circuit 1: three
`WO_BLUE_WELDER` and eight `Camera` nodes on both; census in
`crates/raceplay/tests/ps2_hud_sights_ground_truth.rs`), so the loader's
`circuit_effects` and `circuit_weather` rules (`oag_title::Looks`) now apply to both pressings: the
circuit's placed `ParticleSystem` nodes, its `<Weather>` and the destroy camera's
stations. The `hull_wreck` rule applies to both too, the PS2 wreck taking its
texture set from the entry before it. **Checked, applies, wired**: the PSP's
law carried over, the PS2 port itself unread (confidence 70, same data, same
class ids). **Still PSP-only**: the hull's absorb and LeachBeam overlays (a PS2
VIF batch has no GE-input batch scale to project from), the Quake's road ripple,
the track's chrome shine and the GE hull lights, all of which move PSP-shaped
GE batches. Not seen on a frame: the steam on circuits 5, 7 and 11.

### The PS2 ships the same HUD and hides both halves of it

Same five layouts under the same names, the same widget counts, and - the part
that settles it - the **same `U`/`V`/`TxtrWidth`/`TxtrHeight` boxes**, so both
discs index the identical 256x256 atlas arrangement. Only the on-screen
geometry differs, and **mostly** by one ratio: `SpeedBarBg` is
`x=8 y=16 w=224 h=43` where the PSP has `x=6 y=10 w=168 h=26`, which is
640/480 horizontally and 448/272 vertically.

**Those five are not what a PS2 race draws.** Its modes load a numbered copy,
`Arcade_HUD0.xml` and so on, with the columns 16 units further in and the small
text at `0.8`, and set the text by a law of their own
([hud-text.md](../ghidra/functions/ps2-pulse-eu/hud-text.md)). Ours reads those.
The comparison below is of the plain copies.

**Not every coordinate follows it**, which is why the PS2 sweep below needed
more than swapping in the PS2's grid size. Measured across `Arcade_HUD.xml`'s
141 raw `x`/`y` attribute values on both discs, keyed by tree path rather than
by document order, **119 are the PSP's own scaled by 640/480 or 448/272 and
rounded to an integer; 22 are not**. This paragraph said 121 and 20 until
2026-09-05 - the earlier count used a weaker key and, in one case, paired
`TimeDiffIcon`'s `y` with a value that actually belongs to
`RearWarningMissileIcon`. Of the 22: **18 are the nine `<Mode3D><Model>`
placements**, sitting at the PSP's own `x="-240" y="136"` unchanged - a
placeholder overwritten every frame by `HudSight_Update` (see
[`lock-sight.md`](../ghidra/functions/psp-pulse-usa/lock-sight.md)), so an
unscaled copy costs nothing; **4 are small integer
nudges** (`LapTxt`'s `y`, `RearWarningMissileIcon`'s and
`RearWarningRocketIcon`'s `y`, and most of `TimeDiffIcon`'s `x`) that stay
byte-identical across consoles while the `<Item>` enclosing every one of them
scales its own `OffsetX`/`OffsetY` correctly, dwarfing the nudge. See
`oag_hud::inside_screen`'s doc comment for the full tally and
`crates/raceplay/tests/hud_layout_ground_truth.rs` for the check that runs against
both grids.

**The PS2 layout is now checked for a dropped `<Item>` offset, the same way the
PSP's has been from the start.** `every_widget_lands_on_screen_on_the_ps2`
reads the numbered layouts and `MPTag_HUD.xml` unshortened - the PS2 pressing does not run these
through the `fexml` dictionary - and checks every composed rect against the
PS2's 640x448 rather than the PSP's 480x272. It passes: 187 screen-positioned
widgets checked, the same count as the PSP sweep, none of them off the PS2's
larger screen. The `<Mode3D><Model>` placements above are not part of that
check on either console - `Layout::models` is a separate field the sprite/label
walk never iterates - so their own coordinate space stays unrecovered without
blocking the widget check that matters.

Two things kept it off the screen entirely, and each hid the other:

| | PSP | PS2 |
| --- | --- | --- |
| Layout XML | shortened, `<code>` dictionary | **plain `<?xml`** |
| Atlas entry | `Data\HUD\Textures\PulseHUD.mip` | hashes to nothing; entry **3518** holds it |

**Shortening is per file, not per platform.** The PS2's own `Skin.xml` *is*
shortened while its `Data\XML\*_HUD.xml` are not, so a reader that calls
`fexml::expand` unconditionally rejects a perfectly good layout with "no
`<code>` dictionary element" and the whole HUD goes with it.
[`fexml::text`](../../crates/tables/src/fexml.rs) decides from the blob's own
first bytes instead.

The atlas is an ordinary [PS2 texture](../formats/ps2-texture.md) that the
archive does not file under the name the layout asks for. **How the game
performs that lookup is unknown** - 60 spellings of the name miss all 7,393
hashes on the disc, the directory-position rules that solve models and fonts do
not apply, and a repeated 3,656-byte blob beside the HUD assets that looked
like a name table was checked and ruled out. The entry was found by its picture
and is recorded as a hash in
[`oag_pulse::PS2_IMAGES`](../../crates/pulse/src/lib.rs), which is
what that module exists for. See its documentation for the evidence and
`crates/assets/tests/ps2_image_ground_truth.rs` for the check that re-derives
it rather than asserting the constant against itself. **Confidence 90.**

The atlas's flag byte at `+0x07` is `2`, so `FLAG_SWIZZLED` is **clear** and it
takes the linear path in [`texture.rs`](../../crates/texture/src/texture.rs) - it
is one of the 7 of 13 `FE.wad` textures that are *not* pre-swizzled, unlike the
five `.fnt` atlases, which all are. Size arithmetic closes exactly:
`16 + 256*4 + 256*256 = 66576`.

```sh
just wad list <image>:PSP_GAME/USRDIR/Data.wad
oag-wad cat --expand <image>:PSP_GAME/USRDIR/Data.wad 'Data\XML\TimeTrial_HUD.xml'
```

## The five layouts

One per race mode. Counts are `<Image>`, `<Text>` and `<Mode3D><Model>` elements,
measured with `grep` over the expanded files - independently of the parser, so the
ground-truth test is not checking the parser against its own output.

| Entry | Images | Texts | Models |
| --- | ---: | ---: | ---: |
| `Data\XML\Arcade_HUD.xml` | 35 | 35 | 11 |
| `Data\XML\Elimination_HUD.xml` | 33 | 35 | 11 |
| `Data\XML\TimeTrial_HUD.xml` | 10 | 25 | 2 |
| `Data\XML\Zone_HUD.xml` | 7 | 24 | 2 |
| `Data\XML\MPTag_HUD.xml` | 0 | 8 | 0 |

Most widgets are inactive in any given frame; these are sizes of the layout, not
of what is on screen.

### Eliminator

`Data\XML\Elimination_HUD.xml` was drawn by no mode before
[`oag_race::Mode::Eliminator`](../gameplay/race-modes.md#eliminator)
(2026-09-08) - "Layouts no mode here reaches" used to name it explicitly
alongside HD's Detonator/Duel/MPTag. Wired the same way every other mode's
layout is: `oag_title::HudLayouts::elimination`, read by
`oag_raceplay::hud_layout`. Pulse and HD both author a dedicated file and
use it; Pure, whose own Eliminator layout has never been read off its disc,
falls back to `arcade` - the same "no dedicated file, reuse one that exists"
shape this page's own `speed_lap`/`time_trial` row already has.

**The layout, the `PosTag` kill column and the `KILLS (n)` header are wired**
(see the `PosTag` section above); `Standing::kills` reaches the screen through
`Race::readout`. Deaths and this layout's other counters are not drawn, which is
the same gap `docs/gameplay/race-modes.md` records for `Zone_HUD.xml`: the
substitution rule between a mode's own counters and the widgets a layout
positions is unread on every layout but the ones read one at a time.

## The schema

Small and closed: 8 element names and 33 attributes across all five files. No
`.mip` or `.vex` reference outside the table above.

### Elements

| Element | Count | Meaning |
| --- | ---: | --- |
| `Values` | 264 | attribute carrier for its parent, the format-wide convention |
| `Text` | 127 | a string, a font and a position |
| `Image` | 85 | a rectangle cut out of the atlas - or, with no `Src`, a solid fill |
| `Model` | 26 | a `.vex` model in the 3D overlay |
| `Item` | 26 | **a translation group**; children are positioned relative to it |
| `Variable` | 20 | a named colour or number constant |
| `Screen` | 10 | container |
| `Mode3D` | 6 | container for the 3D overlay layer |

### Attributes that carry geometry

- `x`, `y`, `width`, `height` - destination, in the PSP's 480x272 space. True
  of every `<Image>`/`<Text>` and of a `<Mode3D><Model>` whose enclosing block
  authors `mode="orthographic"`. **A `<Model>` in the other `<Mode3D>` dialect
  reads `x`/`y` differently** - see "Two `<Mode3D>` dialects" below.
- `U`, `V`, `TxtrWidth`, `TxtrHeight` - **source** rectangle in atlas pixels.
  Genuinely differs from the destination: `TimeDiffIcon` samples 28x23 and draws
  it at 14x12.
- `OffsetX`, `OffsetY` on `<Item>` - added to every child's `x`/`y`. **The single
  most important attribute in the format**: dropping it piles the whole HUD into
  the top-left corner, which reads as a layout bug and is a parsing bug.
  Nothing in the shipped data nests `<Item>`s.
- `Centred="true"` (54 uses) - `x`/`y` is the middle of the rectangle, not its
  top-left. Always a screen-centre piece; the pickup box is at `x="240"`, half of
  480.

### Attributes that carry appearance

- `Color`, `BorderColor` - `FEConst->Name` into the `<Variable>` table, or a
  literal `0xAARRGGBB`. Time trial declares five: `HudColour1` `0xFFFFFFFF`,
  `HudColour2` `0xFF7DEFC0`, `HudColour3` `0xFF0DDFDD`, `HudColour3A`
  `0x60B5D7C8`, `HudBGColour` `0x40000000`.
- `font` - `HUD`, `HUDSmall` or `Default`. The role names are the language
  plugin's `<Font Src="...">` attributes, not code-side; `HUDSmall` does not
  appear in the binary at all.
- `align` - `left`, `centre`, `right`.
- `vertalign` - `bottom` (41), `middle` (37), `centre` (16). **Both `middle` and
  `centre` ship and mean the same thing**, unlike `align`, where only `centre`
  appears.
- `scale` - 0.5 to 1.5.
- `idstring` / `string` - a localisation key, or a literal (`"0 kmh"`, `"+0"`,
  `"/"`).

### Attributes not acted on

- `CalcBlur="1"` - on 200 of 264 `<Values>` and **always `1` when present**, so
  presence is the only signal and its meaning is unrecovered. Not modelled.
- `BorderColor` - parsed and carried, **not drawn**: the renderer has no outline
  pass, and faking one with four offset copies would quadruple the glyph count
  for something never compared against the original.
- `ztest`, `Delay`, `Enabletransition`, `cached`, `FirstPass` - all on the
  `<Mode3D>` layer, still deferred. `mode` and `OriginX/Y` are **no longer** on
  this list - see below.

### Two `<Mode3D>` dialects, distinguished by `mode="orthographic"`

**Previously lumped together as one deferred `<Mode3D>` feature; they are
opposite ends of the same fork.** Every `<Mode3D>` block on both Pulse and
Pure, checked across all four layouts that carry one (`Arcade`, `TimeTrial`,
`Elimination`, `Zone`), is exactly one of two shapes and never a mix:

| | sights, Pure's weapon icons/bars | `ReadyGo`/`Cockpit321Go` (the countdown) |
| --- | --- | --- |
| `<Values>` carries | `mode="orthographic"` | `FirstPass="yes" OriginX="0.0" OriginY="35.0"` |
| `x`/`y`, every layout | real screen pixels (`240,250`; `-240,136`; `394,20`) | always `0.0, 0.0` |
| `z` | `0`, `-1` or `-10` - never used for depth | `-70.0` |

The orthographic dialect is the one `model_draw`'s convention was measured
against (`pickup_icon_ground_truth.rs`, `lock_sight_ground_truth.rs`): `x`/`y`
are literal HUD pixels. The countdown's own block never authors
`mode="orthographic"`, and reading its `x=0, y=0` the same way put the widget
off the left edge of the screen - the actual defect behind the countdown being
undrawable in practice, not the runtime-placement question
[countdown-widgets.md](../ghidra/functions/psp-pulse-usa/countdown-widgets.md)
settled separately (there is no runtime writer, and there does not need to be
one). `x=0, y=0` is where a symmetric perspective camera along `-z` always
projects the optical axis, for any FOV and any `z != 0` - so it reads as
screen-centre in this dialect, not a placeholder. `oag_hud::Layout::collect`
now parses `mode` and `OriginX`/`OriginY` per `<Mode3D>` block (`super::Model::orthographic`/`::origin`),
and [`hud_countdown.rs`](../../crates/game/src/hud_countdown.rs) draws the
countdown block through its own perspective pass, with `OriginY` measured as **up**
from the screen's centre
([start-gantry.md](../rendering/start-gantry.md#wipeout-pulse-the-hud-countdown)).
A widget authored at a nonzero `x`/`y` in this dialect is refused rather than
guessed.

#### A `<Mode3D><Model>` quad carries its own blend, and two titles disagree about it

**Measured 2026-09-07 on `pulse-psp-usa.chd` and `pure-psp-usa.chd`,
confidence 95.** A `<Mode3D>` widget's art is not in a texture file - it is
embedded in a `.vex` model - and that model's batch declares a blend equation
in its `pass_mask` exactly the way any other batch does (see
[mesh-draw.md](../ghidra/functions/psp-pulse-usa/mesh-draw.md), "Three
`pass_mask` bits decoded"). The 2D sheet path drew every one of them with an
ordinary alpha blend and never consulted it, which cost the lock-on reticle
its whole appearance:

| Model | `pass_mask` | class | embedded texture |
| --- | --- | --- | --- |
| `missile_sight_outer.vex` | `0x120e` | `Additive` (`0x200`) | `gunsight_ADD.tga`, 32x32 |
| `missile_sight_inner.vex` | `0x120e` | `Additive` | `gunsightdot_ADD.tga`, 32x32 |
| `leachbeam_sight.vex` | `0x120e` | `Additive` | `LeachBeamSight_ADD_nomip.tga`, 32x32 |
| Pure's 10 `Weapon_*.vex` + `grid.vex` | - | `AlphaOver` (`0x100`) | one apiece, 128x16 / 64x64 |
| `Pulse_Ready_Go.vex` | `0x1132` | `AlphaOver` | - |
| `Cockpit_321GO.vex` | `0x1112` | `AlphaOver` | - |

The three sight textures carry **no shape in their alpha channel at all** -
`gunsight_ADD.tga` is 784 texels at alpha 250 and 240 at 255, and its bracket
lives in the colour channels over a black field. Drawn with `SrcAlpha` over
`OneMinusSrcAlpha` that can only produce an opaque black tile with a white
bracket inside it, which is exactly what every reticle capture before this
date shows. Additive makes the black field contribute nothing and the bracket
glow, on both PSP titles.

Two consequences worth carrying:

- **The class is read per model, never tabulated per widget.** Pure's eleven
  icon models declare `AlphaOver` where its *sight* models declare `Additive`,
  in the same layout - so any table keyed on the widget's name would have been
  wrong for one of them. `oag_raceplay::hud::quad_blend` reads it off the
  batch at load and `oag_hud::sprite::Placed::blend` carries it to the draw;
  `pickup_icon_ground_truth::a_held_turbo_draws_its_own_authored_green_on_a_real_race`
  pins Pure's reading and `lock_sight_ground_truth` Pulse's.
- **The countdown was never affected.** Both its models are `AlphaOver`, and
  they reach the frame through the 3D mesh path, which has honoured
  `Batch::blend_class` since it was recovered.

`oag_game::frontend::Draw::BlendedSprite` is the variant that carries it. The
UI pipeline blends *premultiplied* alpha so an additive quad is one emitting
an alpha of zero - one pipeline, one pass, and the draw list's own
back-to-front order untouched; `ui.wgsl`'s `fs_main` has the algebra.

**`OriginX`/`OriginY` reads as a screen-space translation added to the
projected result, not as the projected result itself, and `OriginX="0.0"`
is the reason to believe that rather than the other way round.** The
alternative reading - "`OriginX`/`OriginY` *is* the final screen pixel,
full stop" - would put the countdown right back on the left edge it was
just taken off (`OriginX="0.0"` read as a literal pixel is column zero),
the exact failure this page exists to record. "No horizontal nudge" is
what an author who wants a centred widget actually writes; "column zero"
is not a coordinate anyone authors on purpose next to a `z="-70.0"` that
places the same widget in front of a camera. HD/Fury's own copy of this
element (`hud_ready_go.xml`'s `<aMode3D><Values OriginX="0.0" OriginY="140.0">`,
disabled by the tag-rename convention `hd-hud.md` documents, not
repositioned) is consistent either way and settles nothing on its own - see
[countdown-widgets.md](../ghidra/functions/psp-pulse-usa/countdown-widgets.md)'s
own section on it. The `OriginX="1220" OriginY="412"` data point on HD's
`Team Selection`'s `ShipModel` and `OriginX="960" OriginY="540"` on its
`<BackgroundAnim>` (`docs/formats/race-setup.md`, `docs/formats/hd-frontend.md`)
look like they support "`OriginX`/`OriginY` is the literal screen pixel"
instead, since `960,540` is exactly the centre of a 1920x1080 screen with no
further offset needed - but both carry `nearZ` and sit directly on a
`<Model>`/`<BackgroundAnim>` **widget**, a different XML dialect from
Pulse's and HD's own `<Mode3D><Values OriginX/OriginY>` **container**
attribute. The two attribute sets are disjoint - no Pulse or Pure `<Mode3D>`
block ever carries `nearZ`, and no HD `<aMode3D>`/`<Mode3D>` container ever
carries it either - which is what licenses reading them as two different
attributes that happen to share a name, not one attribute with two
data points pulling in opposite directions.

**Position at `x=0, y=0` is FOV-independent; apparent size is not, and only
the first was derivable here.** `countdown.rs` keeps the same "one model
unit is one HUD pixel" orthographic draw `model_draw` uses for its own
scale, rather than computing a foreshortened size from `z="-70.0"` and a
real perspective camera - correctly, since recovering a size that way needs
the original's actual FOV, which nothing recovered states, and guessing one
is exactly what this page's own derivation avoided doing for position. The
glyph's on-screen size today comes entirely from `Cockpit_321GO.vex`'s own
mesh extents and its authored `Anim Transform` scale-burst (rest ~3.5x,
peaking ~8x), not from a projection - recorded so a reader does not read the
position fix as having also derived the scale.

## Two properties of the data that a first reading gets wrong

Both cost a test failure here, so they are recorded rather than left to be
rediscovered.

**`HeadToHeadBar` is an `<Image>` with no `Src`.** It carries a `Color` and
`height="0"` - a solid bar whose length is supplied at runtime, the same
colour-only convention the front end already uses for backdrops
([`screen.rs`](../../crates/ui/src/screen.rs)'s `Screen::fills`). Read as a
sprite it is a widget with no texture, and it vanishes. One widget across all
five layouts, in arcade and eliminator.

**`PosTag0`-`PosTag7` are a fixed on-screen column, not a runtime anchor -
corrected 2026-09-08.** An earlier reading of this page said they resolve to
negative coordinates, off the arcade layout's inner `<Item OffsetX="-40">`
read alone. `<Item>` offsets compose (`Layout::collect`'s `x = offset_x +
OffsetX`), and the outer `<Item OffsetX="445" OffsetY="5">` around it
composes to `(405, 5)` - measured, not argued:
`postag_is_a_fixed_column_not_a_runtime_anchor` in
`crates/raceplay/tests/hud_layout_ground_truth.rs` pins `PosTag0` at `(405, 25)`
through `PosTag7` at `(405, 165)`, one column, twenty pixels a row, both on
screen and evenly spaced by index - which eight independent per-craft
anchors would have no reason to be. `Elimination_HUD.xml` corroborates at
its own `x=460`, needing no composing at all since its `PosTag` block sits
in a single, unnested `<Item OffsetX="460" OffsetY="5">`.

**What the eight rows draw, read 2026-09-30: the Eliminator's kill column,
and nothing at all in a solo race.** `Hud_UpdateKillColumn` (`0x0881af38`,
[hud-kill-column.md](../ghidra/functions/psp-pulse-usa/hud-kill-column.md))
writes `"<name> <kills>"` into the rows, one per craft, ordered by kills, when
the HUD's `0x200` flag is set - which `Elimination_Construct` sets. A live
Venom Eliminator frame reads `KILLS (5)` over `AG Systems 1`, `Feisar 1`,
`Qirex 1`, `AAA 0`, `Triakis 0`, `Goteki 45 0`, `Piranha 0`, `EG-X 0` in the
`Default` face at `x=460`. In a solo single race, Tournament or Time Trial
nothing writes them (`hud+0x40` has `0x40`, whose reader only writes the
`Position`/`PositionOf` digits); a place *list* in the same rows exists for
multiplayer alone (`0x800`), a mode this build does not run. Wired in
[`oag_hud::kill_tags`](../../crates/hud/src/kill_tags.rs), with a new
`Default`-face text bucket, for Pulse only (`oag_title::HudArt::kill_column`; HD authors
its own `KillsText` and `PosTag0`-`PosTag5`, unmeasured). The player's row is drawn at scale
`1.0` and the others at `0.8`. **Chosen, not measured**: the player's row carries
the player's team name where the original prints the profile tag (this build
has none), and the tie order follows this build's grid array. `PosTag` is no
longer skipped by `hud::is_screen_positioned`.

**`PlrTag0`-`PlrTag7` are the genuine runtime anchor** (drawn since: `oag_hud::player_tags`, in the reticle's placement) - a separate,
multiplayer-only layout (`MPTag_HUD.xml`), and its eight `<Text>` widgets
carry no `x`/`y` at all, unlike `PosTag`. That is the one case
`hud::is_screen_positioned`'s exemption still describes correctly: nothing
to compose, nothing to check.

## The reader is shared with HD/Fury, and HD is what corrected it

`oag_hud`'s `Layout` reads Wipeout HD / Fury's eighteen layouts as well as
Pulse's five - see [hd-hud](../formats/hd-hud.md), which is where the numbers
are. Two rules on this page were right about Pulse and wrong about the dialect,
and HD is what showed it:

- **`<Item>` offsets compose.** The `collect` walker read an offset as absolute,
  on the grounds that no shipped file nested one. Pulse nests none; HD nests
  them three deep and puts them on widgets as well as on `<Item>`. Composing is
  a strict no-op here - all nine assertions in
  `crates/raceplay/tests/hud_layout_ground_truth.rs` pass unchanged.
- **A nameless widget is drawn.** Both widget readers required a `name` and
  recorded the loss in `Layout::skipped` otherwise. Pulse names all of its;
  HD leaves 106 anonymous, mostly background panels behind a named readout.

Neither could have been caught from Pulse's own data, which is the argument for
pointing a parser at a second title even when no milestone is open on it.

### And the grid is the source's, not the PSP's

A layout carries bare numbers and says nothing about the space they are in, so
the renderer has to be told which one. `oag_game::hud_overlay::Overlay` never told it,
and `crate::render::Renderer` starts at `Space::PSP` - so **every HUD, on every
title, was drawn as if authored at 480x272**. That is right for both Pulse
pressings on PSP and for Pure, silently wrong for the PS2 pressing's 640x448,
and badly wrong for HD's 1920x1080: a factor of four in both axes.

Measured 2026-08-20, on `01_vineta_k` and `talons_junction` at tick 1, before
and after. The symptom nobody read as a HUD bug is the reason this section
exists: `hud_lap_counters.xml` authors the lap number as
`<Text name="Lap" color="0xFFFFFF00" x="100" y="88">` under a parent at
`OffsetX="40" OffsetY="40"`, so `(140, 88+40)` in a 1920x1080 grid is the
top-left panel - and in a 480x272 one it is a quarter of the way into the
picture at four times the size. Drawn there, in the disc's own yellow, over a
circuit's grandstands, **it reads as a piece of scenery**: a solid vertical
slab that was reported as "a tower our renderer does not draw properly". It is
the digit `1`. The same frame put `LapOf`'s grey `3` in the middle of the sky
and pushed the speed bar, the total time and the lap times off the right and
bottom edges entirely, which is why an HD race looked like it drew almost no
HUD at all.

The fix is one value, not a scaling pass: `Assets::space` carries
`Space::of(archives.layout.platform)` - the same call `boot::load_shell`
already made for the front end - and `Overlay::new` sets it on both renderers.
`Space` was built for exactly this when the PS2's grid arrived; see
`crate::frontend::Space` for why the grid and the display aspect are two
numbers.

**What it did not fix, and what did.** HD's sprites came from up to six atlases
in one layout against the one sheet everything downstream bound, so the lap
panel behind that digit was not drawn - the digit sat in the right place with no
hexagon around it. That closed on 2026-08-25: the sheet holds every texture a
layout names, `sprite_draw` offsets each sprite by its own texture's placement,
and which widgets are up is a per-title table rather than Pulse's names. See
[hd-hud](../formats/hd-hud.md#the-hud-draws-and-each-sprite-out-of-its-own-texture).
The PS2's own lap panel is still absent for a reason not yet chased.

## The HUD fonts are pre-outlined, and that cost a renderer change

The single biggest surprise in implementing this. `PulseHud.fnt` and `small.fnt`
are **not** plain coverage atlases like the three menu fonts: their palette carries
six distinct greys where the menu fonts carry one pure white, and alpha is the
silhouette of glyph *plus* a baked outline. The grey level is what separates body
from outline.

Drawing them the way the menu fonts are drawn - alpha as coverage, colour from the
vertex - fills the outline with more glyph. A `0` becomes a filled box and a
25-pixel lap time is unreadable. That is exactly what the first working version
did, and the screenshot is what caught it; no test would have.

The fix is in [`oag_game::font`](../../crates/ui/src/font.rs) and
[`render.rs`](../../crates/game/src/render.rs): the glyph atlas is a two-channel
`Rg8Unorm` texture, `r` the body/outline mask and `g` the coverage, and text is
composited as

```text
rgb = mix(BorderColor, Color, mask)
a   = Color.a * coverage
```

which is exactly the two colours the layout supplies. Full measurements in
[fnt.md](../formats/fnt.md#the-rgb-is-a-second-channel-not-a-constant).

**The menu fonts are unaffected by construction**, their mask being a constant 255,
and that was checked rather than assumed: the main menu and the language picker
both still render correctly, accented characters included.

## What a reference frame settled

Captured 2026-07-30 from PPSSPP, a Venom time trial on Talon's Junction sitting on
the start line. Recipe, which works:

```sh
# PPSSPP with the debugger, then drive it to a race
printf '[General]\nRemoteDebuggerOnStartup = True\nRemoteDebuggerLocal = True\n' > /tmp/dbg.ini
SDL_VIDEODRIVER=wayland PPSSPPSDL --appendconfig=/tmp/dbg.ini --windowed data/cache/pulse-psp-usa.iso &
uv run --with websocket-client python scripts/psp-drive.py --port <PORT> menu
# then, with the window focused:
grim -g "<x>,<y> 1142x648" /tmp/ref.png
```

Three traps, all of which cost time here:

- **`RemoteISOPort` does not pin the debugger port.** PPSSPP bound an ephemeral one
  (46659) and `psp-drive.py` defaults to 47810, so `preflight` reported no debugger
  at all. Read the real port off `ss -ltnp | grep PPSSPP` and pass `--port`.
- **The window renders black when unfocused** - the documented SDL throttle. A
  `grim` grab of an unfocused window is a black rectangle with no error. Focus it
  (`niri msg action focus-window --id N`) and check the grab's mean luma is not
  zero before reading anything off it.
- **`niri msg windows` does not print absolute window coordinates**, but
  `niri msg --json windows` gives `tile_pos_in_workspace_view`, which is what
  `grim -g` wants. Getting it wrong crops a corner of the frame, which looks like a
  HUD missing half its widgets.

### Confirmed, and now implemented

| Question | Answer |
| --- | --- |
| Does the bar fill grow from the left? | **The quad does, the art does not** (2026-10-21, [hud-bar-tip.md](../ghidra/functions/psp-pulse-usa/hud-bar-tip.md)): the fill is `floor((0.04 + 0.96 * speed / 700) * 168)` px wide at the bar's left edge showing the **right** part of the art, so the art's pointed end is the tip at every speed. Pulse only (`oag_title::hud::BarTip`); other titles keep the left crop. |
| Is there an outline on widgets with no `BorderColor`? | **Yes.** Every HUD-font widget on the frame is outlined, `CurrentTime` and `BestTime` included. The earlier "draw it transparent" reading was wrong. |
| What does `best` show with no best lap? | **`0.00.00`** - zeros, not a dash placeholder. |
| What precision do times use? | **Both.** `best` is `m.ss.hh` (`0.00.00`) and `current` is `m.ss.h` (`1.27.9`), a few pixels apart. Running clocks carry tenths, a set time carries hundredths. `record` top-right is also tenths (`0.29.0`). |
| What does `ShieldBarText` show? | **`100%`** - a percentage, not the raw `<Misc shield/>` pool. Confirmed from the writer as of 2026-08-10: `Ship_SetShield` (`0x0883e6f4`) calls `Hud_SetEnergyBar((shield / max) * 100, ...)` itself, so the percentage is the original's own arithmetic rather than a reading of a frame. |
| Does the shield bar move? | **Yes, now.** It read a constant full for as long as nothing depleted the pool; wall contact does as of the shield work, so `ShieldBar` and `ShieldBarText` are live. **In a time trial and a speed lap it will still sit near full**, and that is faithful rather than broken - both modes race with the original's `Damage` option off, which floors the pool at 20 and regenerates it at 4 a second. Zone is the mode where it visibly drains. See [shield](../ghidra/functions/psp-pulse-usa/shield.md). |
| Where is `SpeedBarMark`? | It **slides**: authored x plus the fill's width minus 6, and so do `SpeedBarText` and the shield's `ShieldBarMark`/`ShieldBarText` (zero offset at standstill, where the fill is 6 px). Read live, 59 of 60 ticks. **Pulse's widget only**: HD authors no `SpeedBarMark`, and HD's speed fill is a `<CurveBar>` - see [hd-hud](../formats/hd-hud.md#hds-speed-bar-fill-is-a-curvebar-and-it-draws). |
| What is HD's `ThrustBar`? | The craft's throttle after Pilot Assist's scale, `craft+0x30c * 100`, cropped to its width with a truncated `NN%` label and no chase of the HUD's own (99 or 92 with the assist on, 0 with no throttle). `Readout::thrust_percent`, on `oag_hd::hud::ALWAYS_ON` (Omega reads the same list); see [hd-hud](../formats/hd-hud.md#hds-speed-bar-fill-is-a-curvebar-and-it-draws). Not 2048's `thrust_chase_percent`. |

### And one structural finding

**The caption text is not only the layout's.** `TimeTrial_HUD.xml`'s top-right
widget is `TotalTimeTxt` with `idstring="IG_HUD_TOTAL"`, whose English string is
`"Total"` - but the frame reads **`record`**, which is `IG_HUD_RECORD`
(`"Record"`). No shipped layout carries that key, and the unnamed XML entries
around the five were checked and hold no HUD layout either.

So a mode's code can **substitute a different string key** into a widget the layout
has already positioned. That explains the arithmetic: 38 `IG_HUD_*` keys exist in
the binary against 12 `idstring` values across all five layouts, so 26 keys are
reachable only from code. This build resolves the layout's own key and therefore
shows `Total` where a time trial shows `Record`.

**The rule behind this one pair is now read, confidence 90 for the mapping
itself.** `Hud_UpdateTimeCluster` (`0x0881c9d0`) picks `TotalTimeTxt`'s caption
key from a five-way table keyed on an ordinal "tier" value, re-resolving the
localised string only on a transition rather than every tick:

| Tier | Key |
| ---: | --- |
| `-1`, or `>= 4` (except `5`) | `IG_HUD_TOTAL` (the layout's own default) |
| `0` | `IG_HUD_BRONZE` |
| `1` | `IG_HUD_SILVER` |
| `2` | `IG_HUD_GOLD` |
| `3` | `IG_HUD_RECORD` |
| `5` | caption untouched this tick; only the numeric format differs |

All five string addresses round-trip exactly, and the `IG_HUD_RECORD` load is
the *only* code reference to that string anywhere in the binary - a search over
all 525,049 disassembled instructions found one hit. **What the tier value
itself tracks is now read too** - `PlayerStatus_Update` (`0x0883b3b8`,
confidence 92) - and wired up for the campaign gold/silver/bronze case; see
"Medal targets, closed 2026-09-28" below and
[hud-time-caption-substitution.md](../ghidra/functions/psp-pulse-usa/hud-time-caption-substitution.md)
for the full evidence and what still isn't reproduced. This is one widget
pair of the 26 code-only keys; the other 25 are not read.

## Still open after the frame

- **The shield bar is not one colour - wired in 2026-09-05.** Found 2026-08-11
  in the two single-race frames that settled the position anchor, which were
  not looking for it: on the grid the bar is **cyan** at `100%`, and fifty
  seconds later, after wall contact, it is **solid red** at `79%` - same
  widget, same rectangle, same authored `Color`. Two samples could not
  separate a threshold from a gradient, so the colour writer was read
  directly instead: `Hud_UpdateEnergyBar` (`0x0881c638`,
  [shield.md](../ghidra/functions/psp-pulse-usa/shield.md#hud_updateenergybar-0x0881c638-tints-the-bar-from-a-20-threshold-not-a-gradient))
  forces solid red whenever the pool is at or under **20%** or during a
  one-shot flash right after a hit, and otherwise draws the widget's own
  authored colour (`HudColour3`, `0xFF0DDFDD`, the cyan the 100% frame shows) -
  a threshold plus a transient flash, never a blend between two colours. The
  79% frame lands inside that post-hit flash window, which is why it reads
  solid red well above the 20% floor. Confidence 82. `ShieldBarText` stays
  white in both, which is consistent - only the bar fill is tinted. The speed
  bar in the same frames is mint green (`HudColour2`, `0xFF7DEFC0`) and fills
  from the left, which is what this build already draws.
  **Now implemented**: [`Readout::shield_forced_red`](../../crates/hud/src/lib.rs)
  computes the rule from a shield percentage plus a one-tick-memory flash flag
  the readout carries (`Readout::shield_flashing`), and
  [`oag_hud::draw::draw_list`](../../crates/hud/src/draw.rs) applies
  it to `ShieldBar` alone. ~~leaving the alpha byte untouched. **Not
  reproduced**: the low-shield icon's own separate blink cycle (`hud+0x1dc`,
  scaled by `8.0`) ... and `iVar1`, the external override flag ...~~ -
  **both closed 2026-09-25**: `iVar1` is
  `HullOverlay_AbsorbWindowActive(player)` -
  [`Readout::shield_absorbing`](../../crates/hud/src/lib.rs) - and it
  *suppresses* the forced-red branch rather than being an unread override,
  and `hud+0x1dc`'s blink is now applied to `ShieldBar`'s own alpha through
  [`Readout::shield_blinking`]/[`Readout::shield_blink_phase_on`], driven off
  the pool, the post-hit flash, and absorbing together - see
  [shield.md](../ghidra/functions/psp-pulse-usa/shield.md#hud_updateenergybar-the-absorb-flash-2026-09-25).
  **The absorb's glow was settled 2026-11-09**: the fill stamps the bloom's glow mask (`0xff`) for the whole window, in both
  halves of the blink, and the original draws no white layer
  ([shield.md](../ghidra/functions/psp-pulse-usa/shield.md#the-absorb-flash-at-the-draw-call-2026-11-09-pulse-bar-bloom)).
  The low-shield **icon** itself (a separate widget from `ShieldBar`,
  `Hud_SetEnergyBar`'s own two-tier blink) is a different gap and still not
  reproduced.
- **The outline colour is approximate.** The default is the layout's own
  `HudBGColour`, `0x40000000` - 25 % black - because that is what every widget that
  *does* name a border points at, which makes it data rather than invention. The
  original's outline reads crisper and darker than 25 % alpha produces. Measuring
  it off the frame is the fix; opaque black is the obvious candidate.
  **Tried 2026-10-06 and refuted**: an opaque outline fills the digits with
  black halos the original does not show; the gap was the glyph quad clipped
  to its metric box. **Fixed 2026-10-06**: the quad now draws the authored
  `borderExtendPixels` and the halo closes about 43 % of the measured gap -
  see [hud-skins.md part D](hud-skins.md#d-what-was-built-2026-10-06-hud-crisp-lane).
  `[graphics] hud_scale` (default `sharp-bilinear`) is the other half, for the
  raster HUDs. HD alone authors a `Safe Area Setting`, which every title now offers as the SCREEN SIZE row: the whole HUD is drawn
  at `percent / 100` about the screen centre, `[graphics] hud_safe_area` (default 90 on HD, the disc's, and 100 elsewhere;
  [hd-hud.md](../formats/hd-hud.md#the-whole-hud-is-drawn-at-the-safe-area-setting-hd-hud-leftovers-2026-10-21)).
- **`TotalTime` overflows the right edge.** `align="left"` at `OffsetX="475"
  x="-75"` starts at 400, and a `HUD`-font time at scale 1.0 measures 92 px - 12 px
  past the 480-wide screen. Tenths rather than hundredths narrows it but not
  enough. Either that anchor means something other than a left edge, or the
  overflow is real and the original clips too.
- **`PulseHud.fnt`'s stylised lowercase.** The disc's captions render in
  lowercase-looking forms in both the original and here, so this is the typeface
  rather than a case fold going wrong - but it was not measured.

## Widget inventory

Grouped by what drives them. Confidence here is about the *binding*, not the
geometry - the geometry is 95 throughout.

| Group | Widgets | Conf | Note |
| --- | --- | ---: | --- |
| Speed | `SpeedBar`, `SpeedBarBg`, `SpeedBarMark`, `SpeedBarText` | 90 | `speed * 3.6`, the recovered km/h factor |
| Shield | `ShieldBar`, `ShieldBarBg`, `ShieldBarMark`, `ShieldBarText` | 75 | no runtime pool exists yet; see [roadmap](../overview/roadmap.md) M5 |
| Lap | `Lap`, `LapOf`, `Lap Outof`, `LapTxt` | 60 | **lap counting is unrecovered** - see below |
| Position | `Position`, `PositionOf`, `Position Outof`, `PositionTxt` | 95 | **drawn** as of 2026-08-11, from `SimRace::places()`, and checked against the original's own `pos 8 / 8`; only `Arcade_HUD.xml` carries them, and they take the anchor off `TotalTime` - see below |
| Times | `CurrentTime`, `BestTime`, `TotalTime`, `CountdownTime`, `TimeDiffText`, `TimeDiffIcon`, `TimeIcon` | 70 | format `m.ss.hh`, observed as `1.11.08` on the running game. **`TimeDiffText`/`TimeDiffIcon` are the lap-line time gap** (`"+ 2.8"` red behind, `"- 2.8"` green ahead, once a lap), not a clock: [hud-message-triggers.md](../ghidra/functions/psp-pulse-usa/hud-message-triggers.md). **`TotalTime` is not drawn in a single race**: it shares an anchor with `Position` and yields it - see below |
| Weapon | `PickupBackground`, `SubWeapon`, **13** `<Type>Icon` widgets | 95 | **drawn**; the icon is found by *name* - see below. `SubWeapon` is the text line under the icon: the Cannon's rounds left or the Autopilot's seconds left, written every frame ([sub-weapon.md](../ghidra/functions/psp-pulse-usa/sub-weapon.md)); **drawn** as of 2026-10-26 |
| Warnings | `ForwardWarningIcons`, `RearWarningIcons` and children | 95 | **drawn on Pulse (PSP, PS2 inherited)** by `oag_hud::incoming`, raised from `SimRace::note_incoming_fire` at the opponent fire sites (queued under the `hud` feature for the HUD's advance, or for a port that calls `Race::take_incoming_raises`; a spent pickup, a Mine or Bomb drop that starts, a Cannon burst's first round; the original announces per fire request): an opponent's fire raises a 2.0 s warning when the along-track gap `player - firer` is inside the weapon's window (Rocket and Missile `(0, 400)`, Quake `(0, 800)`, Cannon, Plasma, LeachBeam, Repulser, Shuriken `(0, 500)` on the rear slot; Mine and Bomb `(-500, 0)` on the forward slot; "Forward" means a threat ahead); the background and the matching icon blink at 4 Hz (on while `floor(8 t)` is odd) and the slot clears at zero; the projectile's target and lock are never read. Arcade, Tournament, Eliminator and Head-to-Head only (multiplayer modes bind the widgets but never raise them; neither does a split-screen or network race here). `HudArt::incoming_warnings` is `true` on Pulse only: HD, 2048 and Omega author the same names under a different law and stay off. Measured live through the real fire path: [hud-incoming-warnings.md](../ghidra/functions/psp-pulse-usa/hud-incoming-warnings.md). A simulation mod's `raise-warning` (`oag_ext_abi::Command::RaiseWarning`, [wasm-extensions](../architecture/wasm-extensions/README.md)) goes through the same gate and the same `Warnings::raise`, for the viewer's slot only, so it is drawn where a weapon's is and nowhere else. A mod may name an icon of its own `[icons]` and a group instead of a title icon: the group's backdrop plus the art fitted to the box of `RearWarningRocketIcon` / `ForwardWarningMineIcon` (chosen, not measured), a vector icon rasterised again at that box's pixels (`oag_hud::svg::place`); art the sheet lacks lights no group |
| Countdown | `ReadyText`, `GoText`, plus the `Mode3D` models | 65 | |
| Wrong way | `WrongWay` | 90 | `dot(forward, tangent) < -0.4` held for 0.5 s, then blinked, with the `WRONGWAY` cue: [wrong-way.md](../gameplay/wrong-way.md) |
| Zone | `Zone`, `Score`, `Zone_Bar_*` | 50 | Zone mode is a separate scope item |
| Eliminator | kill counters | 50 | |
| Tags | `PosTag0-7`, `HeadToHeadBar` | 95 anchor / 85 content | a fixed column (`405/460, 25..165`), not runtime-anchored; the rows are the Eliminator's kill column, blank in a solo race - see above |
| Tags | `PlrTag0-7` | 50 | genuinely runtime-anchored, multiplayer only (`MPTag_HUD.xml`) |
| Message lines | `Info1`-`Info4` | 80 | **the four message slots**, read 2026-10-06 (`Hud_UpdateMessages`, [hud-messages.md](../ghidra/functions/psp-pulse-usa/hud-messages.md)); drawn as of the same day - see "Medal messages" |
| Debug | `VersionTextOnHUD`, `Info`, `Info2nd` | 40 | present in shipped layouts; purpose inferred from the names |

### The pickup icon is found by name, and there are thirteen of them

**This row read "14 `*Icon` widgets" with "numeric" ids and no known mapping
until 2026-08-11, and both halves were wrong.** `Arcade_HUD.xml` authors
**thirteen** weapon icons - the fourteenth was `TimeDiffIcon` being counted -
and each is named after its weapon's own `type` string:

```text
TurboIcon ShieldIcon AutopilotIcon RocketIcon MissileIcon QuakeIcon CannonIcon
PlasmaIcon BombIcon MineIcon LeachBeamIcon RepulserIcon ShurikenIcon
```

That is exactly `oag_tables::weapons::Weapon::ALL`, misspellings (`LeachBeam`,
`Repulser`) included, so the lookup is `format!("{}Icon", weapon.as_type())` -
`oag_hud::pickup_icon_name` - and needs nothing recovered. Pinned against
the shipped file for all thirteen by
`crates/raceplay/tests/hud_layout_ground_truth.rs`. The numeric ids are real
(`0x0883b3b8` forces `6`) and simply are not needed.

**The four layouts author three different pickup sets**, and the difference is
evidence rather than noise: `Arcade` and `Elimination` carry the backdrop and
all thirteen, `Zone` carries none, and **`TimeTrial_HUD.xml` carries the
backdrop and `TurboIcon` alone** - which is the disc's own event text
(*"a free turbo pickup once per lap"*) recorded a second time. See
[pickups](../gameplay/pickups.md).

**The backdrop's colour is a recovered per-weapon table.** `PickupBackground`
and every `<Type>Icon` are authored `HudColour1`, which is `0xFFFFFFFF`, so as
authored the icon is invisible inside an opaque white hexagon. The original
overrides the backdrop at runtime from a 14-row table at `0x08ab0844`, alpha
`0x80` (pink for the eight attack weapons, green for Turbo, Shield and
Autopilot, blue for Bomb and Mine); the icon stays white. This build draws those
words source-over. Law, evidence and confidence 92:
[pickup-colour.md](../ghidra/functions/psp-pulse-usa/pickup-colour.md); the
page [pickups](../gameplay/pickups.md) carries the summary.
The fade is measured too (2026-10-30): the word is scaled by an eased
overshooting curve over 0.42 s after the grant, held 0.33 s and played
backwards after use. HD, Omega and 2048 carry the same table (2048 with a different rate, what draws it
there unverified), Pure has no backdrop (same page, "Checked on the other titles").

### The place and the total time are authored at one anchor, so one of them has to go

`Arcade_HUD.xml` - the single-race and tournament layout, and **the only one of the
five that carries the place widgets at all** - authors `TotalTime` and `Position`
inside the same `<Item OffsetX="445" OffsetY="5">` with the same everything:

```text
<Text name="TotalTime"><Values scale="1.0" font="HUD" align="right" vertalign="bottom" x="0" y="30" .../>
<Text name="Position"> <Values scale="1.0" font="HUD" align="right" vertalign="bottom" x="0" y="30" .../>
```

Both resolve to `(445, 35)`, right-aligned, so the place's single digit lands on
the last digit of the time. The captions collide too, less exactly: `TotalTimeTxt`
is right-aligned to 445 and `PositionTxt` to 460, which is inside a `HUDSmall`
`"TOTAL"`.

**Coincidence is this dialect's way of saying "at most one of these is live"**, and
the precedent is in the same file: thirteen weapon icons, every one at `x=240 y=35`,
of which the code draws the one being carried. **Confidence 95** for the
coincidence - it is measured, and reproducible with

```sh
# Single-quote the path so your own shell's quoting reaches `just` intact -
# `wad` now hands its arguments through unmangled (see justfile's own
# `positional-arguments` comment); a *doubled* backslash used to be needed to
# survive an unquoted `{{ARGS}}` interpolation eating one layer, and would
# now reach the archive as a literal double backslash and fail to hash.
just wad cat --expand <image>:PSP_GAME/USRDIR/Data.wad 'Data\XML\Arcade_HUD.xml'
```

**The place is the one that wins, and the original was asked.** Confidence **95**,
up from the 55 this section shipped with for a few hours: a single race driven on
the real game (PPSSPP under Xvfb, `psp-drive.py menu --single-race`,
`pulse-psp-usa`, 2026-08-11 - recipe on
[ppsspp-debugger.md](../reverse-engineering/ppsspp-debugger.md#running-without-a-real-display-xvfb-works-no-compositor-needed))
reads

```text
pos
8 / 8
```

in the top-right corner, on the grid and again fifty seconds into the lap, with
**no total time anywhere on the screen**. Two frames, both `POS`, no clock.

**The place was never the reason, and the anchor is not why the clock is
missing.** This section originally read the missing clock as the place winning a
shared anchor and said `Elimination_HUD.xml` "keeps its clock" because it authors no
`Position`. Both halves are wrong. `PlayerStatus_Update` (`0x0883b3b8`) leaves the
clock's target at `-1` in every mode but Time Trial, Speed Lap, Free Play and
Multiplayer Time Trial, and `Hud_UpdateTimeCluster` (`0x0881c9d0`) hides
`TotalTime`/`TotalTimeTxt` on `-1`: the clock is hidden in a single race whether
or not a place is up. A live PPSSPP frame of an **Eliminator** race
(2026-09-30, `g_game_mode` 8) has no `TOTAL` in its top-right corner although its
layout authors no `Position` - the corner holds `KILLS (5)` and the per-craft kill
column - and both widgets' flag words read with the visible bit clear. See
[`race-progress.md`](../ghidra/functions/psp-pulse-usa/race-progress.md#which-modes-hide-the-clock-confirmed-live-2026-09-30)
for the evidence. `Zone_HUD.xml` authors no `TotalTime` at all (only
`TimeTrial_HUD.xml`, `Elimination_HUD.xml` and `Arcade_HUD.xml` do), so there is
nothing to hide there.

The rule this build applies is [`oag_title::HudArt::total_time_timed_modes_only`]
(true for Pulse alone): outside Time Trial and Speed Lap both widgets are hidden.
`oag_hud::place_owns_the_anchor` stays for the titles the flag is `false`
for - 2048 draws `TOTAL` beside `POS` on a live frame, and HD and Pure are
unmeasured - where it asks the *layout*, not just the readout. **The caption pair was measured directly on a single race, 2026-09-30**
(own PPSSPP, Venom single race on Talon's Junction, `g_game_mode` 3, at `0.23.7`):
`PLAYER_HUD+0x30` reads `0xffffffff`; `TotalTime` (`hud+0x200`) and `TotalTimeTxt`
(`hud+0x204`) both have flag word `0xb082`, visible bit `0x4` clear, against `0xf086`
on `CurrentTime`, `BestTime`, `Position` (`hud+0x240`) and `PositionOf`
(`hud+0x244`); the frame reads `pos` over `8 / 8` and no `TOTAL` anywhere. So the
`TOTAL` caption is hidden by the same `-1` gate as its clock, and `POS` is not
hidden by anything: the two never compete for the corner in Pulse. The **~5 px
overlap argument is retired** - nothing in the original is suppressed because of an
overlap. In Time Trial and Speed Lap the clock and its caption show and there is
no field, so no place. `place_owns_the_anchor` is therefore redundant for Pulse
(the mode gate decides first) and remains only for the titles the gate is off for.

**The same two frames settle a second question nobody asked them.** The original
places its own **parked player 8th of 8 on the grid**, before anyone has crossed
the line - not 1st. That is independent corroboration of the lap-1 rule in
`oag_race::Standing::distance`: a craft that has not reached the line is behind the
field, and the arithmetic that read it as almost a lap ahead disagreed with the
original as well as with common sense. See [ai.md](../gameplay/ai.md#the-field-is-placed).

Found by `no_two_live_widgets_share_an_anchor_on_any_shipped_layout`, which is a
new ground-truth check and reported this collision the first time it ran. Its unit
counterpart in `oag_hud` had claimed for months that the shipped layouts were
checked; they were not.

**A bar and its background share a rectangle exactly**, differing only in colour -
pinned by `each_bar_exactly_overlays_its_own_background`. So the fill can only be
a horizontal crop of the same art rather than separate geometry, and `*Mark` is a
slider riding on top. That reading drives the draw code and is **confidence 80**:
it follows from the geometry but has not been checked against a reference frame at
a known speed.

## Localisation keys

The `idstring` values resolve through the language plugin's string table. 38
`IG_HUD_*` keys exist in the binary (`IG_` = in-game), which is a more complete
element inventory than the layouts themselves - several have no widget in any
shipped layout:

`IG_HUD_LAP`, `IG_HUD_CURRENT`, `IG_HUD_TOTAL`, `IG_HUD_BEST`, `IG_HUD_LAP_REC`,
`IG_HUD_NEWLAP_REC`, `IG_HUD_PLAP`, `IG_HUD_FIN_LAP`, `IG_HUD_WRONG_WAY`,
`IG_HUD_1ST`, `IG_HUD_2ND`, `IG_HUD_GOLD`, `IG_HUD_SILVER`, `IG_HUD_BRONZE`,
`IG_HUD_RECORD`, `IG_HUD_KILL`, `IG_HUD_KILLS`, `IG_HUD_CONT_ELIM`,
`IG_HUD_ZONE`, `IG_HUD_ZONES`, `IG_HUD_PERF_ZONE`, `IG_HUD_PERF_BOOST`,
`IG_HUD_NEW_ZONE_RECORD`, `IG_HUD_NEW_SCORE_RECORD`, `IG_PAUSE_QUIT`.

## Parse the disc, or commit a derived definition?

A reasonable question, since the menus use **our own** format
(`assets/ui/menu.toml`, see [menus.md](../architecture/menus.md)) rather than the
disc's. Why not export the HUD geometry once and commit the result?

**Because [ADR-0006](../architecture/adr/0006-no-copyrighted-content.md) forbids
it.** The rule is "no game content in the repository, ever. No assets, no
executables, no extracted data, and **no derived data that reconstitutes the
original**." A file carrying all 211 widgets' pixel coordinates, colours and
atlas UVs is exactly derived data that reconstitutes the original's HUD - a
transcription in a different syntax, not a description of a format. It is the same
line [`handling-stats.md`](../formats/handling-stats.md) draws: *a field name is a
description of the format, a tuning table is the content itself.*

Note that `just audit-leakage` would **not** catch it: the check is
extension-based (`.chd`, `.wad`, `.elf`, …) and a `.toml` passes. The rule is the
constraint here, not the tooling - and committing one would be a new and much
larger instance of the breach [`HANDOVER.md`](../../HANDOVER.md) already flags as
an unresolved decision, where two physics pages quote shipped tuning
values.

### What the idea is right about, and how to get it

Everything except committing the file:

- **An exporter to a gitignored artifact.** A `just` target that reads the disc
  and writes our own format under `data/`. Inspectable, diffable, editable, and
  it makes the geometry visible without a hex editor. No leakage, because `data/`
  is gitignored and the artifact is the player's own.
- **Our own format as an *override*, committed.** A layout **we author** -
  widescreen anchoring, a modern HUD, a de-cluttered one - is our work and is
  fine to commit. That is the genuinely valuable version of the idea, because it
  does something the disc's data cannot: the original's layout is hard-authored
  for 480x272, and a 16:9 or ultrawide HUD wants anchors rather than absolute
  coordinates.
- **No fidelity cost.** Parsing the disc means the HUD automatically matches
  whatever region and revision the player owns. A transcription pins one disc.

### And the decision is cheap to defer

[`hud::Layout`](../../crates/hud/src/lib.rs) is already the seam. It is a plain
geometry type; `Layout::from_xml` is *one constructor*. A `from_toml` beside it is
additive, and nothing downstream - `draw_list`, the renderer, the tests - changes.
So there is no lock-in either way, and no reason to decide now.

There is also no scenario where a committed definition unlocks playing without a
disc: a race needs track geometry, ship models and handling stats from the same
archive.

## The shipped art is raster, and the disc suggests it was not always

Worth writing down because the HUD *looks* vector-native - flat fills, hard edges,
geometric chevrons and bars - and it is fair to ask whether any of it is.

**Everything this build draws is rasterised, and all of it is authored for
480x272:**

| Asset | What it actually is |
| --- | --- |
| `PulseHUD.mip` | 256x256, **8 bpp paletted raster**, 84 of 100 `Src=` references |
| `PulseHud.fnt` | 512x256 **4 bpp paletted bitmap** glyph atlas |
| `small.fnt` | 256x128, likewise |

So every bar, chevron, icon and digit is pixels, and at a modern window size it is
being magnified: the 1440x816 captures in this project are already a ~3x upscale
with linear filtering, which is exactly why the zoomed glyph comparisons look soft.
At 4K it is ~8x. The one exception is `HeadToHeadBar`, which carries no `Src` and is
a solid `Draw::Fill` - resolution-independent by accident rather than by design.

**But 26 `Data\HUD\*.vex` files are polygonal geometry.** They are named exactly
after HUD elements - `Bar_1`, `Bar_2`, `Bar_3`, `Bar_outline_1`, `Speed`, `Shield`,
`Lap`, `Position`, `Thrust`, eleven `Weapon_*`, `Zone_Bar_*`, `Zone_outline_1` -
and their embedded Maya source paths and node names are unmistakably meshes:
`polySurfaceShape1`, `polySurface01_nolight`, `Cube1_nolight`, `Lap1_nolight`,
several carrying `AnimEnd` markers. The `_nolight` suffix is what you would name
flat-shaded overlay geometry.

**Corrected 2026-10-22: Pure's layouts do name them.** `Arcade_HUD.xml` and
`TimeTrial_HUD.xml` author `Bar_1`, `Bar_3` and `Bar_outline_1` as the `Speed3D`,
`Shield3D` and `Overlay3D` `<Mode3D><Model>` widgets, and `Zone_HUD.xml` the `Zone_Bar_*`
and `Zone_outline_1` set under the same names: Pure's speed and shield gauge is these
models, not `<Image>` bars. They are drawn as of that date
([`pure-status.md`](../formats/pure-status.md#the-speed-gauge-is-three-models-2026-10-22)). What
follows is what the Pulse layouts and `BOOT.BIN` say, which is still that no Pulse layout
names one. They are also `.vex` **version 4** with root class
`0x0ee`, which [vex.md](../formats/vex.md) says does not occur in Pulse.

What that means is **not** established. The defensible reading is only that a
geometry representation of these elements existed in the pipeline; whether it was
the source the `.mip` atlas was baked from, an abandoned approach, or another
platform's path is unknown, and the class-`0x0ee` decoder does not exist yet to
look. Do not write it up as "the HUD was vector".

### Redrawing the art as vector is a good future option, and the seams are already right

Recorded as a direction, not a decision:

- **Resolution independence is the payoff.** A vector or procedural HUD is sharp at
  any window size, and the original's own layout is hard-authored for 480x272, so a
  16:9 or ultrawide HUD wants anchors rather than absolute pixels anyway - the same
  argument as the override format below.
- **Our own art is committable.** This is the useful asymmetry with
  [ADR-0006](../architecture/adr/0006-no-copyrighted-content.md): a *transcription*
  of the disc's layout is derived data and cannot be committed, but art **we** draw
  is our work and can be. So the vector path is the part of a "commit an artifact"
  idea that is actually available.
- **The seam exists.** `hud::Sprite` carries a destination `rect` and a source `uv`
  independently, and `draw_list` decides only which widgets are live. Substituting a
  vector or procedural draw for the atlas sample is a renderer concern; `Layout`
  stays the geometry source and the tests stay valid.
- **Keep the layout disc-derived.** Only the *art* becomes ours. Parsing the disc's
  geometry is what makes the HUD match whatever region and revision the player owns,
  and it is what keeps this out of ADR-0006's way.
- **Some of it is already vector.** The bars sample a wedge out of the atlas, but
  they are a rectangle and a crop; `Draw::Fill` draws one with no art at all. The
  bars are the cheapest thing to convert and the most visible.

## Deferred, and known

Recorded so none of this reads as undiscovered work.

- **The `<Mode3D>` layer: the countdown only, now.** `Pulse_Ready_Go` and
  `Cockpit_321GO` still need a second pass with its own projection.

  **Two different objects both plausibly answer "the countdown", and they
  must not be conflated - a mistake this project's own notes made for one
  session before catching it.** One is *this* `<Mode3D>` HUD overlay widget -
  the on-screen "3, 2, 1, GO" graphic drawn near the camera. The other is the
  **track-side starting-line gantry**, a physical 3D object standing on the
  circuit itself, authored per track through `TrackStartup.xml`'s billboard
  slot 8 and unrelated to any HUD layout file - see
  [`billboards.md`](../ghidra/functions/psp-pulse-usa/billboards.md), which has an
  open handover thread of its own tracking exactly which mesh a given circuit's
  gantry resolves to. Findings below are about the **HUD overlay only**; the gantry is a separate,
  still-open question, and it is the more likely home for a player's memory of
  Zone looking different, since it is the one actually standing in the world.

  **The HUD overlay does not vary by mode or view, confirmed 2026-09-02 on all
  three titles checked - `oag-wad`/`psarc.py cat` straight off each disc,
  not inferred.** Pulse's `Arcade_HUD.xml`, `TimeTrial_HUD.xml`,
  `Elimination_HUD.xml` and `Zone_HUD.xml` all carry an identical
  `<Model name="ReadyGo">` entry, `Src="Data\HUD\Pulse_Ready_Go.vex"`, same
  `x`/`y`/`z`/`ztest`, plus an identical `Cockpit321Go` entry pointing at
  `Data\HUD\Cockpit_321GO.vex` - Zone's own copy is byte-for-byte the same
  block as Arcade's. Pure's `Arcade_HUD.xml` and `Zone_HUD.xml` agree the same
  way on a single model, `Data\HUD\Ready_GO.vex` (Pure has no separate cockpit
  entry in either file) - measured in more depth in
  [`rendering/start-gantry.md`](../rendering/start-gantry.md#wipeout-pure-no-track-side-gantry-at-all-confidence-85)'s
  Pure section, since it turned out to be the nearest thing to a gantry this
  title ships: 3 static mesh nodes, an all-white varying-alpha palette, and a
  per-node `TEXOFFSET` scroll unrelated to the track-side gantry's per-vertex
  UV-cell walk. **HD/Fury agrees too, and more thoroughly than
  either PSP title**: its `hud_ready_go.xml` fragment - included by every
  mode's own HUD file via `LoadXML SrcRel`, per this page's own "`SrcRel`
  resolves against the including file's directory" section above, which
  raised exactly this possibility - is **byte-identical across every skin
  checked**, including the default (`/data/xml/`), the `2097_hud` and
  `wo3_hud` skins, and even `splitscreenzone_hud`: all four reference the
  same `Data\HUD\Pulse_Ready_Go.vex` (HD's own asset at `/data/hud/
  pulse_ready_go.vex`), no `Cockpit321Go` sibling found alongside it this
  pass. So **the on-screen "GO" graphic itself is shared across every mode on
  every title checked so far** - Pulse, Pure and HD alike. Zone's own HUD
  layout differs only in its *other* widgets (Pure's Zone layout swaps in
  `Zone_Bar_1/3.vex` and `Zone_outline_1.vex` for the speed/shield bars, in
  place of Arcade's `Bar_1/3.vex`/`Bar_outline_1.vex` - a skin change to the
  HUD bars, nothing to do with the countdown).

  **Correction, 2026-09-06: HD's `hud_ready_go.xml` is disabled, not just
  present.** Its `<Mode3D>`/`<Model>` tags are actually spelled `<aMode3D>`/
  `<aModel>` - the same "authored to be skipped without deleting the
  reference" convention this project's own `docs/formats/hd-hud.md` documents
  for `<aLoadXML>` in `DATA05`'s `speedlap_hud.xml`. `LoadXML_Item` keys on
  the literal tag name, so this fragment is never parsed at all on HD. "Byte
  identical across every skin" above is still true of the fragment's *text*;
  it is not evidence the widget draws - see
  `docs/ghidra/functions/psp-pulse-usa/countdown-widgets.md` for the full
  finding, reached while chasing Pulse's own countdown placement.

  **The track-side gantry is a different story, and it is where a real
  difference is confirmed - on HD, from the disc, not a string search this
  time.** `PS3_GAME/USRDIR/DATA00.PSARC` and `DATA02.PSARC` carry, under
  `/data/billboards/hd_adverts/321go/`, four distinct `.vex` meshes with four
  distinct byte sizes - `321go_startfinish.vex` (12,544 B), `321go_zone.vex`
  (8,368 B), `321go_hd_zone_battle.vex` (10,304 B),
  `321go_hd_detonator.vex` (11,568 B) - real geometry differences, not
  aliases of one shared file. **Which one a given race actually instantiates
  is still the open handover thread's own question**, not settled here or by
  this session. 2048 ships the same four plus two of its own
  (`321Go_2048.vex`, `321Go_2048_Combat.vex`), found by string search rather
  than a full archive listing - not yet cross-checked the PSARC-listing way
  HD was here.
  **A player's memory of Zone showing a different countdown most plausibly
  comes from this gantry, on HD/Fury or 2048** - the on-screen graphic is
  ruled out on every title checked, but the physical track object is a real,
  disc-confirmed difference on HD, still open on whether it actually gets
  drawn per mode.

  **The weapon sights came off this list on 2026-08-26** - they are drawn, and as
  2D quads rather than through a 3D pass. The three model names this entry used
  to list are right; what was missing is that they are **nine widgets over three
  models**: `missile_sight_1` ... `missile_sight_4` all instance
  `missile_sight_outer.vex`, `missile_sight_inner` has its own, and
  `leachbeam_sight_1` ... `leachbeam_sight_4` instance `leachbeam_sight.vex`.
  Each model is a single flat textured quad, so that block needs no projection
  of its own - only a per-quad rotation. **The quad's size is a title
  difference, not a constant**: Pulse's three measure `7.9978027` units square
  and Pure's `missile_sight_inner.vex` measures `11.999471`, both read off the
  vertices at load into `oag_hud::sprite::Placed::quad_extent`.
  `hud::sight_draw::SIGHT_SIZE` still draws all of them at Pulse's `8.0`,
  which is a known flattening rather than a reading - `model_draw` already
  takes the per-model extent and `bracket_draws` does not. See
  [lock-sight.md](../ghidra/functions/psp-pulse-usa/lock-sight.md), which also
  identifies the lock tone as `~ROCKLOCK`.
- **Eliminator's HUD.** Its layout parses; nothing drives its own widgets yet.
  **Zone's no longer belongs on this line** - `"Zone"` and `"Score"` in
  [`text_for`](../../crates/hud/src/draw.rs) draw the counter and the
  score, and as of 2026-08-28 so does a voice line at each milestone this
  title's own `speech_zone.bnk` names one for, see
  [`oag_sound::sfx::Announcer`](../../crates/sound/src/sfx/announcer.rs).
  **Wipeout HD's own Zone counter still has nothing to draw it with**, and not
  for the reason Pulse's did: HD's `zone_hud.xml` authors no `"Zone"` text
  widget at all - the counter is `ZonePlus0`-`ZonePlus10`, a row of
  statically-labelled `"1"`-`"10"` text widgets beside `ZonePlusLight0`-`10`
  image widgets (`docs/formats/hd-hud.md`'s `ALWAYS_ON` list), which reads as a
  light-up dial rather than a number readout, alongside `SpeedClass`/
  `NextSpeedClass` text widgets that likely pair with the `MR_*` speed-class
  voice lines `speech_zone.bnk` also carries
  (`docs/formats/psp-audio.md#speech_zonebnk-names-the-zone-announcer-one-ladder-per-title`).
  Unread on HD's own executable and undrawn here rather than forced onto the
  Pulse-shaped `"Zone"` match arm, which would be wrong for what this widget
  set actually is.
- ~~**Medal targets.** `IG_HUD_GOLD`/`SILVER`/`BRONZE`/`RECORD` need
  progression data...~~ **Closed 2026-09-28** - see "Medal targets, closed
  2026-09-28" below.
- **`IG_PAUSE_QUIT`.** Drawn since 2026-11-07, as the pause screen's QUIT RACE row ([the pause
  menu](pause-menu.md)); it drops the parked race.
- **Unreferenced `Data\HUD\*.vex` models** (Pure's gauge set, `Bar_1`/`Bar_3`/`Bar_outline_1` and `Zone_*`, is referenced and drawn as of 2026-10-22; the rest of the 26 below is not). `Bar_1`, `Speed`, `Shield`, `Lap`,
  `Position`, `Thrust`, 11 `Weapon_*`, `Zone_Bar_*`, `ghostship`, `grid`,
  `memory_stick_anim` (whose texture the [save icon](save-notice.md) draws). Referenced by **no** layout's `Src=` and by no string in
  `BOOT.BIN`. They are also `.vex` **version 4** with root class `0x0ee`, which
  [`vex.md`](../formats/vex.md) says does not occur in Pulse and
  `vex::CLASS_NAMES` does not know. A separate open thread; the 2D HUD is complete
  without them.
- **Text outlines** (`BorderColor`) and **`CalcBlur`**.

### Medal targets, closed 2026-09-28

**The tier `TotalTimeTxt`'s caption table switches on is read, and it is
honest against data this build already has.**
[`hud-time-caption-substitution.md`](../ghidra/functions/psp-pulse-usa/hud-time-caption-substitution.md)
found the selection *mechanism* first; what fed its ordinal tier stayed open
until a PPSSPP write watchpoint on `*(hud+0x3c)+0x30/+0x34/+0x38` (armed live
off `g_hud`, `0x08ab0838`) caught every write inside `PlayerStatus_Update`
(`0x0883b3b8`), across an eight-second drive of a real Venom Time Trial on
Talon's Junction, `pulse-psp-usa.chd`. Full law, the five write PCs and the
two reference frames this closes on:
[race-progress.md](../ghidra/functions/psp-pulse-usa/race-progress.md#the-target-time-readout-0x780x7c0x80-closed-2026-09-28).

**It is a different tier from `Cell_EvaluateMedal`'s, as this section
suspected, and the two are related by exactly `2 - medal` on the three
tiers they share.** `Cell_EvaluateMedal` (`race-campaign.md`) numbers
`0 = gold, 1 = silver, 2 = bronze`, evaluated once, at the end of a race;
`PlayerStatus_Update`'s own tier - `0 = BRONZE` up to `3 = RECORD`, matching
this page's caption table - is evaluated **every tick**, live, against the
*same* cell's `gold`/`silver`/`bronze` fields for a campaign Time Trial or
Speed Lap cell - **except that `RECORD` can win there too**, when the
player's own stored personal best for the cell already beats gold and the
live pace beats that best as well. Otherwise (no campaign cell) the tier is
always `RECORD`, compared against that same personal-best store narrowed by
the track's own best time - which is what the frame `hud.md`'s own
"structural finding" first noticed (`record` where the layout authors
`Total`) turns out to be: a non-campaign Time Trial, comparing against a
personal-best/track-record pair rather than a medal at all.

**Implemented for the whole target-time block, 2026-09-30.**
[`oag_hud::TimeTrialPace`](../../crates/hud/src/time_trial_pace.rs)
reimplements the live tier as a pure function of the elapsed tick count
(`race_ticks` for Time Trial, `lap_ticks` for Speed Lap). A campaign cell
races `oag_tables::race_campaign::Cell::gold`/`silver`/`bronze`; any other
Time Trial or Speed Lap is `RECORD` throughout, counting down to
`min(stored best, authored time)` - `<RaceTimes>` for Time Trial, `<LapTimes>`
for Speed Lap, both from the circuit's own `stats.xml`
(`oag_hud::RecordTarget`, read at load off `FEData.wad` like the
campaign's AI-skill lookup). A campaign cell whose stored best already beats
gold shows `RECORD` while the run is ahead of it, as the original does.
`RaceStage::draw_hud` and the headless capture path both compute it.
**Checked against the original on the same ship and track**: a Venom Time
Trial on Talon's Junction shows `record 1.33.2` at `0.23.7` on the live PPSSPP
frame and `rekord 1.33.2` at `0.23.8` on ours (German UI), and `1.57.0` at the
start of the run (`117.0 s`). **The stored best is this build's own, keyed by
circuit, mode and class - chosen, not measured.** The original keys its store
by team (`FUN_088091a0`, `Profile_GetBestRaceTime` in
[race-progress.md](../ghidra/functions/psp-pulse-usa/race-progress.md#the-stored-best-fun_088091a0-and-the-record-branch-closed-2026-09-30)),
which `oag_records::Key` has no field for, so a run in one team's ship
races the best of any team's. A track whose `stats.xml` does not read (the load
report says so; Pulse on either pressing and HD read it, see below) draws the plain elapsed clock in a plain race, as the original does when
its track record is null; a campaign cell still races its own ladder.

### HD's RECORD, 2026-10-21 (`hd-go-board-hud`)

**The original's HD Time Trial reads `RECORD`, and ours read `TOTAL`: the loader read `stats.xml` on Pulse only.**
All thirteen HD Time Trial pairs show `RECORD` in the top-right panel with a time that, added to the race clock,
is 599.0 s (Ubermall `9.46.1` at `0.12.9`; Modesto Heights `9.46.2` at `0.12.7`; Chenghou Project `9.47.0` at `0.12.0`).
Live on RPCS3 (Modesto Heights state, one boot): the HUD's record struct holds, at `+0x3c`, `53040` while its `+0x30`
(the race clock, f32) reads `68.606`; `53040 + 6860.6 = 59900.6` centiseconds, so the cluster counts down from
59900 cs. That is HD's own `/data/environments/<dir>/stats.xml`: every one of its thirteen Time Trial circuits (and
`_reversed`) authors `<RaceTimes Flash="599" Phantom="599" Rapier="599" Venom="599"/>` and `<LapTimes ... "59">`. Pulse's
reader (`oag_tables::track_stats`, `oag_hud::RecordTarget`) parses it unchanged, and HD's HUD layout already
carries the `TotalTime`/`TotalTimeTxt` widgets the pace drives, so the whole fix was the load: **every title but
Pulse on a PSP disc now reads the file out of the race's own archives** (`oag_raceplay::load::track_stats`), and the
caption becomes the disc's own `IG_HUD_RECORD`. Ours then reads `9.46.0` at `0.12.9` on Ubermall against the
original's `9.46.1` (the one-tick difference of the clock readout both sides share). The stored best is chosen as on
Pulse (this build's own, per circuit, mode and class; no profile in the pairs has one).
The code is HD's `FUN_00094598` (`Hud_UpdateTimeCluster`, [hud-readouts.md](../ghidra/functions/ps3-hdfury-eu/hud-readouts.md#the-time-cluster-hud_updatetimecluster-0x00094598)),
fed by `PlayerStatus_Update`'s branch for modes `5`/`0x13`/`10`: with no ladder it chases `min(stored best,
<RaceTimes>)`, as Pulse's does.
**Cross-title: ported to the title family.** 2048 and Omega read through the same path (`stats.xml` under
`data/environments/<dir>` in their archives where it exists; the load report names the entry or says it did not
read), which is the HD law they inherit; not measured on either, no capture path. Pure: its stats do not sit under
the race's archives, so it keeps `TOTAL` (checked, differs: unmeasured here).
`crates/raceplay/tests/hd_record_target_ground_truth.rs` pins 599 s on Ubermall and on `DEFAULT_TRACK`.

### A downloadable circuit's RECORD

A Pulse pack keeps its circuit's `stats.xml` or `stats_reversed.xml` in `PACKn.edat`, beside the geometry
(`docs/formats/dlc-pack.md`), one direction per pack: Mirage `08`/`11` forward, Harimau `12`/`15` forward,
Icaras `11`/`12` reversed, Auricom `08`/`15` reversed. On the PSP disc the loader read `FEData.wad` only, so
all eight read `TOTAL`; it now falls back to the race's archives (`load/track_stats.rs`). PS2 reads the race's
archives already and was right. The original counts **down** on Vostok Reef White (Auricom's `08_Track`
reversed): `1.41.6` at race clock `11.36` s from that file's Venom figure of 113 s (one frame, confidence 80).
The same record feeds the AI's ambient skill where the craft's title reads the circuit's curve, so opponents on a
pack circuit fly its authored curve, and `Track Creation`'s distance prints its `<Physical Length>`. No campaign
cell of the disc names a pack circuit (the campaign reader is unchanged).
`crates/raceplay/tests/pulse_dlc_record_ground_truth.rs` reads every circuit of both pressings.

### Medal messages, 2026-10-06

**The report from play: a Zone run or a Speed Lap goes on after
gold, and nothing on screen says a medal was earned.** The question was whether
the original draws something there that this build lacks.

**Measured negative, by static census (confidence 85): the original draws no
mid-race medal.** `Cell_EvaluateMedal` is reached from the end-of-race record
and two menus, never from the race HUD; the HUD's own message lines name eight
events and a medal is none of them; Zone's layout has no medal or target widget.
Evidence, addresses and the one-sided limit of it (no live frame of a campaign
Zone or Speed Lap crossing a threshold was obtained - the fresh profile has
those cells locked) are in
[hud-messages.md](../ghidra/functions/psp-pulse-usa/hud-messages.md). What the
original does show mid-race is the live target tier in `TotalTimeTxt`
(`IG_HUD_GOLD`/`SILVER`/`BRONZE`, "Medal targets" above) - the tier the current
lap is on pace for, which in Speed Lap resets every lap and so is not an award.

**What ships, on request: chosen, not measured, no
confidence score.** A campaign **Zone** or **Speed Lap** cell raises
`Gold medal awarded` (`ER_GMA`, `ER_SMA`, `ER_BMA` - the end-of-race screen's own
phrases, resolved from the disc's table) the tick the player's result first
reaches a tier, and again on each better tier. The test is
`RaceStage::campaign_medal` asked mid-race - the same `Cell_EvaluateMedal` law
the results use, so it never promises a medal the results withhold. The race is
**not** ended here: Pulse ends none of these on a medal, and neither does HD in play, whatever its
Speed Lap code reads like ([speed-lap-end.md](../ghidra/functions/ps3-hdfury-eu/speed-lap-end.md)).

The presentation is the original's, not invented: the line goes into the
message lines `Info1` to `Info4` the layouts already author
(`oag_hud::messages`), with the slot law decompiled from `Hud_UpdateMessages` -
four seconds, the `sin(pi * (1 - (t/4)^6))` fade, green for a good message, one
line per 0.8 s when several are raised together. That law is itself decompiled
and not yet checked against a live frame.

**HD, Pure, 2048 and Omega read, 2026-10-12** (`oag_title::HudArt::message_slots`
and `lap_hud`; the evidence pages are each binary's `hud-message-triggers.md`).
The slot law is the same machine on all of them; what differs is data:

- **HD** composes `Info1`-`Info4` through `InfoTextParent`, and **its lines have a
  backing frame** (`FrameMiddle1`/`FrameLeft1`/`FrameRight1`, the same alpha as the
  text), drawn since 2026-10-12 (`oag_hud::messages::backing`; the earlier note that
  HD authors no backing frame was wrong, and is why a bright backdrop washed the
  text). HD announces a medal through these lines in Speed Lap (the measured
  trigger: every best lap inside a tier, with `gold_med_shrt` and its siblings),
  **wired 2026-10-16** as `LapHud::speed_lap_medal`; every other title's line below
  raises on a tier improvement.
- **Pure** keys its eight phrases `HUD_<English>`, draws them **white** and words the
  gap as a sentence ("You are 2.0 secs behind"); its `HUD_Perfect Zone!` and
  `HUD_New Zone Record` are never raised in a race, so its lack of `ER_GMA` stays:
  nothing draws there.
- **2048** authors `Info1`-`Info4` in its composed layouts (the earlier note that
  it has none was wrong) and drains the flag word as HD's routine does; Omega's
  drain and gap read as HD's. **Ported**, with the split table of both chosen from HD.

**A standing line, added the same day (chosen, not measured).** The banner is
four seconds and then the player cannot tell which medal is already safe, so the
last of the four slots (`Info4`) now keeps the best medal earned so far for the
rest of the race, in the same disc phrase (`Gold medal awarded`) and in the
widget's own authored colour and outline - the words name the tier, so no
colour of this build's own is added (a first version tinted it with the campaign
screens' medal swatches; on HD's orange sky the tint disappeared and the
authored white read). It reuses `Info4`, so it lands where no other widget of
any layout does: Pulse's Zone and Speed Lap layouts author `Info1`-`Info4` at
`(240, 80/95/110/125)`, centred and 0.6 scale, with nothing else within
that band (dumped from the composed layouts 2026-10-06); HD's author them at
`(600, 280/365/450/535)` in a 1920x1080 space in both layouts. While a banner
holds that slot the standing line yields, and it is not drawn while a banner
with the same words is up. `RaceStage` raises both through one function,
`oag_game::medal_watch::tick`, which the headless capture calls too, so a
capture of a real run shows exactly what the window would:
`--campaign-cell grid8_3_2` (Pulse Speed Lap, silver at 44 s) or
`--campaign-cell grid0_4_2` (Pulse Zone, or HD's own `grid0_4_2`). Seen on live
frames: Pulse Speed Lap silver at the lap that earned it and still up ten
seconds on, Pulse Zone silver at zone 19, HD Zone bronze at zone 14. On a very bright backdrop (Pulse's cyan
Zone circuit) the line is as hard to read as every other authored Pulse HUD
label there; nothing here adds a backing the layout does not author.

**HD legibility, checked.** HD authors `Info1`-`Info4` as white `Small` text with
a `0,0,0,0.25` border and no backing, in both Zone and Speed Lap, the same
style as every other HD label (`TimeDiffText`, `ZonePlus*`; the ladder tabs are
the only HD text with a backing). So the washed-out banner on a bright backdrop
is HD's own text style over an overbright sky, not a defect of the line, and
nothing was added. The banner's green is Pulse's runtime colour (`0x30ff30`),
which HD inherits under "unmeasured titles take Pulse's law"; HD's own colour
for these lines is unread.

**`MESSAGE` cue, wired.** `Cue::Message` (`"MESSAGE"`, `hud.bnk`, 0.34 s) plays
dry the tick a slot starts showing (`MessageBoard::just_shown`, from
`Race::tick`), as `Hud_UpdateMessages` does. It resolves on every PSP and PS2 disc
and on HD's `weapons.bnk` (6 waveforms; bank presence only, HD's dispatch is
unread). Checked headlessly: two `--dump-audio` runs of the same Zone race, one
with `--force-medal 400:gold`, differ for exactly 0.34 s from the tick the line
shows. Decompiled, not heard against a live original.

**Title status.** 2048: **checked, applies, not wired** - its campaign events
earn `Pass`/`Elite` (`oag_2048::campaign::Tier`), not gold/silver/bronze, its
HUD dialect carries `message_slots: false` and no `Info1`-`Info4`, and
`RaceMedal` was never seen; a medal line there would need its own phrase and
widget first. Omega: **not checkable** (racing out of scope, no HUD to draw
into). Pure: unchanged - no `ER_GMA` in its table, so neither line draws.

**Not done, and open:** the `gold_med`/`silver_med`/`bronze_med` jingles have no
recovered trigger (unplayed even on the end-of-race screen) and stay silent.
Time Trial raises nothing mid-race: its medal is at the finish. Eliminator
(kills against gold) would take the same hook and was not asked for. The
lap-crossing lines (`IG_HUD_PLAP`, `NEWLAP_REC`, `FIN_LAP`) are raised since
2026-10-14 by `oag_raceplay::lap_messages::LapWatch`, **one per person on this
machine**: each slot's own wall scrapes (the original's `craft+0x860 & 0x20`),
rival bumps and laps, shown in that slot's own view (`SlotHud::messages`), see
[split-screen.md](../rendering/split-screen.md). The other events (`PERF_ZONE`,
`NEW_ZONE_RECORD`, ...) have no recovered trigger and stay unraised. A capture aid, `--force-medal TICK:TIER`, shows the
line on any `--race` capture; the real trigger needs a campaign cell, which a
headless run cannot reach.

## Lap counting was the one real blocker

**Resolved 2026-09-16**: `Hud_UpdateLapCounter` (`0x0881a690`) writes `Lap`
and `LapOf` from the `"PLAYER_HUD"` block's `+0x08`/`+0x0c`, which
`PlayerStatus_Update` fills from `craft+0xacc - 1` and `g_race_laps`; the
counter itself is `Craft_UpdateLapProgress` (`0x08842a18`). See
[race-progress.md](../ghidra/functions/psp-pulse-usa/race-progress.md). The
paragraphs below are the search as it stood, kept because the widget-name
lead in them is what found it.

`Lap`, `LapOf` and `Lap Outof` have geometry but no source.
[`track.md`](../formats/track.md#where-is-lap-counting) records `gate` (class
`0x3ca`) as having **no** runtime class registration - all 46 registrar callers
enumerated - and the `SplinePt.flags` (`+0x61`) reading as unverified and zero on
every control point of `01_Track`.

The layouts sharpen the search, because the widget names are in the binary:

- **`FUN_0881fbec`** (`0881fbec`-`08820d77`) is the widget bind: the only referrer
  of `"SpeedBarBg"` (`0x08a79f30`), with 20+ references to the `"HUD->"` path
  prefix. **Whatever writes the `Lap` widget's string is the lap counter's
  consumer.**
- **`FUN_0882d1a0`** is the only referrer of `Data\XML\TimeTrial_HUD.xml`, so it
  selects the per-mode layout.
- The **total** is configuration: the race-setup format string at `0x08a783d0`
  contains `laps="%d"`, and `RC_LAPS`/`RC_LAP` (`0x08a824bc`, `0x08a82f54`) look
  like config keys.

Nothing is renamed on the strength of the above - see
[ADR-0005](../architecture/adr/0005-ghidra-conventions.md) and the
[confidence rubric](../reverse-engineering/confidence-rubric.md).

## Pulse's HUD text steps the pen a whole pixel per glyph (2026-10-21, `pulse-one-pair`)

Read off a GE list of the Moa Therma White grid (`scripts/psp-ge-dump.py`, 680 prims): the HUD text is
one `RECTANGLES` prim per string, a rect pair per glyph, vertex type `0x183` (float uv and position), linear
filter. The best-lap row `0.00.00` at scale 0.6 has its glyphs at x = 34.5, 44.5, 48.5, 58.5, 68.5, 72.5,
82.5: steps of 10 and 4, where `PulseHud.fnt`'s advances at 0.6 are 9.6 and 3.6. `0 kmh` and the lap
counter step the same way (7 and 13 for 7.2 and 13.2), so each advance is `round(advance * scale)`
(confidence 80: three strings, rounding and not flooring or ceiling separated only by 9.6 and 3.6). Ours
stepped fractionally, so the 7-glyph row ended 2.4 px short and its strokes sat on half pixels.
`Renderer::set_whole_pixel_advances` (set for a title whose HUD is raster art, `HudArt::raster`: Pulse; Pure
has its own pens, below, "Pure's HUD text pens") rounds the pen's step and the width an aligned string is placed by. The 24 Pulse PSP grid
pairs' mean grey difference (0-255, `compare_env.overlap_score` edge correlation beside it) fell 0.08 to
0.17 on each but Moa Therma Black (0.00, no text in its error), the Zone pairs moved +0.01 and +0.02.

**Taken 2026-10-21 (`pulse-hud-finish`).** The glyph rect is the box grown 0.5 px each side and the uv 0.5 texel
(`225.5..249.5` for the box `226..249`), in the PSP's pixel-centre convention (a rect edge at `x.5` covers from pixel
`ceil(x)`). The earlier attempt scored the whole frame, where the text is two percent of the pixels, and saw 7.555
against 7.561; against the HUD boxes, once the strokes were right (next sections), it lowers every one of the 24 grid
pairs (5.86 to 5.63 mean grey difference). Wired for a raster HUD (`set_whole_pixel_advances`, Pulse; Pure has its own pens,
below), text only. The PS2 pair reads +0.003.

## An outlined HUD font is two passes (2026-10-21, `pulse-hud-finish`)

Read off the same GE list (Moa Therma White grid; `scripts/psp-ge-dump.py`, the prims' texture, CLUT and state): each HUD
string is **two** `RECTANGLES` prims over one 4-bit font texture under **two CLUTs**, vertex type `0x183`, linear filter,
blend `SRC_ALPHA, 1 - SRC_ALPHA`. `PulseHud.fnt`'s first CLUT is white with the `.fnt` palette's **alpha** per index
(`0, 10, 21, 34, ...`, the silhouette); the second is white with the palette's **grey level** as alpha (`1, 5, 77, 209,
255` on the body's indices, 0 elsewhere, `ffffffff` at index 12). So the original draws the silhouette's alpha in the
border colour first, then the body's grey as alpha in the text colour, each pass filtered on its own alpha.

Ours mixed the two colours by the filtered grey and then multiplied by the filtered alpha, so a stroke under a pixel
wide, which a 0.6 scale makes of most of them, came out grey and dim (a one-pixel vertical stroke read 183 where the
original's read 228 over the same ground; the summed coverage of the best-lap row was 82.5 against 140.4). `ui.wesl`
now composites the two passes for an outlined atlas (`Atlas::is_outlined`, `hud.z`): `a1 = border.a * coverage`, `a2 =
color.a * mask`, `over(color, a2)` over `over(border, a1)`. The menu fonts (one white, no outline) keep their one pass. **Fills are not text and take neither pass twice:** a fill samples the same atlas's solid patch, and with its border colour equal to its own the second pass drew a translucent one as `2a - a^2` (a quarter-alpha bar read 112, one draw is 64; Pulse PS2's menu atlas is outlined, `docs/tools/compare-page.md`, "`menu-grid` and `menu-cell` re-made"), so a fill's border alpha is zero.
This is why the labels were "slightly less sharp": every sub-pixel offset (+-0.5 px in both axes), uv shift, quad
size and the `integer`/`nearest` sampler modes measured **worse** than the placement already had, so it was never
placement. Gradient energy of the HUD text boxes against the original's: best-lap row 24.6 to 29.1 (original 30.3),
shield text 22.8 to 28.7 (27.8), speed text 26.8 to 33.0 (31.3). The border colour's alpha (`HudBGColour`, 0.25) is
still the layout's; the second CLUT does not carry it, so its exact value in the original is unread.

## Right-aligned HUD text ends on the ink (2026-10-21, `pulse-hud-finish`)

The same list places `0 kmh` at `268.5, 274.5, 277.5, 284.5, 291.5` where ours stood 2 px left, `100%` 1 px left and
the `Record` caption 1 px left: each string's last glyph sits where its **ink** ends at the authored `x`, the advance
less the cell width (`h` 7 less 5, `%` 6 less 5, `d` 6 less 5) shifted right, while the record time (`8`: advance 16,
cell 16) never moved. Confidence 75 (three strings and a control, one list; the speed text matches the race pair
`talons-alongside` too, 0.3 grey over the box). `oag_ui::quads::Faces::push_text` subtracts that trailing bearing from the width of a
right-aligned string when the HUD advances whole pixels. **Centred text is unmeasured and unchanged.**

Over the 26 `pulse-psp` pairs (24 grid, 2 Zone) the HUD boxes' mean grey difference (lap, record, best, current, speed text, shield
text, bar; 480x272) went 9.46 to 5.63 over these three changes, speed text 15.8 to 7.3, shield text 13.4 to 5.4,
record 10.8 to 7.4. Moa Therma Black (a tilted HUD in the original), the Zone Talon's pair and `talons-boost` (text the
original draws mid-fade) are not text errors any more and keep their scene-bound scores.

## HD HUD text: ink-aligned ends and half-unit glyph quads (2026-10-22, `hd-sharp-hud`, `hd-hud-leftovers`)

`HudArt::ink_aligned_text` (HD **measured**, 2026-10-22): `LAP`, `Record` and `0 kmh` (right-aligned) sat 2.8, 3.9 and
about 4 px left of the original's at 1920x1080, `100` and the lap digit (centred) 1.7 px, on all 13 cold pairs alike,
while the whole-HUD, the bars and the left-aligned `KM/H` sat within 0.1 px. With the rule on, the text crops'
phase-correlation peak is within 0.3 px on the pairs measured. Omega inherits HD's HUD engine and font, unmeasured;
Pulse keeps the narrower rule above (right-aligned only, on `HudArt::raster`), Pure its own pens (below); 2048
is unmeasured.

`HudArt::half_unit_glyph_quads` (HD **measured**, 2026-10-22): the RPCS3 draw capture's lap `1` (scale 1.0) is a 15x81
quad over the 14x80 cell, and the lap count `3` (scale 0.6) a 26.8x49.0 quad over the 43x80 cell, both with the uv grown
0.5 texel (44x81): `43 * 0.6 + 1.0` and `80 * 0.6 + 1.0`, so the glyph is magnified 1.5 % past its scale. Omega
inherits HD's HUD engine, unmeasured. Pulse's PSP path does the same on its own flag (`HudArt::raster`); 2048 reads it
off its own text builder ([2048-hud.md](../formats/2048-hud.md#the-text-builder-2026-12-07-hud-2048)), together with kerned ink
alignment and whole-pixel pens.


## The Eliminator field strip (2026-12-02)

A race on Pulse under the FURY rule set (`docs/gameplay/race-modes.md`, "Pulse's FURY rule set") shows
HD's race line on its end, down the left of the HUD: a thin bar, one chevron per craft at its place round the
lap with the lap's end at the top (a craft just past the line is at the bottom), the player's larger and red, a craft facing back turned over. **Ours, not
HD's art or placement:** it was requested (a HUD element on the left hand side, vertically, that shows
the player/racer field, like Fury has on the bottom horizontally), and the layout is the fallback layer's
(`assets/fallback/Data/XML/HUD_field_strip.xml`, art `FieldStrip.pix` from `scripts/gen-fallback-strip-art.py`,
authored in the PSP's 480x272 grid, scaled onto the PS2's). It carries HD's widget names (`EliminatorPositions`,
`ShipLinePos0`-`7`), so `oag_hud::race_line` draws it: a bar taller than it is wide stands the placement on its end
(`bar_y + (1 - fraction) * bar_height`), the fractions are the same as HD's bottom line. No count labels (HD's
`ShipsInFront`/`ShipsBehind`). The fragment also authors the sixteen `ScoreFeedBack` widgets the
floating `+N` draws through ([detonator-pulse.md](../gameplay/detonator-pulse.md), "The floating score"). The fragment is spliced into the title's own layout (`splice_field_strip`, the
assist indicator's mechanism) only for an Eliminator under FURY, so Pulse's own Eliminator HUD is unchanged. **Not in a split-screen race:** the split views draw the title's other layouts (`oag_hud::split_hud`, `SplitHud_Pulse.toml`) and the fragment is not spliced into them, so a two-player FURY race shows the scores and `TARGET ( 200 )` but no strip (open).
Frame cost: one more bar and at most eight markers in a draw list that already holds about 130 sprites, no pass and no
extra texture beyond a 48x24 mask (`oag_hud` tests, `rule_sets` in `eliminator_finish_ground_truth.rs`).

## HD's Eliminator race line (2026-11-06, `eliminator-hud`)

The report: in HD's Eliminator the HUD is missing many elements. Compared on RPCS3
(HD Fury EU, Racebox Eliminator, Vineta K, weapons on: the intro board, the countdown, 30 s of
racing with a weapon held; evidence and addresses in
[`eliminator-hud.md`](../ghidra/functions/ps3-hdfury-eu/eliminator-hud.md)) against
`oag-game --race --mode eliminator --track Data\Environments\01_Vineta_K\track.vex` (the default circuit differs). **The original draws `DATA00`'s
`elimination_hud.xml`** (the `HUD_Elim_*` fragments), not `DATA02`'s `KillsText` design: its
executable has no `KillsText`, and the frames show the widgets only `DATA00` authors.

| Element | Original | Ours before | Ours now |
| --- | --- | --- | --- |
| Lap panel `LAP` and the digit | yes | yes | yes |
| Hexagon round the lap digit (`LapPanel2`) | yes | no | **yes** |
| Shield hexagon and `100` | yes | yes | yes |
| Message line (`Machine Gun`, clipped at its left in both) | yes | yes | yes |
| Race line: bar, two end panels, marker per craft | yes | no | **yes** |
| `ShipsBehind` / `ShipsInFront` (`0` ... `7` on a grid of eight) | yes | no | **yes** |
| `TARGET ( 200 )` header | yes | no | **open** |
| Ranked `NAME ( score )` rows, player's highlighted, rank digit and bracket | yes | no | **open** |
| `MPWeaponIcon` | never in a single-player Eliminator, hidden at bind ([eliminator-score.md](../ghidra/functions/ps3-hdfury-eu/eliminator-score.md)) | no | closed |
| `ScoreFeedBack` popups | raised over a craft the person damages or kills: seen live on HD, read static on 2048 and Omega | yes, on HD, 2048 and Omega ([eliminator-score.md](../ghidra/functions/ps3-hdfury-eu/eliminator-score.md), "The popup") | |

Region metric, the fraction of the original's red HUD pixels (relative redness over 45, within 6 px
of one of ours), the countdown frame against ours at tick 60 on the same circuit (Vineta K,
1280x720, safe area 100 percent): lap panel **0.93** (0.40 before the hexagon), race-line band
**0.51**, whole frame 0.24 (rows missing). The band is 0.0 before the race line existed. Safe
area 100 percent is **inferred from panel geometry** (the original's panels start 52 px in on 1278,
ours match there; at HD's default 90 percent ours sit 40 px further in), the profile was not read.
The grid marker sits at about 0.98 of the bar in ours and 0.96 in the original (x 1085 against
1069 on a 926 px bar): the same end of the bar, 16 px apart, which is the unread `RM+0x1948`
offset or the grid's own placement, not explained. A loose metric (the two worlds differ); the
side-by-sides are the evidence, and the pair is an ad-hoc HUD-region one, not a compare-page pair.

The law is on the page above: each craft's marker at `bar_x + fraction * bar_width`, the fraction
the distance into the lap wrapped to one lap, the player's the last slot, the counts the markers
at or past the player's against the rest (`oag_hud::race_line`). The wiring is generic (a layout
that authors `ShipLinePos0` draws it for a readout that carries a line, `oag_raceplay` fills one
in every Eliminator) and the guard is `crates/raceplay/tests/hd_eliminator_hud_ground_truth.rs`.

**Open, and why.** The rows print a *score*, `craft+0x6f80`, not kills: HD's Eliminator is "reach
the target score", with points for damage, for an elimination and for laps, and a loss on being
eliminated. This build races Pulse's kill-count rule, so there is no number to print and a row of
invented `( 0 )`s would be a stand-in for data the original has. The scoring law, the `200`
target (`g_GameState+0x20`) and the row writer `0x0008c6f8` are unread. The marker half turn
(`craft+0x6ad8`) was read 2026-11-07, [eliminator-flip.md](../ghidra/functions/ps3-hdfury-eu/eliminator-flip.md). Not captured: a frame after a kill (none was reachable without
the scoring), the split-screen Eliminator pair (`splitscreen_elimination_hud_{0,1}.xml` author the
same line and take the same code path, unchecked). 2048 and Omega: both executables name `ShipLinePos%d`, `ShipsInFront` and `EliminatorPositions`
and both packages ship the same `Elimination_HUD` / `hud_elim_*` fragments (Omega's
`hud_elim_lap_counters.xml` is 1,482 bytes, HD's size), so the race line **now draws on an
Eliminator race of either through the shared path, unmeasured on both** (no 2048 or Omega
Eliminator frame): **ported, unmeasured**. `LapPanel2` (the lap number's hexagon):
**Omega: ported** - `HUD_Elim_lap_counters.xml` ships in the base package (`data00.psarc`, no
patch copy), 1,482 bytes like HD's, with `LapPanel2` at the same screen rectangle as HD's and the
atlas UVs doubled for `fury_hud`'s 2048 square; the default Eliminator root, both split-screen
pairs (horizontal and vertical) compose it and no other Omega root does, retro skins included
(`omega_hud_ground_truth::the_eliminator_lap_hexagon_is_authored_by_omegas_eliminator_roots_alone`).
Omega's `always_on` is `oag_hd::hud::ALWAYS_ON` itself, so its Eliminator draws the hexagon
(`an_omega_eliminator_draws_the_lap_hexagon`; before the share the lap number floated with no
hexagon behind it). Unmeasured against an Omega frame. **2048: checked, differs** (confidence 90,
a literal read of the package's own layouts). The skin 2048 plays authors no lap hexagon: both its
Eliminator roots, `2048_hud\Elimination_HUD.xml` and the campaign's `2048_hud\Elimination_HUD_HD.xml`
(patch `data2.psarc`), include `2048_hud\HUD_lap_counters.xml`, 507 bytes in the base package,
which authors neither `LapPanel` nor `LapPanel2`. The HD-lineage `HUD_Elim_lap_counters.xml`
(1,482 bytes, `LapPanel2` present) and `SplitScreen_elim_lap_counters.xml` ship in `data.psarc`,
but only the bare-root `Data\XML\Elimination_HUD.xml` includes the former, and that root is the
attract-mode demo's, never a race a player starts
(`oag_2048::hud::skins::DEMO`). So `oag_2048::hud::ALWAYS_ON` keeps its own list without
`LapPanel2`: naming it would draw nothing in any played race, and it is not shared with HD's
list (ADR-0090 clause 3: only data the descendant's own files confirm). Pinned by
`vita_2048_hud_ground_truth::the_eliminator_lap_hexagon_is_authored_only_by_the_unplayed_bare_root`;
no 2048 Eliminator frame was captured, so whether the original's Eliminator shows a lap counter
at all is read from the layouts alone.

## Pure's lap counter closes up on lap one (2026-11-27, `menu-pairs`)

Pure's `Hud_UpdateLapCounter` (`0x0881ed14`,
[hud-lap-counter.md](../ghidra/functions/psp-pure-usa/hud-lap-counter.md)) moves `LapOf` and `Lap Outof` left by 17
layout units while the lap is 1, as Pulse's does. The layout XML authors the lap-two-and-later positions. Wired
through `oag_title::HudArt::lap_one_shift` for both titles; numbers in
[compare-page.md](../tools/compare-page.md), "Pure's lap-one close-up". HD authors no such rule.

## Pure's HUD text pens (2026-11-30)

Pure's race HUD took Pulse's whole-pixel advances until this section, which put glyphs 1 to 3 px off the original's.
It draws its HUD text with the same `Text_BuildGlyphQuads` (`0x08947ae0`) as its front end
([menu-text-centring.md](../ghidra/functions/psp-pure-usa/menu-text-centring.md)), through the **padded** branch
(`0x08947e88`-`0x08947f84`): every face of the HUD authors a `borderExtendPixels`.

**Law (confidence 95: the instructions and a live GE list agree to the pixel).** With `s` the widget's scale, `pad` the
face's `borderExtendPixels` (`HUD` 5, `HUDSmall` 3), `b` and `adv` a glyph's bearing and advance, `w` and `h` its box:

- `pen = x`; right-aligned `pen = x - measure`, centred `x - measure / 2` (`Text_MeasureString`, the bearing walk
  `oag_ui::font::cells_ink_width` already runs); then `pen = pen - b0 * s` for the first glyph's `b0`.
- Per glyph `q = ceil(pen + b * s)`, then `pen = q - b * s + adv * s`.
- The line's top is `ceil(layout top)`, `layout top` being `y` less the line height times `s` for a `bottom` widget.
- The quad is `[q - pad * s, q + (w + pad) * s]` by `[top - pad * s, top + (h + pad) * s]`; its texels are
  `u0 - pad - 0.5` to `u1 + pad + 0.5`, and the same in `v` (the uv is half a texel wider than the quad).

Wired as `oag_title::HudArt::ceiled_pens` (Pure only), in the one text path (`oag_ui::quads::Faces::push_text`), set for the HUD's
four renderers by `Renderer::set_hud_text`. It overrides `HudArt::raster`'s whole-pixel advances; `raster` still gates
the `hud_scale` setting. The ceil is absolute (`ceil(pen + b * s)` with the fractional right-aligned start in `pen`),
not counted from the string's origin as `Pens::Bearing` is on Pulse's front end: Citta Nuova's `2.46.1` puts its `2`
at 367.5 only under the absolute form (366.8 otherwise).

**`TotalTime` moves 16 px left while its string ends in `1`**
([hud-time-ladder.md](../ghidra/functions/psp-pure-usa/hud-time-ladder.md), "The third clock moves for a final
`1`"), wired as `oag_title::HudArt::trailing_one_shift`.

**Evidence, the draw list.** PPSSPP software renderer, Pure USA, Time Trial grid, `scripts/psp-ge-dump.py`, the HUD's
sprites (vertex type `0x19f`, drawn twice: outline, then fill). Every one of the 48 text sprites of the Vineta K frame
sits exactly where the law puts it (residual 0.000 px and texels), and the countdown of a Citta Nuova frame ending in
`1` too. Samples, quad `x` by `y` in the 480x272 grid:

| text | widget `x`, `y`, scale | quad lefts | top | height |
| --- | --- | --- | ---: | ---: |
| `0.21.4` | 4, 30, 0.9 | -0.5, 23.5, 31.5, 53.5, 61.5, 69.5 | 1.5 | 33.3 |
| `1.48.5` | 476 right, 30, 0.9 | 383.5, 391.5, 399.5, 420.5, 444.5, 452.5 | 1.5 | 33.3 |
| `2.46.1` | 476 right, less 16 | 367.5, 391.5, 399.5, 420.5, 444.5, 453.5 | 1.5 | 33.3 |
| `0.00.00` | 4, 54, 0.6 | 1, 17, 22, 36, 52, 57, 71 | 35 | 22.2 |
| `BRONZE TIME` | 476 right, -1, 1.0 | 397, 404, 411, 418, 425, 432, 438, 446, 453, 460, 467 | -4 | 18 |
| `1`, `/`, `3` | lap counter on lap one | -2, 7, 20 | 230, 244, 247 | 37, 22.2, 22.2 |

`hud_overlay::pure_text_tests` (`crates/game`, `#[ignore]`d) draws a Pure race's HUD from the disc and requires a quad
at every one of these.

**Evidence, the 12 pairs.** `scripts/measure-pure-hud-offsets.py PAIRS_DIR data/images/pure-psp-usa.chd` correlates
ours' frame against the original's one glyph at a time over the Time Trial grid pairs
(`data/reference/compare-page/pure-psp/`, 480x272). Median and maximum of `|dx|`, `|dy|` in pixels, before and after:

| element | before dx med / max | before dy max | after dx med / max | after dy max |
| --- | --- | ---: | --- | ---: |
| `CURRENT` caption | 0.08 / 0.28 | 0.00 | 0.06 / 0.24 | 0.00 |
| current time | 0.99 / 5+ | 0.50 | 0.02 / 0.17 | 0.16 |
| `BEST` caption | 0.10 / 0.18 | 0.09 | 0.02 / 0.15 | 0.12 |
| best time | 0.11 / 1.80 | 0.28 | 0.04 / 0.88 | 3.04 * |
| `BRONZE TIME` caption | 0.07 / 0.16 | 0.00 | 0.04 / 0.16 | 0.00 |
| medal countdown | 0.45 / 5+ | 0.39 | 0.03 / 0.16 | 0.35 |
| `LAP` | 0.06 / 0.18 | 0.14 | 0.03 / 0.17 | 0.24 |
| lap number, slash, total | 0.05 / 0.18 | 0.24 | 0.02 / 0.14 | 0.19 |
| speed digits | 0.05 / 0.08 | 0.14 | 0.03 / 0.03 | 0.03 |
| speed bar outline, `km/h`, shield bar | 0.03 / 0.05 | 0.04 | 0.03 / 0.05 | 0.04 |
| now playing (the one pair with the same song) | 0.02 | 0.06 | 0.00 | 0.01 |

`5+`: the search ends at 5 px, the countdown strings ending in `1` stood 16 px off. `*`: one window, the 5 px wide
second `.` of Vineta K's `0.00.00` over a near-white sky. Its quad is the original's (the draw list), its six
neighbours in the string are within 0.23 px, and a plain pixel difference over both `.` windows is lowest 1 px up and
left, so what is left there is at most 1 px of rasterisation on a 3 px dot, not layout. Windows the tool does not score (7 of Sol 2's `CURRENT` block) have the original's animated billboard
behind them. No pickup is held in any of the twelve frames; the held box is measured on its own pair, within 1 px
([pickups.md](../gameplay/pickups.md), "The held box against the original"; Pulse, HD and 2048 are within 1 px and Omega's HD mode within 0.6 px in place,
with the limits listed under "Pulse, HD, 2048 and Omega against the original").

**The HUD cells.** Mean grey difference over the four 120x48 corner cells of the twelve pairs, before to after: every
cell of every pair fell, the mean of the means 12.56 to 7.66 (what is left is scenery behind the text and another
song's name beside the lap counter). The two Zone pairs (`Zone_HUD.xml`) move with it: whole-frame mean grey 35.22 to
35.05 and 34.54 to 34.00, their score, zone number and speed on the original's columns and the centred time where the
law puts its own digits.

**Other titles.** Pulse: its HUD keeps its own measured whole-pixel advances above; its `Hud_UpdateTimeCluster`
(`0x0881c9d0`) writes the third clock's text with no ends-in-`1` test (checked, differs). HD, Omega, 2048: different
HUD engine and fonts, unchanged. A Pulse PSP grid pair, an HD race pair and three Pure menu pairs render
pixel-identical before and after. Pure's pause screen draws the HUD behind it and moves with it
(`menu-pause` edge correlation 0.934 to 0.964).

## The HUD on a screen taller than its grid

Decided 2026-12-29: on a screen taller than the title's HUD grid (16:10, 4:3, 5:4) every element
stands as far from its own screen edge as it does on 16:9. Position changes; size and shape do
not. On the grid's own shape and on wider ones nothing moves, and a test holds that.

The grid is fitted into the middle of the screen (`letterbox_in`), so a taller screen leaves an
equal band above and below. `oag_hud::anchor` moves each element out by that band, according to
the edge its authored group hangs from. The edge is read once, at load, from the authored tree:

| Rule | Why |
| --- | --- |
| An element with `OffsetX`/`OffsetY` and everything under it is one group | Pulse's clock icon and its times, HD's LAP hexagon and plate, the energy and speed bars are authored that way |
| Top: the highest widget centre is in the top quarter and the lowest above four fifths | The place column runs well down the screen |
| Bottom: the lowest is in the bottom quarter and none in the top one | |
| Otherwise it stays, whole | Messages, `WRONG WAY`, the countdown |
| A group reaching from the top quarter to the bottom fifth stays too | HD and Omega's Zone ladder runs the height of the screen; a split moved its last two rows alone |
| A widget far off the grid, or parked at its origin, stays | Placeholders the runtime places |
| The ring round the craft stays | HD and Omega's proximity arc with the assist indicator inside it, and 2048's radar, are drawn about the craft |
| An element with no `<Values>` takes no part in a group's extent | 2048's message stack hangs under an invisible holder |

A split screen's authored layout gives each widget the top or bottom edge it has in the
whole-screen layout, found by name: HD's half-height region would otherwise put the weapon icon in
the middle and its ring at the top. Left and right are read from the split layout itself, which
moves widgets sideways (HD's weapon box sits by the position panel). A view wider than its region
does not move.

The console targets (`psp`, `horizon`) never draw taller than the grid and build
`anchor_absent.rs` in place of the reader.

The song title ticker is drawn from the playing song and not from the layout: it hangs by its bar,
or by its first line where it has none (Pure). Elements projected from the world (reticle, name
tags, rear markers, score popups) do not move.

2048 and Omega: **ported**. Both run the same reader over their own layouts
(`crates/raceplay/tests/hud_anchor_ground_truth.rs`).

Photo mode's HUD row and a replay draw the race HUD through the same overlay, so the rule
holds there.

Not covered: menus and results pages, which lay out through their own grids. Screens wider than
the grid keep the HUD on its grid until [HUD WIDTH](#hud-width-and-hud-height) is stepped.

## HUD WIDTH and HUD HEIGHT

Two rows on the `hud` settings page, under SCREEN SIZE, decided 2026-12-29. They move the race
HUD's groups between the middle and the screen's edges; nothing changes size. Keys
`[graphics] hud_width` and `hud_height`, percent of the screen the groups span, step 2, one value
for every title, applied live (also from the pause menu). SCREEN SIZE works on top of both.

| Row | Range | Untouched |
| --- | --- | --- |
| HUD WIDTH | 68 (HD 76) to 100 up to 16:9, lower on a wider screen | The HUD stays on its grid: 100 up to 16:9, about 76 at 2560x1080, 74 at 3440x1440 |
| HUD HEIGHT | 70 to 100 | The rule above: the groups reach the top and bottom edges |

At 100 a group stands as far from the screen's edge as it does from the grid's edge on the
grid's own shape. An untouched row is stored as absent and follows the window's shape; stepping
back onto the value it shows untouched stores absent again. With both absent the picture is
pixel-identical to the build without the rows (Pulse, HD and 2048 at 1024x768, 1920x1080 and
3440x1440, plus an Eliminator each).

The groups are the ones the section above reads, with the same thresholds across as down. A group
reaching both sides of the screen stays where it is. The ring round the craft and everything
projected from the world do not move.

HUD WIDTH's lowest value follows the screen's shape, because what has to fit is an area measured
against the HUD's own size: 68 % (HD 76, below) of a screen of the grid's shape, as a share of
this one, rounded up to the step. At 68 that is 68 up to 16:9, 52 at 2560x1080 and 3440x1440, and
34 at 3840x1080, so the
untouched value (50 at 3840x1080) is always on the row. A menu reads the shape when it opens. A
stored value under the lowest is drawn at it and stays in the file. On Pulse `0 kmh` first meets
the best time at about 60 at 4:3 and 16:9, 46 at 2560x1080 and 30 at 3840x1080.

The lowest values are where the groups still clear each other, judged on rendered frames
(chosen, not measured):

- width below 68 (at 16:9): Pulse's speed bar (PSP and PS2) runs into the lap times, and at 66 PS2's
  `0 kmh` stands 4 px off the best time on a 960 px wide frame;
- height below 70: in HD's horizontal split `0 KM/H` closes on the position badge (on it at
  60), and below about 58 2048's lap times meet its shield gauge.

Three exceptions keep those values reachable:

- While a race draws its list of craft, HUD HEIGHT stops at 80: below it 2048's eighth
  Eliminator row meets the speed bar. The row still shows the player's value.
- A top group reaching past the middle of the screen (the group holding the Eliminator's
  `PosTag0`-`7` column) keeps its place while that list is drawn, so only the other groups come
  down. In a race with no list it comes down with them.
- (Chosen, not measured.) A view of half the height takes half the height row's pull (a
  horizontal two-player split turns 70 into 85). A view of half the width takes 0.15 of the width row's (a vertical split
  turns 68 into 95, HD's 76 into 96): HD's and Omega's time plate and speed bar start 57 px apart in a 960 px
  wide view. Quadrants have the screen's shape and take the whole of both.

Groups pulled towards the middle can lie over the craft. On Pulse at 16:9 (grid frame) the speed
bar starts clear of the hull from 94 in width and covers part of it below that; the `0 kmh` label
lies over the hull at every width, the untouched one included. The rows are the player's to set
and the picture follows at once, so the range is not cut for that.

Lines that show for a few seconds can still cross a resting widget, and no rule covers them:
the track name and the song ticker cross the times or the speed bar once the bottom groups are
pulled in, and in HD's and Omega's Zone mode the song ticker comes down onto the ladder's title
when HUD HEIGHT is near 70 (it is top-anchored; the ladder spans the whole height and stays).
Two limits are per title (`HudArt::span`, `oag_title::hud::span::SpanLimits`), each a percent of
the width of a screen of the grid's shape, so they hold on every shape:

| Limit | HD | Omega | Others | Why |
| --- | --- | --- | --- | --- |
| HUD WIDTH's lowest | 76 (58 at 2560x1080, 38 at 3840x1080) | 68 | 68 | While a weapon is held HD prints its `DAMAGE` and `Absorb` pills; below 76 the `LAP` and `POS` captions slide onto the figures. Omega prints no figures |
| The lap-line time gap box stops at | 94 | 94 | - | The box (up 3.5 s after a crossing) hangs on the left group and would slide over the held weapon. It stays at 94 while the lap counter goes on. Its tip stops about 5 px short of the weapon box's outer stripes there (1920x1080), and `LAP` and the lap total still clear the box at 76 on 4:3 to 32:9 |

The console targets offer neither row.

## The preview under the HUD settings page

Ours. Stepping SCREEN SIZE, HUD WIDTH, HUD HEIGHT or HUD STYLE on the `hud` page puts the menu
aside for 1.5 s after the last step: the race HUD is drawn at full brightness at its place on
the screen, and only the stepped row stays, on a dark strip just above the middle (45 % down;
half way down, 2048's shield figure reaches it). The change in and out takes 9 ticks. The
values apply as they do with the menu up.

- The HUD is the title's own layout files and sprites (`oag_raceplay::race_hud`). From a front end
  it shows sample values (lap 2 of 3, third of eight, a full shield, a Rocket held); from a paused
  race it shows that race's own, and replaces the dimmed HUD under the pause tint.
- A front end's page is darkened by black at 0.72. A paused race keeps its title's tint, topped up
  to 0.6 where the tint is under half.
- The HUD is read on a worker the first time the page is up and dropped with the page. A step
  before it has landed changes the value and leaves the menu in place. HUD STYLE `OFF` shows the
  row on the darkened picture alone.
- UP, DOWN, confirm, back and reset bring the menu back at once and still do what they do. A
  held direction keeps it aside, each repeat starting the 1.5 s again.
- A click or a tap on the lone row does what it does on the page; anywhere else it only brings
  the menu back. A wheel notch or the secondary button brings the menu back and acts.
- A parked split screen keeps its per-view HUD under the menu and gets no preview. The web build
  has none (its GPU objects cannot be built on a worker), and the console targets have neither
  the rows nor the preview.
- HUD icons a mod adds are not in it.
- 2048's front end has its own options screens, so its preview is reached from the pause menu.
- 2048 and Omega run the same loader and draw: one frame looked at each, no test of their own.

`crates/game/tests/drive_ground_truth/hud_preview.rs` drives it on Pulse.

2048 and Omega: **ported**, the same reader over their own layouts.
