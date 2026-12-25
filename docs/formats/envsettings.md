# `.envsettings`: the light rig a Wipeout HD circuit authors

**33 files, plain UTF-8 text, `key=value` per line.** One per circuit and one
per reversed circuit, plus a front-end file that is a different thing. They
state the sun, the ambient, the fog and the tonemapper for the circuit they sit
beside.

Implemented in
[`oag_tables::envsettings`](../../crates/tables/src/envsettings.rs), read into
a race by [`oag_raceplay::load`](../../crates/raceplay/src/load.rs), drawn
through [`oag_mesh_render::mesh_render::Light`](../../crates/mesh-render/src/mesh_render.rs),
and checked against the disc by
[`envsettings_ground_truth.rs`](../../crates/tables/tests/envsettings_ground_truth.rs).

```sh
just psarc cat data/images/hdfury-ps3-eu-dec.iso:PS3_GAME/USRDIR/DATA00.PSARC \
    /data/environments/talons_junction/track.envsettings
just play hd --race --screenshot /tmp/hd.png --ticks 2
```

## Why it matters more than its size suggests

**The renderer's light rig was a stand-in, and this is what it stood in for.**
`crates/mesh/src/mesh.wgsl` said so in its own header: a fixed two-light rig
with invented directions - `(0.4, 0.8, 0.5)` and `(-0.5, 0.2, -0.7)`, weighted
`0.15 + 0.75 * key + 0.25 * fill` - chosen so that geometry reads clearly rather
than to reproduce the game's look. [`CLAUDE.md`](../../CLAUDE.md)'s rule about
not inventing what the assets already author applies directly, and on HD the
data is not even hard to find: it is plain text sitting beside the track file.

## The format

```text
"Lighting.Constant ambient color"=0.403922 0.392157 0.509804
"Lighting.Sky colour"=128 128 128 0
"Lighting.Sun color"=2.000000 1.827451 0.886275
"Lighting.Sun direction"=-0.777600 0.581520 -0.239110
"Fog.Fog Density"=0.001000
```

No sections, no escaping, no comments, no blank-line grouping. The key is
double-quoted and dotted; the dotted prefix (`Lighting`, `Fog`, `Water`,
`HDR and Bloom`) is part of the key rather than a section header, because there
is no section syntax and no leaf name repeats under two prefixes. The value is
one to four whitespace-separated numbers.

**Confidence 90** on the syntax and the key set: every line of all 33 files
parses, and the 32 circuit files share **34 keys**. Nothing here reads HD's
executable, so *what the original does with any value* is not decoded - the
names below are the file's own, not recovered ones.

### The 34 keys every circuit carries

| Group | Keys |
| --- | --- |
| `Lighting` | `Sun direction`, `Sun color`, `Sun specular scale`, `Constant ambient color`, `Sky colour`, `Sky rotation`, `Spotlight colour scale`, `Spotlight specular scale`, `Ambient false direction`, `Prelit ambient colour scale`, `Prelit ambient colour power`, `Prelit ambient false specular power`, `Prelit ambient false specular intensity`, `Enable dynamic lights` |
| `Fog` | `Fog Color`, `Fog Density`, `Alternate Fog Color`, `Alternate Fog Density` |
| `Water` | `Water distortion`, `Water plane height`, `Refract distortion` |
| `HDR and Bloom` | `Bloom adaption rate`, `Bloom adaption boost`, `Bloom from alpha contribution`, `Bloom from frame contribution`, `Bloom from frame exponent`, `Bloom horizontal size`, `Bloom vertical size`, `Tone adaption boost`, `Radial bloom Enabled`, `Radial Bloom angle`, `Radial bloom distance scale`, `Radial bloom rgb contribution`, `Radial bloom rgb exponent` |

Four more appear on some and not all, and are listed by the ground truth rather
than assumed away: `Tone darkening clamp` and `Tone maximum brightness` on 12
circuits, `Physical Sun direction` and `Use Lens Flare` on 29, and
`Enable spu vertex lights` on 4.

## Two number encodings, and only the formatting tells them apart

**A parser that reads every value as a `0..=1` float gets one key wrong by a
factor of 255.**

```text
"Lighting.Constant ambient color"=0.403922 0.392157 0.509804   <- normalised
"Lighting.Sky colour"=128 128 128 0                            <- bytes
```

Measured over all 32 circuit files, five keys are written with no decimal point.
Four of them are `0`/`1` flags - `Radial bloom Enabled`, `Enable dynamic
lights`, `Enable spu vertex lights`, `Use Lens Flare` - and the fifth is
`Sky colour`, whose range reaches 255. So the integer formatting *is* the type
tag, and `Value::is_integer` records it; `EnvSettings::rgba8` is a separate
accessor from `EnvSettings::vec3` for that reason, and each refuses the other's
shape.

## The sun direction is not a unit vector

Across the 32 circuits the length of `Lighting.Sun direction` takes **eight
distinct values**: 0.000, 1.000, 1.208, 1.784, 2.375, 4.743, 7.348 and 34.641.
Most circuits are unit and several are not, and **two circuits write a tiny
triple**: `tech_de_ra` `0.000040 0.000040 -0.000050` and `modesto_heights`
`-0.000030 0.000040 -0.000060` (and their reversed files), lengths of about
`1e-4`, which is the `0.000` above.

**A tiny triple is a direction, not an off switch (2026-10-20, `hd-scene-light`).**
`Scene_PrepareFrame` stores `Sun direction` normalised
([renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md), "`Constant ambient color`
(`+0x420`) is confirmed wired"), so the length is not an intensity and a short vector
points the same way a long one does. This reader had treated a length under `1e-3` as an
off switch, which sent both circuits to the stand-in rig and dropped their authored
ambient, prelit curve and specular along with the sun. Measured on the HD compare page
(mean grey difference, original against ours, 1920x1080, same state): **Modesto Heights
42.1 to 26.3, Tech de Ra 54.5 to 40.9**, the other eleven pairs byte-identical. The lit
stands, the sun shadows and the blue ambient on Modesto are the original's again; the
sun at zero was tried first (Modesto 38.3, Tech de Ra 42.2) and refused by the frame:
the original's stands and shadows on Modesto are sun-lit. `EnvSettings::direction`
answers `None` only below one quantisation step of the file's six decimals (`1e-6`), the
case where a normalise would be a NaN. Evidence:
`crates/raceplay/tests/hd_tiny_sun_direction_ground_truth.rs`.

## It is authored for a linear HDR pipeline, and this project's now is one

*(Heading updated 2026-08-19; the section below it is kept as the record of
why the magnitudes were once dropped.)* The HD race now renders into a linear
`Rgba16Float` scene target, shades at the authored magnitudes
([ADR-0026](../architecture/adr/0026-hd-authored-lighting-is-linear.md)) and
resolves through the **read** exposure - `scale = Tone maximum brightness -
min(Tone adaption boost * adapted luminance, Tone darkening clamp)`, the
executable's own arithmetic; see
[renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md#the-exposure-is-read-scale-on-the-resolve-not-a-tone-curve-2026-08-19).
The paragraphs below record the constraint as it stood, and still hold for
every non-HD title.

| Key | Brightest across the corpus |
| --- | ---: |
| `Lighting.Sun color` | **4.000** |
| `Lighting.Constant ambient color` | **3.000** |
| `Fog.Fog Color` | **1.852** |
| `HDR and Bloom.Tone maximum brightness` | 4.000 |

Values above 1.0 are only meaningful to a renderer that works in linear light
and tonemaps. This one is gamma-authoritative by
[ADR-0020](../architecture/adr/0020-gamma-authoritative-colour-space.md) and has
no tonemap stage, so a sun colour of 4.0 multiplied into an `Rgba8Unorm` target
clips everything past a quarter brightness to white.

**What is drawn, therefore, is the direction and the hue and not the
magnitude.** `mesh_render::Light::authored` divides the sun colour by its own
largest component - `(2.0, 1.83, 0.89)` becomes `(1.0, 0.91, 0.44)`, the same
warmth inside the range the target holds - and clamps the ambient. That
reduction is **this project's, not the disc's**, and the load report says so per
race:

```text
/data/environments/talons_junction/track.envsettings: sun [-0.78, 0.58, -0.24]
hue [1.00, 0.91, 0.44] over ambient [0.40, 0.39, 0.51] - the authored magnitude
(2.00) is dropped, this target having no headroom for it
```

**Measured, so that the reduction is a decision and not a hope**: on Talon's
Junction at the starting grid the share of pixels at full white goes from
**0.41 % to 1.13 %** and mean luminance from 22.7 % to 31.5 %. Applying the
authored magnitude raw instead of its hue is what the measurement exists to
stop.

That the file authors magnitudes above 1.0 at all is **evidence that
gamma-authoritative is the wrong model for HD specifically** - HD is an RSX
title that renders linear and tonemaps, where Pulse's GE blends stored bytes.
Recorded here rather than acted on: ADR-0020 is immutable, and superseding it
needs a reference frame from the running original, which nothing in this project
has.

## What is read and what is not

| Key | State |
| --- | --- |
| `Lighting.Sun direction` | **Drawn.** Normalised, a tiny triple included (the engine normalises it); only an all-zero triple has no direction |
| `Lighting.Constant ambient color` | **Drawn**, clamped to `0..=1` |
| `Lighting.Sun color` | **Drawn at the authored magnitude** into the linear scene target, per [ADR-0026](../architecture/adr/0026-hd-authored-lighting-is-linear.md); the "hue drawn, magnitude dropped" reduction above is retired |
| `Lighting.Sky colour` | **Drawn**: the sky cube's vertex colour, `byte / 255`, in linear light - **measured**: the original's six sky draws carry the authored bytes unchanged as `COL0`, the fragment program is `tex * COL0`, the faces are sRGB-decoded on fetch, and the live scene target reads `texel * (byte/255)^(1/2.2)` on four circuits (255 gives x1.00; the earlier `byte / 128` fit and its "x2 at 255" were the race-start exposure, not the sky) - [renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md#the-sky-law-read-off-live-draws-byte--255-in-linear-light-the-factor-of-two-was-not-the-skys-2026-10-08-hd-sky-law). The fourth byte is 0 on every circuit read live and is written to the scene's alpha |
| `Lighting.Sky rotation` | **Drawn**: the sky cubemap is turned by it, about the vertical. Degrees is the corpus's own unit - 180 and -40 survive no radian reading - and the sign and axis are this project's choice, said per race in the load report |
| `Fog.Fog Color`, `Fog Density` | **Drawn, on the curve read out of the circuit materials' own fragment microcode**: `f = exp(-(density * view_depth)^2)`, the colour lerped in by `f`. See [renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md#the-race-fog-curve-is-read-out-of-the-circuit-materials-own-microcode). What is *not* read is how the engine fills the shader's coefficient from `Fog Density`; the authored value is passed through unscaled and judged against an rpcs3 reference frame |
| `Fog.Alternate *` | Read, unused - the original selects it per chunk by render flag `0x20` (measured 2026-10-07, [rcsmaterial.md](rcsmaterial.md)), not wired |
| `HDR and Bloom.*` | **Drawn** (2026-08-19): the whole non-radial chain - gate, adaptation fade, blurs, exposure - runs on the read formulas in `oag_post::hd_bloom`, every key's field pinned by the executable's own settings registrar. Still unused: the `Radial bloom *` set (read in [zone-frame.md](../ghidra/functions/ps3-hdfury-eu/zone-frame.md#the-radial-pass-drawn-only-behind-a-craft-out-of-the-race): in a Zone or Detonator race it draws only behind a craft out of the race; `Radial bloom Enabled` is `0` on every circuit but `zone_1`, census 2026-10-07) and `Bloom feedback` (authored by no circuit) |
| `Water.*` | Read, unused. No water surface is drawn |
| `Lighting.Prelit *`, `Spotlight *`, `Ambient false direction` | Read, unused, and undecoded - what "prelit ambient false specular" means is not established |

**The asset viewer is deliberately not lit by this**, the same way it is
deliberately unfogged: `just view --mesh` and `--track` bind `Scene::off` and
draw through the stand-in rig, because the viewer's job is to show what is on
the disc clearly rather than as the circuit stages it. The authored rig reaches
a race and nothing else.

## The front end's files

Seven more files under `data/fe/` light the front end's models: `fe.envsettings`,
`fe.fury.envsettings`, their `.track` and `.medal` variants. They author the same `Lighting.`,
`Fog.` and `HDR and Bloom` keys as a circuit's, and the executable loads one by front-end style
into a block of the front end's own
([front-end-model-lighting.md](../ghidra/functions/ps3-hdfury-eu/front-end-model-lighting.md)).
Ship Select's craft is lit by one of them (`fe.fury.envsettings` or `fe.envsettings`, by style; Omega's `fe.EnvSettings`), read through the reader a circuit's file takes (`oag_raceplay::authored_light`); the other screens' models and the `.track` and `.medal` variants are not read.

## The one file that is not a lighting file

`/data/fe/fury.envsettings`, 436 lines, with `Feedback`, `Equaliser` and
`Music Pulse` keys for the Fury front end. It parses through the same reader and
shares almost nothing else; the ground truth names it rather than filtering by
line count, so that a *second* non-circuit file shows up as a failure instead of
being quietly absorbed.

## Where the executable touches this, located and not read

Recovered 2026-08-18 with Ghidra open on `EBOOT.elf` and
[`scripts/ps3-toc.py`](../../scripts/ps3-toc.py), which resolves each function's
own TOC rather than the one Ghidra picks for all of them - see
[`memory.md`](../ghidra/functions/ps3-hdfury-eu/memory.md), because 59 % of
TOC-relative loads otherwise land on a real string that is not the one the code
loads.

| Address | What names it |
| --- | --- |
| `0x003a83d8`, `0x003a9520` | `"Lighting.Sky colour"` and `"Lighting.Sky rotation"` |
| `0x003f3fb0` | `"sky.gtf"`, `"skycube"` and `"Data/Tex/ZoneSky.gtf"`, all three |

**Nothing is renamed on the strength of that**, per
[`CLAUDE.md`](../../CLAUDE.md)'s rule: naming a function needs more than knowing
which strings it mentions, and below 50 confidence the hypothesis is written down
instead of dressed up as a name. `0x003f3fb0` is a large per-race setup function
that also builds pads and cameras; which part of it loads a sky is unread.

Two things the string sweep turned up that this page's key list does not have:

- **`"Lighting.Debug.Draw sky"`** - a debug toggle, so the sky is drawn through
  something switchable and separately named.
- **`"%s.Lighting.Sky reflection colour"`, `"%s.Sky horizon colour"` and
  `"%s.Sky zenith colour"`** - `%s`-prefixed, so there is a **second, prefixed
  key namespace** these settings are read through, and it is not the flat one the
  33 files on the disc write. What supplies the prefix is unread.

### The prefixed namespace covers fog too, and one lookalike is not fog at all

Swept 2026-08-18. `"%s.Lighting.Fog colour"`, `"%s.Lighting.Fog density"`,
`"%s.Lighting.Alt Fog colour"`, `"%s.Lighting.Alt Fog density"`,
`"%s.Lighting.Track Fog colour"` and `"%s.Lighting.Track Fog density"` sit at
`0x007b24d8`-`0x007b2568` and are all named by one function, `0x003d0b98`. So the
prefixed namespace is not a sky-only thing: it covers the same fog values these
files write flat, and it carries a **`Track Fog` pair no file on the disc
writes**.

**`"%s.sections[%d].fogStart"`, `"fogLength"` and `"fogExponent"`
(`0x00788cc8`-`0x00788d08`) are not this file's fog and not the race's.** They
read exactly like the fog curve anyone would go looking for, which is why they
are named here: their neighbours in the same key block are `effectMode`, `fovy`,
`duration`, `dofStart`, `dofStrength`, `dofFactor`, `focusStart` and `focusEnd`,
and the `.cpp` name immediately after them at `0x00788e58` is
`BackgroundController_Item.cpp`. They belong to the **front end's background
camera flythrough**, a per-section rig with depth of field, and have nothing to
do with a circuit.

## Open

- **What the original does with any of it.** Every name here is the file's own.
  No handler has been read, and nothing has been checked against a running
  frame - the ceiling the [confidence rubric](../reverse-engineering/confidence-rubric.md)
  puts on a static reading.
- ~~**Whether the sun direction's length is an intensity.**~~ Closed 2026-10-20: the engine
  stores the direction normalised, and the frame agrees (a tiny triple lit as a normalised one
  matches Modesto Heights, above).
- **The sky is drawn now, and `Sky colour` still is not understood.** HD's
  circuits author **no `Skycube` node** - class `0x3c6` is in the class table
  and zero nodes carry it - and the sky is `sky.gtf` beside the track, a
  six-face **cubemap** [`gtf::Texture::face_to_rgba`](gtf.md) decodes.
  `oag_mesh::mesh::sky_cube` builds it into a camera-centred cube whose quads
  sample each face exactly where the RSX's own cubemap addressing would, drawn
  through the same `Depth::Sky` path as Pulse's authored `Skycube` mesh; the
  picture is the disc's and the cube is the geometry a cubemap defines for
  itself. `Sky rotation` turns it (see the table above). What `Sky colour`
  does is now read: it tints the sky cube, see the row above.
- **The fog curve is read**, out of the circuit materials' own fragment
  microcode rather than the executable's `fogFactors` blocks (which turned out
  to be the front end's): `f = exp(-(coefficient * view_depth)^2)`, the
  coefficient and the fog colour patched together into one `float4` the shader
  interface itself names `fogColour` - a `~crc32` preimage. The census and the
  instruction listing are in
  [`renderer.md`](../ghidra/functions/ps3-hdfury-eu/renderer.md#the-race-fog-curve-is-read-out-of-the-circuit-materials-own-microcode).
  **Still open**: whether `fogColour.w` is `Fog.Fog Density` unscaled - the
  race passes it through unscaled and says so. Matched-camera grid stills on Talon's
  Junction and on Sol 2 (the heaviest genuinely authored density, 0.002) show no
  distance-graded haze by eye in either image (2026-09-13, confidence 55: weakly favours
  fog being off or imperceptible in that race type). (What selects the `Alternate` pair is
  now measured, below.)
- **`Alternate Fog Color` and `Alternate Fog Density`**, on every circuit. **Measured
  2026-10-07 (`vineta-k-fidelity`)**: the pair is patched into the fragment programs of one
  contiguous group of draws in a frame (Vineta K's scenery beyond the tunnel glass, 36 of 273
  draws at the tunnel pose, a few runs on the start straight), the rest using the primary pair
  - `Alternate Fog Color` `0 0.031373 0.031373` and `Density` `0.0045` exactly. What selects the
  group is **the chunk's render flag `0x20`** (2026-10-07, `hd-glass-opus`: both fog publishers test it,
  and 35 of 35 alternate-fog draws are `0x20` chunks, 76 of 76 primary-fog draws are not); not wired; see
  [rcsmaterial.md](rcsmaterial.md#vineta-k-against-a-draw-capture-the-start-lines-light-bars-the-seas-real-inputs-and-the-alternate-fog-2026-10-07-vineta-k-fidelity).

## Wipeout 2048 authors the same shape under different key names

Every base and DLC circuit ships a `track.EnvSettings` (capitalised
differently, read case-insensitively the same way every other sibling-path
lookup in this project is) in the identical `"Key.Subkey"=float [float...]`
syntax - no format change, so `oag_tables::envsettings::EnvSettings::parse`
reads it unmodified. **The key names differ, confirmed from the executable's
own registrar rather than guessed from the file**:
`Environment_RegisterLightingSchema` (`0x810175fc` in
`vita-2048-eu-v104/eboot.elf`, confidence 85 - see
[lighting-schema.md](../ghidra/functions/vita-2048-eu-v104/lighting-schema.md))
binds every key a `track.EnvSettings` can carry, and the ambient and sun
terms are spelled differently from HD's:

| HD | Wipeout 2048 |
| --- | --- |
| `"Lighting.Constant ambient color"` | `"Lighting.Constant ambient colour"` |
| `"Lighting.Sun color"` | `"Lighting.Sun diffuse colour"` (plus a separate `"Lighting.Sun specular colour"`, an RGB term where HD has only a scalar `Sun specular scale`) |
| `"Lighting.Sun direction"` | Same key, unchanged |

Before this was found, `envsettings_light` read HD's keys against every
title's file indiscriminately, so a Wipeout 2048 race always reported *"no
usable sun direction, colour and ambient; lighting with the stand-in rig"* -
not because the file was missing or malformed, but because none of its real
keys matched the constants being asked for.
[`oag_tables::envsettings::PSP2_AMBIENT_COLOUR`](../../crates/tables/src/envsettings.rs)
and `PSP2_SUN_DIFFUSE_COLOUR` are 2048's own spellings, and
`crate::race::load::environment::envsettings_light` picks between the two
key sets on whether the circuit's geometry is `psp2` (`mesh::rcs::psp2::is_psp2`).
A race now reports, for example:

```text
Data\art\published\environments\altima\track.envsettings: sun [-0.16, 0.56, 0.81]
colour [2.00, 1.80, 1.70] over ambient [0.15, 0.25, 0.38], prelit 1.0*lightmap^1.0,
specular x0.00 - 2048 authors no equivalent prelit or specular keys, so both stay
at the identity
```

**Omega's files add `"Lighting.Sun diffuse intensity"`** (and `Sun specular
intensity`), which 2048's carry none of: **checked, differs**. The executable
multiplies the diffuse one into the diffuse colour where the light is built (default
1.0), so Omega's sun is the product, now read
([sun-intensity.md](../ghidra/functions/ps4-omega-eu/sun-intensity.md)). The specular
pair is read on Omega too (2026-11-16, `panelmap-sun`): `Sun specular colour` times
`Sun specular intensity` fills `mesh_render::Light::sun_specular`, which only the panel-map road's
sun lobe reads; 2048 stays unwired for the reason below.

**2048 additionally authors a literal `"Lighting.Sun color"` key, spelled
exactly like HD's, and it is deliberately not wired as the diffuse term.**
The registrar binds it to its own field, distinct from `Sun diffuse
colour`/`Sun specular colour` - not a parser alias - but every consumer-search
technique this pass tried either found nothing or was inapplicable to this
binary's addressing mode for that field (see
[lighting-schema.md](../ghidra/functions/vita-2048-eu-v104/lighting-schema.md)
for the full account, including why an absolute-address xref check is blind
here). Five of the 14 sampled circuits carry the exact value the registrar's
own compiled-in default initialises the field to, which is corroborating,
not conclusive, evidence that the shading path does not read it. Wiring it
as a light-rig colour on the strength of its name alone is exactly the
"plausible-looking stand-in" `CLAUDE.md` warns against - it stays unwired
until a real consumer, or the confirmed absence of one, is found.

**On 2048 `"Lighting.Sun specular colour"` is left unwired too, for a different
reason: a shape mismatch, not an unresolved key** (Omega reads it into a separate RGB field,
`Light::sun_specular`, because its panel-map road has a consumer; 2048 has none). `mesh_render::Light::authored`
takes a scalar `specular_scale`; 2048 authors a full RGB term. Reducing it to
a scalar (a luminance, say) would be this project inventing a blend the disc
never specifies, so it is left absent - the same as a missing key - rather
than approximated.

## Wipeout 2048 fog: the authored colour and density, with HD's curve inherited

2026-10-06, `2048-sky-fog`. 2048 authors one `"Lighting.Fog colour"` key of
**four** numbers (colour, then a fourth: 0.0001 to 0.0021 on every circuit
that has one) where HD authors `Fog.Fog Color` and `Fog.Fog Density`. Evidence
the fourth is the same quantity as HD's density: the shader interface of both
titles names one `float4` `fogColour` ([gxp.md](gxp.md)), HD's microcode takes
its coefficient from that vector's `w`, and the shared circuits agree in order
of magnitude (Anulpha Pass 0.0004 in both). They are not equal everywhere
(Sol 2: 0.002 in HD, 0.001 in 2048; Talons: 0.001 vs 0.0009), so it is a
retuned value, not a copy.

`environment::envsettings_fog` reads it on the `psp2` branch and hands the
renderer the same `exp(-(density * view_depth)^2)` curve HD uses. **That curve
is inherited, not measured**: 2048's fragment programs are USSE and the fog
term in them is unread (gxp.md's `cf_alpha4glow` note is at confidence 45), so
this is the "unmeasured titles inherit Pulse's rule" fallback, labelled
`INHERITED` in the loader report. No confidence score. At these densities the
haze is faint (altima, w = 0.0002: 0.04% at 100 units, 0.4% at 300), which
matches HD's own finding that its fog is near imperceptible.

`Fog Alternate Color` (four numbers, as `Fog colour`) fogs the track meshes named `wohdsecondaryfog`; only Vineta K's DLC1
copy has any, and its glass target draws them with it
([refraction-pass.md](../ghidra/functions/vita-2048-eu-v104/refraction-pass.md), "The alternate fog").

Authored and **left unread**: the `Fog Region Colour Override 0..11` and
`Fog Region Transition Distance 0..11` ladder and `Fog Default Transition
Distance` (the original picks a region by placed box volumes and blends over the
transition distance,
[lighting-schema.md](../ghidra/functions/vita-2048-eu-v104/lighting-schema.md),
"The fog table is `FogController`'s"; ours draws the default only),
`Fog sun colour`/`direction` and `Depth Fog Offset RecipRange` (0, 0.01 on every
circuit). The `HDR and Bloom`-shaped keys (`BloomFactor`, `BloomGate`,
`Exposure*`) were read off the executable on 2026-10-26 and are **drawn since
2026-10-26** (`2048-exposure-wire`): the race composite's exposure, adapted per
frame to `ExposureScale` over the mean luminance the gate writes, clamped at
`ExposureMax`, at `ExposureSpeed` per frame; `BloomGate` is the bloom gate's
threshold and `BloomFactor` the bloom's weight in the composite
(`oag_post::wo_composite`, `oag_tables::envsettings::EXPOSURE_SCALE` and its
four siblings), see
[exposure.md](../ghidra/functions/vita-2048-eu-v104/exposure.md). A DLC
circuit's values come from the pack's copy of the file, not the one inside
`data.psarc` (Vineta K: 0.5 / 8 / 0.05 against 0.6 / 12 / 0.05, read live), and
ours reads them so, as it does every file of a pack's circuit
([archive-mount.md](../ghidra/functions/vita-2048-eu-v104/archive-mount.md), "A DLC pack's circuits shadow the
base"). Pinned per base circuit by
[psp2_sky_fog_ground_truth.rs](../../crates/raceplay/tests/psp2_sky_fog_ground_truth.rs);
the drawn values by `vita_2048_lighting_ground_truth.rs` (Altima) and
`vita_2048_hud_event_ground_truth.rs` (Vineta K, the pack's copy).

**Omega: ported.** Omega's `track.envsettings` carries the same
`Lighting.Fog colour` bytes (altima: `[0.13, 0.11, 0.16]` at 0.0002, identical)
and the same `GeometryKind::Ps4` branch reads it, so the fog is drawn there
too, inherited the same way. Omega's sky is a six-face cube
(`skycube_altima_1..6.gnf`, 12 triangles) rather than 2048's panorama dome, and
its `Sky rotation` is its own value (altima 156.814 against 2048's 145); the
dome turn applies to it through the same function.

## Wipeout: Omega Collection: the Nova triple and the `Tonemap` block

2026-10-02, `omega-lightmap`. Omega's `.EnvSettings` is 2048's spelling
(`Constant ambient colour`, `Sun diffuse colour`) with two additions the
executable registers (`FUN_015c1f20`) and this crate now reads:

- `"Lighting.Nova prelit scale bias power"` - **three scalars**, not HD's
  per-channel vectors. The circuit pixel shaders compute `scale *
  pow(lightmap.rgb, power) + bias`; a file that omits it keeps the
  executable's `(1.4, 0.2, 1.5)`. 88 of 97 files author it
  ([`NOVA_PRELIT`](../../crates/tables/src/envsettings.rs)). Evidence:
  [lightmap-prelit](../ghidra/functions/ps4-omega-eu/lightmap-prelit.md).
  **2048 writes the same key as four numbers** (`1.0 0.2 1.0 0.0`), a four-float
  field whose first three the programs read; ours reads the first two of either
  shape on 2048 ([lighting-schema](../ghidra/functions/vita-2048-eu-v104/lighting-schema.md),
  "`Lighting.Nova prelit scale bias power` is four floats").
- `"Tonemap.*"` and `"TonemapHDR.*"` - ten keys each (exposure
  minimum/maximum/response/time, luminance and source-colour end a/b
  coefficients, start and end angle), read whole by `EnvSettings::tonemap`.
  Consumer and law: [tonemap](../ghidra/functions/ps4-omega-eu/tonemap.md).
- `"Bloom.*"`, with `"BloomHDR.*"` and, in the patch, `"BloomVR.*"` - the bright pass
  (threshold, offset, scale, power, alpha scale) and `Blend factors`, four numbers
  (three under `BloomHDR`), read by `EnvSettings::bright_pass`. Not HD's
  `HDR and Bloom.*`, which Omega's registrar never names.
  Every circuit file authors `Bloom.*` whole; drawn by `oag_post::omega_tonemap`
  ([tonemap](../ghidra/functions/ps4-omega-eu/tonemap.md), "The bloom chain").

## See also

- [hd-status](hd-status.md) - the format layer across the whole disc
- [gtf](gtf.md) - the textures, including the sky cubemap that is refused
- [rcsmodel](rcsmodel.md) - the geometry this lights
- [skycube](skycube.md) - how Pulse authors a sky, which HD does not
- [lighting-schema](../ghidra/functions/vita-2048-eu-v104/lighting-schema.md) -
  the registrar this page's 2048 section is read from
- [ADR-0020](../architecture/adr/0020-gamma-authoritative-colour-space.md) - the
  colour-space decision this file argues against for HD
