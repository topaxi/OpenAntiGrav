# The start gantry: how a `3`, `2`, `1`, `GO` is drawn

The object standing over the start line, not the HUD graphic drawn on the
screen. Two different things have both been called "the countdown display" in
this tree; [`ui/hud.md`](../ui/hud.md) covers the on-screen `<Mode3D>` overlay
(`Pulse_Ready_Go` / `Cockpit_321GO`, identical across every mode on every title
checked), and this page covers the physical gantry, which arrives through
`TrackStartup.xml`'s **billboard slot 8** ([`formats/README.md`](../formats/README.md)'s
Track startup row).

> **2026-10-06, billboards lane: the original draws this model to a texture.**
> A live PPSSPP GE dump of Talon's Junction shows the gantry (pass B: 8 prims, the
> model's own camera at aspect 4.0 and 61.93 degrees, a 128 x 128 target) and the
> circuit's slot-7 advert (pass A) rendered offscreen and **sampled on the quads the
> track textures `billboard8.tga` and `billboard7.tga`**
> ([billboards.md](../ghidra/functions/psp-pulse-usa/billboards.md), 2026-10-06). So
> the mount this page measures is the quad the original samples the gantry on, and
> `oag_raceplay::gantry` still stands the model on it directly - a placement measured
> against the original and kept; the render-to-texture path the other six slots now use
> (`oag_raceplay::adverts`) was not applied to slot 8. Checked, applies, not wired.
>
> **Wired on Pulse 2026-10-18**, see [the Pulse card
> section](#pulse-the-gantry-is-a-card-too-2026-10-18-gantry-pulse).

**Read on Wipeout Pulse (`pulse-psp-usa.chd`, `UCUS-98712`; and
`pulse-ps2-eu.chd`, `SCES-54748`), Wipeout Pure (`pure-psp-usa.chd`,
`UCUS-98612`), Wipeout HD/Fury (`hdfury-ps3-eu-dec.iso`) and Wipeout 2048
(`data/extracted/vita/PCSF00007`, the decrypted EU Vita package).** The
closing section says what looks title-wide across all four and what is
per-title. Pure ships no track-side gantry at all; PS2 Pulse ships the
identical asset PSP does, under an external skin (below); HD ships four
files, and its own section is where the packaging question the Pulse pass
left open gets an answer; 2048 ships those same four plus four of its own
(three real glyph files and one empty stub), and turns out to author a third
countdown mechanism entirely - a manifest reaches only two of the eight.

> **The gantry is placed, and it is drawn - on every platform that ships a
> slot 8 now.** This page used to open by saying nothing on it placed the
> gantry. That changed in two steps on 2026-09-06: HD/Fury's equivalent code
> path was read end to end and provably reads no position either - it
> reaches the world only by binding to geometry the **track model** authors,
> keyed by the name `billboard<num>` - and Pulse's own track files turned out
> to author the identical surface, at coordinates this project's parser
> reads straight off the disc. `oag_mesh::gantry` measures that surface
> per circuit and `oag_raceplay::gantry` stands `321Go_StartFinish.vex` on
> it, so a race now plays the `3`, `2`, `1`, `GO` on the object over the
> start line rather than as a screen overlay - on Pulse, and, since
> 2026-09-13, on HD/Fury too, once the same texture match was widened to
> HD's own full-path label shape and the PS3 model's own sibling-`.rcsmodel`
> load path was wired in. HD's own board plays the same authored 6.000 s
> teleport Pulse's does, confirmed through this project's pipeline, and,
> since 2026-09-17, its own glyph *reveal* plays too: one Edge Animation
> curve, on the digit board's own material, walking across a shared texture
> the same way Pulse's own shared offset does - wired generically
> (`oag_mesh::mesh::rcs::curve_track`) and confirmed by direct capture to
> read `3`, `2`, `1`, `GO` in order. **PS2 Pulse joined them on 2026-09-25**:
> reported from play as entirely absent, it was in fact placed and animated
> correctly and only the palette texture was missing - the PS2 disc's
> `Texture` nodes carry no pixels by design, the same directory-position gap
> already fixed for the hull, the plume and the shield models - and skinning
> it the same way makes it read pixel-for-pixel identical to PSP's own
> countdown at every phase checked. See [the placement section
> below](#where-the-placement-actually-comes-from-hdfury-answers-it-for-pulse),
> [what it took to draw it](#what-it-took-to-actually-draw-it),
> [the HD implementation](#implemented-on-hd-the-same-mechanism-on-a-mount-that-is-not-flat),
> [the PS2 implementation](#implemented-on-ps2-the-identical-asset-under-an-external-skin),
> and
> [`ghidra/functions/ps3-hdfury-eu/billboards.md`](../ghidra/functions/ps3-hdfury-eu/billboards.md).

## The asset

`Data\Environments\321_Go\321Go_StartFinish.vex`, 54,032 bytes in `Data.wad`.
Named by slot 8 of every one of the eleven Pulse circuits that author a
manifest, and it is the **only** gantry model on the whole disc (below).

28 nodes: one `World`, two `Transform` (`camera1`, and a bare childless
`start_lights` locator), nine `Anim Transform` (`0x3c0`) each carrying one
`Mesh`, and six `Texture`. 1,728 triangles, radius 21.44.

```text
world
  camera1 -> cameraShape1                      (a Maya camera, not drawn)
  start_lights                                 (locator, no children)
  start_light_background      -> Mesh            17 tri
  Text                        -> Mesh           436 tri
  Arrow                       -> Mesh           123 tri
  Board                       -> Mesh            17 tri
  Honey_Board                 -> Mesh            48 tri
  polySurface7                -> Mesh            68 tri
  polySurface17               -> Mesh            49 tri
  Jons321go:Jons321go:start_light_321go -> Mesh 474 tri
  JonsFinalLap:Final_Lap      -> Mesh           496 tri
  6 x Texture: 321go_NOMIP.tga (16x32), Fx400_nomip.tga (128x32),
               Honey_LightBlue.tga, Honey3.tga, Checkered.tga, Honey2_KEY.tga
```

**All six textures are colour palettes, not glyph atlases.** Every piece of
lettering the gantry shows - the digits, `GO`, `FINAL LAP` - is geometry. That
is the fact the rest of this page turns on, and it is what makes a 16x32 texture
enough for a whole countdown.

## The mechanism: four UV cells walked across a palette staircase

**Confidence 90.** Read straight off the file and confirmed by rendering it;
nothing here is decompiled or inferred.

`start_light_321goShape` carries **exactly four distinct per-vertex `(u, v)`
pairs**, and each one is a glyph. Their model-space `x` spans say which:

| glyph | `u` | u in texels | `v` | v in texels | vertices | x span |
| --- | --- | --- | --- | --- | --- | --- |
| `3` | 0.054 | 0.86 | 0.984 | 31.49 | 87 | -17.11 .. -4.66 |
| `2` | 0.187 | 2.99 | 0.984 | 31.49 | 102 | -5.33 .. 6.59 |
| `1` | 0.304 | 4.86 | 0.984 | 31.49 | 61 | 5.72 .. 16.87 |
| `GO` | 0.492 | 7.87 | 0.953 | 30.50 | 230 | -12.22 .. 11.59 |

Left, middle, right, then one wide centred shape - which is what "3 2 1" side by
side and a `GO` across the board looks like.

**Order them by `u`, not by where they sit.** `u` is the axis the offset track
walks, so it is the mechanism's own order - and it is the only one that gets the
labels right: `GO` spans the whole board, so its left edge sorts it *second* by
x, between `3` and `2`. A first pass at the ground-truth test sorted by x and
mislabelled two of the four while still looking like it measured something.

`321go_NOMIP.tga` is a **staircase**, not a ramp. Its 16x32 texels, by region:

```text
rows  0..21   col 8 opaque white; everything left of it alpha 0
rows 16..22   cols 0..5 dark red (100,49,49) but alpha 0
rows 23..29   cols 0..5 dark red, alpha 255 - except three white pairs:
                rows 24..25  cols 4..5   opaque white   -> lights `1`
                rows 26..27  cols 2..3   opaque white   -> lights `2`
                rows 28..29  cols 0..1   opaque white   -> lights `3`
rows 30..31   alpha 0 left of col 8
cols 12, 14   full-height red and green columns, unused by this node
```

The material's own texture-transform block - the `TEXOFFSET` keyframe track
[`formats/vex.md`](../formats/vex.md) documents and `oag_vex::vex::mesh_tex_transforms`
already parses - then slides one shared offset across it:

```text
loop 6.000 s    step false    seconds_per_key 1/60
TEXOFFSET, (u, v) in 1/256 units:
    frame   0 -> (  0,    0)
    frame 180 -> (  0,  -64)     v -0.25   =  -8 texels
    frame 181 -> (  9,  -64)
    frame 182 -> ( 12,  -64)     u +0.047  = +0.75 texel
    frame 358 -> ( 12, -127)     v -0.496  = -15.875 texels
TEXSCALE constant (256, 256)
```

`v` slides from texel 31.49 to 23.49 over the first three seconds while `u`
holds, so **each glyph's own column crosses its own white pair at its own
moment**. The windows fall out of the grid arithmetic alone:

| glyph | palette columns | white rows | lit from | to |
| --- | --- | --- | --- | --- |
| `3` | 0-1 | 28-29 | 0.93 s | 1.31 s |
| `2` | 2-3 | 26-27 | 1.68 s | 2.06 s |
| `1` | 4-5 | 24-25 | 2.43 s | 2.81 s |
| `GO` | 8 | 0-21 | ~3.6 s | 5.97 s |

Outside its window a digit is the dark red the same columns hold at rows 23-29,
and above row 23 (past 3.18 s) or below row 29 (before ~0.56 s) it is alpha 0 -
gone rather than dimmed. `GO` reaches its own opaque column only after the
`u` step at frames 181-182, which is what hands the board over from the digits.

**`GO`'s column is not solid, and that is a real difference, not noise.**
Columns 0-5 are opaque across the digits' whole row band, but columns 8-9
*alternate* opaque and alpha-0 row by row over rows 0-21 (opaque on 0, 1, 2, 4,
6, 8, 10, 12, 14, 15, 16, 18, 20, 21; transparent on 3, 5, 7, 9, 11, 13, 17,
19). Scrolling through that makes the word **flash** rather than fade in, while
the digits do not. Over the 3.60-5.95 s span `GO` owns, sampling every 50 ms
finds it lit on 33 of 47 samples and dark on 14. A test that pinned `GO` to one
instant the way the digits are pinned would answer by luck; the ground-truth
test asserts the strobe instead.

**Verified headlessly**, one capture per phase, with
`oag-view --mesh ... --only start_light_321go --anim-seconds T --yaw 1.5708
--pitch 0 --screenshot`:

| `T` | what renders |
| --- | --- |
| 0.0 | nothing (alpha 0) |
| 1.0 | `3` white, `2` and `1` absent |
| 2.0 | `2` white, `3` fading dark red, `1` dark |
| 2.6 | `1` white, `3` and `2` dark red |
| 3.0 | all three dark red together - `v` parks at row 23.49 |
| 4.0 | `GO`, part-lit |
| 5.9 | `GO` white |

The `T = 2.6` frame was **predicted from the texel grid and then rendered**,
which is what takes this from a plausible reading to a measurement.

**Which of these numbers are measured, and which are derived.** The window
*boundaries* in the table above are computed from the texel grid and the key
times - nothing samples them. What the ground-truth test pins is the
*midpoints*: it evaluates the real track against the real palette at 1.10 s,
1.85 s and 2.60 s and asserts exactly one digit is lit each time, in order. So
a decoder change that shifted every window by a fraction of a second would keep
the tests green and leave this table wrong. Re-derive the boundaries rather
than trusting them if the offset evaluator ever moves.

So: not node animation, not per-node visibility, not a material swap, and not an
atlas-cell swap. A shared UV offset against a per-glyph palette column. The
project already implements both halves - `vex::mesh_tex_transforms` parses the
track and `oag_render`'s `TexAnims` replays it per frame - so **no new rendering
mechanism is needed to play this once something places the model.**

## What is not proven: that the engine plays the authored track

**Confidence 55, and deliberately kept apart from the 90 above.**

The asset authors the sequence. Whether the *engine* runs that authored track,
or writes the offset itself per countdown state, is unrecovered. There is a live
competing candidate:
[`billboards.md`](../ghidra/functions/psp-pulse-usa/billboards.md) found slot 8's
material object holding **four** wrapper sub-objects at `+0x88`, `+0x90`,
`+0x98` and `+0xa0`, plus a per-frame accumulator at `0x0890cf34` gated by a
flag byte:

```text
lbu   a1, 0xc0(a0)         ; gate flag
bne   a1, zero, +0x1c      ; skip the accumulation while it is set
lwc1  f13, 0x40(a0)
add.s f12, f13, f12        ; += elapsed time
swc1  f12, 0x40(a0)
```

Four state groups for four states is exactly the shape a per-state write would
have. Neither candidate has been traced.

These two claims are kept separate on purpose. `billboards.md` merged a pair of
claims this shape once - "construction writes no transform" became "nothing
overrides what is drawn" - and the project owner caught it from playing the
original. The scores here are 90 for what the file authors and 55 for what the
engine does with it, and they are not the same sentence.

## Timing against the measured countdown

**Measured 2026-09-29 (confidence 85): the timeline starts at race tick 92, and
its `GO` lands on the thrust release.** The numbers:

- `GO` first lights **3.03-3.6 s** into the asset's own clock, and the `u` step
  that hands the board from the digits to `GO` is at frame 181.
- The measured thrust gate is **272 ticks = 4.533 s**
  (`oag_race::COUNTDOWN_TICKS` - see
  [`gameplay/race-modes.md`](../gameplay/race-modes.md#the-countdown-is-measured)).
- The asset's countdown panel **exits at frame 360/361 = 6.000 s**, 2.97 s after
  `GO`, precisely as the 6.000 s texture loop closes. **That is what the file
  authors, not what the original was seen to do**: it never happens on a
  stationary craft in 21 s (next section).

The capture is in
[`gameplay/race-modes.md`](../gameplay/race-modes.md#the-race-clock-starts-at-the-release):
one screenshot per tick through a Time Trial's countdown in PPSSPP, the ticks
numbered from the thrust release (tick 272), on four runs. The board is a blank
dark-red panel until tick 132 (`3` reads white), tick 178 (`2`) and tick 222
(`1`) - 46 and 44 ticks apart against the asset's 45 - and turns **green with
`GO` on tick 273**, one tick after the release. Two things pin frame 0:

- **The green step, tick 92.** The `u` step at frame 181 is the one sharp edge
  and lands on tick 273, so frame 0 is tick 92 = `272 - 180`. Confidence 85.
- **The digit windows, ticks ~85-96.** Their midpoints (152, 197, 242) against
  this page's lit windows (0.93-1.31 s, 1.68-2.06 s, 2.43-2.81 s) give frame 0 at
  about 85, and against the texel rows (`3` rows 28-29, `2` rows 26-27, `1` rows
  24-25, the `v` offset walking 8 texels in 180 frames) at about 96. These are
  soft edges (a threshold on white pixels) and the two window models disagree by
  11 ticks, so they bracket the green step rather than confirm it to a tick.

The clock uses 92, and the digits may sit up to ~7 ticks early or late against
the original; only `GO` on the release is pinned. **The 92 is Pulse only**; the
rule is not. HD's and 2048's gantry files are different timelines (2048's `GO`
slides in at frame 200), so their start tick is not 92 - see
[the inherited rule](#every-other-title-pulses-rule-on-its-own-go-edge).

`crates/raceplay/src/gantry.rs::CLOCK_START_TICK` is that measurement, and
Pulse's gantry clock is `(tick - 92) / 60`.

### Every other title: Pulse's rule on its own `GO` edge

**Not Omega or 2048 (2026-12-22):** their boards take the countdown lead read from their own executables
(`ps4-omega-eu/gantry-clock.md` and `vita-2048-eu-v104/gantry-clock.md` under `docs/ghidra/functions/`).

**HD's start tick and what it does after the release are both read from its
EBOOT (the HD and "After the release" bullets below). The rest of this section
is inherited from Pulse, unmeasured (2026-10-03, rule: a title
with no measured rule runs the known one). No confidence score.** The rule is
that the board's `GO` edge lands on the tick after the thrust gate (273) and
the clock is held on `GO` from there. `race::gantry::clock::go_edge` reads the
edge off the title's own asset: **the first frame at which a drawn vertex
samples the authored green texel** of the board's texture, walking the model's
own texture tracks (`TexAnims`) at 60 frames a second, and
`Clock::inherited` sets `start_tick = 273 - go_frame`.

- **Check against the one measured title.** Run on Pulse's own
  `321Go_StartFinish.vex`, the rule finds **frame 181** - the `u` step the
  capture was pinned on - so it gives `273 - 181 = 92` with no Pulse constant in
  it (`start_gantry_clock_inherit_ground_truth.rs`). The same walk finds the
  first frame a drawn node leaves its place after the edge at **350** (the
  `Board` teleport), one frame past the chosen loop end of 349.
- **HD**: the edge is **frame 203**. `321_go_64.gtf`'s backdrop column steps
  from its red texels to the green marker column (cols 57-59) as the Edge
  Animation curve's `u` ramps 0.861 -> 0.901 over frames 198-204. **HD does not
  start the board off this edge**: it zeroes the board on entering the
  countdown, so frame 0 is **tick 93**, 180 before the release (2026-11-27,
  [gantry-clock.md](../ghidra/functions/ps3-hdfury-eu/gantry-clock.md#the-circuits-own-board-2026-11-27-hd-go-board)).
  The lit digits change on ticks 128 (`3`), 178 (`2`) and 228 (`1`). The free
  run reads frame 180 on the release, short of the edge, and the release jump
  below lights `GO`. `GO`'s letters reach full opacity a few frames after the
  green (alpha 72 at frames 207-210, 255 from 211); **on HD that ramp is never
  seen**, because the jump lands past it, as the 2026-10-04 capture shows (`GO`
  bright on the step frame).
- **After the release, HD's own law, read from its EBOOT (2026-10-04,
  confidence 85; [gantry-clock.md](../ghidra/functions/ps3-hdfury-eu/gantry-clock.md)).**
  The billboard's curve time is the gantry node's animation time, and HD's race
  manager (`RaceManager_Update`, `0x0005e948`) keeps it inside a window picked
  by the player's lap, calling `SetTime(from)` whenever it reads outside. Before
  the first line crossing the window is **`[3.83, 5.25)` s**. On the release the
  free-running time (frame ~202, red board) is outside it, so the clock **jumps
  to frame 229.8, where `GO` is already lit and the digits long gone, and loops
  every 86 ticks**: `Clock::hd`, `HD_PRE_LAP_WINDOW`. This replaces the chosen
  221..359 hold. The later windows, by the lap counter `ship+0x7810` (1 on the
  first lap): `[6.017, 9.3)` otherwise, `[9.5, 9.9)` on `lap == total - 1`,
  `[12.35, 13.3)` on `lap == total` (where the `FINAL_LAP` announcer cue also
  fires). Which board state each shows on HD's own timeline is not read.
  **Played since 2026-10-04**: the original, forced into each window on
  RPCS3, shows the `FX-350` art between laps, a strobing `FINAL LAP` on the
  lap before the last and a chequered flag on the last; ours plays the same
  frames and culls per frame to the panel (`race::gantry::BoardWindow`,
  `PanelCull`; [gantry-clock.md](../ghidra/functions/ps3-hdfury-eu/gantry-clock.md#the-lap-windows-played-2026-10-04-hd-gantry-laps-lane)).
- **2048 and Omega play `321Go_2048.vex` as a card, and the HD-lineage board too since `omega-billboards`** ("Omega and 2048: the HD-lineage board counts down", at the end of this page) (2026-11-10,
  [the section below](#omega-and-2048-the-native-board-as-a-card-2026-11-10-omega-gantry)). The clock
  for that board is `Clock::assembled_at_release` over the board's authored `GO` frame, not HD's
  race-manager window. 2048's native files have no texture track, so `go_edge` would report none
  there as well.
- **A title whose edge is not found** keeps the timeline running from the race
  start, chosen, and the loader says why (`start gantry clock: no GO edge
  found in ...`).

Played on HD (`oag-game --race --track /data/environments/talons_junction/track.vex
--ticks N --screenshot`, `hdfury-ps3-eu-dec.iso`), since the release window (2026-10-04): the red
`3 2 1` strip at tick 272, a fully lit `GO` on tick 273 with no digit left, dark at
+18..+30, +59..+67 and +104..+116 ticks, and the same 86-tick loop on. The side
by side against the capture is in the gantry-clock evidence page.

### HD's countdown on RPCS3, measured 2026-10-04

**Question: at which race tick does HD's board turn green and `GO` light,
against the frame the craft can first move?** Answer: **on the release, to
within one 30 fps video frame (2 ticks). Confidence 75.** The start tick this
build used then (70, off the asset's `GO` edge) fits that but is not measured by
it; HD's code puts frame 0 on tick 93
([gantry-clock.md](../ghidra/functions/ps3-hdfury-eu/gantry-clock.md#the-circuits-own-board-2026-11-27-hd-go-board)).
The method below and its mismatches are as captured on 2026-10-04, against
start tick 70.

Method. `scripts/rpcs3-drive.py countdown` boots HD on a private RPCS3 (own
`XDG_CONFIG_HOME`/`XDG_CACHE_HOME`, display :91, GDB port 2391, silent), walks
`Team Selection -> InGame`, starts RPCS3's own recording on `Team Selection` so
the load and the whole countdown are in the file, taps cross once to skip the
track fly-over (the race opens on a fly-over with a `START RACE` prompt) and
then holds thrust. `scripts/hd-countdown-frames.py` reads the recording
(Talon's Junction entered through the Campaign path the harness walks - `Campaign Selection -> Grid Selection Fury -> Cell Selection -> Team Selection` - not a Single Race, which was not captured; the default grid ship, 1280x720; every video frame is a new image, consecutive-frame road differences never fall below 9, so it is a true 30 fps and a frame is 2 ticks).
Three things share one clock - the video:

- **The board.** Red `3`, `2`, `1` strip on a dark teal board, then in **one
  video frame** the red is gone and a bright `GO` is on the teal board: frame 223
  on both boots (red pixels in the board crop 271 -> 16 and 237 -> 4, teal 2 ->
  580 and 11 -> 594).
- **The race clock.** The HUD lap timer reads `0.00.0` until frame 226 (boot 2) /
  227 (boot 3), `0.00.1`, then +0.1 every 3.0 frames out to `0.01.3`: the video is
  real time and the clock zero is frame 223.0 (boot 2) / 224.0 (boot 3), +-1.
- **The craft.** The road crop's difference against a held frame sits at the idle
  noise (4-5) until frame 222 (boot 2) / 223 (boot 3) and then climbs 11, 19, 26,
  31 (boot 2) / 4, 12, 20, 27 (boot 3): first movement at frame 223-224.

So the green step is at the clock's zero and the craft's first movement, 223 vs
223-224 vs 223-224. Two ticks per frame puts the step at tick 272 +-2 where the
inherited rule says 273. First `3` sliding in: frame 146 / 144, i.e. about 150
ticks before the step (inherited: `3` about tick 110, 163 before; so the digits
read up to ~13 ticks later than the asset-walk estimate on this capture).

Where it **does not** match the inherited build:

- **`GO` arrives at once.** The original's `GO` is bright on the step frame
  (223) and the `1` is gone with the red. Ours at tick 273 is the teal board
  with a ghost of the `2 1` digits and no `GO`; the letters reach half at 279 and
  full at ~286, the 8 ticks of alpha ramp the asset authors (72 at frames
  207-210, 255 from 211). One 30 fps frame cannot show a ramp, so the original
  either skips it or runs it inside 2 ticks; **not resolved**.
- **Both are resolved by HD's race-manager window** (2026-10-04, same day,
  [gantry-clock.md](../ghidra/functions/ps3-hdfury-eu/gantry-clock.md)): the
  clock jumps to 3.83 s on the release and loops `[3.83, 5.25)`, 86 ticks. Its
  dark centres off the asset are +24, +63 and +110 against the capture's +23,
  +61 and +109 (`start_gantry_clock_inherit_ground_truth.rs`). The two bullets
  below are the mismatch as captured, kept as the evidence.
- **After `GO` the original pulses, and not in our phase.** `GO` goes bright ->
  empty -> bright repeatedly (so "held" was wrong in that it is not steady;
  ours pulses too, from the asset's own glyph walk). Dark centres, in ticks
  from the step: original +23, +61, +109 (video frames 235, 254, 278; both
  boots agree to a frame); ours +50, +89, +129 (ticks 323, 362, 402). As asset
  frames under start tick 70 the original's dips fall at about 226, 264 and 312
  against ours at 253, 292 and 332; the spacing (38 then 48 ticks) is not yet a
  loop period. The
  original's first bright stretch is ~14 ticks (frames 223-230), ours ~26.
  Shifting the start tick cannot fix both: moving it 25 ticks earlier would
  put the green step 25 ticks before the release, which is the one thing that
  was measured sharply. Unresolved: the pulse is probably driven by a curve
  with its own phase, or the hold loop the original runs starts elsewhere than
  frame 221.

Reproduce, from the repo root:

```sh
S=data/scratch/<lane>; export XDG_CONFIG_HOME=$S/xdg/config XDG_CACHE_HOME=$S/xdg/cache
export OAG_RPCS3_DISPLAY=91 OAG_RPCS3_GDB=127.0.0.1:2391
python3 scripts/rpcs3-drive.py display
uv run --with evdev python3 scripts/rpcs3-drive.py --log-dir $S/boot --image data/images/hdfury-ps3-eu-dec.iso countdown
python3 scripts/hd-countdown-frames.py <recording.mp4> --out $S/frames
```

(Copy `~/.config/rpcs3` into `$S/xdg/config` first, minus `savestates`.) The
side-by-side: original frames `f` against ours at tick `273 + 2 (f - 223)`, from
`oag-game --race --track /data/environments/talons_junction/track.vex --ticks N
--screenshot`. Captures: a scratch directory, not kept (`boot2.mp4`,
`boot3.mp4`, `compare_strip_a_digits_to_go.png`,
`compare_strip_b_go_pulse.png`, `b2_timer_sheet.png`, `b2_go_perframe.png`,
`b3_go_perframe.png`, `ours_go_perframe.png`). Limits: 2 ticks per frame, the
video is of a ~30 fps presentation, the lap timer is read by eye, and the
"release" is taken as the clock's zero and first road motion (no thrust-gate
read; a `Z2` watchpoint on the gate would give the tick exactly).

### What the original does after `GO`: it holds `GO`

**Measured 2026-09-30.** Reported from play: past `GO`, a full `3 2 1 GO` strip
stayed visible above the gantry, beside the banner. Reproduced first: on
`16_Track`, `--race --ticks 460/700`, `start_light_background` (node 5) and
`start_light_321go` (node 19) sit 9.99 units above the aperture (`--draws`
lists both, `oag-view --anim-seconds 7.0` shows them stacked over `Board`),
and the 6.000 s texture loop replays `3`, `2`, `1`, `GO` on them. The mount
measures 45.5 x 10.4, so +9.99 is one aperture height up: the file authors
"out of the aperture" and relies on the track's own structure to hide it, which
this project's open-air draw does not have. Candidates (a) and (b) of the lane
brief are ruled out (the transform track is played correctly, the UVs are the
authored four cells); (c) is out too, the nodes are the countdown itself.

Then the original, PPSSPP, `pulse-psp-usa.chd`, Talon's Junction, Time Trial,
fresh profile, **craft not driven** (no thrust, so the gantry stays in view),
one screenshot per ~0.4 s wall for 46 s, which is about 21 s of HUD race clock
at the emulator's roughly half speed. Two runs agree:

- The board goes green and reads `GO` on the release, and **keeps showing
  `GO`, strobing between lit, dim and dark, through the whole capture.**
- It never replays `3 2 1`, the panel never moves up out of the frame, nothing
  sits above the banner, and the `Board`/`Text`/`Arrow` dressing (which the
  file brings in at 5.85 s) never appears. The authored teleport at frame 360
  is therefore not played in the original, at least on a stationary craft.

**What holds it, read from `BOOT.BIN` (2026-10-04, confidence 85;
[gantry-clock.md](../ghidra/functions/psp-pulse-usa/gantry-clock.md)).** The
same law HD's race manager runs, with Pulse's own numbers. The intro sets the
gantry mesh's time to 0 beside `ready`, the release sets it to 3.0, and
`RaceManager_Update` (`0x08829778`) then keeps it in a window picked by the
player's crossing count, resetting it to the window's start whenever it reads
outside: `[3.2, 5.5)` before the first crossing, `[6.0, 9.0)` between laps,
`[9.5, 12.0)` on the lap before the last, `[12.4, 13.3)` on the last. A craft
that never crosses loops frames 192..330 every 138 ticks: `GO` green one tick
after the release, strobing, and never the `Board` teleport at 350. That is
both measurements above, and the 2026-09-30 contact sheet happens to contain
the loop's seam: one frame at 2.3 s of race clock (exactly one period) shows
the dim `3 2 1` ghost that frame 192 carries.

**Ours since 2026-10-04**: `race::gantry::Clock::PULSE` carries
`PULSE_PRE_LAP_WINDOW` and `PULSE_LAP_WINDOWS`, the HD lane's per-frame
`PanelCull` plays the `Board`, `FINAL LAP` and chequered states by lap, and
the chosen 216..349 `GO_LOOP` is gone. Played (autopilot, `16_Track`): `GO`
strobing on a stationary craft at tick 460; the teal `Board` with its arrow
approaching the end of lap 1; `FINAL LAP` approaching the end of lap 2; the
chequered flag on the crossing into lap 3. Only the first is compared with
the original; the lap states were not captured on PPSSPP. **PS2 Pulse runs
the same clock** (every non-PS3 source takes `Clock::PULSE`), inherited from
the PSP read and unread on its own executable; its between-laps `Board` was
seen once at player size, matching the PSP's.
`crates/raceplay/tests/start_gantry_go_hold_ground_truth.rs` pins that the panel
never leaves the aperture on Pulse's clock and does on the raw one.

**The hexagon is answered, and it was not the gantry.** The green chevron
hexagon over the banner's left end was this project's Time Trial `TurboIcon`,
granted on the release. The original grants the free Turbo on the line
crossing ([pickups.md](../gameplay/pickups.md)), so a stationary craft holds
none; fixed the same day.

### What this retires: the two do not share a zero, and ours drew `GO` 1.5 s early

This page used to argue at confidence 82 that the asset's clock and the thrust
gate **share a zero to within three frames**, from `g_ingame->0x40` being zeroed
once per race in `InGame_Construct` and read by every in-race animation path, and
concluded that the original lights `GO` about 0.93 s before the craft can move
and holds it for 1.4 s after. **Both halves are wrong for the gantry.**

- The board is not driven by `g_ingame->0x40`, or not by it alone: a restart does
  not reset that field (it read 41.9 s and 77.0 s at the first tick of two
  captures, on a race started from the pause menu), yet the board still starts
  from blank on every run and plays 3, 2, 1, `GO` in the same ticks.
- The original's `GO` is drawn **on** the release, not 0.93 s before it. The
  strobing `GO` column the asset authors is what the board shows from there on.

The consequence reported from play was real and was ours: the
gantry ran off `world.tick / 60` from tick 0, so `GO` lit at tick ~182 and the
board was green for the last ~90 ticks of the countdown, before the craft could
move. It is fixed by starting the gantry's own clock at tick 92; nothing else on
the track is shifted (the scenery's animation is still `world.tick / 60`).

What is *not* settled is what starts the timeline at tick 92 in the original: a
gated accumulator (`0x0890cf34`, above) or a per-state write are both still
candidates, and the fit only shows that the *result* is a 1:1 replay of the
authored track that starts 180 frames before the release.

The same file carries every state the gantry ever shows, as non-overlapping
windows on one 60 Hz timeline. From the nine `Anim Transform` nodes' own keys:

| frames | seconds | what happens |
| --- | --- | --- |
| 0..358 | 0..5.967 | the countdown panel plays `3`, `2`, `1`, `GO` |
| 350/351 | 5.833/5.850 | `Board`, `Text` and `Arrow` teleport in from y = -34 to y = 0 |
| 351..407 | 5.850..6.783 | `Arrow` scales 2.5 -> 1.0 |
| 360/361 | 6.000/6.017 | `start_light_background` **and** the digit panel teleport +9.99 in y - out of the aperture, as the texture loop closes |
| 407..435 | 6.783..7.250 | `Text` slides x 10.46 -> 0 |
| 560/561 | 9.333/9.350 | `Board` drops away; `Honey_Board` and `Final_Lap` slide in, x -33 -> +33 |
| 740/741 | 12.333/12.350 | `Final_Lap` slides out; `polySurface7` (chequered) and `polySurface17` slide in, x +42.7 -> -42.7 |

`Text` and `Arrow` author `LoopEnd` = 9.333 s; every other node takes the
6,000 s default, so they are one-shots. `polySurfaceShape7` has a
texture-transform of its own - loop 13.333 s, keys 741..800, `v` 0 -> -2.0 -
which is the chequered scroll.

This is why `14_Track`'s manifest carries two `#`-prefixed `<Billboard num="8">`
lines after its root close naming `Checkered_StartFinish.vex` and
`Final_Lap_StartFinish.vex`: neither file is on the disc, and the content they
would have held is in the timeline above. They are the fossil of a three-file
design that got folded into one, and reading them made `14_Track` look like the
one Pulse circuit whose `num` is not unique. It is not - see
`oag_tables::trackstartup`.

## Which model a mode selects on Pulse: none. Confidence 85

**Pulse ships one gantry model and has no per-mode selection to find.** A
`strings` sweep of all three WADs (`Data.wad`, `BEData.wad`, `FEData.wad`) and
of `PSP_GAME/SYSDIR/BOOT.BIN` turns up `321_Go`, `321go_NOMIP.tga`, the Maya
authoring path `321Go_StartFinish.mb`, and the HUD's separate `Cockpit321Go` -
and nothing else. There is no `321Go_Zone`, no mode variant of any spelling.
`BOOT.BIN` names no gantry model at all: the model reaches the engine only
through slot 8 of a circuit's manifest.

Zone on Pulse runs `26_Track`, `25_Track`'s Zone variant, which **authors no
`TrackStartup.xml` of its own** - so it has no slot 8, and no gantry from this
path at all.

**Do not inherit HD's shape.** HD/Fury ships four distinct `321Go_*.vex`
(`StartFinish`, `Zone`, `HD_Zone_Battle`, `hd_detonator`) with four different
byte sizes, and a code-confirmed substitution site exists at runtime - see
[the HD section below](#wipeout-hdfury-four-files-one-mechanism-concept-two-encodings)
and
[`ps3-hdfury-eu/billboards.md`](../ghidra/functions/ps3-hdfury-eu/billboards.md)
for exactly what it does and does not settle; 2048 ships those four plus four
of its own (three real glyph files and one empty stub) - see
[the 2048 section below](#wipeout-2048-eight-files-plus-fx350-two-reached-by-any-of-26-manifests-a-third-countdown-mechanism).
Pulse has one file and no chooser. The per-mode axis is real on the later
titles and absent on this one.

## Wipeout Pure: no track-side gantry at all. Confidence 85

**Read on `pure-psp-usa.chd` (`UCUS-98612`).** Pure's `TrackStartup.xml` was
never read for content before this pass - `docs/formats/pure-status.md`
reached the plugin id and stopped - and the race-start handover thread
recorded `psp-pure-usa` as unreachable through `ghidra-mcp` in an earlier
session. Neither mattered: everything below came off the disc with
`oag-wad cat` and `oag-view`, the same two tools the Pulse pass used, no
Ghidra and no emulator.

**Every one of Pure's 16 circuits' own `<TrackStartup>` was read, exhaustively,
and none of them authors a slot 8.** `Data\Plugins\PI001\Definition.xml` names
eight race circuits, four Classics and four Zone circuits; each race circuit's
`TrackStartup.xml` carries `<Billboard>` entries and each Classics/Zone one
carries none at all. Across the eight that do, slot numbers run 1 to 7 -
`12_Sol_2`'s manifest is the one that reaches 7 - and never 8, model or
colour. This is the exact schema Pulse's own `14_Track` debris pointed at, and
`crates/tables/tests/start_gantry_pure_ground_truth.rs` reproduces the count:
42 billboards over 16 circuits, 0 naming a `location`.

**Pure's `<Billboard>` schema is not Pulse's schema, either.** Every one of
those 42 slots carries `type` and `color` and no `location` attribute at all -
`<Billboard num="1" type="landscape" color="red"/>`. Pulse's own
`trackstartup.rs` module already knows this shape exists (`Fill::Colour`,
14 of Pulse's own 118 slots) as a live but unresolved lead of its own -
`Data\Plugins\PI004\Definition.xml`'s colour-tagged sponsor-logo catalogue -
and that catalogue is confirmed, on Pure too, to be about advertising
hoardings (`Data\Billboards\3DVexWindow\*\logo.vex`) and nothing gantry-shaped.
So even under the most generous reading - that a colour slot resolves through
a pool the way Pulse's might - **there is still no slot 8 for it to resolve
from** on any Pure circuit.

**Nothing else on the disc names a gantry either.** A guessed-path sweep
(`Data\Environments\321_Go\321Go_StartFinish.vex` and half a dozen spelling
variants) and a `strings` pass over `PSP_GAME/SYSDIR/BOOT.BIN` both come back
empty - no `321`, no `StartFinish`, no `Countdown`, no `Gantry`. The one hit
either search turns up is `ReadyGo`, which is the on-screen HUD widget
`ui/hud.md` already names (`Data\HUD\Ready_GO.vex`), not a track-side object.

**The static "starting line" architecture baked into each circuit's own
`track.vex` is not it either.** `01_Vineta_K\track.vex` authors over thirty
`starting_line_Shape*` mesh nodes as part of the environment, some of them
carrying their own `TEXOFFSET` tracks - but every one measured is a short,
2-key linear scroll (0.8-8 s loops, `u` or `v` sliding once with no
intermediate keys), the shape of a chasing light strip or a scrolling banner
accent, not a multi-state countdown. None comes close to the gantry's own
5-key, ~6-second track. So the physical start-line structure is there, static
lighting flourishes and all, but nothing on it walks through `3`, `2`, `1`,
`GO`.

**Conclusion: Wipeout Pure ships no track-side start-line gantry object, on
any circuit, reachable by any lead tried.** This is a negative claim over an
open-ended search rather than a confirmed positive, which is why it sits at
85 rather than the 90 the Pulse mechanism carries - but the one part of it
that *is* exhaustive (every circuit's own manifest schema) is tested, not just
observed, in `start_gantry_pure_ground_truth.rs`.

**The nearest analogous asset is the on-screen HUD widget, and it uses a
different mechanism from Pulse's track-side one.** `ui/hud.md` already names
`Data\HUD\Ready_GO.vex` as Pure's shared `Arcade_HUD.xml`/`Zone_HUD.xml`
`<Mode3D>` overlay, with no separate cockpit variant; measuring it here for
the first time, since it is the only `3`-`2`-`1`-`GO`-adjacent asset Pure
ships:

- **3 static mesh nodes** (`loftedSurfaceShape1/2/3`, 54 triangles each), not
  Pulse's one node carrying every glyph.
- **One embedded 32x64 8bpp texture**, 256 palette entries, **every one of
  them pure white** (`255, 255, 255`) with only the alpha channel varying -
  not Pulse's multi-colour staircase.
- Each mesh node carries **its own** `TEXOFFSET` track (per-node, not
  per-vertex-cell), and all three are **identical**: 2 keys, `v` sliding
  0 -> 251/256 over a 0.983 s loop, interpolated rather than stepped. Nothing
  like Pulse's 5-key, ~6 s, multi-phase track.
- Per-vertex UVs are **continuous strip coordinates** - `u` pinned to 0.0 or
  1.0 (a tube's two edges) with `v` running the full 0..1 range and beyond -
  not Pulse's four discrete per-glyph cells. Rendered, the three nodes are
  nested ring/loop shapes, not digit outlines.

**What the file settles.** The UV-cell-against-a-palette mechanism does **not**
generalise to Pure's on-screen widget: a scrolling alpha gradient along ribbon
geometry is a different technique. Pure draws no `3`, `2`, `1` at all; see
[Pure's start on the original](#wipeout-pure-ready-three-rings-go-measured-2026-12-11).

**Pulse's own on-screen `ReadyGo` widget, measured 2026-09-06, is the same
shape family, not a digit display either.** `Data\HUD\Pulse_Ready_Go.vex`'s
one mesh (`thingieShape`, 285 vertices) renders, standalone off the disc, as
a nested ring/swoosh - the same "loop, not glyph" reading as Pure's three
nodes above - and its own material `TEXOFFSET` track is a 2-key, 0.983 s
loop, the identical period to Pure's. Pulse still ships the literal digits
too, on the *other* `<Mode3D>` model in the same widget pair
(`Data\HUD\Cockpit_321GO.vex`, four glyph nodes, see `ui/hud.md`) - so on
Pulse the two mechanisms sit side by side in one HUD block rather than one
title using one and another using the other. What blocks drawing the ring is
not its shape but its envelope, since measured: see
[`countdown-widgets.md`](../ghidra/functions/psp-pulse-usa/countdown-widgets.md#measured-live-2026-12-11).

## A start with no gantry (2026-12-11)

Where `Scene::draws_gantry` is false the HUD counts down instead (`oag_hud::start_countdown`,
asked by the window and by `--screenshot`). The HUD is the **craft's** title's, so is the count
(`HudArt::start_countdown`):

| Case | What is drawn |
| --- | --- |
| Pulse craft on a Pure circuit (`oag.pure-campaign`), on a track file, or in Pulse's Zone | `Cockpit_321GO.vex` over `Pulse_Ready_Go.vex`, on the original's clock, pass and fade ([below](#wipeout-pulse-the-hud-countdown)) |
| Pure craft | `Ready...`, the three blue rings, then green rings and `GO!` ([Hud_UpdateReadyGo](../ghidra/functions/psp-pure-usa/ready-go.md)) |
| A circuit with a gantry | nothing on the HUD |
| HD, 2048 or Omega craft with no gantry | nothing |

A track file never stands the title's gantry ([track-file.md](../formats/track-file.md#zone-mode-on-a-track-file)),
so it always takes the HUD count; there is no author field.

The models are drawn **under** the HUD's own text, their `<Mode3D>` block being `FirstPass="yes"`
(Pure's frames show `READY...` white over the arcs). A split screen draws one picture and one word
per view, at the layout's fraction of the view with one scale on both axes (**chosen**; neither
original title has a split countdown).

**PS2 Pulse** takes PSP's clock, pass and place (**inherited from PSP**, unmeasured on PS2); the
digits draw at the same screen position. Its `Pulse_Ready_Go.vex` decodes to 120 vertices within
0.15 units against PSP's 285 within 16, so no ring is seen there. The cause is not separated (our
PS2 decoder, or a differently authored mesh).

**Where ours differs from the original**, on purpose or still open:

- Ours counts in the chase view in every mode; the original shows the art only in Zone or the
  cockpit view (2026-12-11, the project's choice).
- On a gantry circuit ours draws nothing on the HUD, in the cockpit view too, where the original
  draws the art under the gantry.
- The digits never jump to 3.2 s at the release. The original's jump is inside
  `if (manager->gantry)`
  ([gantry-clock.md](../ghidra/functions/psp-pulse-usa/gantry-clock.md#3-the-writers)), and ours
  draws only where no gantry is, so its Zone clock, `(tick - 91) / 60`, is every mode's here:
  `GO` reads from tick 288.
- The `ReadyGo` ring's loop plays on our race clock. Three of the original's Zone frames
  (ticks 100, 132, 270) fit a loop zero 10 ticks later than ours (mod 0.983 s), a phase a player
  does not see; its writer is unread.

Ground truth: `start_countdown_ground_truth` (capture, and the models drawn alone against the
original's ticks, boxes and radii) and `drive_ground_truth::start_countdown` (window).

## The console ports' gantry and countdown (2026-12-25)

`ports/psp/race` and `ports/n3ds` draw both from the disc, with the desktop's laws shared and only
the drawing their own:

- **Gantry**: the slot 8 model through its own camera into a 128 x 128 target that the
  `billboard8` quad samples. The mount, the panel cull and the camera matrix are
  `oag_mesh::gantry` and `oag_mesh::card`; the clock is `race_clock`. On the PSP the card is
  the top 32 KiB of video memory, which textures are kept out of, and its pieces are drawn with
  no depth test: they lie flat in their draw order.
- **Repaints.** The card's UV tracks change on every tick in all of 0 to 2.2, 2.2 to 4.55, 4.55 to
  6, 6 to 9, 9.5 to 12 and 12.4 to 13.3 s, so a moving picture repaints it. The PSP paints it
  only in a picture that draws a quad showing it.
- **PSP, no target of its own.** Before the frame's clear, the card is drawn into the top left
  128 x 128 of the buffer being built, at the frame's stride, and moved to its place with
  `sceGuCopyImage` and `sceGuTexSync`; the clear then takes the buffer back. A real PSP, with a
  build that pointed the draw buffer at the card itself (pitch 128), showed the card's picture as
  a dark strip over the top rows of the shown frame (photograph, 2026-12-25). PPSSPP 1.20.4 does
  not. Why the console did that is not established. `result-menu.txt` records the video memory
  size and the card's address (PPSSPP: 2097152 B and `0x041f8000`).
- **No gantry**: Pulse's Zone flies `zone_track.vex` on both, which has no surface for a card, so
  `Cockpit_321GO.vex` over `Pulse_Ready_Go.vex` are drawn flat over the race display through
  `oag_hud::start_countdown::place`. The widget lookup is `n3ds_drive::countdown`, the 3DS's
  Zone art and models are packed by its converter.

PSP, compared with desktop stills at 480 x 272 in PPSSPP 1.20.4 (OpenGL renderer): ticks 132,
178, 222 and 273 on `16_Track`, `03_Track` and `02_Track` reversed; 100, 140, 185, 230 and 295 in
Zone; `FINAL LAP` at tick 4815 and the chequered flag at 6960 with both sides flown by the
autopilot (the chequered flag on a build before the card was copied; the others again with the
copy at ticks 132, 178, 222, 273 on `16_Track` and 4815). An earlier build showed thin black lines across the card under PPSSPP's software
renderer, moving between runs; one grab of the present build under it shows none, and the cause is
not established. 3DS, in Azahar: the gantry at tick 178 and Zone at 140, 185, 230 and 295.

**PSP cost**, one `16_Track` race, emulated, before and after, with the card drawn to its own
target every changed picture: frame mean 62.21 to 62.46 ms,
about 0.2 ms of it the card (the timed section it lies in went from 26 to 224 us a picture),
430 ms more load, lowest free memory 4292608 to 3891712 B.

## The start countdown on the original (2026-12-11, `start-countdown-capture`)

PPSSPP v1.20.4, software renderer, muted. Frames kept in `data/reference/start-countdown/`.

**Axis.** Pulse (`pulse-psp-usa.chd`): tick 0 is the first `Ship_UpdateCraft` (`0x08849618`) entry
past the track description screen, one screenshot per entry; the release (`craft+0x2b8` non-zero) is
**tick 272** on every run, Zone included. On the Time Trial runs the gantry turns green on tick 273,
as in the 2026-09-29 series. The presented frame is within about 2 ticks of its row.

### Wipeout Pulse: the HUD countdown

Talon's Junction, Time Trial (gantry) and Zone (no gantry). The brief for this capture named
`26_Track`; `--mode zone --track 26_Track` is refused by ours (`zone_26_Track` is in no archive), and
`26_Track` is Arc Prime Black's catalogue id ([track.md](../formats/track.md)), so Zone on Talon's
Junction, the circuit ours' own Zone check uses, was captured instead.

**When it is shown.** Read from `Hud_UpdateCountdownFade` and checked live, see
[countdown-widgets.md](../ghidra/functions/psp-pulse-usa/countdown-widgets.md#measured-live-2026-12-11):
in **Zone** in any camera view, and in every other mode **only in the cockpit view**, gantry or not.
Seen: Time Trial chase view, 2 runs, nothing on the HUD; Time Trial cockpit view, 2 runs, the art
under the gantry; Zone chase 2 runs (frames) and Zone cockpit 2 runs, the art. Confidence 90 for the
rule. Modes other than Time Trial and Zone were not captured; the instruction gives them the Time
Trial behaviour.

**Ticks.** "First" and "last" for the digits are the ticks where more than 150 pixels of the glyph box
are near white against the art-free frame (Time Trial cockpit, 3 runs over 2 boots, agreeing to
1 tick). Zone digits read by eye match within about 4 ticks (bright background); Zone's `GO` differs.

| Element | First | Last | What it is |
| --- | ---: | ---: | --- |
| dark rings (`ReadyGo`) | 94 | ~296 | `Pulse_Ready_Go.vex`, tint `(R 23, G 5, B 5)`, full alpha until 271, then the cubic fade (alpha 0 at 301) |
| `3` | 130 (faint 126) | 156 | `Cockpit_321GO.vex` |
| `2` | 175 | 201 | |
| `1` | 220 | 245 | |
| `GO`, Time Trial | 279 | 322 (fading), widget hidden at 331 | |
| `GO`, Zone | 288 | 330, widget hidden at 331 | |

**The clock.** The glyph nodes' animation time reads `0` at tick 91 and advances `1/60` a tick
(per-tick RAM read), so art time is `(tick - 91) / 60`, one tick before the gantry's frame 0 (92) and
on the `ready` cue's tick. In Time Trial (2 runs) the time is **set to 3.2 s on the release tick**
(271 reads 3.000, 272 reads 3.200); in Zone (1 run, 272 reads 3.017) it runs on. That jump is why
`GO` is 9 ticks earlier in Time Trial: both appear at art frame ~198. Whether the jump keys on the
mode or on the circuit having a gantry is not separated (Time Trial had both). Confidence 85 for the
zero, 80 for the jump.

Ours' own rendering of the same asset shows `3` faint at its tick 35 and solid by 41, the original's
126 and 131: the 91-tick shift reproduces it.

**Where.** The widgets have their own pass, read from one GE list dump (`scripts/psp-ge-dump.py`, tick
~138, cockpit): identity view, perspective with **vertical fov 1.0 rad** (`P00 = 1.0373`,
`P11 = 1.8305`), aspect 480:272, near 20, far 100, the models at `z = -70` (glyph nodes at -69), and a
viewport of 480 x 272 centred on **(240, 101)** (`OFFSETX 1808`, `OFFSETY 1947`). That predicts the
glyph `3` (vertex half extents 12.4 x 6.1) at x 195..285, y 79..123; the pixels measure x 196..283,
y 79..122, and `GO` x 151..328, y 80..121. Ours draws the same asset about **3.6 times smaller** and
lower (`3` x 228..252, y 164..177). Confidence 90 (one dump, agreeing with the pixels).

### Wipeout Pure: `READY...`, three rings, `GO!` (measured 2026-12-11)

`pure-psp-usa.chd`, Time Trial, Vineta K, Feisar, from the pause menu's RESTART, 4 runs over 2
boots with the same edges and growth (the rings' turning phase differs between boots). Pure updates at 30 Hz, so one screenshot per
`Ship_UpdateEngine` (`0x0892f1f0`) entry, 2 ticks apart; the first update with throttle is set to tick
272 (it follows `go` by 2 to 4 frames, [countdown-voice.md](../ghidra/functions/psp-pure-usa/countdown-voice.md)).
Ticks are +/- 2. **There are no digits at any tick.** Confidence 90 for what is drawn.

| Element | First | Last | Detail |
| --- | ---: | ---: | --- |
| `READY...` | 94 (`R`) | ~184 | typed in one glyph an update, whole word by 102, dots by ~110, fades from ~144 |
| three rings, blue | 96 (fading in) | 270 | `Ready_GO.vex`; all three arcs show together and turn, none lights alone; `(0, 114, 206)` |
| three rings, green | 272 | 312 | the same, `(0, 240, 96)`, from the release |
| `GO!` | 272 | ~310 | whole at once, fades with the rings; gone at 314 |

**The rings' pass** (GE dumps): identity view, perspective with vertical fov 65 degrees
(`P00 = 0.8895`, `P11 = 1.5697`), near 20, far 100, the same viewport centred on (240, 101).
`loftedSurfaceShape1` (outer, half extent 17.9 units), `loftedSurfaceShape2` (middle, 12.7) and
`loftedSurfaceShape3` (inner, 8.8) share one translation, `z = -93.69` while blue (the authored
`z=-70` is not what is drawn).

**Colour** is the GE's global ambient (`0x5C`, alpha `0x5D`) over a white material with lighting on:
`0xce7200` (BGR) alpha `0xff` while blue, `0x60f000` alpha `0xd8` in a green frame that is already
fading. The `TEXOFFSET` V offset differs between the two dumps, so the file's scroll is playing.

**Growth.** After the release the rings grow. Outer radius from the pixels (top edge, centre y 101):
36 px up to update 140 (tick 272), then 42 at tick 280, 49 at 288, 53 at 292, 58 at 296, 65 at 300,
74 at 304, 81 at 308; the same on 2 boots. Dumps taken in the green phase read the shared translation
at `z = -79.64` and `-52.97`, so the growth is that translation moving toward the camera; with the
projection above the radius is about `3670 / |z|` px. The motion code was read afterwards:
[`Hud_UpdateReadyGo`](../ghidra/functions/psp-pure-usa/ready-go.md), `z = -70 - 10 t + 110 g`,
which also has the rings receding (51 px down to 36) before the release.

The disc authors the rest (`Data\XML\Arcade_HUD.xml`, `TimeTrial_HUD.xml`): `<Mode3D>` model
`ReadyGo` = `Data\HUD\Ready_GO.vex` at `z=-70`, `ztest=0`; `<Text name="ReadyText">` and
`<Text name="GoText">`, `font="HUD"`, `Scale="1.5"`, centred at `x=240 y=100`,
`BorderColor=0x40000000`. The strings are `HUD_Ready...` ("Ready...") and `HUD_GO!` ("GO!") in
`Data\Plugins\PI000\Definition.xml`.

Not captured: Pure Zone, other modes, the EU pressing.

## Wipeout HD/Fury: four files, one mechanism concept, two encodings

**Read on `hdfury-ps3-eu-dec.iso`.** HD is the interesting case the Pulse and
Pure passes both flagged: it ships **four** distinct `321Go_*.vex` files under
`/data/billboards/hd_adverts/321go/` rather than Pulse's one, confirmed as
genuinely different content by rendering them in the prior scoping session -
see [`ps3-hdfury-eu/billboards.md`](../ghidra/functions/ps3-hdfury-eu/billboards.md).
This pass measured `321go_startfinish.vex` (the one slot 8 actually names on
every circuit) the same way the Pulse and Pure passes measured their own
assets: `oag-view --nodes`/`--draws`, then the geometry and material tables
directly through `oag_formats`, no Ghidra and no emulator.

**The four files are not all in one archive, and not even self-consistent
under one name.** `python3 scripts/psarc.py list` over the whole disc finds
`321go_startfinish.vex` (12,544 B) and `fx350.vex` only in `DATA02.PSARC`;
`321go_hd_detonator.vex` and `321go_hd_zone_battle.vex` only in `DATA00.PSARC`;
and `321go_zone.vex` in **both**, at two different sizes - 8,368 B in
`DATA00.PSARC`, 2,672 B in `DATA02.PSARC`, each with its own distinct texture
(`321_go_zone.gtf`, 2048x1024, beside the `DATA00` copy;
`321_go_64_zone2.gtf`, 64x128, beside the `DATA02` copy). **Measured, not
traced**: which archive set a given mode actually loads from is unread, so
this is recorded as a fact about the disc's own packaging rather than
resolved to a loader. Confidence 90 for the listing itself, and explicitly
open which copy (if either alone) a race reaches.

### The geometry moved out of the `.vex`; the mechanism has to be looked for beside it

Every HD `Mesh` node's own payload is a bounding box and a hash, nothing else
- `oag_rcs::rcsmodel` is where the real vertices, indices, texture
coordinates and material table for a PS3 model live (see that module's own
doc comment, and `docs/rendering/scenery-animation.md`). `321go_startfinish.vex`
is exactly that shape: 43 nodes, 19 of them `Mesh`, and reading any of their
288-byte-or-smaller payloads finds a bounding box, a hash, and zeroes - no
embedded palette, no `TEXOFFSET` block, because there is nowhere in this
payload shape for either to live. **This is the first fact that has to be
priced in before comparing HD to Pulse at all**: Pulse's whole mechanism lived
inside the `.vex`; HD's geometry-bearing half of the same story lives in
`321go_startfinish.rcsmodel` (51,796 B), beside it in the same `DATA02.PSARC`
entry list.

The glyph node itself is named `pasted__Go_HD_start_light_321go` - an
`Anim Transform` node carrying one `Mesh` child, the same two-node shape
Pulse's own `start_light_321go` takes. Its payload's hash (`0x81f409f5`)
resolves to one chunk of the `.rcsmodel`, material index 2:
`data/materials/billboards/simpletextureandtexturealphauvoffsetscale.rcsmaterial`,
texture `data/billboards/hd_adverts/321go/321_go_64.gtf`.

### The texture is Pulse's staircase, scaled up and DXT-compressed - confidence 88

`321_go_64.gtf` decodes (`oag_texture::gtf`, format `Dxt45`) to **64x128** -
exactly 4x Pulse's 16x32 in both dimensions - and a full-texel opaque-white
scan (every texel with alpha > 200 and RGB > 200) finds:

```text
rows  7..14  cols  0..7    opaque white  (band 1)
rows 15..22  cols  8..15   opaque white  (band 2)
rows 23..30  cols 16..23   opaque white  (band 3)
cols 32..39, rows 40..127  alternating opaque/dark 8-row bands
cols 48..54                red   (255,0,0), alpha ~128 (half), rows 32..127 only
cols 57..59                green (0,169,25), alpha ~128 (half), full height
```

That is Pulse's own staircase shape, at 4x scale and moved onto a diagonal:
Pulse held `u` fixed per digit and walked a shared `v` down three row-pairs at
one `u`; HD's three white bands step **both** row and column together, three
8x8-texel blocks descending a diagonal. The red and green columns at the far
right - half-alpha rather than Pulse's fully opaque markers, but otherwise the
same idea - are the same "authored, unused by this node" markers Pulse's own
`321go_NOMIP.tga` carries at columns 12 and 14 - present at both resolutions,
on both platforms, doing nothing either time.

**The glyph's own five per-vertex UV cells align to these bands once the
material's own static `u` offset is added**, which is the strongest evidence
this is the same authored concept: reading `pasted__Go_HD_start_light_321goShape`'s
`.rcsmodel` chunk (stride 14, 200 vertices) finds five distinct `(u, v)`
cells, not Pulse's four:

| raw `u` | raw `v` | `x` span | `+0.04` `u` in texels | falls in band |
| --- | --- | --- | --- | --- |
| 0.0547 | 0.0128 | -16.60..-4.95 | 6.06 | 1 (cols 0-7) |
| 0.1831 | 0.0128 | -5.05..5.35 | 14.26 | 2 (cols 8-15) |
| 0.1920 | 0.0128 | -4.10..6.30 | 14.86 | 2 (cols 8-15) |
| 0.3079 | 0.0128 | 6.12..16.59 | 22.26 | 3 (cols 16-23) |
| 0.4968 | 0.0451 | -11.94..11.30 | 34.4 | the alternating column |

`0.04` is exactly the material's own authored `uvOffset.x` (below). Adding it
to each cell's raw `u` lands the leftmost cell (`x` -16.60..-4.95, reading-order
"3") in band 1's own column range, the two near-identical middle cells (`x`
-5.05..6.30, "2"'s position) in band 2's, and the rightmost cell (`x`
6.12..16.59, "1"'s position) in band 3's - the same reading-order-by-`x`
outcome Pulse's own four cells give, and not a coincidence four independent
column ranges land where four independent digit positions do. The fifth cell
is wide (`x` -11.94..11.30, spanning the whole board like Pulse's `GO`) and,
after the same offset, sits in the alternating column rather than any of the
three staircase bands.

**Two things are reported rather than storied, because the evidence does not
resolve them and a tidy label would look measured without being it** - the
same trap a first pass at Pulse's own test fell into sorting by `x` instead of
`u`:

- **Five cells for four states.** The two near-`u` cells at `x`
  -5.05..5.35 and -4.10..6.30 are not identical - a real, if small,
  `x`-shifted twin - and nothing here explains the second one. It is left
  unexplained rather than folded into "two overlapping quads for the 2" on a
  guess.
- **The alternating column is not confirmed to be a "GO" flash.** It reads as
  the same *shape* of thing Pulse's `GO` column does (alternating opaque and
  transparent 8-row bands over a much taller span than any digit needs), but
  nothing here traces it to the word "GO" the way Pulse's own strobe test
  samples a known span and asserts exactly one label. Confidence 60 on "this
  is HD's `GO` region" alone, separate from the 88 above on the staircase
  correspondence.

### What is not proven: whether anything ever changes it - confidence 40, and this is where HD's answer genuinely differs from Pulse's

**The material's `uvOffset`/`uvScale` are a static value, not a keyframe
track, and this is a fact about the format, not an inference from one
file.** `oag_rcs::rcsmodel::material::parameters` decodes a material
record's parameter table as a name-hashed array of `{value: [f32; 4], quads:
u32}` entries with no time axis at all - a `quads` above one would be a longer
vector the shader indexes, not a sequence of keys, and every parameter this
material carries reports `quads == 1`. Feeding this exact node's payload
through `oag_vex::vex::mesh_tex_transforms` - the same parser that
recovers Pulse's `TEXOFFSET` track and is proven title-agnostic on HD's own
byte order (`docs/rendering/scenery-animation.md`) - returns `None` for every
material on the node: there is no texture-transform block here for it to
find, because a PS3 `Mesh` payload carries no batches at all past its
bounding box and hash. **So if HD's countdown swaps between states, no track
on disk drives it, on either the geometry or the material side - the same
conclusion Pulse's own competing "does the engine write it per state"
candidate reached for different reasons, except here it is not a competing
candidate, it is the only mechanism the file format has room for.**

**That does not mean the countdown swaps at all, and the material's own
disc-wide use argues against reading too much into one static value.**
`simpletextureandtexturealphauvoffsetscale.rcsmaterial` is not
countdown-specific: the same material, by name, backs at least nine other
advert boards surveyed across both archives - `aftermath_board`,
`blitzed_board`, `corruption_board`, `impact_board`, `nuked_board`,
`turbulance_board`, `voltage_board`, `vortex_board` and `arial_landscape_01` -
each with its own baked, unrelated `uvOffset` (`(0, 1)`, `(0, 0)`, `(0,
0.958)`, ...) and every one of them a single static advert, not a
multi-state display. Read plainly, this is a generic "sample one fixed
window of a shared texture" shader used disc-wide, and `321go_startfinish`'s
own instance - `uvOffset = (0.04, 0.4189558)` - is one more static value in
that same family. Sampled at rest, none of the five glyph cells lands on
opaque white: the four digit-shaped cells land at texel row ~55, well below
every staircase band (rows 7-30), and the wide cell lands in a gap between
two of the alternating column's opaque bands (`rgba = [255, 255, 255, 71]`,
near-white but 28% alpha) - so as authored, at rest, nothing reads as lit.

**Both readings are left standing rather than one being picked**: the
geometry's own column alignment against the texture's diagonal staircase (88
above) is real evidence an artist laid this out as a walkable countdown the
same conceptual way Pulse's palette is; the material system's disc-wide,
single-static-value usage is real evidence this specific instance is nothing
more than one crop window like every other advert's. If the display does
change at runtime, this project's own reading of the format says the write
has to land in this exact shader parameter (or an equivalent uniform this
static value seeds) once per state, since there is nowhere else in either
file for a change to come from - but nothing here observed that write happen,
and settling it needs the same live-tracing step
[`ps3-hdfury-eu/billboards.md`](../ghidra/functions/ps3-hdfury-eu/billboards.md)
already named for `mode_descriptor`. Confidence 40, and explicitly the
softest claim on this page - lower than Pulse's already-open 55, because
Pulse has an authored track to weigh against a competing write and HD does
not even have that much to weigh.

**Superseded, 2026-09-17: it does change, and the mechanism is a third thing
this section did not have a slot for.** `mesh_tex_transforms` correctly finds
no `TEXOFFSET`-shaped block, because HD's own equivalent is not that format -
it is a material's `+0x20`-then-`+0xc` pointer into Sony's own Edge Animation
Tools clip format, decoded in full by `lane/hd-edgeanim` and
`lane/hd-gantry-wire` (`docs/formats/edge-animation.md`). That resolves this
section's own "if HD's countdown swaps between states, no track on disk
drives it" the other way: a track does drive it, in a place this pass had no
name for yet. See ["What is still open"](#what-is-still-open) below for the
resolved finding and real captures.

### The 6.000-second loop close generalises - the best result of the three-title sequence

**Confidence 85.** `pasted__Go_HD_start_light_321go`'s own `Anim Transform`
carries a translation channel with exactly two keys, at frames 359 and 360 -
5.983 s and 6.000 s, `seconds_per_key` confirmed 1/60 the same way every other
HD node's is. Sampling it (`AnimTransform::sample`, `step` false) holds the
node at its rest position through 5.9 s, then moves it **+10.004 in world Y**
by the time the second key lands at exactly **6.000 s**. That is the same
shape and the same instant as Pulse's own finding: `start_light_background`
and the digit panel "teleport +9.99 in y - out of the aperture, as the
texture loop closes" at Pulse's frames 360/361 - also 6.000 s on Pulse's own
60 Hz clock. The frame indices differ by one (359/360 against 360/361) and the
magnitudes differ (+10.004 against +9.99, off different quanta), so this is
not claimed as the identical authored value - it is claimed as what it is:
**both titles move their countdown glyph roughly ten units up and out of view
at the same 6.000-second loop-closing instant**, independently authored, on
two different platforms, in two different file formats. A sibling node,
`Go_HD_start_light_background`, does the same kind of teleport (+11.149 in Y)
at a different, earlier instant (3.35 s) - the same "something moves away
before the loop resets" shape Pulse's `start_light_background`/`Board`/`Text`/
`Arrow` group also carries, just at a different node boundary.

**This finding grew a great deal once the 2048 pass checked it against HD's
own disc directly rather than stopping at this one node**: `polySurface7`
and `pasted__Final_Lap` both carry the same 9.333 s/12.333 s beats Pulse's
own file authors, confirmed by `start_gantry_hd_ground_truth.rs`'s own sixth
test - see the 2048 section below, "The master timeline is three beats, not
one", for the full three-title account.

### Which model a mode selects: a substitution site exists, at slot 7 - not slot 8

**Confidence capped at 84**, the whole page's own static-reading ceiling,
inherited from [`ps3-hdfury-eu/billboards.md`](../ghidra/functions/ps3-hdfury-eu/billboards.md).
That page traced `TrackStartup_Load` end to end and found a real,
code-confirmed substitution: when `num == 7`, and `mode_descriptor`'s own
`field_0x90` and `field_0x4c` are both non-null, the engine throws away
whatever `fx350.vex` slot 7's own manifest authored and substitutes a
computed pointer instead. **This fires on slot 7, not slot 8** -
`321Go_StartFinish.vex` (slot 8) is not special-cased anywhere in that
function and loads exactly as authored, on every circuit, in every mode.

Four strings that look like the four `321Go_*.vex` names sit in the same TOC
window as the attribute names that substitution reads, which is a real lead -
the mode-free single race/time trial, Zone, Zone Battle and Detonator each
have exactly one - but the computed pointer was never traced to one of those
four addresses, so **which of the four names slot 7 actually resolves to in
which mode remains unread**, and stays a lead rather than a finding per that
page's own account. No new Ghidra time was spent chasing it this pass: the
mechanism question above was the cheap one, per this thread's own priority
order, and answering it did not make the chooser question moot, but it does
mean **the countdown asset itself is mode-independent as authored** - if
Zone's gantry really does show a track icon instead of `3 2 1 GO`, per the
player's own memory `billboards.md` already recorded, that difference has to
come from slot 7's own substituted content standing in for or beside slot 8's,
not from slot 8 switching files. That tension is unresolved and is exactly
where the next Ghidra or live-tracing pass on this subsystem should start.

### Is the gantry placed on HD? No - a second, independent witness

**Confidence 90, agreeing with `ps3-hdfury-eu/billboards.md`'s own reading by
a completely different route.** That page found nothing in `TrackStartup_Load`
or either billboard constructor that reads a position, rotation or scale.
This pass's own geometry-side reading agrees: `pasted__Go_HD_start_light_321goShape`'s
`.rcsmodel` chunk carries `bias = [-0.0078, -0.0078, 0.047]`, `scale =
[0.0078, 0.0078, 0.0078]` - centred on the origin, the same "node-local with a
bias near the origin" shape `docs/formats/README.md`'s Track startup row
already records for HD's ordinary advert billboards. Nothing on this page's
own HD section places the gantry either - it is the **track**'s own
`billboard8.gtf`-bound geometry that does, the same convention Pulse's
`321backplate`/`billboard8` binding is, found by extending the mechanism
already recovered for Pulse below rather than by anything new on this
model's own side. See ["Implemented on HD"](#implemented-on-hd-the-same-mechanism-on-a-mount-that-is-not-flat).

## HD's GO board in the compare pairs is a pulse phase, and a lighting gap at its peak (2026-10-21, `hd-go-board-hud`)

**The thread said the original's GO board is lit and ours dark with faint text. Read on the 13 HD Time Trial pairs, that
is two things, and the first is not a rendering gap.** Every pair is taken 12.0 to 12.9 s into the race, on the first
lap, when the board plays the lap-0 window `[3.83, 5.25)` s in a loop of 86 ticks ([gantry-clock.md](../ghidra/functions/ps3-hdfury-eu/gantry-clock.md)).
The original's board in the thirteen frames is bright with a halo (Tech de Ra, Sol 2, Ubermall, Vineta K), dim grey
(Modesto Heights, Anulpha Pass, Sebenco Climb, Moa Therma) or the glyph absent altogether (Chenghou Project): the loop's
phases. Ours, run to the same race clock, plays the phase the race clock gives (the jump to the window happens at the release,
then 86 ticks a loop); the original's phase is the gantry node's own animation time, and on several of the thirteen the two
disagree (Modesto Heights: the original dim, ours bright purple; Chenghou Project: the original's glyph absent, ours
bright), so a pair compares different frames of the loop whenever they do. Rendering ours on Ubermall at eight offsets
across one loop (86 ticks, 11 apart) gives the sequence GO bright, mid-grey, **absent**, bright, bright, absent, dim,
bright, so every state the original shows is one ours plays too.

**What remains where both are bright (Ubermall's own pair is one: both bright; measured 310x70 px over the glyph, grey levels):** the
original's 90th percentile is 255 (clipped, with a bloom halo wider than the strokes) and ours peaks at 186, a flat light
grey with no halo; the teal panel around it is also lighter in the original. Tech de Ra's pair reads alike by eye at its
bright phase, so the gap looks per circuit: the original's program for the track's `billboard8` quad is
`(f[TC0..] + ambient + sun * sat(N.L)) * card` (above), a factor that exceeds 1 in an indoor circuit like Ubermall, and ours
reaches 186 of 255 on a white glyph there (a factor of about 0.73, taking the card's glyph as 1). The constants of that draw on Ubermall were not captured. **Not wired.** Next: (1) read the
gantry node's time (`+0xc0` of the `MeshImporter` node, `AnimNode_GetTime`) out of RAM at the capture and hand it to ours,
so a pair compares like with like (a pair-script change, plus a way to hand ours a gantry time); (2) with
that, capture the quad's fragment-program constants on Ubermall (`rpcs3_draw_hook.py`, `HOOK_TGT` for the main target) and
compare with what ours multiplies the card by.
**Omega/2048: superseded 2026-11-10.** Both titles stand a card for `321Go_2048.vex` (the section "Omega and 2048"
below); the HD-lineage board's digits are UV keys in its `.vex`, read since `omega-billboards`, so it plays too
("Omega and 2048: the HD-lineage board counts down").

**Closed 2026-10-21 (`hd-emissive-glow`, [hd-glow-mask.md](hd-glow-mask.md)).** Both leads above are answered, and neither was the lighting factor:
(1) the **phase** is read out of RAM now: the gantry node's `+0xc0` among the circuit's `MeshImporter` nodes (19 sit inside a race-manager window, all at one value),
`scripts/rpcs3_hd_field.py::gantry_seconds`, and `oag-game --gantry-seconds` pins the race manager's board with it; the pair script passes it, and the capture waits for the RSX to
present before the grab (the screenshot was 0.1 to 0.3 s older than RAM). (2) the **gap where both are bright** was the glow mask: the card's program ends `MOV H0.w, {1}` (read
live on Metropia: `tex0 * (glow.a + glow.rgb * light)`, draws 96, 101 and 106), so the original's board blooms from a mask of 1 that ours did not write, and ours' pre-bloom colour was already
the original's. With the mask wired and the phase pinned Metropia's `GO` reads bright white with the original's halo. **Closed 2026-12-01:** the side boards' advert card
(ours showed `FX-350`, the original's are plain teal in that frame) is the logo layer's fade, [below](#the-fx-350-cards-logo-fades-out-2026-12-01-hd-chenghou-hoardings-confidence-92).
**Still open:** `cf_vex_billboard`'s multiply-by-the-card shape (rcsmaterial.md).

## Wipeout HD: the gantry is a card, and the mode picks the file (2026-10-08, `hd-gantry`)

**Two reports from play, both measured on RPCS3** (private instance,
muted, 1280x720 at render scale 100; Talon's Junction, Vineta K). Captures under
a scratch directory, not kept (`pl1`, `pl2`, `zp` RSX dumps; `cd1`, `zcd2`, `zb`, `det`,
`elim-cd` recordings). Not a new binary read: the mode numbers below agree with the
PS4 branch in [`ps4-omega-eu/billboards.md`](../ghidra/functions/ps4-omega-eu/billboards.md).

### "The countdown is very blurry": a bloom halo on a white board, because it was not a card

**What the original does, read off a hooked frame (`scripts/rpcs3_draw_hook.py`,
`scripts/rsx-draw-list.py`; one boot, texture named against `321_go_64.gtf` by its first
bytes and three further samples; confidence 85, one boot):**

- the main target is **A8R8G8B8 with 2x MSAA** (surface word `0x3148`: colour format 8,
  depth `0x40`, pitch `0x2800` = 2560 x 4 B), not fp16 as a first reading said;
- the frame draws **two 512 x 256 colour cards** before the scene (surface `0x123`,
  offsets `0x02aa0000` and `0x02ae0000`, pitch `0x400`). The second holds slot 8: 14
  draws of `321_go_64.gtf` (64 x 128 DXT5, 8 mips, min filter trilinear, mag linear) through
  `TEX; MUL H0.xyz, H0, {1,1,1,1}`. The first is slot 7 (`fx350`);
- the scene then samples the card on the track's `billboard8` quad (draw 128, program
  `0075f501`: `(f[TC0..] + ambient {0.404, 0.392, 0.51} + sun * sat(N.L)) * card`, then fog), so the board
  is **lit like the road under it**. A lit `GO` reads **(132, 131, 112)** on screen, not white.

**What ours did:** drew `321Go_StartFinish.vex` as a model stood on the mount, straight
into the scene. Its `GO` came out full white, above the HD bloom gate's knee, and
`post::hd_bloom` smeared it into a halo wider than the letter strokes. **A/B, same
camera and tick**: with the bloom term removed
the letters are crisp but still white; with the card route they are cream, crisp, and carry no halo,
matching the original frame. So the "blur" is not the texture (64 x 128 with the disc's
own 8 mips is what the original samples too), not the sampler and not the render scale.

**Fix:** `oag_title::adverts::Adverts::gantry_card` (HD `true`, measured; Pulse `false`).
On HD slot 8 goes through the advert card path (`oag_raceplay::gantry::place_card`): the
model is drawn through its own camera into the 512 x 256 target and the track's `billboard8`
quad samples it. The gantry's clock, per-window cull and `GO` edge are the ones
[`gantry-clock.md`](../ghidra/functions/ps3-hdfury-eu/gantry-clock.md) measured; they now drive the
card. The card's R5G6B5 format was reproduced on 2026-10-26 ([below](#the-card-is-5-6-5-in-linear-light-2026-10-26-hd-card-panels)). Pulse's frame is
byte-identical before and after (a scratch directory, not kept, sha256 `6318e31c...` at tick
150, `72fc7de6...` at tick 273).

### The card is 5-6-5 in linear light (2026-10-26, `hd-card-panels`)

**Answer.** The three cards' panels read red about +9 over the scenery because the original's card target is
`R5G6B5` and holds **linear light**: the card pass writes the texture decoded to linear and **rounded to the
nearest of 31 (R), 63 (G) and 31 (B) levels**, and the track quad samples those levels. The panel's red is dark
(`honeyblue_noalpha`'s texel R is about 25 of 255, 0.0098 linear), under a third of the first level
(0.0323), so most red texels round to **0** and the rest to 1; the quad's red falls by 12 to 14 after the
encode while green and blue (levels 4 and 2.5 on average) keep their value. Ours kept the 8-bit gamma texel,
so the dark red survived. Confidence 90 (a live read of the original's card; the law fits 89 to 90 % of its
red and blue texels and 86 % of its green, the rest being ours' own 8-bit, filtered card).

**Evidence.** RPCS3, Chenghou Project time-trial start save, game paused, `Write Color Buffers` on: a GDB
read of VRAM at `0xC0000000 + 0x02ae0000` (512 x 256, pitch `0x400`, **big-endian 16-bit words**, red in bits
15-11) is the slot 8 card; the `fx350` card is at `0x02aa0000`. On the panel region (rows 20-236, columns
5-70 of the card, away from the glyph): original mean levels **R 0.267, G 4.348, B 2.697** (R levels:
10,317 zeros, 3,702 ones, 21 twos); the same texels from ours' card, decoded and rounded, give R 0.281, G 4.384,
B 2.671 with the sRGB curve and R 0.139 with the 2.2 power, so the decode is the **piecewise sRGB curve** the
texture unit applies and the rounding is to nearest (a floor drops the green and blue means to 3.74 and 2.03).
Metropia's card read the same panel means (0.267, 4.348, 2.697), so the card is circuit-independent.
A card read does not come back from a hooked frame's dump (the older note in `rpcs3-capture.md`); with the
game paused after a state restore it did, on the second pause of a retry loop on Metropia (the first read all zeros).

**What ours does now.** `oag_title::adverts::Adverts::card_store` (HD `R5G6B5Linear`, measured; Pulse `Rgba8` until 2026-11-10, see "Pulse's card is 5-6-5, truncated" below) makes `oag_raceplay::adverts::Cards` draw the card with `SceneStore::Packed565`, which sets
the shader override `packed_out`; `oag_shaders::target::target_out` (the one place every colour fragment
stage ends on) then rounds the colour to the 5-6-5 levels in linear light by the sRGB curve and stores it encoded with
the 2.2 power the track quad's sampler decodes with, so the quad receives the rounded level itself. Test:
`hd_gantry_card_holds_565_levels_of_linear_light` (disc-backed, fails at 0.24 of the card on the grid when the
title field is dropped, passes above 0.8) and `hd_declares_its_cards_565_and_pulse_does_not`.

**Result, 13 HD pairs** (`compare-page/hd/<pair>`, ours re-rendered from each pair's recorded flags, theirs unchanged;
blur 7, mean absolute RGB; the card mask is the pixels that change when `OAG_SKIP_MATERIAL=321go` drops the gantry
model, inside x 720-1560, y 120-600; the **panel** is that mask where the original reads teal, green and blue each
25 above red, and both sides are under luma 150, which leaves the glyph and its halo out; the scenery is the box
outside the mask):

| pair | card-mask MAE | panel MAE | panel R bias | scenery R |
| --- | ---: | ---: | ---: | ---: |
| anulpha-pass | 16.70 to 16.47 | 5.46 to 4.85 | +7.6 to +3.7 | -1.5 |
| chenghou-project | 7.62 to 6.60 | 7.59 to 5.83 | +12.2 to +7.7 | +0.9 |
| metropia | 18.27 to 16.84 | 19.04 to 16.79 | +22.3 to +14.4 | -0.1 |
| moa-therma | 5.41 to 5.08 | 3.95 to 3.25 | +8.5 to +6.0 | +1.6 |
| modesto-heights | 5.16 to 4.97 | 5.42 to 4.77 | +8.2 to +7.2 | +4.0 |
| sebenco-climb | 7.26 to 6.43 | 6.95 to 5.61 | +14.2 to +9.4 | +4.0 |
| sol-2 | 4.35 to 4.01 | 4.35 to 3.80 | +8.4 to +6.6 | +1.9 |
| talons | 11.28 to 10.03 | 7.59 to 6.24 | +12.7 to +7.7 | +5.3 |
| talons-assegai-c1 | 16.62 to 16.09 | 7.39 to 6.23 | +10.2 to +5.7 | +5.4 |
| tech-de-ra | 9.42 to 8.72 | 6.93 to 5.34 | +10.1 to +0.8 | +3.1 |
| the-amphiseum | 8.26 to 7.01 | 5.95 to 4.18 | +11.2 to +3.8 | +4.7 |
| ubermall | 11.07 to 10.44 | 9.32 to 8.38 | +6.7 to +1.0 | +0.4 |
| vineta-k | 5.62 to 5.07 | 5.51 to 4.59 | +11.4 to +7.6 | +0.1 |

Mean: card-mask MAE 9.77 to 9.06, panel MAE 7.34 to 6.14, panel R bias 11.1 to 6.3.
Every pair's panel error falls, including `anulpha-pass` and `ubermall` (their card mask carries the glyph's phase, which this
does not touch). **Not closed:** the panel red is still +4 to +14 over the scenery on 11 of the 13 pairs. Where it comes from, on Chenghou's panel strip (frame x 840-900, y 265-375,
away from the glyph so its phase and bloom do not count): red bias **+12.6 before, +6.1 with this card, +3.0 with the original's own
card** (a scratch patch, not committed, wrote the GDB-read card over ours' render; green and blue move by under 1.5). So the 5-6-5
rounding closes about half of the gap and the card's content (ours' red level mean is 0.294 against the original's 0.267, 89 % of the
texels equal) about a quarter; the other quarter, +3.0, is downstream of any card (bloom and the board's own program). **The cause of the
higher red level density is unread**: it is not the card pass's texture filtering order (decoding each texel before filtering raises
dark linear values, the wrong way). Metropia keeps red +14 and **green +14** with the original's card too (+12.9 and +14.4 over the panel),
so its residual is the board's own program (`cf_vex_billboard`'s lit combine), not the card; open. The sRGB decode is the measurement and
is kept over the 2.2 power: on the same strip the 2.2-power card reads **-5.9** against the original card's +3.0 (the sRGB card +6.1), so the
sRGB card is the nearer to what the original's card gives (8.9 against 3.1 away), whatever the whole-panel mean says (-3.7 against +6.3).
The test pins the curve (the panel's red mean 0.22 to 0.36 levels).

Whole frame, per pair (blur 7, mean absolute RGB over 1920 x 1080), before to after: anulpha-pass 8.652 to 8.615, chenghou-project 5.357 to 5.288,
metropia 6.863 to 6.800, moa-therma 6.241 to 6.218, modesto-heights 7.227 to 7.219, sebenco-climb 5.952 to 5.920, sol-2 4.964 to 4.834, talons 4.644 to
4.585, talons-assegai-c1 4.964 to 4.932, tech-de-ra 5.317 to 5.262, the-amphiseum 8.014 to 7.955, ubermall 5.651 to 5.606, vineta-k 6.260 to 6.139; every pair
down, mean 6.162 to 6.106. The HD race pair `hd-race/talons-pack`, rendered from its flags with the field off and on, is **byte-identical** (no advert quad
in view). The change rounds every HD advert card (slots 2, 3, 5, 7 and the Zone board), not only the gantry's; the side cards' FX-350 advert shows no banding
at player size.

**2048 and Omega: ported (2026-11-10).** Both titles' `Title::adverts` is HD's pass with `CardStore::R5G6B5Linear`, inherited
by the project's rule; the Vita's and PS4's own target format is not measured (RPCS3 has no Vita or PS4 counterpart;
Vita3K gives no VRAM readout and shadPS4 no memory readout).

### "Zone levels have a different gantry animation": the mode picks the file

Measured live, one boot per mode, slot 8 on Vineta K, from the Racebox `RACE TYPE` row
(`rpcs3-drive.py countdown --nav "Single Player=right,..."`):

| Race type | `GetMode()` (TTY) | Gantry before the release | File (inferred from the picture and the names) |
| --- | ---: | --- | --- |
| Single Race | 3 | `3 2 1 GO` board | `321Go_StartFinish.vex` |
| Eliminator | 8 | the same `GO` board | `321Go_StartFinish.vex` |
| Zone | **6** | dark panel; a loop icon assembles from light pieces | `321Go_Zone.vex` |
| Zone Battle | **13** | dark panel with arrow glyphs | `321Go_HD_Zone_Battle.vex` |
| Detonator | **14** | dark panel with scrolling glyph shapes | `321go_hd_detonator.vex` |

**The mode numbers are the ones the PS4 binary branches on** (`ps4-omega-eu/billboards.md`: allowlist
`{6, 13, 14, 21}`; 13 and 21 select Zone Battle, 14 the detonator, 6 `321Go_Zone.vex`), so the
rule HD follows is Omega's, by mode id. Confidence 85 for "the mode picks a different file", 80 for the
name per mode (the picture, the file shapes and Omega's table agree; HD's own code site was
not read: the four names are only referenced by a name-to-hash registration loop at
`0x003f1300`, entries in the registry at `+0x4a20...`, which is not a chooser).
The Zone icon was read off video as starting about 3.5 s before the release and complete about 10 frames before
it (`zcd2`, release at video frame 1066 of 30 fps); the executable puts the start at 3.0 s
([gantry-clock.md](../ghidra/functions/ps3-hdfury-eu/gantry-clock.md), "What zeroes it in the countdown").

**Wired for Zone on 2026-10-12 (`hd-zone-board`), Detonator on 2026-11-13 and Zone Battle on 2026-12-21** ([below](#wipeout-hd-the-zone-battle-board-2026-12-21)). The paragraph this replaces said
`321Go_Zone.vex` "draws blank white on both archive copies" and that `DATA00`'s textures "cannot make" the
picture. **Both claims were wrong, and the blank panel was not the model:** see
["The Zone board", below](#wipeout-hd-the-zone-board---the-model-was-fine-the-zone-grade-was-covering-it-2026-10-12-hd-zone-board).

**Per title** (the rule is a single name table by mode id): **Omega** - ported in the binary's own code
(`ps4-omega-eu/billboards.md`), checked, not wired (`zone_gantry` stays `None`: the Zone board's art is HD-lineage, and
the curves below are unread); **2048** - checked, differs: no manifest
of the twenty-six names any of the three files (see the census above), so the rule has nothing to
substitute there; **Pulse** - checked, differs: one gantry file, no chooser, and its gantry
stays a placed model (the card route is measured on HD only).

## Wipeout HD: the Zone board - the model was fine, the Zone grade was covering it (2026-10-12, `hd-zone-board`)

**A Zone race in ours now shows the original's Zone board: a dark panel on which a loop icon assembles from
light pieces before the release** (210 ticks when this was written, 180 since the clock below). Disc-backed, no
RPCS3 frame of this session (see "Not captured" below). Frames, at 210: Vineta K, `--mode zone`, 1440x816, ticks 63, 100, 140, 180, 220, 262, 273 and 330
(the board is empty on tick 63 and the loop is whole by about 262); `just play --race --mode zone --track
/data/environments/01_vineta_k/track.vex --ticks 180 --screenshot out.png`.

**Which copy: `DATA00`'s, 8,368 bytes. Confidence 80 (static; the game's own load order, not a frame).**
The two `321Go_Zone.vex` copies are different files, not a patch of one another:

| copy | size | nodes | textures | what it is |
| --- | ---: | ---: | --- | --- |
| `DATA00` | 8,368 | 37 (16 drawn meshes) | `black_fadeout`, `detonator_scroll`, `hd_flyer_col`, `simpletextureandtexturealphauvoffsetscale` | **animated geometry**: `pPlane5`-`8` keyed `[0, 250-253]`, `Background5`/`6` `[60, 260]`/`[260, 500]`, `planarTrimmedSurface7` `[198, 211]` - pieces flying in and settling |
| `DATA02` | 2,672 | 11 (3 drawn meshes) | `321_go_zone.gtf` (2048x1024, R/G/B/A = four loop pieces), `honeyblue_noalpha`, `321_go_64_zone2` | static nodes; the loop's four pieces coloured by `cf_321_zone`'s program, pulsing red over 13.3 s |

The game's own `TTY.log` load order is `data01, data02, data03, data04, data05, data06, data00`, last wins
(`oag_hd::campaign::PER_DIFFICULTY_MEDAL_ARCHIVE`'s own reading), so **`DATA00` is live**. `Archives::read_name`
agrees by a different rule (the bulk archive first), so this is a coincidence of the two and not a replay of
the order; a title whose bulk archive differs would need the order asked for. `DATA00`'s copy is the one that
draws the assembly (above), `DATA02`'s does not move. **A read, not live:** `DATA02`'s `cf_321_zone.rcsmaterial`
fragment program (`ps3-microcode.py fp-file`) is `x = bg; x = lerp(x, c1, tex.r); x = lerp(x, c2, tex.g);
x = lerp(x, c3, tex.b); x = lerp(x, c4, tex.a)` with `c1..c4` and `bg` five `float3` parameters (alpha out 0),
the four colours driven by the material's curve (the same red ramp on all four). It is not wired; nothing live
reaches it.

**Why ours drew a blank white panel: the Zone grade, not the model.** `shade.wesl` replaces every surface's
albedo with the Zone stage's own surface in a Zone race (a documented blanket approximation: "the original
applies it per material"), and the slot 8 quad is one of them, so the card was never sampled. The same card
showed `3` `2` `1` `GO` in a single race, and the model (loaded as a card, read back off the GPU) held the
assembly all along. **Switching the grade's mix weights to zero showed the board at once**, which is the
evidence. The material is `sign_emissive_glow`, whose Zone variant (fragment block #7) declares
`zoneColourTint` and samples `zoneTexInner`, **no albedo**: by that program the original would not show the
card in a Zone race either, **and RPCS3 (2026-10-08) shows it does**. Open: how the original keeps the board
(a variant the engine does not select for this chunk, or Zone effects being off until the release, or the
board drawn some other way). **What was done** (superseded as to why by ["The board's quad under the Zone grade"](#the-boards-quad-under-the-zone-grade-2026-12-22)): the grade is switched off for the
card's own quad vertices in a Zone race (`oag_mesh::gantry::exempt_served_placeholders_from_zone`, a
glow-table entry carrying `ZONE_EXEMPT_RATE`, read in `shade.wesl`; the load report says how many vertices).
Every other surface keeps the blanket grade, so the sky, pads and the rest of the track are unchanged: an HD
single race and a Pulse race are byte-identical before and after (sha256 of one frame each), and only the board
region differs in a Zone frame.

**The clock (2026-11-27, `hd-zone-start`).** `Clock::assembled_at_release(180)`: frame 0 on tick 93, so the
board's own `t` is 3.0 s on the release (tick 273). The original zeroes the slot 8 node on entering the 3.0 s
countdown ([gantry-clock.md](../ghidra/functions/ps3-hdfury-eu/gantry-clock.md), "What zeroes it in the
countdown", confidence 85), which replaces the 210 read off video and settles the two readings of that video that
disagreed by about 45 ticks. **From the release the race manager's lap windows hold it**
(`ModeGantry::race_windows`; same page, "The mode boards after the release"): the clock jumps from 3.0 s to
3.83 s, where the loop icon is whole, and a Zone race past its first crossing plays `[6.017, 9.3)`, in which the
loop draws itself. HD only; Omega's and 2048's boards run their timeline on to `CLOCK_LIMIT`, chosen.

In the original's frame 2.43 s into the countdown the outer pieces are still in flight, and ours at frame 180 (the
release) has not finished them either, so the video's "complete about 10 frames before the release" can only have
meant the centre loop.

**The outer pieces fade in the original and not in ours.** In the countdown pair's frame the pieces left and right
of the centre are translucent, darkening upward. The board authors six `black_fadeout.gtf` quads
(`Background1` to `Background6`) in its blend list, and ours draws them first, so the pieces paint over them.
Drawing the blend list in reverse (`OAG_DEBUG_REVERSE_BLENDED=1`) fades the outer pieces as the original does and
hides the centre ones, so the order is neither: **HD's blended-list order for a billboard is unread** and nothing
is wired. Next read: the draw order of the gantry's billboard pass in a live frame (`scripts/rsx-draw-list.py` on a
countdown dump), or the sort in the billboard's submit path.

**Not captured.** An RPCS3 frame beside ours was not obtained: under Xvfb RADV cannot present (no DRI3) and
the NVIDIA ICD boots but the guest freezes on the grid ("The PS3 application has likely crashed" after a
frozen `START RACE`). Nothing here compares a pixel of the original. The command that gives the same frames on a host where the
emulator runs: `rpcs3-drive.py countdown --load 75 --drive 25 --nav "Main Menu=right" --nav "Single
Player=right,right,right,right,right,cross"`, then `scripts/hd-countdown-frames.py` on the recording.

**Captured 2026-12-21** (`zone-battle-capture-3`,
[rpcs3-capture.md](../reverse-engineering/rpcs3-capture.md), "A third look: the gantry boards and a shielded pass"): the Zone board's first
piece shows 178 ticks before the release (180 is what ours runs), the loop is **held after GO with no fade** and side triangles recur every 87 +- 2
ticks, which fits the race manager's 86-tick pre-lap window ours already applies to this board (hypothesis, 60; ours not rendered beside it). Zone Battle's board is three chevrons between side triangles, first seen 139 to 145 ticks
before the release, and it too stays after GO (wired, see below). Omega and 2048: not measured live (HD only).

**Compared by picture (2026-12-25).** Talon's Junction, `--mode zone --no-hud`, 1920x1080, Feisar, ticks 123, 219
and 273 against RPCS3 frames 43, 44 and 45 of the 2026-12-21 capture: the first pieces, the assembling loop and
the whole loop at the release match in shape and place. After GO (frame 46, 14 game s on) the craft has left the
grid in a headless run, so ours was rendered at the release with `--gantry-seconds 4.5`: the centre panel matches.
The side boards in frame 46 carry equaliser bars, which are not slot 8.

**Per title (2026-10-12).** **2048:** checked, applies, not wired - its `base/PSP2/data.psarc` ships a
`321Go_Zone.vex` (8,448 bytes, not HD's 8,368) but 2048 draws no card and no manifest names it. **Omega:** checked,
applies, not wired (corrected 2026-10-13: this said "not checkable, no extracted copy of its archives",
and the copy was there) - `data00.psarc` ships `Data/billboards/HD_Adverts/321Go/321Go_Zone.vex`
(8,448 bytes), `321Go_StartFinish.vex` (13,584), `321Go_HD_Detonator.vex` (11,392) and
`321Go_HD_Zone_Battle.vex` (9,744), each byte-identical to the 2048 copy (MD5 compared), and the
binary names them in its mode table (`ps4-omega-eu/billboards.md`); no PS4 capture path exists to
say which a mode loads. **Pulse:** differs - one gantry file, no chooser.

## The board's quad under the Zone grade (2026-12-22)

**A mode board that reads black on a Zone-grade mode is the track's `billboard8` quad taking the grade, not the card.**
Zone, Zone Battle and Detonator replace a graded surface's albedo with a stage colour; Detonator's first stage is black, so
the card was never sampled. On Omega's Talon's Junction and 2048's DLC Vineta K all 18 draws of `321go_hd_detonator.vex`
were textured (5 of 5 materials) and the board was black on every countdown tick.

| title, circuit | `billboard8` quad's own flag | Detonator board before |
| --- | --- | --- |
| HD, Talon's Junction and Vineta K | `ZONE_PLAIN` (`oag_rcs::rcsmodel::RENDER_ZONE_PLAIN`) | shows |
| Omega, Talon's Junction | none | black |
| 2048, DLC Vineta K | none | black |
| 2048, Altima | none | showed, and the exemption changes no pixel; why the grade does not reach it is unread |

- **HD: the disc authors it** on the two circuits read, not checked on the others (confidence 85: the flag's law is 90,
  [zone-plain-chunks.md](../ghidra/functions/ps3-hdfury-eu/zone-plain-chunks.md); the bit on this quad is read from the
  loaded vertices). It also answers how the original keeps the board in a Zone race: the chunk draws on its plain program.
- **2048 and Omega: inherited from HD.** The container has no render-block halfword, so the loader names the quad itself
  (`load/gantry_visibility.rs`, `exempt_served_placeholders_from_zone`), in Zone, Zone Battle and now Detonator. Which
  program either executable runs for that quad is unread, and no live frame of either exists.
- Checked by picture at ticks 131, 200, 273 and 700: only Omega's and 2048 Vineta K's Detonator frames change (the ticks
  up to 273; at 700 the board is behind the camera). HD, Altima, Zone and Zone Battle frames are byte-identical.
- **Slots 1 to 7 on 2048 and Omega (2026-12-22):** on an HD-lineage circuit a Zone-family mode binds the shared target
  there, read in both executables
  ([zone-hd-content-sky.md](../ghidra/functions/vita-2048-eu-v104/zone-hd-content-sky.md), 80), and ours does in Zone and
  Detonator with the quads off the grade (inherited from HD). The equaliser's bars are not drawn on these two titles
  (`zone_equaliser_bars`), though 2048's Zone frame shows bars there.
- Test: `crates/raceplay/tests/start_gantry_board_grade_ground_truth.rs`.

## Wipeout HD: the Zone Battle board (2026-12-21)

A Zone Battle race (`GetMode()` 13) shows `321Go_HD_Zone_Battle.vex` on slot 8: three chevrons between side triangles. It ships in `DATA00.PSARC`
alone (10,304 bytes; `DATA01` to `DATA06` have no entry at that path), so there is no copy to choose.

**The lead is the Zone and Detonator one, 180 ticks, and the capture's onset follows from the asset.** `polySurface3` keys at 35 to 40,
`polySurface2` and `polySurface4` rest off panel through key 35 and move from 36, so with frame 0 on tick 93 (release on 273) the first chevron shows
about 142 to 144 ticks out; the capture reads 139 to 145 (`rpcs3-capture.md`, "A third look", confidence 85).

**The clock is the race manager's windows, not a free run.** `SPZoneBattle_Update` calls `RaceManager_Update`
([zone-battle-rules.md](../ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md)), so the windows act on slot 8 as for the other boards (read,
confidence 85), and after GO the node is held in `[3.83, 5.25)` on an 86-tick loop. The asset authors no `LoopEnd` (every node reads 6000 s) and
its last key is near frame 500, so a free run would freeze the board a few seconds after GO, while the capture's side triangles keep flashing.
The original's loop period is unmeasured, and our after-crossing window (`[6.017, 9.3)`, the race has no lap count) is not compared: the capture
held the craft on the grid. The Zone grade is switched off for the card's quad as on the Zone board ([why](#the-boards-quad-under-the-zone-grade-2026-12-22)).

**Picture check** (Talon's Junction, Feisar, `--no-hud`, 1920x1080, `--mode zone_battle`), against frames 49 to 51: nothing on the board at tick 129, the
first chevron at 131 (142 before release), two chevrons and a left triangle by 213, both side triangles at 243 to 272, all three chevrons at the release
and after it (ticks 285 to 393). After GO the film's side triangles are faint blips, mostly on the right; ours shows a faint right-hand shade near
ticks 359 to 366 (once per loop) and none at 276 to 353. Compared by eye, not quantified, not by colour.

```sh
oag-game data/images/hdfury-ps3-eu-dec.iso --race --mode zone_battle --track /data/environments/talons_junction/track.vex \
    --team feisar --no-audio --no-hud --size 1920x1080 --ticks 273 --screenshot out.png
```

**Omega and 2048: ported.** Both list the board in `mode_gantries`, both `.vex` copies hold the same key times as HD's (Omega's read by hand: same first and
last translation key on every animated node; 2048's copy is byte-identical to Omega's), and both select it and draw it (`--mode zone_battle`, checked by
screenshot). Their mode rows (Zone, Zone Battle, Detonator, Combat) take 180 ticks and HD's lap windows, **read on each title** (2026-12-22):
[2048](../ghidra/functions/vita-2048-eu-v104/gantry-clock.md), [Omega](../ghidra/functions/ps4-omega-eu/gantry-clock.md). Not seen live on either.

**Detonator** (`Mode::Detonator`, `321go_hd_detonator.vex`) is wired on the same rule; `DATA00`'s `321Go_Zone.vex` already references
`detonator_scroll.gtf`, so some of the Detonator board's art is on the disc under another file's name.

## Wipeout 2048: eight files plus `fx350`, two reached by any of 26 manifests, a third countdown mechanism

**Read on `data/extracted/vita/PCSF00007`** (the decrypted EU package: base,
the 1.04 patch, and both DLC packages), with
`crates/rcs/tests/start_gantry_2048_ground_truth.rs` (9 tests) and
`crates/hd/tests/start_gantry_hd_ground_truth.rs`'s own added sixth test as
the executable form of every claim below. No Ghidra and no emulator - the
same `oag-wad`-equivalent reading (`scripts/psarc.py` for the archive census,
then `oag_formats::{trackstartup, vex, rcsmodel::psp2}` directly) the first
three passes used, plus two one-off reads: one of node trees and `.rcsmodel`
submesh dumps, and one of sampled transforms, generalised
to take an archive spec and a node list so the same read checks a claim
against HD's own disc, not only 2048's copy of it - see below).

### The archive census: eight `321Go_*`/`321Fight_*` files, plus `fx350.vex`

**Confidence 95** - a real PSARC listing, the same standard the HD pass held
its own four to before this pass, closing the "six or seven, string-search
only" gap the handover thread opened with. `base/PSP2/data.psarc` carries all
four of HD's own glyph files under `Data\Billboards\HD_Adverts\321Go\` -
identical names, `321Go_StartFinish.vex`, `321Go_Zone.vex`,
`321Go_HD_Zone_Battle.vex`, `321Go_HD_Detonator.vex` - HD's separate
substitution-target `fx350.vex` alongside them, plus **four** of 2048's own:
`321Go_2048.vex`, `321Go_2048_Combat.vex`, `321Fight_2048.vex` and
**`321Go_HD.vex`**, a 752-byte stub scene (a camera, a `start_lights` locator
and a `start_light_background1` locator, all static `Transform` nodes, no
`Mesh`, no `Anim Transform`, no sibling `.rcsmodel` anywhere in the package) -
easy to miss on a first pass precisely because it carries nothing to find.
Every one of the seven glyph files that *does* have geometry, plus `fx350.vex`
itself, has a sibling `.rcsmodel`, and every sibling opens as
`oag_rcs::rcsmodel::psp2`'s container (`0 unpaired_pointers` on all eight)
- **2048 re-exported HD's own four glyph files (and `fx350.vex`) into its own
Vita container rather than shipping the PS3 bytes verbatim**, a measured fact
about the pipeline, not an assumption.

**The 1.04 patch carries an eighth copy, not an eighth file**:
`patch-v104/PSP2/data2.psarc` ships its own `321go_startfinish.rcsmodel`, 160
bytes shorter than the base copy (51,183 against 51,343) and independently
confirmed as a valid `psp2` container by its own magic. Which of the two a
patched retail unit actually loads is unread - `oag_2048::open` deliberately
does not mount the 1.04 patch archives at all (see that module's own doc
comment: a patch shadows the base and this project's `Archives` searches the
base first, so mounting the patch behind it would be worse than not mounting
it), so **this whole page's own reading, like the rest of this project's 2048
support, is the base copy**, on the same terms every other unread-patch axis
in `docs/formats/2048-status.md` already is.

### Which of the eight a manifest actually names: two, across all twenty-six circuits

**Confidence 92**, from reading every one of the **twenty-six** circuits'
own `TrackStartup.xml` the whole package ships across all three
archives - ten native, four HD-ported and re-shipped in the base package, four
more HD-ported in `dlc1.psarc` alone, and eight more HD-ported in `dlc2.psarc`
alone (including all four `Zone` circuits) - not just the base package's
fourteen, the same exhaustive standard the Pure pass held itself to for its
own negative:

| file | reached by a manifest? |
| --- | --- |
| `321Go_2048.vex` | **yes** - slot 8, all ten native circuits (`altima`, `arena`, `bridge`, `cathedral`, `mall`, `park`, `sol`, `square`, `subway`, `tower`) |
| `321Go_StartFinish.vex` | **yes** - slot 8, all sixteen HD-ported circuits, across all three archives |
| `fx350.vex` | **yes** - slot 7, the same sixteen HD-ported circuits, the identical pair HD's own manifests carry |
| `321Go_2048_Combat.vex` | no |
| `321Fight_2048.vex` | no |
| `321Go_Zone.vex` | no |
| `321Go_HD_Zone_Battle.vex` | no |
| `321Go_HD_Detonator.vex` | no |
| `321Go_HD.vex` | no |

**Not even the four `Zone` circuits (`zone_1`-`zone_4`) reach `321Go_Zone.vex`**
- every one of them keeps HD's ordinary `fx350`/`321Go_StartFinish` pair, the
same as every other ported circuit. **None of the ten native circuits authors
a slot 7 at all** - unlike every HD-ported one, which keeps HD's exact
substitution-site pair unchanged. So 2048's own circuits have no
manifest-level equivalent of HD's slot-7 substitution to feed, and whether the
six unreached files load through some other, engine-side selection - the same
kind of site
[`ps3-hdfury-eu/billboards.md`](../ghidra/functions/ps3-hdfury-eu/billboards.md)
found for HD - is **unattempted for 2048**: no Ghidra time was spent on this
pass, per the thread's own priority order, so this is a manifest-level
negative only, not a runtime one - but it is now an exhaustive one, checked
against every circuit the package ships rather than only the base fourteen.

### The mechanism: four separate sliding nodes, not a UV-cell walk - a third encoding

**Confidence 90**, read directly off `321Go_2048.vex`'s node tree and its
`Anim Transform` decode - independent of the `.rcsmodel` correlation problem
below, which this finding does not need.

`321Go_2048.vex` authors `Three`, `Two`, `One` and `GO` as **four separate
`Anim Transform` nodes**, each carrying its own single `Mesh` child and its
own keyframe schedule - not Pulse's one node with four per-vertex UV cells,
not HD's one node with five. Sampling each node's translation:

| node | starts | slides on-screen at | slides off-screen at |
| --- | --- | --- | --- |
| `Three` | on screen (`x ≈ -0.1`) | - | frame 62 (1.033 s), to `x ≈ -33.6` |
| `Two` | off screen (`x ≈ -38.9`) | frame 79 (1.317 s), to `x ≈ 0.1` | frame 122 (2.033 s), to `x ≈ -27.3` |
| `One` | off screen (`x ≈ -38.9`) | frame 139 (2.317 s), to `x ≈ -0.4` | frame 182 (3.033 s), to `x ≈ -27.3` |
| `GO` | off screen (`x ≈ -43.2`) | frame 200 (3.333 s), to `x ≈ 5.8` | frame 360/361 (6.000/6.017 s), to `x ≈ -34.2` |

So the state a viewer sees is **which node is parked at `x ≈ 0` this
instant**, not which UV cell a shared offset has reached. `Three` is the one
exception to the "starts off screen" shape because it is first - its own
track only ever moves it *away*. Three `Stripe_0N` decorative nodes and a
static (non-animated, class `Transform`, not `Anim Transform`)
`start_light_background2`/`start_light_background3` pair round out the panel;
the background halves never move at all on this title, unlike Pulse's own
`start_light_background` node.

**Position selects the state; scale is polish within it, not a second
selector.** Every digit also carries a `scale` channel, sampled alongside
translation: each one opens at roughly its rest
scale (`Three`, `GO` at exactly `1.0`; `Two`, `One` already at `0.988`, having
inherited whatever `Two`/`One` last held), eases down to `0.5` partway through
its own *visible* window (`Three`: `1.0 -> 0.5` between frames 0 and 40, while
still parked on screen; `GO`: the same shape between frames 200 and 220), and
holds at `0.5` afterwards, on or off screen, until the file's own end. So the
on/off state is entirely the translation channel's doing - a digit at `x ≈ 0`
and one shrunk to half size are both "shown," just at different points in its
own settle - and scale is an entrance flourish (pop large, settle to half
size) layered on top, not a fifth encoding needing its own row in the
cross-title table.

**The digit shape is geometry, not a texture lookup - checked, not assumed.**
Positionally matching each node to its `.rcsmodel` submesh by node-declaration
order (see the next section's own caveat on why this is positional rather
than addressed) finds the `Three`/`Two`/`One`/`GO` submeshes each carry **as
many distinct UV cells as they have vertices** - a fully unique unwrap, the
shape a hand-modelled glyph outline takes, not a shared-atlas sample. `GO`'s
own submesh (88 triangles) is visibly wider (`x` span ±17.4) than any single
digit's (`Three` ±6.8, `Two` ±6.7, `One` ±2.9), the same "GO spans the whole
board" shape Pulse's and HD's own wide cell take. The same positional mapping
puts `polySurface7Shape` (the chequered-flag mesh, see below) at submesh 0,
bound to material 0 - `2048_checkered.gxt` - whose own UVs run outside
`[0, 1]` (e.g. `(1.500, -0.501)`), exactly the tiling an artist authors for a
texture meant to scroll rather than sample once; a third, independent
agreement with the node-name match below, on the same capped 75 confidence
this whole positional mapping carries.

### Why node-to-submesh correlation is positional here, not addressed

**Superseded (2026-12-16):** the meshes join their `.vex` nodes by shape name ("2048's original countdown", below). The
text here records the first reading.

**This container has no hash, no name, nothing to address a chunk by at
all** - `oag_rcs::rcsmodel::psp2`'s own module doc states this plainly:
every HD chunk is found through a `Mesh` node's `+0x30` hash, and 2048's
format simply has no equivalent field. So unlike
`start_gantry_hd_ground_truth.rs`, which resolves `pasted__Go_HD_start_light_321go`
to its exact `.rcsmodel` chunk by that hash, nothing here can prove which
submesh is `ThreeShape` versus guess from the order both the `.vex`'s 40
`Mesh` nodes and the `.rcsmodel`'s 40 submeshes are declared in. The count
matching exactly (40 and 40) and the shapes lining up (triangle counts, `x`
spans, the "GO is widest" property) is corroborating, not proof - carried at
a capped confidence (75) separate from the 90 above, which needs none of it.

### `321Fight_2048.vex`: the same asset, `GO` replaced by `FIGHT`

**Confidence 80.** `321Fight_2048.vex` is otherwise node-for-node identical to
`321Go_2048.vex` - same `Three`/`Two`/`One`, same `Stripe_*`, same
`Main_Logo` sponsor-reveal subtree - except the `GO` node is replaced by a
`FIGHT` node (its own `Anim Transform`, key times `[199..220, 360, 361]`,
the same 6.000 s loop-close pair `GO` carries) and the tail overlay node is
renamed `Hex_Overlay_Hex_Overlay` rather than `start_light_background3`.
**Unreached by any of the twenty-six circuits' own manifests, across all
three archives** (previous section), so this is a real, measured asset with
no confirmed trigger - the same "authored but unwired" state `HANDOVER.md`
already tracks for several particle effects, now joined by a countdown
variant. `321Go_2048_Combat.vex` is a smaller variant again: identical to the
base file except its own tail overlay swaps to `Hex_Overlay` while keeping
`GO` - also unreached by any manifest measured here.

### The master timeline is three beats, not one - 6.000 / 9.333 / 12.333 s, and it holds on HD's own disc too

**Confidence 88, the strongest single finding of the whole four-title
sequence.** The first pass at this section read Pulse's, HD's and 2048's
6.000 s teleports as one isolated coincidence. They are not isolated: Pulse's
own file (already on this page, above) authors a `start_light_background`/
`Board`/`Text`/`Arrow` teleport at 6.000 s, a `Board`/`Honey_Board`/
`Final_Lap` entrance at 9.333 s and a `Final_Lap`-out/`polySurface7`-in swap
at 12.333 s - **three beats, on one authored clock**, not three separate
findings. Checking 2048's own inherited copy of `321go_startfinish.vex`
found the same three beats on its `pasted__Go_HD_start_light_321go` (6.000 s),
`pasted__Final_Lap` (9.333 s entrance) and `polySurface7` (12.333 s) nodes -
and rather than trust a title's *re-export* of another title's file,
a one-off read was pointed straight at
`hdfury-ps3-eu-dec.iso:PS3_GAME/USRDIR/DATA02.PSARC`'s own
`321go_startfinish.vex` to check HD's own disc directly. It carries the
identical keys: `pasted__Final_Lap`'s translation times are exactly
`[560, 561, 740, 741]` - entering at 9.333/9.350 s and exiting at
12.333/12.350 s - and `polySurface7`'s are exactly `[740, 741]`, both now
pinned by `crates/hd/tests/start_gantry_hd_ground_truth.rs`'s own sixth test,
added this pass specifically to check HD's disc rather than lean on 2048's
copy of it.

`321Go_2048.vex`'s own **native** gantry - not the inherited file - carries
the same three beats again, independently authored a third time in a
completely different node graph:

- **6.000 s**: `GO`'s own key times (`[198, 199, 200, 360, 361]`) land a
  teleport exactly on frame 360/361, the same frame numbers Pulse's and HD's
  own files use (HD's is one frame earlier, at 359/360). The delta is real
  but large (`x` moves from `5.777` to `-34.159`, about 40 units) and on a
  different axis than Pulse's and HD's own `y` moves (~10 units) - the
  *instant* matches exactly across all three; the axis and the magnitude do
  not, and are reported as measured rather than smoothed into agreement.
  Three `Stripe_0N` nodes teleport at the same 360/361 pair alongside `GO`,
  the same "more than one node moves together" shape Pulse's own
  `Board`/`Text`/`Arrow` group takes at its own 360/361.
- **~9.333 s**: `321Go_2048.vex` spells `FINAL` and `LAP` **letter by
  letter** - `Final_F`/`Final_I`/`Final_N`/`Final_A`/`Final_L`,
  `Lap_L`/`Lap_A`/`Lap_p` - each its own node, going a step further than
  Pulse's and HD's shared single `Final_Lap` node. Every one of those eight
  nodes' own first translation key lands at frame 558-566 (9.300-9.433 s) -
  the same instant, to within one frame in sixty, Pulse's and HD's own
  `Final_Lap` node enters at (frame 560/561, 9.333/9.350 s exactly).
- **12.333 s**: `321Go_2048.vex` carries a node named **`polySurface7`** -
  the identical name Pulse's and HD's own chequered-flag nodes carry - whose
  own translation keys are exactly `[740, 741]`, the exact frame pair both
  other titles use for the same chequered-flag entrance.

One shared node name and one exact frame-pair match would be a coincidence
worth a sentence; a **three-beat clock**, independently authored on three
platforms in at least three genuinely different geometry encodings, with one
node name surviving byte-for-byte across all three, is the sequence's actual
headline result.

### Placement: untried, on the same terms as the other three

Nothing in this pass looked at slot 8's transform for 2048 - the same
question every earlier title's own pass left open, now simply not attempted
here rather than measured absent. A reader who solves it once solves it for
all four titles at once, per the standing note at the top of this page.

## What four titles now say, and what a fifth should expect

**Nothing generalised the way the Pulse-only version of this page guessed,
and the things that did generalise were not predicted going in.** Four titles
in, all four gantries a disc actually ships have been read with no Ghidra and
no emulator - only Pure's own absence needed neither. This is the actual
state:

| | Pulse | Pure | HD/Fury | 2048 |
| --- | --- | --- | --- | --- |
| Slot 8 exists | yes, on 11/12 circuits | **no**, on any of 16 | yes, on all 16 | yes, on all 26 |
| Files behind it | one, `321Go_StartFinish.vex` | none | four, plus `fx350` | eight, plus `fx350`; a manifest reaches two, plus `fx350` |
| Geometry lives in | the `.vex` itself | n/a | a sibling `.rcsmodel` | a sibling `.rcsmodel` |
| State encoding | 4 UV cells + an **animated** material track | n/a (nearest asset uses a different technique) | 5 UV cells + a **static** material parameter | **4 separate sliding nodes**, no UV walk at all |
| Palette/geometry shape | 16x32 staircase texture, `u` fixed per digit | n/a | 64x128 (4x) diagonal staircase texture, DXT4/5 | each digit its own fully-unwrapped mesh, no shared atlas |
| Unused marker columns | yes (2, in the palette) | n/a | yes (2, wider, same idea) | n/a - no shared palette to carry one |
| Master timeline (6.000/9.333/12.333 s beats) | authored reference: the panel teleports, FINAL LAP enters, chequered flag enters | n/a | **confirmed on HD's own disc**, all three beats, `polySurface7`/`pasted__Final_Lap` named identically to Pulse's | **confirmed on 2048's own native file**, all three beats, on a different axis/magnitude for the first one |
| Per-mode chooser | none - one file | n/a - no slot to choose into | a substitution site exists, at slot 7, untraced to a result | none authored on slot 8 itself; six of eight glyph files unreached by any of 26 manifests |
| Placed at the start line | no | n/a | no | untried |

**What holds across every title that has a slot 8 at all** - Pulse, HD and
2048: the model name family (`321Go_StartFinish`/`321go_startfinish`/
`321Go_2048`), node names surviving verbatim or near-verbatim across three
completely different pipelines (`polySurface7` is byte-for-byte the same
string on Pulse's PSP export, HD's own PS3 disc and 2048's Vita one, checked
directly on all three rather than assumed from one re-export of another;
`Final_Lap`/`pasted__Final_Lap` becomes 2048's own `Final_*`/`Lap_*` letter
set, the same word broken down further rather than renamed), the "one asset
carries the whole race's states, including the chequered board and FINAL LAP"
design, and - the strongest result across the whole sequence - **a shared
three-beat master timeline**, not a single shared instant: something moves at
6.000 s, `FINAL`/`LAP` enters at 9.333 s and the chequered flag enters at
12.333 s, on all three titles that ship a gantry, independently authored in
three genuinely different geometry encodings. Three platforms, three
geometry formats, three completely different state-selection mechanisms, and
the same authored clock underneath all of them.

**What is per-title, not shared, is everything about *how* a state is
selected and drawn** - and this is where 2048 breaks the pattern the first
three titles' own comparison predicted, rather than extending it. Pulse walks
one shared texture offset across per-vertex UV cells; HD's file format has no
room for a texture-offset track at all, so its own five cells sit against a
static material parameter with the runtime-write question left open; **2048
does neither** - it authors four entirely separate mesh nodes, each a
hand-modelled glyph, each toggled visible by sliding its own `Anim Transform`
node on and off screen, with a `scale` channel layered on top as an entrance
flourish rather than a second selector. A shared texture atlas, an offset
track and a static parameter were the only three shapes considered across
three titles; 2048 is a fourth shape a reader should not have assumed was
exhaustive. **Also per-title**: how many files answer slot 8 (one, zero,
four-plus-`fx350`, eight-plus-`fx350`); whether a manifest reaches every file
it ships (2048 is the first title where it does not - six of eight
`321Go_*`/`321Fight_*` glyph files sit on the disc unreached by any of
twenty-six circuits' own manifests across all three archives,
`321Fight_2048.vex`'s swapped-in `FIGHT` node and the empty `321Go_HD.vex`
stub both included); and whether the state-selecting mechanism is an
**authored, played-back track** (Pulse, confidence 55 on the "played" half),
has to be **written by the engine because the format has no room for a track
at all** (HD, confidence 40), or needs **no offset write at all because each
state is its own node** (2048, confidence 90 on the mechanism itself, since a
node's own translation track is on-disk and self-contained - nothing here
needed to observe an engine write to explain how 2048's countdown advances,
which is a real, structural difference from HD's open question rather than a
higher-confidence answer to the same one).

**Placement is the one constant nobody has broken, and the one question no
pass has answered.** Four titles, at least three distinct geometry formats,
and not one of them has been found to read a position, rotation or scale for
the gantry anywhere between a manifest attribute and a constructor - Pulse and
HD by two independent routes reaching the same "nothing here places it"
result, 2048 simply untried. A fifth title, or a return pass on any of these
four, should expect the same absence and treat *recovering* it - not
re-confirming its absence again - as the actual remaining prize this whole
sequence has been circling.

**What a reader picking this up next should carry forward is the shape of
the check, not any row of the table above.** Read the manifest schema first
(does a slot 8 exist, and does anything else reach it, the way 2048's own
slot 7 turned out to be empty where HD's is not); confirm every candidate
file through a real archive listing before reading any of them, the way this
pass closed the previous one's "six or seven, string-search only" gap; then
look for the state-selection mechanism with no assumption about its shape at
all - a shared atlas, an offset track, a static parameter and a set of
separate sliding nodes are the four this sequence has found, and a fifth
title is not obliged to pick from that list.

## Where the placement actually comes from: HD/Fury answers it for Pulse

2026-09-06. Six passes on Pulse had failed to find what writes slot 8's world
transform, and the last one concluded that nothing static-only remained untried
and that a live PPSSPP breakpoint during a track load was required. **That
conclusion rested on a wrong premise: that the billboard system places the
gantry at all.** Reading the same subsystem on a *different title* - where
Ghidra's call xrefs actually work - shows it does not, on either title.

### What HD does, and why it settles the shape of the question

Full account in
[`ghidra/functions/ps3-hdfury-eu/billboards.md`](../ghidra/functions/ps3-hdfury-eu/billboards.md).
The short form:

- The billboard object's transform is written **once, to a literal 4x4
  identity**, confirmed from raw disassembly with every `vsldoi` shift worked
  through (confidence 88). Nothing in the subsystem ever writes anything else
  into it.
- The loader (`0x003a4da0`) touches the *track* in exactly one place: it builds
  the string `"billboard" + num` from the manifest's own `Num` and rebinds the
  matching material's texture (confidence 84).
- The disc corroborates the convention independently: `billboard7.gtf` and
  `billboard8.gtf` are present in **all 17** HD environments' own texture sets,
  bound through `billboarddiffuse.rcsmaterial` (confidence 90).

So on HD the artist models the billboard's mounting surface into the track, at
the right place, per circuit, and the engine swaps its texture. **The placement
lives in the track model, not in billboard-system state.**

### Pulse authors the identical convention

`oag-view --nodes` against `pulse-psp-usa.chd`'s `Data.wad` finds the same
placeholder family inside Pulse's own track scenes, under
`Data\Environments\GenericTrackTextures\`:

| circuit | `billboard8.tga` | `321backplate.tga` |
| --- | --- | --- |
| `01_Track` | yes | yes |
| `02_Track` | yes | yes |
| `03_Track` | yes | yes |
| `05_Track` | yes (with `billboard1`-`billboard7` too) | yes |
| `16_Track` | yes | yes |

**This overturns a standing rejection.**
[`docs/formats/README.md`](../formats/README.md)'s "Track startup" row currently
dismisses this route: "a tempting shortcut - bind a slot to the like-numbered
`billboardN.tga` placeholder quad already baked into the track mesh - fails its
own disc: `16_Track` authors all eight slots but only five numbers have a
matching placeholder texture." **That argument does not hold, and HD's
executable is the counter-example.** `amphiseum` authors eight slots and ships
only `billboard3/7/8.gtf`, and `0x003a4da0` performs the name lookup anyway - a
slot with no matching placeholder simply binds nothing. The count mismatch
refutes "every slot binds"; it does not refute "binding is by name." That row's
stronger claim is untouched and is the load-bearing one: slot 8 is
`321Go_StartFinish.vex` on every circuit of both titles that authors a slot 8.
*(Flagged rather than edited - `docs/formats/` was outside this pass's lane.)*

### The placement, recovered: `16_Track`'s mesh node 74

`oag-view --draws` does run headlessly - the earlier "it needs a GPU" reading was
wrong, it is simply slow on a 603-mesh track and two runs were killed by their
own timeout. Given long enough it resolves the whole chain, and the answer is one
node:

```
$ oag-view "data/images/pulse-psp-usa.chd:PSP_GAME/USRDIR/Data.wad" \
      --mesh 'Data\Environments\16_Track\track.vex' --draws
  ...
  opaque node   74   290 tri  tex 41: factory_floor_01_rp.tga 64x64  centre 34,-42,-185
  opaque node   74   176 tri  tex 41: factory_floor_01_rp.tga 64x64  centre 34,-42,-185
  opaque node   74    36 tri  tex 40: billboard8.tga         8x8     centre 34,-36,-185
  blend  node   74    57 tri  tex 42: 321backplate.tga      64x64    centre 35,-36,-185
```

**One mesh node carries all three materials**: a factory floor, a 36-triangle
`billboard8.tga` quad and a 57-triangle alpha-blended `321backplate.tga` panel,
the last two at the same centre. So both textures are *bound by real draws*, not
unused entries in the file's texture palette - which is what the previous
revision of this section could not yet say.

**`billboard8.tga` is 8x8.** Every other texture on this node is 64x64. An 8x8
texture is a stub, which is exactly what a surface whose texture is replaced at
runtime looks like - the same role HD's `billboard8.gtf` plays there.

### The coordinates, and why they are usable as they stand

Node 74's parent is node 34, a `Transform` with a **zero-byte payload** - a pure
grouping node with no matrix - whose own parent is the `World`. No `Anim
Transform` is anywhere in the chain, so [`mesh`](../../crates/mesh/src/mesh.rs)'s
"anchored, not absolute" caveat does not apply here and the composed centres are
in the track's own space. That the numbers are track-space and not node-local is
confirmed by their range across the file: **x `-1273..952`, z `-1817..683`** over
2,079 draws.

Against that, three positions that agree with each other:

| what | position |
| --- | --- |
| **slot 8's mount surface** (node 74, `billboard8` + `321backplate`) | `(34, -36, -185)` |
| the `Start Position` node (`0x3bc`, the file's only one) | `(-131.8, -50.9, -173.6)` |
| all 55 `startline_*`-textured draws | two clusters, x ~ `-147` and x ~ `22..24`, z `-160..-211` |

The mount sits at the `+x` end of the same start-line structure the grid sits
inside, **about 15 units above the road plane** (`y = -36` against the
surrounding road's `y ~ -51`) - over the track, not on it. That is where a gantry
stands.

**Confidence 85** that this is the gantry's placement on `16_Track`. It is read
straight off the disc by this project's own parser, so it is not capped by the
static-Ghidra ceiling; it is held below 90 because `centre` is a per-draw
centroid rather than the node's transform origin, and because nothing has yet
drawn `321Go_StartFinish.vex` at this position to confirm it looks right.

### The same signature on a second circuit

Repeated on `05_Track`, which authors all eight slots rather than `16_Track`'s
subset, and the shape is identical - **one node, both textures, an 8x8
`billboard8` stub**:

```
  opaque node   19    57 tri  tex 22: billboard8.tga    8x8    centre -37,-2,-219
  blend  node   19    36 tri  tex 21: 321backplate.tga 64x64   centre -38,-2,-219
```

Against `05_Track`'s own reference points:

| what | `16_Track` | `05_Track` |
| --- | --- | --- |
| slot 8's mount | `(34, -36, -185)` | `(-37, -2, -219)` |
| `Start Position` | `(-131.8, -50.9, -173.6)` | `(21.3, -16.4, -66.3)` |
| `startline_*` draws, z | `-160 .. -211` | `-217 .. -218` |
| mount height above the road plane | ~15 | ~10 |
| distance from the grid to the mount | ~166 | ~164 |

Four independent agreements across two circuits: the two textures always share
one node, `billboard8` is always the 8x8 stub, the mount always sits ~10-15
units above the road, and it always stands ~165 units from the grid. **That last
number repeating to within 2 units on two unrelated circuits is the strongest
single signal here** - it is what a fixed authoring convention looks like, and it
is not something a coincidence of unrelated geometry would produce.

### The basis, the scale and the whole disc: `gantry_mount_ground_truth`

The two circuits above were done by hand with `--draws`. The sweep in
[`crates/render/tests/gantry_mount_ground_truth.rs`](../../crates/render/tests/gantry_mount_ground_truth.rs)
does every circuit on the PSP disc through `oag_mesh::gantry`, which fits the
mount's **plane** - principal axes of its own vertices, so the
smallest-variance axis is the surface normal and the other two span the panel -
rather than only its centroid. **Twelve circuits author a mount**, not the two
this was found on - and that is the count off the base disc alone, over
`track.vex` only:

| | measured |
| --- | --- |
| circuits with a mount | **12** (`01`-`07`, `09`, `10`, `13`, `14`, `16`) |
| panel size | 45.13-45.50 wide x 8.61-12.96 tall, except `13_Track` at **36.30 x 8.61** |
| panel thickness | 0.000-0.100 - flat, so the normal means something |
| angle between the panel's normal and the `Start Position`'s own forward | **0.0-3.0 degrees**, on all twelve |
| the mount's direction from the grid, dotted with that forward | **+0.99 to +1.00** - dead ahead, on all twelve |
| distance from the `Start Position` | 163.5-173.9 |

Two of those close the questions this section used to leave open.

**The basis.** The panel's normal lands within three degrees of the start
line's own authored forward on every circuit, and the panel is flat to a
tenth of a unit. That is not something a centroid could have said and it is not
something unrelated geometry does twelve times: the mounting surface faces
straight back down the track at the grid. The eigenvector's *sign* is
still ambiguous - a principal axis is a line - so `Mount::matrix` takes the
race direction from the caller and points the board at the grid, which the
`+0.99` column is what justifies.

**Which surface.** `321backplate.tga`, and the argument that settles it is not
the texture list - it is `14_Track`. On eleven circuits the `billboard8` stub
sits 0.48-1.63 units from the backplate on the same plane, so the choice would
be noise; on `14_Track` the two are **354 units and 54 degrees apart**. So they
are not interchangeable, the stub is not a safe fallback, and
`oag_mesh::gantry::mount` prefers the backplate - which the sweep asserts,
per circuit, rather than leaving to a comment.

**And the scale is 1.0, measured.** The gantry's own countdown board
(`start_light_321goShape`) is 34.02 units across against a 36.30-45.50 panel,
so it fits its mount at 1:1 on every circuit including the narrow one. The
model's *widest* piece is the 43.25-unit chequered board, which would overhang
`13_Track` - but that is one of the pieces clipped away below, so it never
reaches the screen.

### What it took to actually draw it

Three things the coordinates alone did not say, found by rendering:

1. **The gantry cannot stand exactly on the panel.** Its board is then coplanar
   with the track's own and loses a `Less` depth test at every distance - the
   whole gantry invisible, with the 8x8 placeholder showing through where it
   should be. `oag_raceplay::gantry::CLEARANCE` stands it one unit in front.
   That value is **chosen, not measured, and carries no confidence score**; what
   is measured is only its order of magnitude, from the 0.48-1.63 units the
   artists themselves put between the two co-located surfaces.
2. **The parked states have to be clipped, or the race opens with `FINAL LAP`.**
   One asset carries every state as windows on one timeline (above), and a state
   that is not its turn is *parked to the side* - 33 units left for `FINAL LAP`,
   43 right for the chequered board - not hidden. The original parks them behind
   the track's own structure; this project draws the model in open air, so
   without a cull the first frame of lap one shows a full-size, legible
   `FINAL LAP`. `oag_mesh::gantry::clip_to_panel` drops the draws whose own
   extent sits outside the **mount's authored width**, which is 6 or 7 of the
   model's 15 on every circuit - the two states whose trigger is unrecovered,
   and nothing else.
3. **The gantry's clock starts at tick 92 on Pulse (other titles: [Pulse's rule on their own edge](#every-other-title-pulses-rule-on-its-own-go-edge)) and is held at frame 559** - the last
   frame before `Final_Lap`'s own first key. The 92 is measured, not chosen: it
   puts the asset's `GO` step on the thrust release, as the original does - see
   [the timing section](#timing-against-the-measured-countdown).

Rendered on `16_Track`, `05_Track`, `13_Track`, `14_Track` and
`16_Track`'s reversed variant at 1.00 s, 1.83 s, 2.60 s, 4.00 s and 5.90 s, the
board plays the sequence this page predicts from the texel grid: `3`, then `2`,
then `1` white with `3` and `2` gone dark red, then a green `GO`. **The `2.60 s`
frame is the one that was predicted before it was drawn**, and it is the one
that matches.

### The count through the loader is larger than the count off the base disc

The twelve above is what the sweep measures, and the sweep opens the base disc
alone and reads `track.vex` alone. The game's own loader mounts the downloadable
packs too and races the reversed variants, and driving `oag-game --race
--track ...` over every circuit and both variants places a gantry on **32 track
files - sixteen circuits, forward and reversed - with no circuit reporting an
absence.** The four circuits the sweep does not see (`08`, `11`, `12`, `15`) are
the ones that arrive with a pack.

That is the number that describes what a player gets. The twelve is the number
that describes what one disc image proves without any pack mounted, which is why
both are here.

### What is still open

- **What starts the timeline at tick 92 in the original.** The fit places frame 0
  there to about 3 ticks; nothing has read the code that does it. See [the timing
  section](#timing-against-the-measured-countdown).
- **The `FINAL LAP` and chequered states are not shown at all**, because their
  triggers are unrecovered. Recovering them turns the clip above from a
  necessity into a per-state cull.
- **Pulse's own binding path.** `search_strings billboard` on
  `/pulse/BOOT-psp-pulse-usa.BIN` returns only `Billboard` (the XML element),
  `PI_BILLBOARD` and `PI_Billboard` - **no lowercase `billboard` base string for
  a `billboard%d` build**, so Pulse does not obviously use HD's exact name
  concatenation. The geometry is now located either way; how the engine finds it
  is not.
- **The Zone negative control did not run.** `Data\Environments\26_Track\track.vex`
  does not exist in `Data.wad` under that name, so the check that a
  manifest-less circuit also lacks this surface is **untested**, not passed.

**No live emulator work was needed for any of this.** That is the substantive
change this pass makes to the blocker: the six-pass conclusion that unblocking
required a PPSSPP breakpoint on `func_0x00140bd4` during a track load rested on
the premise that the billboard system places the gantry, and it does not.

## Implemented on HD: the same mechanism, on a mount that is not flat

> **Superseded for drawing, 2026-10-08:** HD no longer draws the placed model; slot 8 is a card
> (see ["the gantry is a card"](#wipeout-hd-the-gantry-is-a-card-and-the-mode-picks-the-file-2026-10-08-hd-gantry)).
> The measurement of the mount below still feeds the panel cull and Pulse's route.

2026-09-13. The Pulse mechanism above generalises to HD with one extension and
one genuine title difference, both measured rather than assumed. No Ghidra and
no emulator - everything below is `oag_render`/`oag_game` reading the real
disc through this project's own parser, the same standard the sections above
hold themselves to.

### The mount: matching HD's own label shape, confidence 90

`oag_mesh::gantry::mount`'s texture match used to compare a draw's whole
texture label against `321backplate.tga`/`billboard8.tga`. That is exactly
right for Pulse, where [`mesh.rs`](../../crates/mesh/src/mesh.rs) reduces an
embedded `Texture` node to its bare file name before it ever reaches
[`Model::textures`](../../crates/mesh/src/mesh.rs) - but an HD (or Wipeout
2048) `.rcsmodel` material names its `.gtf` by the **full archive path** the
sampler table carries (`crates/mesh/src/mesh/rcs/skin.rs`'s `path`
argument, passed to `ModelTexture::from_gtf` unchanged):
`data/environments/talons_junction/textures/dds/billboard8.gtf`, not
`billboard8.gtf`. Matching the whole label never found an HD surface by name
at all. `mount` now matches on the label's own file name
(`oag_assets::texture_name::stem`: the stem, so `.tga`, `.gtf`, `.gxt` and `.gnf` are one comparison) and tries
[`SLOT8_STEM`](../../crates/mesh/src/gantry.rs) (`billboard8`),
after Pulse's backplate - HD ships no backplate-shaped second surface next to its
own stub, so there is only one name to try there.
`oag_mesh::gantry::strip_slot_placeholders` gained the same eight `.gtf`
spellings, so HD's own `billboard1-8` stubs are finally suppressed the way
Pulse's were.

**Measured on four circuits** (Talon's Junction, Amphiseum, `01_Vineta_K`,
`Tech_De_Ra`), each through exactly one draw bound to `billboard8.gtf`, no
unioning of unrelated surfaces:

| circuit | centre | width | height | thickness | vertices |
| --- | --- | --- | --- | --- | --- |
| Talon's Junction | `(75.2, -34.6, -185.8)` | 46.3 | 9.8 | **3.00** | 228 |
| Amphiseum | `(-516.5, 18.2, 45.7)` | 46.3 | 9.9 | **2.97** | 228 |
| `Tech_De_Ra` | `(-120.3, 3.7, 70.3)` | 46.6 | 9.8 | **2.99** | 228 |
| `01_Vineta_K` | `(-24.1, 52.2, -106.3)` | 44.7 | 10.8 | **2.02** | 276 |
| `12_Sol_2` | `(275.9, 9.1, 411.4)` | 42.4 | 10.3 | **1.91** | 276 |

**The load-bearing number is thickness, and it is not the Pulse story.**
Pulse's own `billboard8.tga`-bound stub measures 0.000-0.100 across all
twelve circuits that author one - flat, which is what makes reading a
"panel" off it meaningful. HD's own `billboard8.gtf`-bound chunk measures
**1.9-3.0** on every circuit checked: it is not a thin placeholder quad, it
is part of a real 3D structure - on Talon's Junction, visibly the same
boost-gate frame arching over the track that every capture in this section
shows. `oag_mesh::gantry::mount`'s principal-axis fit still returns a
usable plane (width and height both land in the same order Pulse's own
panels do, and thickness stays well under height on every circuit, so it is
not fitting a blob), but the *centroid* it returns sits inside that
structure's own volume rather than on a single flat backing surface the way
Pulse's does. `crates/raceplay/tests/start_gantry_hd_mount_ground_truth.rs`
pins Talon's Junction's own numbers, thickness included, specifically so a
future change that makes this read back near zero is treated as a
regression to check by hand, not a fix.

### Loading the model: the sibling `.rcsmodel`, confidence 90

`race::gantry::load` bailed on every HD gantry with "a PS3 .vex carries no
render geometry" - correct, and the reason is the same one
["The geometry moved out of the `.vex`"](#the-geometry-moved-out-of-the-vex-the-mechanism-has-to-be-looked-for-beside-it)
gives above: `321Go_StartFinish.vex`'s own `Mesh` payloads are a bounding box
and a hash, and the real vertices are in `321go_startfinish.rcsmodel` beside
it. `load` now detects an external PS3 `.vex`
(`oag_vex::vex::geometry_is_external`) and builds through
`oag_mesh::mesh::rcs::build` with that sibling - the same function a craft's
own livery loads through, not `build_scene`: the gantry has no world-baked
second pass of its own to justify `build_scene`'s extra skip, the identical
reasoning that function's own doc comment gives for every non-track caller.
Confirmed decoding cleanly: 19 of 19 mesh nodes, 1,530 triangles, radius
23.25 - exactly the count `docs/ghidra/functions/ps3-hdfury-eu/billboards.md`'s
rendering pass already recorded for this file.

### A second, independent bug the load exposed: stale bounds under a placement matrix

Getting the model to load found a bug in an entirely different place, latent
since the mechanism first landed on Pulse. `oag_mesh::pvs::visible`'s
frustum test reads a draw's own `bounds` and trusts them to already be in
world space - true for the track (baked at build time) and true for any draw
under an `Anim Transform`, which is skipped from the test outright
(`DrawCall::moving`) because its bounds are stale the moment the node
animates. Neither covers a standalone prop carrying its own **external**
placement matrix, the shape `race::gantry::Placed` is: its bounds describe it
centred near its own origin, before the mount's matrix ever moves it.

**Pulse never hit this.** Every one of `321Go_StartFinish.vex`'s nine `Mesh`
nodes sits under its own `Anim Transform` (["The asset"](#the-asset)'s node
tree above), so every Pulse gantry draw is already `moving` and the frustum
test never ran on one. HD's own `321go_startfinish.vex` mixes animated and
plain `Mesh` nodes - the digit board and the background panel both teleport
at 6.000 s and are `moving`, but several smaller pieces are not - so this is
the first gantry pass with a draw left for the bug to reach. Left unfixed,
every non-`moving` draw's local-space sphere is tested against a world-space
frustum and fails everywhere except the world's own origin, which reads
exactly like "the gantry never draws" and is easy to mistake for a placement
error. `race::gantry::place_bounds` now rewrites every draw's bounds into the
placed matrix's own space once, at load.

### The digit board's own teleport plays correctly, confirmed through this project's pipeline

`oag_mesh::mesh::Model::write_node_anims`/`CLOCK_LIMIT` already replay an
`Anim Transform` track off the race clock - nothing new was needed for the
mechanism itself, only for a HD model to reach it. Sampling the loaded
model's own digit-board node at `t = 5.9` and `t = 6.0` through
`Model::sample_anim_nodes` gives world Y `-0.719` and `9.286` - a **+10.004**
move, matching
["The 6.000-second loop close generalises"](#the-6000-second-loop-close-generalises---the-best-result-of-the-three-title-sequence)'s
own figure exactly, now reproduced through this project's own model builder
rather than only the raw `.vex` track that section and
`crates/hd/tests/start_gantry_hd_ground_truth.rs` already read directly.
`crates/raceplay/tests/start_gantry_hd_mount_ground_truth.rs`'s own third test
pins this.

### Placement is confirmed correct; what was actually in the wrong place is borrowed slot-7 art

2026-09-13. A player reported two defects together: "the HD gantry doesn't
show the numbers, and has a Wipeout symbol drawn in the middle of the track."
The first is the glyph-walk gap above; the second reads, before measuring
anything, like a placement bug in [`Mount::matrix`](../../crates/mesh/src/gantry.rs) -
and it is not one.

**The board itself is placed right.** `data/reference/hd-capture/talons-ships/00.png`
(the original, default chase camera, grid, `0.00.0`/`0 KM/H`) and this
project's own render at the matching pose and tick (`--ticks 5`, same
default chase framing) put the gate structure - the blue speed-pad loop, the
green pipes either side, the grey gate frame - at the same screen position
in both, pixel for pixel, and the countdown board's own backing panel sits
inside that gate at the same height and horizontal centre in both. No change
to `mount()` or `matrix()` was needed or made; changing either to chase this
report would have been a regression against a board that already lines up.

**What actually floats over the open road is seven mesh nodes carrying
slot 7's own art, pasted into slot 8's shared model.** `321go_startfinish.vex`
authors `polySurface151` through `polySurface157` bound to
`fx350_nomip.gtf` - the "FX-350 Official A-G Racing League" checkered
banner [`billboards.md`](../ghidra/functions/ps3-hdfury-eu/billboards.md#the-four-321go_vex-shapes-are-confirmed-as-genuinely-different-content-by-rendering-them)'s
own rendering pass already found, not slot 8's own `321_go_64.gtf`
staircase. Three of the seven, `polySurface155/156/157`, sit at local `z` ~=
33 - a full panel-width off the digit board's own display plane (`z` = 0,
the same plane [`clip_to_panel`](../../crates/mesh/src/gantry.rs)'s own
doc comment measures this node's normal against), not beside it in `x` the
way `Final_Lap`/chequered are, so the existing width-only clip never touched
them. Once [`Mount::matrix`](../../crates/mesh/src/gantry.rs) faces the
model at the grid, that trio lands roughly 33 units towards the camera, over
the open road: three overlapping ring/ellipse shapes (`oag-view --only
polySurface15 --screenshot`, autocontrasted to see past the standalone
viewer's own unresolved shading) that render as a stray logo - a
byte-for-byte match to "a Wipeout symbol drawn in the middle of the track."
None of the seven nodes appears anywhere in `talons-ships/00.png`, at the
gate or over the road, so the fix is not "move this trio" but "never draw
any of the seven": `oag_mesh::gantry::strip_fx350_art` drops every draw
bound to `fx350_nomip.gtf`, the same by-texture pattern
[`strip_slot_placeholders`](../../crates/mesh/src/gantry.rs) already uses
for the track's own billboard stubs, rather than a per-node coordinate that
happens to explain one report. **Confidence 90** - read straight off the
model's own node/texture bindings and confirmed by a matching-pose render,
not decompiled or inferred.

Rendered before and after, at `--ticks 5/120/180/240/300/400` on Talon's
Junction: the ring cluster is gone at every tick and the gate/board region is
pixel-identical to before the change (the fix only removes draws; it moves
nothing). `crates/raceplay/tests/start_gantry_hd_mount_ground_truth.rs`'s own
second test now also asserts the report names `fx350_nomip.gtf` as stripped.

### The glyph walk stays unwired on HD, on purpose

Pulse's countdown plays because its material's own authored `TEXOFFSET` track
is replayed - the mechanism this page opens with. HD's own equivalent
material carries no such track at all
(["What is not proven: whether anything ever changes it"](#what-is-not-proven-whether-anything-ever-changes-it---confidence-40-and-this-is-where-hds-answer-genuinely-differs-from-pulses)),
confidence 40, deliberately not raised by this pass: nothing here traced a
runtime write, and the render pipeline that would carry one
(`crates/mesh/src/mesh/rcs.rs`'s own material/shader-variant resolution) is
outside this lane's own boundary while `lane-hd-material-curve` is active.
Writing a synthetic UV offset here to make a digit appear would be inventing
the mechanism `CLAUDE.md`'s own "never invent what the assets already
author" rule exists to stop - HD's file has nowhere on disk for such a track
to live, so at rest the board plays exactly what it is authored to: nothing
readable, per that section's own texel-sampling result. This is left as an
honest absence, the same as slots 1-7's own unrecovered hoarding mounts.

**New evidence on the direction of the confidence-40 question, not a
resolution of it.** `data/reference/hd-capture/talons-ships/00.png` - a real
capture at the grid, HUD timer `0.00.0`, `0 KM/H` - shows a lit white `3` on
the gantry board. The static parameter alone cannot produce that: sampled at
rest, all four digit cells land at texel row ~55, below every staircase band
the section above measures. A capture showing a lit digit is independent
evidence, from neither of the two readings that section already weighs
against each other, that **something writes this parameter at runtime** -
strengthening the case for a runtime write without settling where it comes
from or raising the static confidence score itself, which is about the
*format* having no on-disk track, not about whether the engine compensates
for that at runtime.

**2026-09-13, a live capture through an actual countdown makes this a
progression, not a single frame - still not a resolution.** `scripts/rpcs3-drive.py
capture --shots 5 --interval 1 --keep-dumps`, RPCS3 on a virtual display
(`docs/reverse-engineering/rpcs3-capture.md`), Talon's Junction, five poses
roughly a second of real thrust apart from the grid. The gantry board across
the five: nothing, nothing, a faint red sliver at the panel's left edge, a
clear white-on-red `3`, then `3` and `2` visible together (the fourth and
fifth frames, cropped and read directly - `/tmp/oag-drive/glyphs/countdown-crop-{2,3,4}.png`
in this pass's own scratch output). A static rest cell cannot produce a
sequence; this is the board changing *while a race plays*, which is
stronger than the single lit frame above and is new evidence a runtime write
exists, not new evidence of what writes it.

**The write itself was not isolated.** `Billboard_LoadModelAndBind`
(`docs/ghidra/functions/ps3-hdfury-eu/billboards.md`) already names the
carrier a write would take: a per-instance `uvOffset`/`uvScale` pair,
initialised to identity `(0,0,0,0)`/`(1,1,1,1)` and bound as named fragment-program
constants patched **straight into the shader microcode** (the `fslot` patch
chain `scripts/ps3-microcode.py` documents), not a separate register - so a
per-frame write would show up as a change to the uploaded fragment-program
bytes in the RSX pushbuffer, not a constant-buffer upload. A raw byte diff
between consecutive captures' pushbuffer dumps was tried first and is too
noisy to read this way: one region (the RSX FIFO ring proper) changes by only
a handful of bytes between any two frames, but the two larger regions carry
every other draw's own per-frame data (camera, ship, scenery animation) and
change in hundreds to thousands of places a frame apart, with no reliable
way from raw bytes alone to tell "the gantry material's own patched constant"
from "an unrelated draw's constant that happens to live nearby in the ring."
A step-pattern scan (stable across the frames before the digit appears, then
a clean jump) found four candidates, all of which reverted on the very next
frame rather than continuing to step - consistent with ring-buffer command
placement drifting frame to frame rather than with one stable, patched value.
**Confidence 40 is unchanged**: this is new evidence a runtime write exists,
not a location for it. The nearest concrete next step already on the page is
[`billboards.md`](../ghidra/functions/ps3-hdfury-eu/billboards.md#the-slot-8-asymmetry-and-what-is-still-not-established)'s
own named lead - eleven of the fourteen `lwz 0x834(` sites that read
`table_base + 0x834`, the cached slot-8 texture-bind slot the loader stores
and nothing was found reading, are unexamined. That is a *candidate* carrier,
not a confirmed one: `table_base + 0x834` is the texture binding, not the
`uvOffset`/`uvScale` pair above, and nothing on this page or `billboards.md`
has traced either to the other. Either a semantic, packet-aware read of the
pushbuffer against the fragment program's own patch-slot table (the raw diff
above's own missing half), or opening those eleven call sites in Ghidra, is
the next step - not another raw byte diff, which this pass already showed
does not converge on its own.

### 2026-09-17: the runtime write is located, with a patched RPCS3 GDB watchpoint

**`lane/hd-gantry-glyph-walk`.** `just build-rpcs3-watchpoints`'s patched
RPCS3 (working `Z2` write watchpoints - `rpcs3-debugger.md`) attacked the
open question directly instead of another pushbuffer diff: read
`Billboard_LoadModelAndBind`'s own decompile for the *runtime* addresses of
slot 8's 19 per-submesh instance blocks (heap-allocated, not knowable
statically), armed a `Z2` on all 19 at once, then let an actual countdown
play. **Result: a real write fires**, at instance index 2's own `uvOffset.x`,
same PC (`0x005f9c9c`) on two independent boots with two different heap
layouts. The writer is `AnimCurve_EvaluateChannels` (`0x005f9bd0`), called
from the per-frame `Billboard_UpdateInstanceUvs` (`0x003e4f18`) off
`Billboard_UpdateAndRender` (`0x003a5f68`) - three newly named functions, full
write-up, evidence and addresses in
[`billboards.md`](../ghidra/functions/ps3-hdfury-eu/billboards.md#2026-09-17-the-runtime-write-is-located-live-with-a-patched-rpcs3-gdb-watchpoint).

**This closes the location and mechanism, not the authored data.** The
curve's own content (`target+0x20+0xc`) was not decoded, and the resource it
hangs off is the loaded `.rcsmodel`'s own in-memory object - very likely
authored in that file, in a section `oag-rcs` does not parse yet. Playing it
back needs that decode first, then a replay hook in
`crates/mesh/src/mesh/rcs.rs` (owned by `lane-hd-material-curve` while that
lane runs) - see `billboards.md`'s own closing paragraph for the exact two
steps. **The confidence-40 score for "HD's material carries no `TEXOFFSET`
track" is unchanged and still correct** - it is a finding about the
*material's own format*, and this pass's write comes from a different
resource-level mechanism entirely, not from that track.

**The `lwz 0x834(` lead this page pointed at is dead - do not re-run it.**
`billboards.md`'s own 2026-09-15 section (dated two days before this one, in
the same file) already re-examined all 14 matches after the lvlx reimport and
ruled out every one: 3 in `FUN_000654e0` (a `RaceManager` cursor, different
base entirely), 2 more decompiled and ruled unrelated, and the remaining 9
are `-0x834(r2)` - ordinary TOC-relative globals off the TOC pointer, a
different addressing shape than `table_base + 0x834` by construction, caught
by the search pattern's own substring match rather than being real
candidates. The "eleven unexamined" figure the previous version of this
bullet named was already stale when it was written; this is
`handover-threads-lag-docs` in miniature, inside a single doc file rather
than between a thread and the code.

### What is still open

- **RESOLVED, 2026-09-17 (`lane/hd-gantry-wire`): the countdown mechanism is
  material 2's own curve, alone - the same "one shared offset on one
  material" shape as Pulse's gantry, not a distributed four-curve one.**
  `lane/hd-edgeanim` decoded Edge Animation Tools' own byte layout
  ([`docs/formats/edge-animation.md`](../formats/edge-animation.md)) and,
  measuring one curve at a time, read each of the four as "a per-material
  wipe/reveal ramp... not four discrete glyph states" - true of any one curve
  in isolation. This lane wired the replay generically
  (`oag_mesh::mesh::rcs::curve_track`, every `.rcsmodel` material with a
  curve, the same per-model race clock every other animation already rides,
  no new time base), actually played it, and then checked *which* of the
  four curved materials' own geometry was actually on screen: only material
  2's - `Go_HD_start_light_backgroundShape` (the backdrop) and
  `pasted__Go_HD_start_light_321goShape` (the digit glyph mesh with its five
  UV cells) both bind it. Materials 1, 3 and 4's own geometry
  (`polySurface7Shape`, the chequered-flag state; `polySurface151Shape`
  through `polySurface157Shape`, slot 7's embedded `fx350` art; and
  `pasted__Final_Lap*Shape`, the `FINAL LAP` state) is removed from every
  frame by mechanisms this project already had before this lane -
  `oag_mesh::gantry::clip_to_panel` and `::strip_fx350_art` - so those
  three curves never reach the screen regardless of what they sample.

  Played for real: `oag-game --race --track
  /data/environments/talons_junction/track.vex --no-audio --screenshot`,
  `hdfury-ps3-eu-dec.iso`, ticks 0/90/180/240/360. The board is blank at
  tick 0; `3` and `2` are both legible by tick 90 (1.5 s); `3`/`2`/`1`
  together by tick 180 (3.0 s); `GO` alone, on a banner that has gone from
  red to green, by tick 240 (4.0 s); and the whole board is gone by tick 360
  (6.0 s) - the pre-existing `Anim Transform` teleport-out this page's own
  master-timeline section already documents, untouched by this lane. **A
  control render with every material's curve disabled** (`anim` forced to
  `0`) shows the backdrop and the digits vanish together at every tick, not
  just the digits - ruling out a curve-independent node swap as the source
  of the red-to-green change, and pointing at the shared texture
  (`321_go_64.gtf`) instead. **A plausible but unmeasured reading**: this
  page's own "authored, unused" red/green marker columns are what the
  backdrop samples as the same offset that reveals the digits crosses them -
  the timing and colours fit, but nothing has sampled the backdrop's own UV
  cell against the texture to confirm it, the way this page's own digit
  windows are confirmed. The frames from both renders were a lane's scratch
  output and are not kept.

  **The per-node `+0xe4` static UV override table this page used to name as
  a competing glyph-selection candidate is chased and ruled out, live and
  separately from the above**: a throwaway script (not kept; method in `billboards.md`) reads the pointer
  at `+0xe4` for all 19 of slot 8's own instances on Talon's Junction, at
  load, +3 s and +6 s into a real countdown, and it is `NULL` at every point
  checked, including the digit board's own submesh - see
  [`billboards.md`](../ghidra/functions/ps3-hdfury-eu/billboards.md)'s own
  2026-09-17 section for the full account, the precise pointer-indirection
  layout the table actually has, and why this also explains the previous
  pass's two unexplained rest-state values as ordinary static material
  parameters rather than this table's doing. This table plays no role in the
  countdown; the curves above do the whole job on their own.

  **What is not settled**: `3` and `2` reveal together rather than strictly
  one after the other, and the full sequence takes about 4 s of the asset's
  own clock rather than the ~6 s the measured thrust gate does - both read
  exactly as the disc authors them, not smoothed into a tidier story. Only
  one circuit and one boot were checked.
- **The backing pieces sit inside the mount's own thick structure.**
  `CLEARANCE` (1.0, unchanged, still Pulse's own measured order) clears the
  digit board's near-zero local depth but not `Honey_Board`'s HD analogue,
  authored several units further back in the model's own local space - a
  larger clearance was tried experimentally and rejected, both because it
  is fitted to an HD rendering question this lane cannot close (whether the
  board is ever lit at rest) and because it visually buried the boost-gate
  structure the reference frame shows the board sitting *inside*, not in
  front of. Left as Pulse's own measured value; a future pass with the
  material-curve lane's own shader-variant work landed may find this stops
  mattering once the board itself paints correctly.
- **Only four circuits are measured by hand**; the ground-truth test covers
  Talon's Junction alone, per `just check-test-budget`'s own ratchet. The
  other twelve HD circuits (and their reversed variants) are unswept.
- **Mode variants** (`321Go_Zone`, `321Go_HD_Zone_Battle`,
  `321go_hd_detonator`) are untouched by this pass, per the standing
  instruction to implement the plain race first - see
  ["Which model a mode selects"](#which-model-a-mode-selects-a-substitution-site-exists-at-slot-7---not-slot-8)
  above.

## Implemented on PS2: the identical asset, under an external skin

**Reported from play by the user, 2026-09-17**: "the gantry is not
implemented/rendered/animated" on PS2 Pulse, while PSP Pulse and HD/Fury have
it. Read on `pulse-ps2-eu.chd` (`SCES-54748`), against `pulse-psp-eu.chd` at
the same ticks with the same team, this session (2026-09-25).

### Authored identically: same name, same manifest slot, same mount

**Confidence 92.** `oag-wad cat` against `WADS2.WAD` finds
`Data\Environments\321_Go\321Go_StartFinish.vex` at the same path PSP uses -
74,944 bytes, against PSP's 54,032, a different file rather than a missing
one - and `TrackStartup.xml` for `16_Track` (Talon's Junction) authors the
identical `<Billboard num="8">` line naming it, byte-for-byte the same
manifest schema. `oag_mesh::gantry::mount` finds the identical
`321backplate.tga`/`billboard8.tga` surface `crate::race::gantry` already
measures for PSP - node 76 on this disc against PSP's node 74 (the node
numbering shifts because the PS2 track file's own node list differs
elsewhere; the surface itself is the same shape, measured the same way).
**Nothing about placement is PS2-specific**, so `oag_raceplay::gantry`
already stood the model on its mount correctly, before any fix in this
section - confirmed with `--dry-run`, which reported `start gantry ... on
node Some(76)` and no `no start gantry` line even on the unmodified tree.

### What was actually missing: the palette, not the placement

**Confidence 95, measured directly.** A `--race --ticks 170 --screenshot`
capture on the unmodified tree shows the gantry board present, correctly
placed, correctly clipped to its panel - and blank: a near-uniform pale cream
slab with, at most, a faint double-exposure ghost of the glyph geometry
underneath it, at every tick checked. That is the same picture a PS2
`.vex`'s empty texture block always produces when nothing resolves it - see
`docs/formats/ps2-texture.md` and the identical symptom already fixed once
for the hull (`livery::one`), the plume (`livery::plume`) and the shield
(`livery::shield_model`) - and `crate::race::gantry::build` was the one
loader in this family that had not taken the same branch: it built with
`mesh::build_with_textures(name, blob, None)` unconditionally, so
`321Go_StartFinish.vex`'s six `Texture` nodes always bound nothing.

The fix is the same directory-position rule applied a fourth time:
`crate::race::gantry::ps2_skin`, called when every texture slot the file
declares comes back `None` (the PS2 signature; a PSP or HD gantry has its
textures embedded or `.rcsmodel`-resolved and never enters the branch),
resolves `mesh::Ps2TextureSet::parse(&archives.read_preceding(candidate))`
and rebuilds with it. The load report now reads `6 of 6 texture(s) from the
preceding archive entry, into 6 slot(s)` - every one of the model's declared
textures, not a partial match.

### The countdown reads pixel-identical to PSP's, phase for phase

**Confidence 90.** `--race --track Data\Environments\16_Track\track.vex
--team Assegai --ticks N --no-audio --screenshot`, both discs, `N` in `{30,
66, 111, 156, 260}` (before `3` lights; on `3`; on `2`; on `1`; mid-`GO`).
Every pair is the same picture: the same glyph lit white against the same
dark-red neighbours at the same tick, the same green `GO` banner at tick 260.
Nothing was tuned to make this true - the fix only supplies the pixels the
file already authors; the timing was never in question, since the asset's
own `TEXOFFSET` track is read once by `oag_render::TexAnims` regardless of
where its texture came from. `ps2_start_gantry_ground_truth.rs` pins the
three digit phases (1.10 s / 1.85 s / 2.60 s) directly against the decoded
external palette, the same assertions
`start_gantry_ground_truth.rs::one_glyph_is_lit_at_each_phase_in_order` makes
against PSP's embedded one.

### A real content difference from PSP, found while writing the test

**Confidence 90, off `oag-view --nodes` on both discs directly.** PSP's
glyph node, `Jons321go:Jons321go:start_light_321goShape`, is one `Mesh`
carrying all four UV cells this page's own mechanism section documents. **The
PS2 disc splits that one node into two**: `start_light_321Shape` (three UV
cells, `3`/`2`/`1` only) and a separate `Anim Transform`/`Mesh` pair named
`Go`/`GoShape` (8,000 bytes) - ten `Mesh` nodes on this disc against PSP's
nine. Both still bind the same six-texture material set, and the `GO`
capture above shows the split node plays correctly: the renderer walks every
node's own authored `Anim Transform` and texture-transform track generically
(`oag_render`'s `TexAnims`/node-anim tables), so a second node carrying its
own track is not a special case - it is what the generic path was already
built for. `GoShape`'s own track is not separately pinned by the ground-truth
test, which is scoped to the three-digit node; the matched screenshot pair at
tick 260 is the evidence for the word itself.

**Also different: the palette's own resolution.** PSP's `321go_NOMIP.tga` is
16x32; the PS2 disc's copy (same path,
`Data\Environments\GenericTrackTextures\startlights\321go_NOMIP.tga`) is
32x32 - the same three-row staircase, re-authored at double the column width
(four texture columns per digit instead of two), not a scaled copy of the
same bitmap. Read with a one-off palette read rather than
asserted on faith. Neither the shader nor `oag_render::TexAnims` cares about a texture's
absolute size - sampling wraps against whatever `width`/`height` the decoded
texture reports - so this needed recording rather than fixing.

### What is still open

- **Only Talon's Junction is checked.** The mount, the manifest and the skin
  are all measured off one circuit; the placement mechanism is shared with
  PSP's own eleven-circuit path so a per-circuit regression is unlikely, but
  no PS2 circuit past `16_Track` has had its own screenshot taken.
- **`GoShape`'s own UV cell and track are not asserted**, only observed to
  render correctly in a capture - see above.
- **Modes other than the plain race are untouched**, per the standing
  instruction the HD section above already states for its own mode variants.

## The board's background is black on the original and transparent here

**Reported from play, 2026-09-07, on `pulse-psp-eu` - not
fixed, deliberately, and recorded so it is not rediscovered.**

> *"the gantry does have a black background, while ours is transparent"*

Visible in the side-by-side capture taken the same day
(a scratch image, not kept: ours left, original right): the original's countdown board is an opaque dark panel that the
digits sit on, so the arch reads as a screen. Ours lets the environment
through behind the glyphs, which is why the board picks up the red-brown of
the structure behind it and reads as a tint rather than a display.

**This is not the placeholder bug and must not be confused with it.** The
8x8 `billboard1..8.tga` stubs were being drawn as a white blur and are now
suppressed (`oag_mesh::gantry::strip_slot_placeholders`); that was
confirmed correct against the original, which shows nothing in those slots
either. The background is a separate question about the board's *own*
surface.

**Resolved 2026-10-18**: the card route draws the board opaque, see
[the Pulse card section](#pulse-the-gantry-is-a-card-too-2026-10-18-gantry-pulse).

**Do not paint it black to make it match.** The rule that governed the
placeholder fix governs this one: suppressing an unbound slot is faithful,
choosing a colour is an invention. Two candidates are worth checking before
anything is authored:

1. **`321backplate.tga`'s own alpha.** The arch attaches to this surface, and
   if the texture authors an opaque dark backing that we are drawing with the
   wrong blend mode - or sampling alpha from the palette byte rather than the
   separate alpha channel - the black is already in the file and we are
   discarding it. `oag_fx::psys` had exactly this class of bug in August,
   where a whitening term overrode an emitter's own colour table.
2. **The `<Mode3D>` widget's blend state.** The countdown glyphs are geometry
   drawn through the perspective dialect; if the backing quad is drawn
   `AlphaOver` where the original uses an opaque pass, the difference is in
   the blend class rather than the asset.

Neither has been checked. Whoever picks this up should parse the backplate
first and only then look at the blend state - the cheaper answer is that the
asset already says what to draw.

## Pulse: the gantry is a card too (2026-10-18, `gantry-pulse`)

**Reported from play, all titles: "on some tracks the gantry is blurry, it has transparent
edges".** Reproduced on Pulse PSP (USA and EU) and PS2 (EU) before any change, and fixed on
both pressings with one definition (`oag_pulse::TITLE.adverts.gantry_card = true`).

**What the player saw, measured on ours (model stood on the mount, tick 150, Talon's
Junction).** The board is translucent: the environment shows through it (pink, the structure
behind it readable), and the `3` carries a soft halo. Three runs of the same frame with the
model route (`--msaa off --motion-blur off --reconstruction off`, and `--anisotropy off`) leave
both unchanged. So the halo is not the sampler, the mip chain or the resolve (hypothesis (a) of
the lane brief is out: every glyph vertex carries one constant `(u, v)`, so no filter can give a
glyph a soft rim); it is the bloom on a pure-white glyph that HD's "very blurry" section above
already found. The translucency is the model drawn alpha-over straight into the scene.

**What the original does (PPSSPP v1.20.4, software renderer, `pulse-psp-usa.chd`, Talon's
Junction, Time Trial, VENOM, restart race, one run, ffmpeg x11grab at 15 fps).** The board is an
opaque dark-red panel, black to the right, with rounded corners; the `3`, `2` and `1` read crisp
white with the 128-wide card's own softness and nothing shows through; it turns green with `GO`
on the release and strobes, as the clock section above records. Laid side by side at the `3 2`
frame the two pictures agree in layout, digit art, panel shape and phase.

**Cause and fix.** Pulse's own 2026-10-06 GE dump (billboards.md) already says pass B draws
the gantry into a 128 x 128 target that the track's `billboard8` quad samples; this page left it
"checked, applies, not wired". Wired now: `oag_raceplay::gantry::place_card` takes a `ClockRule`,
so Pulse plays `Clock::PULSE` and `PULSE_LAP_WINDOWS` through the same card HD plays its own
clock through (`place_card` and the card target are gantry-hd's; the change is that one
parameter and the report line). The card is cleared to 0 and the quad is opaque, which is where
the original's black panel comes from: with the board draw hidden the quad is plain black.

**A second bug, found on the way, that also changed every Pulse advert.** With the card route
the board was a red/black gradient with **no digits at all**, although a read-back of the card
showed the `3` in it. The track's quads sample the card with V negated (`flip_v`,
TEXSCALE V = -1) and `mesh_render::card_material`'s sampler clamped: every negated V is at or
below 0, so the whole quad read the card's first row. The authored UVs say why that is wrong:
slot 8's quad runs V 0..1 on Talon's Junction but **U 0.875..2.0, V 0.5..2.0 on 12 of the 16
circuits that author one** (`01`-`05`, `07`-`12`, `15`; `13` and `14` have windows of their
own), and the other slots' V is -2..-0.5 once negated. Those only mean something under a
wrapping sampler. Pulse's cards now sample with both axes wrapping through the one knob,
`oag_title::adverts::Adverts::wrap` (Pulse `true`, chosen, not measured; HD `true`, measured on
RPCS3 by the HD lane's section below; Omega has no adverts table). Before: Talon's Junction
slot 7 at tick 150 drew plain dark blue; after, its two white stripes. **Every Pulse advert's
sampling changed with this, not only the gantry's** (slots 1, 2, 6 and 7 have V -2..0 once negated,
so a wrapping sampler draws slot 1's quad as two tiles of its card: unverified against the original,
no framed shot of it was obtained). The wrap needed for the U window was checked by picture
against the original on Moa Therma White (PPSSPP, `3 2` frame, one run), which is our `03_Track`
(matched by its scenery and the sign on its left; the quad's U is 0.875..2.0 there): same panel,
digit size and vertical position, no seam and no tiling inside the aperture
(`fin/compare03.png` in the lane's scratch, not kept). **Chosen, not measured** (superseded: read from the GE dump, see "Pulse's gantry card against the original" below): that the
original's wrap *mode* is repeat in both axes: the picture agrees, the `TEXWRAP` register was not
read from a GE dump.

**Shown across the circuits.** All 16 Pulse PSP circuits that author slot 8 (`01`-`16`) at
tick 222 read `3 2 1` on an opaque panel; Talon's Junction and Moa Therma White (`03_Track`)
were compared against the original, the other 14 were not. The old route was only reproduced on
Talon's Junction, so which circuits "blur" under it was not surveyed.

**PS2.** Same asset, same card route, same wrap (PS2 EU, tick 150/222/290: `3`, `321`, `GO`).
Not compared against PCSX2: the PS2 route is by analogy with the PSP capture and the earlier
PS2 note; the PS2 screenshots of the carded board show no halo (looked at, not A/B'd against
[`ps2-bloom.md`](ps2-bloom.md)'s bloom).
2048 and Omega place no gantry, so there is nothing to carry across (checked, not
applicable); HD already drew a card.

**Tests.** `adverts::tests::pulse_psp_loads_slot_8_as_a_clocked_card` and its PS2 twin (card,
clock, 128 x 128, wrapping), `pulse_psp_gantry_card_counts_down`
and its PS2 twin (a GPU read-back: a white `3` on a red panel at 1.0 s, green with a lit `GO`
somewhere in 3.7..5.5 s). The sampler's wrap itself is covered by the screenshot A/B above, not
by a test: a sampler descriptor cannot be read back.

**Open.** The wrap mode in the original (`TEXWRAP`); the other 14 circuits against PPSSPP; the
adverts' two-tile slots (slot 1) against the original; PS2 against PCSX2; whether the second `billboard8` quad on circuits `11` (75 vertices) and `14` (81
vertices, U 0..2) is a second board or debris.

### The final-lap and finish boards (2026-10-18, narrowed to: sometimes on the final lap or finish display)

**Original** (PPSSPP software renderer, Talon's Junction, the crossing count forced with
`scripts/psp-gantry-clock.py --force-n LAPS-1,LAPS`, 10 fps video, one run): the lap-before-last
board is `FINAL LAP` on a dark brick-textured panel that strobes between a bright and a dim, ghosted
state (the asset's own alternating alpha column); the last lap shows a chequered board. Both sit
inside the aperture.

**Old route (model on the mount), same two states** (`--anim-seconds 10.9`, `12.65`): the panel and
its lettering overhang the gantry frame at both ends, and the lettering carries the bloom halo.
**Card route:** the board is clipped to the quad, opaque, and reads like the original's at
10.2..11.25 s (bright and dim phases) and 12.65..13.0 s (chequered), by eye on matched states,
not by clock-matched frames. The dim `FINAL LAP` phase looks blurry and see-through on the
original as well: it is authored, not a defect of ours. The chequered board's rows lean slightly
more in ours than in the original's frames; the asset scrolls it (`polySurfaceShape7`, V 0 to -2),
and the phase was not matched, so that is open. Only Talon's Junction was captured.

## HD: "the gantry is blurry, it has transparent edges" - measured on all twelve circuits (2026-10-18, `gantry-hd`)

**Reported from play, all titles.** This section is the HD half; a negative result on the hypotheses
that could be tested here, with what is still open.

**What was run.** `oag-game --race --track /data/environments/<env>/track.vex --ticks 273` (and 150, 215, 245, 330 on
`02_track`) with the default camera and `--camera-view far`, 1280x720 and 1920x1080, on the twelve circuits the
carousel lists (`amphiseum`, `modesto_heights`, `talons_junction`, `tech_de_ra`, `01_vineta_k`, `02_track`, `03_track`,
`04_chenghou_project`, `05_ubermall`, `10_sebenco_climb`, `12_sol_2`, `15_anulpha_pass`).

- **(d) falsified.** All twelve take the card route: the loader (`RUST_LOG=debug`) prints `start gantry ...: drawn through
  its own camera into a 512x256 target shown on the circuit's billboard8 quad(s)` on every one. The same run lists
  `billboard slot 7: .../fx350.vex drawn through its own camera ...` on every circuit and slots 2, 3, 5 on Talon's
  Junction. (Report lines are `debug`; at the default level none prints.)
- **(a) falsified for the composite.** The card is cleared `Color::TRANSPARENT` but its model draw is
  `GlowMask::Protected` (`ColorWrites::COLOR`), so its alpha is 0 over the whole card. Clearing to opaque black instead
  (the R5G6B5 card has no alpha) changed **0 pixels** on `10_sebenco_climb` and `12_sol_2` (`magick compare -metric AE`).
  It did change `02_track`: the centre board turned flat white, so **something in the scene does read a card's alpha**
  and an alpha of 1 is wrong there. The edit was reverted; the clear stays transparent. Open: what reads it.
- **(c) not seen.** The card, read back through the existing `adverts::tests` dump (`OAG_ADVERT_DUMP`, now with
  `OAG_ADVERT_TRACK` to pick a circuit), is the same 512x256 picture on Talon's Junction and `02_track`: slot 7 the teal
  FX-350 banner, slot 8 `3 2 1` then `GO`, slot 2 the EGX advert. The quad UVs show the whole card on every circuit
  looked at.
- **(b) not a difference.** The card target has one mip level; the original's card is a render target too (surface `0x123`,
  one level) so a missing mip chain on the card is not a difference. (Whether the card's own sampler on the track quad matches the original's was not read.)
- **What a player sees.** The `GO` strokes are soft at the far camera because the 512x256 card is minified onto a quad
  that is small on screen; the original does the same ("The countdown is very blurry" above). On `10_sebenco_climb`
  (white snow level) the three panels read with a white rim: the surroundings are blown out to white there, and the rim
  is the board frame against it. `02_track` shows thin dark outlines around the side panels.

**The original, tried and not usable for pixels.** `rpcs3-drive.py countdown --load 40 --drive 25 --nav "Main Menu=right"
--nav "Track Creation=right,right"` ran to the grid and recorded 35 MiB (`Moa Therma` loads: that is `03_track`, not
`10_sebenco_climb`; the carousel order is not the model order above). Under Xvfb the frame is washed out to near white
and the video has decode damage, the failure `Not captured` above names; the player's grid slot differs too (POS 8
there, slot 1 here) so the board is far ahead in the original and overhead in ours. No pose-matched frame pair was
obtained, so no claim of "matches the original" or "differs from it" is made about edge or blur.

**Per title.** HD: above. Omega: no PS4 capture path and the `--race` run on the extracted tree did not start here;
not checkable. 2048: `no start gantry: this circuit's track authors no 321backplate/billboard8 surface`, so the board
is not drawn at all on the default circuit (checked, differs; unchanged by this lane). Pulse: out of lane.

**Open.** (1) A pose-matched RPCS3 pair on a host where RPCS3 renders (`scripts/rpcs3_draw_hook.py`, the billboard8 draw's
sampler and blend), on `10_sebenco_climb` and `02_track`. (2) What reads the card's alpha on `02_track`. No code
behaviour changed.

## HD: "the gantry is blurry, it has transparent edges" - the card sampler wraps, and the alpha reader is found (2026-10-18, `gantry-hd-alpha`)

Follow-up to the section above. Four results: the alpha reader is the stand-in specular (not a player-visible bug), the
twelve circuits' `billboard8` materials fall into three families, the original's card sampler was read off RPCS3 and
**wraps** where ours clamped (fixed), and the blur is the original's own minification.

**What reads the card's alpha.** `shade.wesl`'s specular term is gated by `texel.a` ("gloss lives in the diffuse alpha").
The card is cleared `Color::TRANSPARENT` and drawn colour-only, so its alpha is 0 and the gate is shut; clearing it opaque
opens the gate, and the stand-in specular (exponent `32`, because the program has no `pow` chain to resolve one from) blows
a lit board out to white. Measured, opaque clear at `--ticks 273`: `02_track` 13,071 px change (centre board flat white),
`talons_junction` 2,483, `amphiseum` 2,750, `10_sebenco_climb` 0 (an emissive material: `slots::EMISSIVE` zeroes specular).
**The original never reads it:** `billboarddiffuse` (fragment blocks #2-#4, the ones that bind sampler `0x3bdc0403` alone)
and `cf_vex_billboard` (#2-#6) sample `TEX H0.xyz` only and carry no `LG2`; `LG2` appears only in the larger blocks (#5-#8
and #7-#9), which this race's draw does not use. So the transparent clear is **right** and stays, with a comment. A base frame
shows no white board, so this is not the player's "transparent edges".

**The twelve `billboard8` materials** (`.rcsmodel` record, `crates/raceplay/tests/gantry_mount_hd_circuits_ground_truth.rs`
`survey_billboard8_records` / `survey_billboard8_materials`, `OAG_SWEEP=1 ... --run-ignored all`):

| circuit | material | slots word | indices | UV rect |
| --- | --- | --- | --- | --- |
| amphiseum, modesto_heights, talons_junction, tech_de_ra | `billboarddiffuse` (lit) | `0x18` | 228 | 0..1 |
| 02_track | `cf_vex_billboard` (lit, second texture `tv_glow.gtf`; slots word `0x0d000118` since the Metropia wiring: `ADD_SECOND` and billboard entry 1) | `0x18` when surveyed, `0x0d000118` now | 6 | 0..1 |
| 01_vineta_k, 05_ubermall | `sign_emissive_glow` | `0xd8` | 276 | -0.003..0.997 x 0.003..1.003 |
| 03_track, 12_sol_2, 15_anulpha_pass | `sign_emissive_glow` | `0xd8` | 276 | 0..1 |
| 04_chenghou_project, 10_sebenco_climb | `sign_emissive_glow` | `0xd8` | 6 | 0..1 |

All twelve: blend `0x302/0x303`, state `0x7c` (transparency bits clear, so the draw is **opaque** and the blend and the alpha
func, `0x204` or `0x201` on `02_track`, are inert), vertex alpha 1.0, one `texture_sampler` hash `0x3bdc0403`. `0x18` is lit,
`0xd8` is `NO_AMBIENT | NO_SUN`.

**The original's card sampler (RPCS3, 2026-10-18, one hooked boot of `03_track`, `rpcs3_draw_hook.py`).** The frame has two
draws reading a 512 x 256 `R5G6B5` target (format byte `0x84`, one mip level, `0x1a429`): texture address `0x60010101`
(wrap on U, V and W), filter `0x02062000` (linear magnification, `LINEAR_MIPMAP_LINEAR` minification, LOD bias 0), control
`0x80078000` (max anisotropy field 0). The disc's own DXT1 advert textures on the same draws carry the same address, with a
`-1.5` LOD bias. Ours was `ClampToEdge`, bilinear, one level. **A track quad whose coordinates run past 0..1 therefore showed
the card's edge texel smeared where the original repeats the picture**: on `01_vineta_k` a side panel is a flat dark teal
under clamp and shows the banner's hexagon pattern under wrap (2,611 px of the far view, 1,722 at the player camera;
`05_ubermall` 120-563, `talons_junction` 388, the rest 0). That is a "blurry on some tracks" a player can see, and it is
per-circuit because only some circuits' quads tile.

**Implemented:** `oag_title::adverts::Adverts::wrap` (HD `true`, measured; Pulse `true` since the Pulse gantry-card lane, chosen, not measured; was `false`),
carried on `Card`, `set_albedo` and `oag_mesh_render::mesh_render::card_material`. Tests: `hd_points_every_served_placeholder_at_its_card`
asserts every served placeholder is bound wrapping, the two Pulse variants assert none is.

**Blur from minification, not fixed (and not a difference).** The centre board is about 290-385 px wide for 512 texels at the far
camera (1.3-1.8 texels per pixel across, about 2.2 down). The card has one level, the original's has one, and the sampler
above has no anisotropy: the original softens and shimmers exactly as ours does. No mip chain or anisotropy was added, since
that would be invented.

**Per title.** Omega and 2048: `adverts: None` today, so the card route is not wired there (**checked, applies, not wired**
for Omega, whose `billboard8` the shared lineage would put on the same quads; 2048's default circuit has no `billboard8`,
**checked, differs**). Omega's own sampler is **not checkable** (no PS4 capture path).

**Open.** (1) `billboarddiffuse` and `cf_vex_billboard` have no specular chain, but the stand-in `32` still applies to every
lit HD material whose program resolves none: switching it off for all of them (`no_specular` without `colour_factor`) moved
`10_sebenco_climb` by 2,197 px beyond the board, so it is an HD-wide picture change that was not measured here. (2) ~~`tv_glow.gtf`
on `02_track`'s `cf_vex_billboard` is not bound~~: closed. `billboard_glass::classify` takes the compile with no `k`, so the
slot carries `ADD_SECOND` and `Emissive::program` mode 1 (`picture * (glow.a + glow.rgb * light)`, `docs/formats/rcsmaterial.md`, "The gantry boards on Metropia"); pinned by
`hd_program_glow_ground_truth::metropia_carries_its_programs_glow_masks`. Omega and 2048: **checked, applies, not wired** (same page).

## Pulse: FINAL LAP and the flag on a second circuit, PSP and PS2 (2026-12-25)

**Both show the boards Talon's Junction did, and ours draws them.** Moa Therma White (`03_Track`).

- **PSP** (PPSSPP software renderer, `pulse-psp-usa.chd`, Time Trial, two boots): `scripts/psp-gantry-clock.py
  --force-n LAPS-1,LAPS` on the grid. `FINAL LAP` strobing at a crossing count of 2 of 3, the chequered flag at 3.
  Ours: `--track Data/Environments/03_Track/track.vex --anim-seconds 10.4|10.9|12.65`.
- **PS2** (PCSX2, `pulse-ps2-eu.chd`, Single Race from the campaign grid, one boot, two runs): there is no PS2
  lap-count poke that the board reads, so the one instruction that loads it, `0x001272f0` (`lw v1, 0xb90(v0)`), was
  overwritten over PINE with `addiu v1, zero, N` from a grid save state and restored afterwards. `FINAL LAP`
  strobing at 2, the flag steady at 3.

The count is forced, so this is each build's window selection on screen, not a flown race. PSP against PS2 and both
against ours were judged by eye on the panel.

## PS2's lap-0 window starts at 3.41667 s (2026-12-25)

**Read from `SCES_547.48`, confidence 85; not measured live.** The PS2 counterpart of `RaceManager_Update`'s window
block is inside `FUN_00126f20`: it reads the gantry time, then the count at `+0xb90` of the player against the
laps global `0x002dab14`. Its windows are `[3.41667, 5.5)` for a count of 0, `[9.5, 12.0)` at laps minus 1,
`[12.4, 13.3)` at laps, `[6.0, 9.0)` otherwise. Only the first bound differs from the PSP's 3.2
(reset value `0x405aaab9`). Ours plays it on a PS2 disc (`Clock::PULSE_PS2`, test
`pulse_ps2_loads_slot_8_as_a_clocked_card`, red at 3.2 before). The effect is the phase of the `GO` strobe after
the release. Whether the PSP's extra loop tick also holds on PS2 is unread.

## Pulse's gantry card against the original: sampler read, ten circuits laid (2026-10-18, `pulse-card-verify`)

Follow-up to "Pulse: the gantry is a card too". **Method:** PPSSPP v1.20.4, software renderer,
`pulse-psp-usa.chd`, Single Race, VENOM, every circuit reached through Track Select with the dev
unlock (`psp-drive.py menu --unlock --track-down N`, identified by the craft's start position and by
the gantry quad's bounding box below), `gpu.record.dump` read with `scripts/psp-ge-dump.py census`
(now carrying `TEXWRAP`, `TEXFILTER`, `TEXMODE`, `TEXSCALE`, the target address and each draw's UV range).
A draw "samples the card" when its texture address is the 128 x 128 target (`0x154000`, `TEXSIZE0`
`0x707`) that 34 earlier prims drew into.

**The sampler, measured.** On every card-sampling draw of ten circuit loads (`01`, `02`, `04`,
`05`, `06`, `07`, `09`, `10`, `13`, `14`) and on a second PPSSPP boot (`16_Track`, Talon's Junction):
`TEXWRAP = 0` (repeat on U and V), `TEXFILTER = 0x107` (linear magnification; minification
`LINEAR_MIPMAP_LINEAR` over a level count of one, `TEXMODE` max level 0, so plain bilinear),
`TEXSCALE V = -1`, `TEXSCALE U = +1`, alpha blend off. The decode reports clamp when it is set: the
same dumps show `0x101` on the bloom ping-pong targets. So **Pulse's `wrap: true` is measured, not
chosen** (confidence 80: two boots, eleven loads, one emulator; the same register on the PS2 is
unread). `mesh_render::card_material` samples linear in both directions over one level, which is
what the original's state reduces to: the card's own softness is the original's, not a sampler
difference.

**The gantry quad is the one ours draws.** On `01_Track` (Basilico Black, start `(-701.2, 4.0,
144.5)`) the card is sampled by a 59-vertex prim, box x -733.9..-688.8, y 11.7..22.2, z 311.1, UV
U 0.875..2.0 and V 0.5..2.0 (raw, before the V negation): our loader reports a 45.1 x 10.5
panel on the same circuit. The same signature (a 59-vertex prim, U 0.875..2.0 / V 0.5..2.0, 45 x 10.5
units) is the board on `02`, `04`, `05`, `07`, `09` and `10`. The other circuits author their own
windows, and each matches the mount `crates/render/tests/gantry_mount_ground_truth.rs` finds by centre:
`06` a 12-vertex prim at (170.5, 14.6, 310.1) with U/V 0..1 (ours: mount 171.5, 14.3, 312.3), `13` a 62-vertex prim
(U 0.75..1.75, V 0..1; 36.2 wide, ours 36.3), `14` a 38-vertex prim at (267.2, 127.4, 549.3), U/V 0..1
(ours 267.2, 127.4, 549.3).

**Laid against ours (`--ticks 150`, same circuit and team; judged at player size, whole frame).**
The original shows a dark-red panel with the digit on its left and black to the right, rounded
corners, nothing showing through, on every circuit where the board was in frame (`01`, `04`-`07`, `09`, `10`, `13`; on `02` the capture was past the `3`, on
`14` the original's start camera faces away from the board); ours reads the same on all ten
(`01`, `02`, `04`, `05`, `06`, `07`, `09`, `10`, `13`, `14`). No see-through edge, no wrong tile, no seam
on any. The cameras differ (the original's countdown camera sits further back than our chase
camera), so digit size is not compared; the digit's softness is the same 128-wide card minified in
both. Several originals were caught after the `3` (`2`, `1` or `GO`): the panel layout is the same in
each phase. **Not captured:** `03` and `16` (done by the earlier lane), and `08`, `11`, `12`, `15`,
which the original's Track Select does not offer (24 entries map to 12 circuits). `11` loads in ours
with a "44.6 x 643.7" panel extent (a fit across two far-apart quads) and the board hangs very close
over the grid; it is a circuit nobody can pick on the original, so it is recorded here and not chased.

**Slot 1's two tiles (item 2): the original tiles too.** Quads whose raw V runs 0..2 (V -2..0 once
negated), or U past 1, sample the card in the original under `TEXWRAP 0`: `13` has a 32-vertex prim U 0..1.75,
V 0..2; `04` U 0..1.5, V 0..1.75; `09` U 0..2, V 0..1.5; `01` two prims U 0..3.0. With repeat in the
hardware state those draw more than one tile, exactly what our wrapping sampler draws, so the
change to every Pulse advert's sampling is the original's behaviour. A framed shot of one such quad
in both was not obtained (the countdown camera does not frame it, and one `place` toward `14`'s
second quad was not honoured by the game), so the picture-level confirmation is open; the register-level one is not.

**The second `billboard8` quad on `14` (item 4): undecided.** The track authors two draws bound to
`billboard8.tga`: the board's 108 indices at (267.2, 127.4, 549.3) and an 81-index draw
(27 vertices, radius 8.5) at (378.8, 90.5, -273.9), 650 units away and out of the grid's view. The
start frames of the original sample the card only on the board's quad. Whether the small one is a
second board is decided by a dump taken near it; `psp-drive.py place` did not hold the pose (the craft was back at the grid), so
this stays open. The `11` quad was not reachable on the original at all. (The survey now prints each
`billboard8`-bound draw: `OAG_REQUIRE_GAME_DATA=1 cargo nextest run --cargo-profile quick -p oag-render
--run-ignored all --no-capture every_circuit_authors`.)

**Final lap / chequered:** not re-run on a second circuit; the first lane's Talon's Junction result stands.
Time went to the sampler and the circuit sweep.

**Per title.** PS2 unchanged (by analogy, not on PCSX2). HD already measured its own sampler above. 2048 and
Omega: no gantry card (checked, not applicable).

## HD: the FINAL LAP and chequered states - the card was lit twice (2026-10-18, `gantry-finish`)

Follow-up to "the gantry is sometimes blurry with transparent edges ... on the final lap or finish". The countdown
state was already fixed; this section covers the two later states. Result: **a real difference found and fixed - our
card was drawn through the stand-in key and fill rig, so every card texel was multiplied by 0.514; the original's card
passes are unlit.**

**Tooling (no code needed).** Ours reaches both states at player size with the default chase camera: `oag-game --race
--mode single_race --autopilot --track data/environments/talons_junction/track.vex --ticks N --screenshot out.png`
(5 s a frame). With 3 laps the line crossings are at about tick 2,900 (lap 2: FX-350 art), 5,340 (lap 3: the `FINAL LAP`
window ends and the flag begins) and 7,760 (finish). The board is ahead of the craft for the 20 ticks before each
crossing: `--ticks 5322 ... 5342`, FINAL LAP strobes at 5334-5338 and the flag is on the board at 5342-5380. The previous
lane's blocker was `--camera-pose`, not the lap count. `rpcs3-drive.py lapboard` now takes `--hook` (see
`docs/reverse-engineering/rpcs3-capture.md`).

**The original, hooked (RPCS3, Talon's Junction from the Campaign path, lap-0 window bounds overwritten with
`[9.5, 9.9)` and `[12.35, 13.3)`, one boot, `HOOK_LIGHT=1`; confidence 85, one boot):**

| | final lap `[9.5, 9.9)` | chequered `[12.35, 13.3)` |
| --- | --- | --- |
| draws | 711 | 680 |
| slot 8 card, surface `0x123` 512 x 256, offset `0x02ae0000` | 19: two opaque (`blend 0`, depth write, colour mask all) then 17 blended (`SRC_ALPHA, 1-SRC_ALPHA`, depth write off, alpha not written) | the same 19 |
| quad draws sampling a card | `fmt 0x1a429` R5G6B5, address `0x60010101` (wrap), filter `0x02062000`, **blend off**, alpha test off | identical |
| card fragment programs | `TEX H0.xyz; MUL H0.xyz, H0, {1,1,1,1}; MOV H0.w, 0` (opaque) / `... MOV H0.w, H0` (blended) | identical |

So the states change the card's content only; the quad's sampler and opaque state are the countdown's. The draw list is
the same in both windows (the model draws every piece and the clock moves the unwanted ones off the card), and ours has
the same structure: `survey_gantry_draw_lists` finds two opaque draws (`honeyblue_noalpha.gtf`, `checkered.gtf`, alpha
255 everywhere) and 17 transparent ones (`321_go_64.gtf`, `fx350_nomip.gtf`). **The opaque flag, the card sampler and
the alpha are all as the original's: nothing alpha-related shows in the final-lap or finish states.**

**The difference.** The card's own pixels cannot be read from the original (the target reads back all zeros), but its
fragment programs are `TEX * 1` with no light, so a white texel is 255 on the card. Ours: a model vertex with no colour
set is `lit`, the card model is drawn with the stand-in rig (`0.15 + 0.75 key + 0.25 fill`), and `checkered.gtf`'s white
squares came out **131 (0.514)** across every channel; the dark panel (`honeyblue_noalpha.gtf`, red 21-58) came out half
as bright again. On the board: the original FINAL LAP panel is teal (median `65 120 118` in both the lit and the dim phase)
with white letters and the flag is crisp black and white (median `206`, 95th percentile `255`); ours was a near-black
panel (`15 29 29`) with grey letters and a grey and black flag (95th percentile `178`). That is the "dim, washed out"
final-lap and finish board.

**Fixed:** `oag_raceplay::gantry::unlit` clears `lit` on the gantry card's model vertices (HD slot 8 only; the other
cards and Pulse are untouched). Ours at the same ticks afterwards: FINAL LAP letters bright cream on a teal panel (median
`27 57 62` dim phase, 95th percentile `235`), flag whites `255`, black squares `21`. The countdown `GO` reads `160` (was
`82`; the original read `132 131 112` on `01_vineta_k`). Test: `the_card_is_drawn_unlit`.

**Open.** (1) The panel is still about 2x darker on screen than the original's (`27 57 62` against `65 120 118`): the two
frames are not pose-matched (the original is on the grid looking at the board from behind it, ours from under it), and
the quad's lighting factor `(ambient + sun * N.L)` depends on the angle, so this is not called a difference. A pose-matched
pair needs the gantry window forced on ours, which no flag does. (2) The same lit-twice reading applies to the other
cards (`fx350` slot 7 and the adverts) whose original programs are the same `TEX * 1`; not measured per slot here, so left
alone. (3) The card's R5G6B5 format is still RGBA8 here (chosen). (4) The final lap state's strobe phases (lit, dim,
dark) were compared only by eye. **Per title:** Omega, 2048: **checked, applies, not wired** for Omega (no card route),
**checked, differs** for 2048 (no `billboard8` on its default circuit). Pulse's FINAL LAP mesh: not done, waits on
`gantry-pulse` merging.

### Is Pulse's card pass lit? No (2026-10-18, `pulse-card-verify`, lead's question)

The same GE dumps, `census` now recording `LIGHTINGENABLE` (`0x17`), `LIGHT0-3`, `MATERIALUPDATE` and `TEXFUNC` per
draw. Every prim drawn into the 128 x 128 card target (`0x154000`; 34 prims on `01`, 9-10 on `07`, 14 on `16`, 67 on
`13`; four dumps, three circuits, two boots) has `LIGHTINGENABLE = 0`, no light enabled, `MATERIALUPDATE 0`, `TEXFUNC 0`
(modulate), vertex type `0x13d`/`0x13f`/`0x80011c` (texture and 8888 vertex colour, no lighting inputs used). The
control: the same frames' main pass has `LIGHTINGENABLE = 1` on 49-253 of its ~600-800 prims, so the decode reads the
bit. So **Pulse's card pass is unlit**, like HD's (`TEX * 1`, measured on RPCS3 by `gantry-finish`). The flag is now
a title field with provenance, `oag_title::adverts::Adverts::card_unlit` (HD and Pulse `true`), read by
`place_card` in place of the `!pulse` test. **Picture effect on Pulse: none measured** - `01_Track` at tick 150
is pixel-identical before and after (0 differing pixels, the digit reads `(238,238,255)` in both), so Pulse's model
vertices already carried no stand-in light; the field records the measurement and keeps the two titles on one rule.
PS2: not read (no PCSX2 capture).

## HD: every card is unlit, a pose-matched FINAL LAP pair, and the finish (2026-10-18, `hd-cards-unlit`)

Follow-up to "the card was lit twice". Four results: **the other cards are unlit too (fixed)**, the FINAL LAP panel's gap
split into a whole-frame factor and a smaller panel factor, the finish is the same board by the static reading, and the
Omega check.

**1. Every HD card pass is `TEX * 1` (RPCS3, Talon's Junction; confidence 85, two boots).** Reused the two frames
`gantry-finish` hooked (grid pose, FINAL LAP and chequered windows) and took two more on a fresh boot with the craft
placed among the hoardings (`rpcs3-drive.py place --pose ... --dump 0x40000000:0x20000 --hook scripts/rpcs3_draw_hook.py`,
`HOOK_LIGHT=1 HOOK_NEED_SCREEN=1`; the craft landed at `-264,-50,-676` and `-159,-39,-800`, not where asked, which is
where those hoardings are). A card target is a surface with a 512 x 256 clip (`0x200`/`0x204` words `0x02000000`/`0x01000000`);
the fragment programs are read from each draw's own `SET_SHADER_PROGRAM` address with `ps3-fp-live.py`:

| Frame | card targets | passes | fragment programs |
| --- | --- | --- | --- |
| grid, FINAL LAP window | 2 (slot 7 = 23, slot 8 = 19) | 42 | all `TEX; MUL H0.xyz, H0, {1,1,1,1}` |
| placed, two frames | 4 (10, 22, 42, 46) | 120 per frame | 2 shapes only: `TEX H0.xyz; MUL ...; MOV H0.w, 0` (opaque) and `TEX H0; MUL ...; MOV H0.w, H0` (blended) |

No pass has a light term (no `DP3`, no second unit, no varying colour multiply) and the constant patched per draw is
`{1,1,1,1}` on every one. **The falsifier** (any card program with a light term or another constant) did not fire in 162
passes. Which slot each of the four targets in the placed frames is was not named by texture (the grid frame's two are
slots 7 and 8 per the earlier section); all four are adverts or the gantry, so all five slots ours draws are covered by the
claim, but a pass-per-slot table is not claimed.

*The adverts are drawn only when near.* The grid frame draws two cards, not the five Talon's has quads for: the engine
runs a slot only when its proximity bit is set (`billboards.md`, "Proximity gate"), which is why the earlier dumps had no
slot 2, 3 or 5. Ours still draws every card every frame (unchanged).

**Fixed:** `oag_title::adverts::Adverts::adverts_unlit` (HD `true`, measured; Pulse `false`, unread) sits beside main's `card_unlit` (slot 8) and replaces the `!pulse` test
`place_card` had, and `adverts::load_card` clears `lit` on every card's vertices through `gantry::unlit` when it is set.
Shared-code edits are the one field and one line in Pulse's `Adverts` literal (`adverts_unlit: false`, no behaviour change; the
Pulse lane can set it when it measures the same programs). Test: `hd_draws_every_card_unlit`. Card pixels before and after
(`OAG_ADVERT_DUMP`, mean over RGBA at 2.5 s): slot 7 on Talon's and `03_track` `90 -> 115`; slots 2, 3, 5 and 8 unchanged in
that reading (slot 8 was already unlit; the adverts' mean is dominated by their alpha-255 background, so the visible change
is in the lit texels). On screen at player size (`--pose` among the hoardings): the banner above the track at `-455,-4,-540`
goes from near black to bright blue and white, and the board at `-640,-4,-640` from grey to bright cream; the FX-350 teal
beside the grid's `3` at tick 150 goes from `70 79 79` to `74 101 98`. No HD golden hash moved (see the gate).

**2. FINAL LAP, pose-matched.** Ours can be forced into the window with `--anim-seconds 9.75` (it pins the gantry's clock, so
no new flag is needed). Original: the grid frame `w9.5-00` (the `place` run's own start pose `-132.15,-49.6,-175.36`, the
same grid slot POS 8 as the `lapboard` run). Ours `--pose=-132.15,-49.6,-175.36 --ticks 280 --anim-seconds 9.55..9.85`, default
camera: the board is in the same place at the same size. Medians over the panel (original 1760 wide, ours 1440; **the original here is a WCB-off capture, so the ratios below are an artefact, see the closing note after the table**):

| | panel | whole frame (median) | whole frame (mean) |
| --- | --- | --- | --- |
| original (4 phases) | `63..66, 118..122, 119..128` | `117 169 175` | `126 168 166` |
| ours (4 phases) | `34..41, 61..64, 61..65` | `74 104 115` | `84 108 118` |
| ratio | 0.53 to 0.56 | 0.63 to 0.66 | 0.66 to 0.71 |

**Closed 2026-10-19 (`hd-frame-brightness`): both factors were the reference, not the renderer.** The original frame above
(`w9.5-00`) was shot with RPCS3's `Write Color Buffers` **off** (the lane's config read `false`; no `Used configuration:` dump was
kept, so "inferred off"). Re-shot on the same boot recipe with it **on** (`Used configuration:` reads `Write Color Buffers:
true`, `Resolution Scale: 150`; six frames kept in `data/reference/hd-capture/talons-finallap-wcb-on-s150/`), the original
reads whole frame median `62 93 96` (luma 84) against `118 172 179` (luma 157) off: 1.87x darker, the exposure artefact of
`rpcs3-capture.md`, "A screenshot's brightness depends on `Write Color Buffers` too". Ours at the same pose reads luma 88.9, so
the whole-frame ratio is **1.06**, not 0.63 to 0.66. The panel (upper teal band, interior of the board) reads median
`32..37 70..76 68..73` on the WCB-on original across six frames against `45 93 89` on ours (`45 80 79` over the whole interior
at the 5th/50th/95th percentile `50/70/165` against the original's `49-51 / 54-78 / 140-209`, which flickers with the glyph
phase), so there is **no panel-only residual** to chase within the measurement: the card is `TEX * 1` and the lit-twice fix
was the whole of it. No code changed. Omega: not checkable (no PS4 capture path), and the artefact is an RPCS3 option, not an
engine property.

So the "2x darker" of the earlier section is two factors. **A whole-frame factor of about 0.65** (sky, tubes, road all read the
same ratio, so it is not the card) is the HD scene brightness gap recorded as 1.56 to 1.71x (`rpcs3-capture.md`,
"Write Color Buffers"); this boot had the option off, see the closing note above. **A panel-only residual of about 0.8** (0.53 / 0.65)
is left: the card is now `TEX * 1` on both sides, so it is the quad's lighting term `(TC0 + ambient + sun * sat(N.L)) * card`,
fog, or the 8-bit-versus-R5G6B5 card format; which of them was not separated (it needs the quad's draw state on both sides at
this pose, the next measurement). The glyphs' phases agree with the earlier by-eye comparison: dim phase `121` at the 95th
percentile, lit `232` on ours; the original reads `255` on every one of its four frames.
**Also visible, not a gantry fault:** the original's posts carry two red advert boxes beside the board where ours has dark grey
ones. The original boot is a Campaign race, where slot 7 is `Blitzed_board.vex` and not `fx350` (`billboards.md`, "Slot 7 is not
`fx350` in a campaign race"); ours is a single race. Known, open there.

**3. After the finish.** The race manager's third branch is `lap == total` **or** `ship+0x7814 - 2 >= total`, so the flag window
persists once the finish is counted (`gantry-clock.md`, read from the EBOOT, 85). Ours already does this
(`BoardWindow::select(4, 3, true) == Chequered`, `a_three_lap_race_walks_the_windows_in_order`), and `--autopilot --ticks 7740`
shows the flag at the top of the frame; from the finish at about tick 7760 the headless `--race` run puts the RACE COMPLETE
table over the picture, so no later frame of the board exists to compare. **On the original this is not reachable from the
tools here:** `lapboard --laps -1,-2 --crossings` (two boots, 4 shots each) writes `ship+0x7810` and `+0x7814` (the HUD's `LAP`
reads 3, then 4 and the crossing count sticks at 5) but the board stays on the lap-0 `GO` window, because the lap counter is
rewritten from elsewhere every frame and branch 1 (`lap == 0`) is tested first. So the post-finish board is the static
reading, not a capture; a real finish on RPCS3 (three laps, about 7,760 ticks of driving) would settle it.

**4. Per title.** **Omega: checked, applies, not wired** - `adverts` is `None`, `Billboard_ConstructResource` carries HD's two
magic constants and the lineage is HD's, so the same unlit cards are expected once a card route exists; not checkable on a
sampler (no PS4 capture path). **2048: checked, differs** - no `billboard8`/`321backplate` surface on its default circuit, so there
is no card to light. **Pulse:** `unlit` stays `false` (not measured), `gantry-pulse` / `pulse-card-verify` own it.

## HD: FINAL LAP and the flag over a real three-lap race (2026-12-25)

**Ours shows the original's board on all three approaches to the line.** RPCS3, Talon's Junction, Racebox single race,
Venom, three laps flown by the Autopilot from a grid save state (two runs, 55 and 64 frames around the line, board clock
read with each frame; the Autopilot only gets the craft there, nothing about handling is read). Ours: `--mode
single_race --autopilot`, 1668x938, at the ticks that put the craft on the same stretch before each crossing (crossings
near ticks 2573, 4787 and 7000).

| approach | original | ours |
| --- | --- | --- |
| end of lap 1 | the `fx350` logo card, teal | the same (tick 2535) |
| end of lap 2 | `FINAL LAP`, strobing between dark, dim and cream | the same, cream at tick 4726 (ticks 4700 to 4766) |
| end of lap 3 | the chequered flag, steady | the same (tick 6965) |

The board shows what the next crossing starts: `FINAL LAP` is up all through the approach to the last lap, and the flag
all through the approach to the finish. **This closes the finish capture** left open below ("After the finish"). Not
captured: the board after the finish has been crossed (the Results screen covers it).

## Pulse: circuit 11's mount, the second `billboard8` quads, and the adverts' lighting (2026-10-18, `pulse-mount-11`)

Three results: **a mount fix (circuit `11`, fixed)**, **the second quads decided from the asset**, and **Pulse's adverts
measured unlit**.

**1. Circuit `11`: the mount fitted one plane across two quads (fixed).** `11` arrives with a pack (`data/dlc`, loaded with
`race::Options::dlc`). It binds `billboard8.tga` on two draws and has no `321backplate` to prefer, so `gantry::surface`
fitted a plane across both:

| Draw | Indices | Node | Bounds centre | Radius | From the Start Position | Ahead-ness |
| --- | --- | --- | --- | --- | --- | --- |
| board | 171 | 250 | -368.5, 20.3, -367.1 | 23.2 | 164.5 units, 14.7 above | +1.00 |
| second | 75 | 413 | 255.2, 41.5, -465.1 | 16.3 | 795.4 units, 35.8 above | +1.00 |

The board draw is the same 171-index quad and the same 164-165 units / 14-15 above that `01`-`05`, `07`, `09` and `10`
author. The second is a flat panel (30.2 x 16.4, 0.06 deep). The fit read "44.6 x 643.7". **Fix:** `surface` now fits the
draw with the most indices and the draws whose bounding spheres touch it (`oag_mesh::gantry::surface`; the choice of
"most indices" is **chosen, not measured**, backed by the two numbers above). Result on all twelve base circuits: every
mount line (centre, width, height) is byte-identical to before, and `14_Track`'s stub now sits on its backplate's plane
(12 of 12, was 11 of 12 with `14` 354 units and 54 degrees off), so `every_circuit_authors_the_same_gantry_mount` asserts
agreement where it used to require one disagreement. Test: `pulse_gantry_circuits_ground_truth::circuit_11_mounts_on_its_board_quad_not_a_fit_across_two`
(board-sized extent, 150-180 units from the Start Position, under 200 vertices); it fails with the old `surface`.

**What the picture does and does not show.** The overhead board in `11`'s start frame (tick 150, 215: the `3` then `32`)
is the track's own `billboard8` quad, so it is pixel-identical before and after: the extent only feeds the mount's
`PanelCull` half-width (322 before, 22 now) and the report's "surface" figures. The defect that moved is the cull: with a
322-unit half-width nothing parked beside the aperture would have been dropped from the card pass. The board itself hangs
without the support frame the other circuits' backplate authors, close over the grid (the chase camera sits under it); that
is authored, not our mount. `11` is not offered by the original's Track Select, so no capture was possible.

**2. The second `billboard8` quads (`11`: 75 indices, `14`: 81 indices): repeater panels by the asset, not seen drawn on the
original.** Both are flat or near-flat panels (`11`: 30.2 x 16.4 x 0.06; `14`'s node: 16.1 x 10.2), 795 and 880 units from
the Start Position (`14`'s is +0.31 ahead-ness, 22.5 below), bound by the track to the same `billboard8` material as the
board; the shape is a scenery panel and not debris, and a draw's texture is its binding, so the original would show the
card on it. **Not confirmed by a picture or a dump**: the original's start frames do not reach it (out of view at 650-880
units), and a pose beside it was not reached (`psp-drive.py place` on `16` respawned the craft off the track twice; `14`
was not retried in the time box). Ours draws the card on every `billboard8` draw. Reading, not measured: no confidence score.

**3. Pulse's adverts are unlit (PPSSPP software GE dumps; census records `LIGHTINGENABLE`).** The adverts share slot 8's
128 x 128 target (`0x154000`): each advert is a separate run of prims into it, followed by the main-pass quad that samples
it. Re-reading the 41 dumps already taken plus two placed on `16`'s home straight beside slot 7 (billboard7 at
-249, -8, -252; the main-pass draw sampling the target is at -254..-243, -15..0, -271..-234): runs of 14, 8, 7, 10 and 9
prims, **all `LIGHTINGENABLE` 0** (the clear sprite reads none). On `01` four advert quads beside the grid
(-746..-738, 34..65, 300; -682..-675; -676, 42..58, -14..9; -671, 16..31, -84..-61) each have a run with 0. The two
other targets in the frames (`0x110000`, `0x132000`) are the bloom ping-pong (a 1320-vertex blur, 256 x 136), not cards.
**Fixed:** `Adverts::adverts_unlit` is `true` for Pulse. **Picture effect: none** (`16_Track` at tick 150 is pixel-identical;
Pulse's advert model vertices already carry `lit` 0 on the default circuit, so `pulse_draws_every_card_unlit` passes with
the field either way and `pulse_declares_its_adverts_unlit` pins the field). PS2: not read.

**Per title.** HD unchanged. Omega: checked, applies, not wired (no card route). 2048: checked, differs (no
`billboard8`/`321backplate` surface). The `surface` cluster rule is title-agnostic and HD's mounts are unchanged
(`gantry_mount_hd_circuits_ground_truth`, `start_gantry_hd_mount_ground_truth` in the gate).

## PS2 Pulse's gantry card on PCSX2: measured, no defect (2026-10-19, `ps2-gantry-pcsx2`)

**Method.** PCSX2 v2.9.39 (`pcsx2-qt`, OpenGL, own Xvfb and data path through `OAG_PCSX2_DISPLAY` / `OAG_PCSX2_DATA`),
`pulse-ps2-eu.chd` (`SCES-54748`), Single Race, Assegai, Venom. Two circuits: Moa Therma White (`03_Track`, the profile's
own grid cell) and Talon's Junction White (`16_Track`, reached by overwriting the 16 in-RAM `03_Track\0` strings with
`16_Track\0` at the ship-select screen; the game then loads and announces Talon's Junction). The countdown was
reached from a save state taken in the fly-through, then paused and stepped with verified frames; a single-frame GS
dump (`scripts/pcsx2-drive.py gsdump`, new) was taken on the `3` of Moa Therma and the `2` of Talon's, read with
`scripts/pcsx2-gsdump.py`. Ours: `oag-game pulse-ps2-eu.chd --race --track ... --team Assegai --ticks 111/156` on the same
two circuits, read as whole frames.

**The route is measured on PS2, not by analogy (confidence 85: two circuits, two dumps, one emulator).** In both dumps
the frame first draws into a **128 x 128 PSMCT32 target** (`FRAME_1` fbw 2, block `0x3480`): two sprites clear it
(colour 0,0,0 alpha 255, so opaque black; the first only touches the Z buffer), then one 208-prim strip draws the digit
glyph from the 32 x 32 palette texture (`321go_NOMIP`'s PS2 copy) with vertex colour (127,127,119,127). The main frame
then draws a **32-prim subdivided board mesh sampling that target**: `TEX0` 128 x 128 PSMCT32, `TCC` 1, `TFX` 1
(**DECAL: unlit, texture colour as is, vertex colour not applied**), `ALPHA` `0x44` (source alpha over destination),
`TEX1` `0x61` (linear magnification and minification, one level), `CLAMP` `0x5` (**clamp** on U and V). UVs span
U 0.000..0.994, V 0.000..1.000 on both circuits.

**Differences from PSP, and what they mean for ours.**

- The sampler is **clamp, not repeat**, but the PS2 board mesh never leaves 0..1 (the card is sampled whole), so
  clamp and repeat draw the same picture. PSP's U 0.875..2.0 quads are a PSP asset property; the PS2 data was not
  surveyed for other advert quads, so `Adverts::wrap: true` stays one shared definition and is **unmeasured for PS2 advert
  quads past 0..1** (open).
- The card is unlit (`TFX` decal), as on PSP (`card_unlit`): checked, same.
- The card's alpha is opaque black behind the glyph: the board is opaque, as ours draws it.

**Laid against ours (whole frame, player size).** Moa Therma `3`, `2`, `1` and `GO`, Talon's Junction `3` and `2`:
original shows an opaque dark-red panel, the digit on the left and black to its right, rounded corners, nothing showing
through, a soft digit (the 128-wide card minified); ours shows the same on both circuits at ticks 111 and 156, and the
`GO` banner holds green after the start on both. No see-through edge, no wrong tile, no extra bloom halo found. The
cameras differ (the original's countdown camera sits further back than our chase camera), so digit size is not compared.
During Talon's fly-through the original also shows an orange animated advert board ("harim u") with crisp edges.

**Not done.** FINAL LAP and chequered states on PS2 (a race to the last lap was not reached in the time box); a framed
advert quad beside ours; the PS2 advert quads' UV extents (`wrap` for them). **Per title:** PSP unchanged; HD unchanged;
2048 and Omega: not applicable (no card). **No code change**: the evidence supports the existing PS2 path, so
`ps2_skin` and the shared `Adverts` data stay as they were.

**Tooling added.** `scripts/pcsx2-drive.py`: `OAG_PCSX2_DISPLAY`, `OAG_PCSX2_DATA` (own display, data path, log, pid file;
`stop` kills only the recorded pid there), `GSDumpSingleFrame` bound to `F9` and a `gsdump` subcommand. Trap: a save
state loaded while the VM is paused leaves it paused; `press pause` resumes.

## A dark board in a Pulse comparison pair is the pre-countdown clock (2026-10-20, `pulse-pair-diffs`)

The 12 pose-matched Pulse PSP pairs first showed the board dark in ours and green with `GO` in
the original. Both are right: the pair script rendered ours at `--ticks 0`, where the gantry clock
reads 0 (`3 2 1` unlit, dark red texels), while the original's state is after the release. Ours at
`--ticks 300` with the same pose shows the green `GO` board on all 12 circuits; no gantry change was
needed. `scripts/psp-pulse-pair.py` and `scripts/pcsx2-pulse-pair.py` now render at 300 ticks.

## Pulse's gantry phase in a compare pair is the pair's tick, not the clock (2026-10-21, `pulse-one-pair`)

`GO` strobes in `[3.2, 5.5)` and the pair frame lands anywhere in the loop, so a pair compares the board's phase
before anything else. Read live on the 24 Time Trial grid states (breakpoint `0x089128fc`, `s0` is the `Mesh` node,
`+0x40` its time, read with the race clock at the same stop): `Clock::PULSE`'s prediction at that race clock is
within 0 ticks up to clock 16 s, 1 tick from 17 to 27 s, 2 ticks at 40 s and 12 ticks at 216 s (the original steps
at 59.87 Hz, so its loop is 0.2 % longer in clock seconds), with no scatter. The stored pairs were 4 ticks off
because they predate `GO_TICK` 272; with it (`psp-pulse-pair.py`) ours is within about 2 ticks and Moa Therma
White's board matches. What is left needs the node time read at the capture and handed to `--gantry-seconds`
(the HD pair script does this): a one-tick phase error is 0.3 of this pair's mean grey difference.

## Pulse's card is 5-6-5, truncated (2026-11-10, `psp-blue-bias`)

**Claim: Pulse PSP's gantry and advert card target is a 16-bit R5G6B5 buffer and the GE truncates the 8-bit result to it,
so the track quad sees 5-bit red and blue and 6-bit green levels. Confidence 90 for the format (read live, two frames),
85 for truncation over rounding (the original's panel blue sits at the truncated level, below).** Found while hunting
the "systematic blue lift" of ours against Pulse PSP's race pairs: most of the blue-specific excess is the green `GO`
panel, 4 to 6 % of the frame, which ours drew 4 higher in blue than the original (11 or 12 against 8).

**Evidence.**

- PPSSPP v1.20.4 software renderer, `pulse-psp-usa.chd`, Metropia White grid state, `psp-ge-dump.py dump` twice (identical):
  every one of the 22 PRIMs into the 128 x 128 target (`FRAMEBUFPTR` `0x154000`, `FRAMEBUFWIDTH` `0x80`) has
  `FRAMEBUFPIXFORMAT` (`0xD2`) **0** (`GE_FORMAT_565`); the main target (`0`, 512 wide) and the two bloom targets (`0x110000`,
  `0x132000`) read 3 (8888). `DTE` (dither enable) is set on those prims but the four dither matrix registers
  (`0xE2` to `0xE5`) are **zero**, so the write is a plain truncation, not dither.
- The panel's modal colour in the six best pairs (R, G, B, `theirs.png`, the green panel after the release or the
  red one before): blue **8** in five of six (9 on Metropia), where ours drew **11 or 12** and the 5-bit expansion of the
  truncated level is 8. A rounding quantiser (tried first, `floor(c * 31 + 0.5)`) put the quad's blue at 13: wrong way.
- Not tested: the track textures' `CLUTFORMAT` (`0xC5`) in the dump, so whether any Pulse texture decode rounds differently is open.
- Ours after the change draws blue **8** (9 on Metropia) on all six; green still reads 2 higher than the original (77 against 75),
  not explained here (open below).

**Scope: every Pulse card, not only slot 8.** The 2026-10-18 `pulse-mount-11` measurement has the advert passes (slots 1 to 7) run into the
same 128 x 128 target as slot 8, and the GE dump above shows one target, so every Pulse advert card now goes through the truncation. Read on
three gantry pairs and on Outpost 7 White and Vertica White, whose frames also carry a non-gantry advert: no banding or colour shift
visible at 3x between before and after.

**What ours does now.** `oag_title::adverts::CardStore` replaces the `card_565` flag: `Rgba8`, `R5G6B5Linear` (HD) and
`R5G6B5Gamma` (Pulse). `SceneStore::Packed565Gamma` sets the shader overrides `packed_out` and `packed_gamma`;
`oag_shaders::target::pack_565_gamma` truncates the 8-bit value to its high 5, 6 and 5 bits and reads it back with the
high bits replicated into the low ones (`(v >> 3 << 3) | (v >> 5)`), in gamma space (the PSP does no sRGB decode).
Pulse PSP and PS2 share `oag_pulse::TITLE`, so PS2 carries it **inherited from PSP, not measured**. Test:
`pulse_gantry_card_holds_truncated_565_levels` (disc-backed, GPU; fails with the title's `card_store` set back to `Rgba8`).

**Result, 28 Pulse PSP pairs** (grid, zone and race shots, `ours.png` re-rendered on copies from each pair's recorded flags,
`theirs.png` kept; whole-frame mean of ours minus theirs, PIL RGB):

| | before | after |
| --- | ---: | ---: |
| mean blue bias, the six best pairs | +0.88 | +0.56 |
| mean absolute blue bias, all 28 pairs | 1.62 | 1.49 |
| blue stddev bias (ours flatter), six best | -0.62 | -0.27 |
| mean grey difference | every pair within -0.10 to +0.02 of its old value; 26 of 28 fall or hold |
| pairs without a gantry in frame (race shots, zone) | unchanged to the byte |

The claim "per-channel bias under 0.3 on R, G and B" is **false** for the six: after the card, blue is under 0.3 on two of them
(Tech de Ra Black -0.23, Talon's Black +0.11) and red and green are untouched (+0.4 to +0.6 on average). What remains is not blue-specific.

**Open, measured the same day.**

- With the GO board and the craft's plume box masked, the six pairs' bias is a uniform **+0.7 on all three channels**
  (R +0.73, G +0.75, B +0.73), not a blue lift: the plume and hull glow near the craft (white blob in the difference
  image on four pairs) and structured texture detail carry it. Flat regions agree exactly (63 to 65 % of the pixels flat in both
  frames differ by 0).
- **Pulse PS2:** `oag_pulse::TITLE` is one definition for both pressings, so PS2 carries the card format **inherited from PSP, not measured**.
  The one PS2 race pair (`pulse-ps2/moa-therma-white`) moves by 0.00 mean grey (13.12 to 13.12, RMSE 0.1539 both). To opt PS2 out, give it its own
  `Adverts` value with `card_store: CardStore::Rgba8`.
- The panel is drawn through the blend pipeline here, so the texel's alpha (about 0.97) scales the stored level; the original's
  panel prims have `ABE` 0. Ours' green reads 2 higher than the original's after the card and the opposite sign to what an
  opaque panel would give: the quad's own lighting or the card sampler is the next thing to read.
- The original's panel carries a fine 4 to 5 px pattern (blue 3 to 9, green 74 to 78) that ours' panel does not. The `GO` letters
  read 21 higher in blue and 12 higher in green in ours than in the original on Metropia White and the other way round on
  Talon's Black: the letters' fade phase at the captured tick, not the format.
- **Other titles:** HD already carries its own measured 5-6-5 (linear light, rounded). 2048 and Omega draw no Pulse-style card
  target; not checkable against this PSP read.

## Omega and 2048: the native board as a card (2026-11-10, `omega-gantry`)

**Wired:** both titles stand `321Go_2048.vex` (nodes `Three`, `Two`, `One`, `GO`, stripes) as a card on their
circuits' `billboard8` quad, through HD's existing card pass (`oag_raceplay::gantry::place_card`). The HD-lineage board
(`321Go_StartFinish.vex`) is **withheld, and the loader says why**: its digits are material curves, and the Vita and PS4
material containers' curves are unread (`omega-status.md`, "Adverts"; the 2026-10-26 attempt drew its static face).
**Retired the same day by the next section: the curve is in the `.vex`, and the board plays.**

**Census (2026-11-10, `data/extracted/vita/PCSF00007` and `data/extracted/ps4`).**

| | HD | 2048 | Omega |
| --- | --- | --- | --- |
| native board `321Go_2048.vex` | absent | 33,328 bytes, slot 8 on all ten native circuits | the same size, in `data00.psarc`; `Data/environments2048/<c>/TrackStartup.xml` names it in slot 8 on all ten (`altima`, `sol`, `park`, `square`, `arena`, `subway`, `bridge`, `cathedral` in `data04.psarc`, `tower`, `mall` in `data00.psarc`) |
| HD-lineage board `321Go_StartFinish.vex` | slot 8, 17 circuits | 13,584 bytes, the 16 HD-ported circuits | the same size, the HD circuits |
| slot 8 placeholder | `billboard8.gtf` | `textures/billboard8.gxt` (112 bytes) on nine of ten native circuits; **`park` ships none in the base package** | `texturesps4/billboard8.gnf`, `park` included |
| slot 7 art | `fx350_nomip.gtf` | `.gxt` | `.gnf` |

The earlier "2048 and Omega place no gantry" was a **spelling miss**, not an absence: `oag_mesh::gantry` matched `.tga`
and `.gtf` only. `is_slot_placeholder`, `mount` and the FX-350 match (`is_fx350_texture`) now take `.gxt` and `.gnf`
too (since then they compare the stem, and no spelling list remains) (`gantry/tests.rs`), and `Title::adverts` of both titles is HD's pass, inherited (`CardStore::R5G6B5Linear`, target
512x256, planes `0.5`/`5500`), with `gantry_boards` naming the one board each plays and its `assembly_ticks`.

**The card carries Omega's and 2048's slot 1-7 adverts too** (the same pass): on Omega's Vineta K the side cards now show
the Harimau logo card the shadPS4 frame shows (`omega-status.md` had them "dark teal with no logo": that was the `.gnf`
spelling of `fx350_nomip`). Not otherwise compared. On 2048 the same pass now draws the slot 1-7 cards on the HD-ported circuits
(Vineta K shows the Harimau card): inherited from HD, not compared against a Vita frame.

**Clock: see [2048's original countdown](#2048s-original-countdown-2026-12-16-2048-graffiti-gantry)**, which replaces the
chosen tick 73 this section was first wired with.

**Evidence: shadPS4 cannot show this card's face.** `scripts/shadps4-omega-countdown.py` walks Omega to Race Box, sets GAME
MODE to WipEout 2048 (one Right), takes Track Select's first circuit (Altima) and the first craft, and grabs frames across the
countdown (about 5.4 frames per second; the HUD's race clock shows the emulator runs at roughly 0.4x real time). Over the whole
countdown, 3 to 1 and the first `GO` second (frames 34 to 84, the race clock starting at about frame 56), **the board's
face is a blank white card in every frame**: no digit, no purple panel. The original's gantry body, struts, hazard stripes and
the mount's place in the frame are there. So shadPS4 gives the board's **position**, not its digits or phasing, as on Vineta K
(where only the pre-`3` blank face was captured).

**Pair and box.** `FEISAR_C1`-class craft in 8th place on Altima (ours with `--mode single_race --class venom --team
FEISAR_C1 --opponents --no-hull-shake`, 1920x1080, tick 100) against shadPS4's grid frame 40, the same camera, the same
circuit, the same grid slot. Box: the board's face, `180x37+830+255` at 1920x1080. Whole-box RMSE (normalised) against the
shadPS4 frame: **0.429 with the pass off (the 112-byte `billboard8.gxt` stub drawn raw: a cyan quad with a white glow) to
0.342 with the card** (tick 100; 0.341 at tick 200). The face reads purple with a white wipe bar on ours and white on theirs,
so this is the drop in a box whose theirs is blank, not a match of the digits: **do not read it as the countdown matched.**
The gantry frame sits within about 20 px of theirs (their outer bar starts at x 782, ours at 801). A whole-frame delta under
1 grey is noise; this box is not a whole frame.

**Played as a player would** (Altima, Omega and 2048, 1920x1080, `--camera-view far`): `3` at frame 50 and `2` at 100 sit
in a ring on a purple hex panel with side arrows; a white stripe wipes in between digits (frames 20 and 150), `GO!` shows from
tick 300 (on the first, chosen clock). Whether the wipe bars are the authored stripe nodes or the positional node-to-submesh mapping
(75, "Why node-to-submesh correlation is positional here", above) putting a stripe under a digit node is not settled: the
glyphs and the `GO!` read right on both titles.

**Per title.** **2048: ported** (`start_gantry_clock_inherit_ground_truth.rs`: ten native circuits, nine card, `park` no
surface). **Omega: ported** (Altima card; Tech De Ra and the default circuit withhold the curve board). **Open:** the
HD-lineage board on both (PS4 and Vita material curves), `park` on 2048's base package (the patch is not mounted,
`oag_2048::open`), the Zone and detonator boards, and the digits' phasing (needs a reference that draws the card: Vita3K for
2048, nothing known for Omega).

## 2048's original countdown (2026-12-16, `2048-graffiti-gantry`)

**The report.** White rectangles covered the digits of 2048's board while they changed.

**The original (Vita3K v0.2.1, EU v1.04, Queens Mall's grid, `vita-2048-pair.py --walk --event "2048 - Event 2" --burst 64`,
a frame every 0.15 s; confidence 80).** The board shows the sponsor logo, then each digit change is a soft white flash
over the digit's place: flash, `3`, fade, empty ring, flash, `2`, flash, `1`, then `GO!`. There is no solid block.

**The flash is authored**: mesh `polySurfaceShape3`, a `simpletextureandtexturealphauvoffsetscale` quad over a fade
picture, whose `uvOffset` the `.vex` keys flash at each change. Its programs output the picture's alpha
([`2048-material-params.md`](../formats/2048-material-params.md), "A blended surface covers by its own output alpha");
on the red lane the fade is white to its edges, which is the rectangle. Every mesh of the board joins its `.vex` node
by shape name, not by position, and carries its keys by the mesh object's hash, so the positional mapping of
"Why node-to-submesh correlation is positional here" is not what draws it.

**Phase (confidence 85, within the 0.15 s grab spacing).** The HUD's clock reads the release 6.98 s into the burst
(`TOTAL` minus its value, five frames agreeing to 0.03 s). Against it the original's flashes sit at release-157, -102 and -39
ticks, `3`, `2` and `1` at -139, -83 and -20, `GO!` on the release, then dark at +40 and +134. That is asset frame 0 on
tick 93 and HD's race-manager windows from the release ([`gantry-clock.md`](../ghidra/functions/ps3-hdfury-eu/gantry-clock.md)):
ours on those two rules shows the same picture at each of these ticks, the blink included. `GantryBoard::assembly_ticks`
is 180 for both titles and `raceplay::gantry::native_clock` sets HD's windows. The windows themselves are **HD's, not
read on 2048**; the capture covers the pre-lap one only.

**No cull on a node-driven board.** HD's board leaves out the draws beside the panel at frame 0. Here `Two` and `One`
start off the panel and slide on, so that cull removed them for the whole race; the card's own camera clips instead.

**FINAL LAP and the flag now play** off HD's lap windows (the file's beats are 9.333 and 12.333 s, above), drawn as
`FINAL LAP` and the chequered field. Not compared with the original: no 2048 capture of either.

**Omega: ported, phase inherited from 2048.** Omega plays the same file with the same title data and clock. Its builder
already gave every material the alpha lane, so its flash was never a rectangle. shadPS4 draws the card's face blank, so
its phase is not checkable there.

**Tests.** `adverts::tests::the_2048_board_keeps_its_late_digits_and_fades_its_flash` (culling the node board, or leaving
the blend on the red lane, turns it red), `start_gantry_clock_inherit_ground_truth` (the clock line and nothing parked)
and `native_2048_gantry_under_off_redraws_once_a_state` with Omega's (eight states).

## Omega and 2048: the HD-lineage board counts down off its `.vex` UV keys (2026-11-10, `omega-billboards`)

**This retires "withheld" in the section above.** `321Go_StartFinish.vex` now plays on Omega's HD circuits and on 2048's
HD-ported circuits, through HD's card pass and HD's clock (`gantry::place_card`, `hd_clock`), and a Zone race on either
title shows `321Go_Zone.vex`.

**Where the curve is (confidence 88).** Not in the `.rcsmodel`: the Vita and PS4 models carry static `uvOffset`/`uvScale`
and no Edge Animation clip. Each `Mesh` node of the `.vex` carries Pulse's texture-transform keyframe block behind a
material array at payload `+0x34`, and Omega's `Mesh_Update` (`0x0170c8b0`) samples it with `TexAnim_UpdateTransform`
(`0x0172ba00`) into a per-mesh instance `Billboard_ConstructResource` points the material's two uniforms at. Layout, the
instruction-level read and the census (19 `Mesh` nodes, 18 keyed, 800-frame loop):
[`ps4-omega-eu/billboards.md`](../ghidra/functions/ps4-omega-eu/billboards.md), "The UV keys". The `.vex` is byte-identical
on Vita and PS4, and both models join their 19 mesh objects to the 19 nodes by the hash at mesh object `+0x04`.

**Wired.** `oag_vex::vex::external_mesh_tex_transforms` reads the block; `oag_mesh::mesh::rcs::psp2::build_billboard`
(the Vita/PS4 branch of `gantry::build`, so every advert slot, as the engine's constructor does for every slot) gives each
keyed mesh an `AnimTrack::Psp`, reaching only a material that declares `uvOffset` or `uvScale`. A board
`Adverts::gantry_boards` does not list then plays HD's clock instead of being withheld.

**The clock.** Both executables' countdown entries zero the board 180 ticks before the release, and the race manager's
lap windows hold it, as on HD (read 2026-12-22, `ps4-omega-eu/gantry-clock.md` and `vita-2048-eu-v104/gantry-clock.md`
under `docs/ghidra/functions/`): frame 0 is tick 93. The green step `go_edge` finds (**asset frame 202**, HD's curve gives
203) no longer times it.

**Played as a player would** (Tech De Ra, `--camera-view far`, 1920x1080, Omega and 2048 each at ticks 100, 140, 185, 230
and 280): a blank red panel, then `3` on the left third, `2` in the middle, `1` on the right (the earlier digits fading to
a ghost), then a green panel reading `GO`. Reproduce with
`oag-game <source> --race --track <tech_de_ra track.vex> --no-audio --camera-view far --size 1920x1080 --screenshot out.png --ticks N`.
Not compared against the original: shadPS4 draws this card blank white, and no Vita frame was taken. On 2048 the panel also
shows a stippled triangle across one half of the quad, as other 2048 surfaces in the same frame do; not chased here.

**Zone (`321Go_Zone.vex`).** The board is each title's own substitution in a Zone race, read from both executables
(Omega `TrackStartup_Load` `0x01391130`, confidence 85; 2048 `TrackStartup_Read` `0x8121b688`, confidence 80,
[`vita-2048-eu-v104/track-startup-sound-bank.md`](../ghidra/functions/vita-2048-eu-v104/track-startup-sound-bank.md)). Its
`assembly_ticks` are 180, inherited from HD and not measured on either title (HD's board shows its first piece 178 ticks out,
[rpcs3-capture.md](../reverse-engineering/rpcs3-capture.md), "A third look", confidence 75); they were 210 until 2026-12-21, and both titles' own countdown entries read 180 ([2048](../ghidra/functions/vita-2048-eu-v104/gantry-clock.md), [Omega](../ghidra/functions/ps4-omega-eu/gantry-clock.md), 2026-12-22). Tech De Ra in `--mode zone` at ticks 100, 200 and 280 on both titles: a dark
panel on which the loop icon's light pieces assemble, as HD's Zone board is described above. Eight of its meshes ride UV keys.

**Per title.** **Omega: ported. 2048: ported**, each on its own `.vex` and `.rcsmodel`
(`start_gantry_clock_inherit_ground_truth.rs`: the clock line and that `3`, `2`, `1` and `GO` light different vertices, on
Omega's default circuit and Tech De Ra and on 2048's thirteen HD-ported circuits). **Open:** the
2048 Combat board (`321Go_2048_Combat.vex`): its file builds and
the substitution is read, and `Adverts::mode_gantries` lists each (`every_omega_mode_board_resolves_to_an_authored_vex`, `every_2048_mode_board_resolves_to_an_authored_vex` read them off the disc), but this engine has no `Mode` for Combat, so Zone, Zone Battle and Detonator are selected (`gantry_mode`); the digits' phase
against the original on either title; FINAL LAP and the chequered flag on the node-driven `321Go_2048.vex`.

## HD's `GO` at 0:26.8 in the Shield pairs is the pulse phase (2026-11-27, `hd-gantry-weaponbox`)

The `hd-shield-hit-flash` pair shows `GO` in the original and a bare board in
ours at race clock 0:26.8. **Not a missing hold.** Both play the pre-lap loop,
`[3.83, 5.25)` s, 86 ticks, which lasts until the first line crossing
(measured:
[gantry-clock.md](../ghidra/functions/ps3-hdfury-eu/gantry-clock.md#the-lap-0-window-live-parked-and-across-the-line-2026-11-27-hd-gantry-weaponbox),
confidence 92). Ours' capture is at tick 1883, 62 ticks into a loop, inside the
asset's dark span 59 to 67; rendered at ticks 1883 plus or minus 43, eight
apart, ours shows `GO` bright, grey and absent in turn. The pair records no
gantry time for the original, so `--gantry-seconds` cannot be set for these two
grabs; a re-grab through `rpcs3_hd_field.gantry_seconds` (as
`scripts/rpcs3-hd-pair.py` does) would pin it. Nothing was wired.

Omega and 2048: **not checkable** for the hold law here; it is read off HD's
`RaceManager_Update`, and neither executable's race manager was read for it.

## The FX-350 card's logo fades out (2026-12-01, `hd-chenghou-hoardings`, confidence 92)

**What a player sees.** The side boards beside the HD start gantry (the circuit's `billboard7`
quads, slot 7's `fx350.vex` card) showed the "FX-350 / Official A-G Racing League" logo for the
whole 4.5 s loop in ours; in the original the logo flies in, holds and fades away, so the end of
each loop is the plain teal board.

**The law.** The logo layer's material is `cf_fx350` (blended `SrcAlpha`/`OneMinusSrcAlpha`), and
its card program (`data/materials/billboards/cf_fx350.rcsmaterial`, fragment block `@0x310`) is

```text
TEX H0, uv unit0
MUL H0.xyz, H0, constantAmbientColour        taken as {1, 1, 1}
MUL H0.w,   H0, Constant1                    alpha = tex.a * Constant1
```

`fx350.rcsmodel` authors `Constant1` as 0 and its curve (duration 4.5 s) drives it with the
third channel ([billboards.md](../ghidra/functions/ps3-hdfury-eu/billboards.md), "The channel a
descriptor reads"): **1.0 to 3.3 s, 0.9 at 3.4, 0.6 at 3.5, 0.3 at 3.6, 0.0 from 3.7 s to the end**.
The card's clock is the scenery clock (billboards.md, "Every billboard slot but the gantry runs on
the scenery clock").

`constantAmbientColour` is **taken as `{1, 1, 1}`, not read for this material**: the card passes measured
([above](#hd-every-card-is-unlit-a-pose-matched-final-lap-pair-and-the-finish-2026-10-18-hd-cards-unlit)) are a
campaign race, whose slot 7 is `Blitzed_board` rather than `fx350`. Chenghou's right board, mean RGB
`29.4 90.9 100.8` in ours against `25.5 89.1 99.8`, agrees within 4 levels.

**The originals show it.** Phase is the pair's `world_clock_offset_s + race_clock_s` mod 4.5, as
read from RAM: Ubermall (0.81) and the Amphiseum (0.80) show the mark flying in, Tech de Ra (3.50)
logo and text, Sebenco Climb (3.66) the same barely visible, and Vineta K (3.81), Metropia (4.05),
Anulpha Pass (4.19) and Chenghou Project (4.29) a plain board.

**Wired.** `oag_mesh::mesh::rcs::layer_opacity` gives each `cf_fx350` slot whose curve carries
`Constant1` an `AnimTrack::Param` row and a glow-table entry of mode 35
(`PROGRAM_LAYER_OPACITY`); `mesh.wesl` multiplies the row's value into the colour alpha. The
gantry's own embedded `fx350` art is another material
(`simpletextureandtexturealphauvoffsetscale`) and is untouched. Test:
`adverts::tests::hd_cards_draw_something_into_their_targets` (logo whole at 3.0 s, faint at 3.6,
the card equal to the plain board at 4.0).

**Compare pairs** (13 HD race pairs, the same inputs, base build against this one): none worse than
the re-render noise (at most 0.01 mean grey), eight better. Mean grey over each frame: Sol 2 3.47 to
3.09, Vineta K 2.59 to 2.47, Anulpha Pass 4.97 to 4.87, Chenghou 2.05 to 1.94, Sebenco 3.93 to
3.87, Moa Therma 2.62 to 2.57. On the pixels that changed, the mean grey difference to the original
fell on every pair that moved (Sol 2 17.8 to 2.4, Vineta K 13.2 to 1.5, Anulpha 14.1 to 1.5,
Chenghou 15.0 to 4.6). Chenghou's right board `1332,320 243x100`: 6.86 to 2.31 (RMSE 0.056 to
0.013); its left board `590,320 220x100`, which has foliage in front, 12.12 to 10.14, and
foliage-free `690,330 120x90` 4.81 to 2.63. A phase inside the 3.4 to 3.7 s fade also carries the
0 to 3 tick presented lag.

**2048 and Omega: checked, differs.** Both ship `HD_Adverts/321Go/fx350.vex` and its
`.rcsmodel`, but the logo layer there is `cf_fx350_noalpha`, whose `.rcsmaterial` declares no
`Constant1` (it declares `uvOffset`, `uvScale`, `constantAmbientColour` and fog), and the model
records author only `uvOffset` and `uvScale`. Whether their logo fades by another route is not
read. The gate (shader `cf_fx350`, a `Constant1` channel) matches nothing on either.


## 2048's Park board is its screen quad (2026-12-25)

**Park's start-grid panel drew black; it is the gantry's board.** Park authors no `billboard8` quad. Its panel is
`videobillboard8` on `fc01_video_emissive`, which ours handed to the movie as cell 8. The executable's walk over the
track's textures (`FUN_81015006`, read, confidence 80; no capture of Park) tests the name for `billboard` and then
`billboard<N>` for `N` = 12 down to 1, so `videobillboard8` matches `billboard8` and takes the branch that stores the
gantry's surface pointer (`0x81519384`). It binds the same texture every other circuit's `billboard8` quad gets, so
the panel shows the countdown card that `TrackStartup.xml` names in slot 8. `oag_render::gantry::slot_number` now
reads `videobillboard8` as slot 8 and the video screens skip it. Red test first:
`wipeout_2048_park_plays_its_own_board`. All ten native 2048 circuits show a board at tick 100.

**The six native `trackZone` models bind it too** (`altima`, `bridge`, `cathedral`, `park`, `sol`, `subway`; a
census of the Vita archives' track models). Among the racing `track` models only Park does. So a Zone race on those
six now shows the Zone board on that quad where it played the Zone movie. That follows the load-time bind. The
executable's Zone, Zone Battle and Detonator updates (`FUN_812c4408`, `ZoneBattle_UpdateRacing`, `FUN_8117e9c2`)
later rebind the same pointer to the Zone texture, or to none on a native circuit, once a state at `+0x6e50` reads 1;
that state is unread, so ours keeps the board for the whole race.

**Omega: checked, applies.** Its executable has the same walk (`FUN_013bc180`,
[2048-status.md](../formats/2048-status.md), "Video screens"); its Park copy ships `billboard8.gnf`, and all 22
circuits show a board. **HD: not applicable**, it ships no `videobillboard` stub.

## 2048's black gantry boards were the quad, not the card (2026-12-13)

On Tower, Cathedral and Chenghou Project the card target held the right picture (`2`, `GO`, the
adverts) and the board on screen was black: the loader multiplied the `billboard8` quad by
Chenghou's black `NOVAColor` and by the other two's lightmaps. The quad's material,
`sign_emissive_glow`, reads neither
([rcsmaterial.md](../formats/rcsmaterial.md), "2048's `sign_emissive_glow`"). The same census:
16 HD-lineage circuits and nine native ones show a board; Park authors no `billboard8` quad (its
panel is the screen quad, above). Omega's Tower board is on `fc06_lambert_emissive`: it drew black until 2026-12-25, when
its GCN programs were read and the add they end on was applied
([rcsmaterial.md](../formats/rcsmaterial.md), "Omega's `fc06_lambert_emissive`").

## A tour grid that reads a bright `GO` over a faded one is the strobe's phase (2026-12-27)

Three tour grids (Pulse PS2 Edgewinter White and Gemini Dam Black, PSP Fort Gale White) show the
original's `GO` almost gone where ours is full white. **Both fade: the two pictures catch different
moments of one strobe** (confidence 85).

- **PS2, asset time against brightness.** From the grid's own grab state, stepping PCSX2 two frames at a
  time, reading the gantry's time (`0x006cf3c0` in that state) and photographing the board: it dims at
  asset times 4.16 and 4.91 s (screenshot lag of four frames taken off), ours at 4.12 and 4.88 s. Same
  low and high brightness (162 and 208 against 159 and 210 of 255, the board's box).
- **Ours reaches the same picture.** Edgewinter at tick 1876 (16 ticks before the pair's), Gemini Dam at
  1621 or 1701 (the pair is at 1725) and Fort Gale at tick 689 (one tick after the pair's, at the loop's
  seam, where the frame is the dim `3 2 1` ghost) look as the originals do.
- **Why the phase differs on the PS2.** The original's loop there lasted 2.162 s of HUD clock (the
  gantry time wraps with that period), ours lasts 126 ticks (2.1 s). The likely cause (not read on the
  PS2) is that it steps the gantry by its own frame, about 0.039 s, and resets only once it has read at
  or past 5.5 s, so the loop's length follows the frame rate. After a dozen loops the phase is anywhere. On the PSP the measured loop
  is 139 calls, the same as ours, and Fort Gale is one tick apart, inside the unread order of the reset
  and the draw.

Nothing is wired: matching a tour picture would fit the phase to one frame rate and one capture. The
board-box scores of these three places move with the phase of the grab, not with a fault.

## A track file's board

A track file names a mesh of its own as the board (`[art.start_board]`,
[track-file.md](../formats/track-file.md#the-board-over-the-start-line)). Nothing here is new to the card: the loader
gives the mesh a texture slot labelled `billboard8` (`oag_raceplay::foreign::art::start_board`), and slot 8's own path
does the rest: the card the host's default circuit names in its `trackstartup.xml`, the mode boards, the clock of
the title's family, the target. The quad's `v` is turned at load so the card's top row is up, and `flip_v` is not
applied to it. Only slot 8 of the manifest is read, and only when the file has a board. The simulation is not told.

| Host | What the board shows |
| --- | --- |
| Pulse PSP and PS2 | `3 2 1 GO`, then the lap loop, on the measured clock |
| HD/Fury, 2048, Omega | the title's card on the race manager's clock, Zone, Zone Battle and Detonator boards included |
| Pure | nothing, and a line in the loader report: its gantry is a model with a place in the world, not a card (`adverts` is `None`) |
