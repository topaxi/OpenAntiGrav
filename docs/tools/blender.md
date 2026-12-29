# The Blender add-on: author a track, export it, race it

**Status: built (2026-10-12); the art section since 2026-10-29.** Blender 4.2 or later; developed and tested on 5.2.2 LTS, headless; `just blender-fixtures` passes on 5.3.1 (2026-12-22).
The add-on writes this project's own track format ([track-file.md](../formats/track-file.md),
[ADR-0063](../architecture/adr/0063-the-own-track-format-is-glb-plus-a-toml-manifest.md)) and
nothing else: every field it writes is a field the format defines. Where it derives a value
the author did not give, the derivation is **chosen, not measured** and listed below.

Source: `scripts/blender/oag_track/` (an extension: `blender_manifest.toml`, plain Python, no
dependency). It lives under `scripts/` beside the other tooling; the format code (`trackfile.py`,
`derive.py`, `f32.py`) imports no `bpy`, so it can be read and tested without Blender.

## Install

1. Zip the folder: `cd scripts/blender && zip -r oag_track.zip oag_track`.
2. Blender: Edit > Preferences > Get Extensions > Install from Disk, pick the zip.
3. The panel is in the 3D view sidebar (N), tab **OAG**.

Check the manifest without installing anything: `blender --command extension validate scripts/blender/oag_track`.

## Author a track

Everything in the scene that is **tagged** is exported, and nothing else. A tag is the custom
property `oag_kind` on the object (the panel's buttons set it; so does adding the property by hand).

| `oag_kind` | Object | What it becomes |
| --- | --- | --- |
| `spline` | a closed (cyclic) Curve, or a Mesh of baked points | the AI line / racing spline: one record per sampled point |
| `racing_line` | a closed Curve beside a spline (`oag_path` = the spline's index, default 0) | that spline's `racing_line` offsets, [hand-editable](#the-racing-line) |
| `floor`, `wall`, `reset`, `mag_floor`, `cage`, `track_wall` | a Mesh | a collision node of that kind, triangulated, transforms baked |
| `start` | an Empty: +Y forward, +Z up | the start slot |
| `speedup`, `weapon` | an Empty: X lateral, +Y forward, +Z up | a pad |
| `trigger` | an Empty named `oag/triggers/<name>`: X lateral, +Y forward, +Z up, its box in **Box min** / **Box max** | a trigger volume a simulation mod hears craft enter and leave |

The six collision kinds and the five above are the whole list: the format has no `scenery`
kind (a reader refuses an unknown tag by name). An **untagged** mesh that renders is **art**
(see [Art](#art-meshes-textures-the-sun-and-baked-light) below); fog, point lights and scenery
animation are not in the format
([what it carries](../formats/track-file.md#what-format-1x-carries-no-field-for)).
An untagged object hidden from render (`hide_render`) is not part of the track.

Steps (the same ones `scripts/blender/roundtrip.py loop` runs headless):

1. Draw a **cyclic Curve** (Bezier or poly, any number of control points) and tag it `spline`.
   In the panel set *Spline points* (default 64), *Half width* (default 20) and *AI line
   fraction* (default 0.6). The add-on samples the curve evenly by arc length.
2. **Build Floor and Walls** makes a tagged `floor` mesh and a `wall` mesh (inner and outer,
   *Wall height* default 15) along the spline. Edit or replace them: any tagged mesh works,
   and nothing requires them to follow the spline.
3. **Add Start** puts the start slot 154 units behind spline point 0 (see below); move or
   rotate the Empty to place it elsewhere.
4. **Add speedup pad** / **Add weapon pad** put a pad on the spline point nearest the 3D
   cursor. The pad's box (`oag_min`, `oag_max`, in the format's pad-local axes lateral, up,
   forward) defaults to the disc's own volume of that kind (measured off Pulse PSP's circuits: speedup 9.55 lateral by 8.72 forward, weapon 9.89 square; `derive.PAD_BOXES`), so the boost and pickup fire where a disc pad's would.
5. Set the track id, title, **Runs on**, **Offered on** and notes at the top of the panel, then **Export OAG Track**
   and choose `name.track.toml`; `name.glb` is written beside it.

### What the add-on derives (chosen, not measured)

All of it follows `crates/trackfile/src/fixture.rs`, in `f32`, so a flat loop authored here
matches what that generator would write.

| Field | Rule |
| --- | --- |
| Spline `pos` | the curve sampled at equal arc length, around the ring |
| `tangent` | the unit chord from the previous point to the next |
| `lateral`, `down` | `lateral` = unit(tangent x world up); `down` = -up, with up = lateral x tangent (the lateral axis stays level, up follows a slope; **banking is not authored**) |
| `progress` | cumulative gap over the total, 0 at point 0 |
| `half_width`, `ai_bound` | the object's half width; AI bound = -/+ half width x AI fraction |
| `racing_line` | computed by default (minimum curvature inside the AI bound), or read off a racing-line curve you edit; see [The racing line](#the-racing-line) |
| `section`, `flags`, `light_scale` | `0xff`, 0, 255 (`light_scale` lowered under art when the spline sets *Cover light*, see [Art](#art-meshes-textures-the-sun-and-baked-light)) |
| path `entry`/`exit`, junction | `0`/`0` and one junction `[0, -1]` -> `[0, -1]`: a single closed loop |
| `max_spacing` | the largest gap between neighbours |
| Start slot | 154 units back along the ring from point 0, level, facing along the line. The race puts the **lap line** 154 units ahead of the start slot (`oag_race::Course::START_LINE_ADVANCE`), so spline point 0, the curve's first control point, is the lap line |
| Pad matrix | the Empty's unit basis in rows (lateral, up, forward) and its position; scale is ignored, the size is the box. A trigger's the same |
| Mod properties | every custom property `mod_<name>` on a pad or trigger Empty, a spline object, or the scene, as `<name>` ([track file](../formats/track-file.md#properties-and-triggers-for-simulation-mods)): a number as its `f32`, a bool as 1.0 or 0.0; a string or an array refuses the export naming the object and the key. Import writes them back as `mod_*` properties |
| Track id | the scene's id, else the scene name slugged |
| `track.host` | the scene's **Runs on** (`oag_track_host`: `none`, default, or one of the five title slugs): the title whose disc the art's host textures and sky resolve from; export refuses `none` when the art borrows ([ADR-0076](../architecture/adr/0076-a-track-file-carries-its-art-as-an-optional-section.md) decision 13). Import refuses an unknown value |
| `track.air_seconds` | the scene's **Seconds in the air** (`oag_track_air_seconds`), 1 to 60; 0 writes no key (the game's own rule) |
| `track.titles` | the scene's **Offered on** (`oag_track_titles`), comma-separated slugs; empty writes no key (every title) |
| `[art.skybox]` | the Art panel's **Own sky** (`oag_skybox`): **Gradient** with **Zenith** and **Horizon** (scene-linear colours, `oag_sky_zenith`, `oag_sky_horizon`) and six **Face** images (`oag_sky_face_0..5`, cubemap order `+X, -X, +Y, -Y, +Z, -Z`; empty draws the gradient). Each image becomes a texture row like a material's. Not with **Sky** (the host form); export refuses both ([ADR-0076](../architecture/adr/0076-a-track-file-carries-its-art-as-an-optional-section.md) decision 14) |

"Tiles", "AI line" and "start grid" in other tools map to fields that exist here: the pad lists,
the spline with its `ai_bound`/`racing_line`, and the start slot (the engine lays its own grid from it).

Axes: Blender is Z-up, the format Y-up, `(x, y, z)_blender = (x, -z, y)_format`. A permutation and a
negation, so exact `f32` values and winding survive in both directions. Mesh transforms are baked
into the vertices on export (`matrix_world`; an identity transform is not multiplied, so bits do not move).
A mesh over 65,535 vertices is split into several collision meshes of one node, because the format's
indices are `u16`.

## The racing line

`racing_line` is one number per spline point: a signed distance **along that point's own
`lateral` axis, positive to the driver's right**, from the spline point (the centre) to
the line the AI aims at (`oag_vex::track::Sample`, `oag_raceplay::spline::racing_line`:
the driven point is `pos - lift * down + racing_line * lateral`). The AI corridor
(`ai_bound_left`, `ai_bound_right`, also offsets along `lateral`) is cut around that line,
and Pulse's loader forces it to straddle the line by at least 0.1
([track.md](../formats/track.md#the-curve), "the load pass"). Before 2026-10-29 the add-on
wrote 0 here, so opponents took every bend down the middle. (Pulse's own circuits mostly
author 0 too, [track.md](../formats/track.md#wipeout-2048-authors-version-0x107-and-the-control-point-shrank-to-96-bytes);
a line off the centre is this add-on's own choice, not something the discs show.)

**Default: computed at export (chosen, not measured).** A spline drawn as a Curve gets the
minimum-curvature line inside its AI corridor, unless the spline's *Compute racing line*
(`oag_auto_racing_line`) is off, which writes the centre as before. The method is in the
docstring of `scripts/blender/oag_track/racing_line.py`: the sideways second difference of the
driven line over the square of its gap, integrated along the line (gaps re-measured on the
line itself, six fixed rounds), minimised inside the **middle 40 percent of the corridor**
(the box: 30 percent of the corridor's width in from each bound, never under 0.1) by an active
set over a sparse banded solve. Pure Python, no numpy, fixed order over doubles,
offsets rounded to `f32` at the end, so the same scene gives the same bytes on every machine.
A ring of more than 64 points is solved on every `m`-th point and joined by a cyclic cubic
(the sampled polyline has a kink at every vertex, which a minimiser would otherwise fit).
A line is only as good as the centre line is smooth.

*Why the middle 40 percent, not the whole corridor.* The original driver (`oag_ai::original`) measures
its lane across the room between the line and each bound (`TrackPoint::lane_of` divides by it), so a
line near a bound leaves one side with almost none; that is the likely reason for what follows, not a
traced one (nobody looked at which sample went unresolved). Measured on `blender_loop` (corridor +-12), headless, Pulse physics: a line
allowed to 0.1 from the bounds, and one allowed to 20 percent of the width in, both leave
the opponents' speed plan unable to learn a lap (`1 unresolved`, no lap in 256,000 steps);
25, 30 and 40 percent get round. 30 keeps a margin from that cliff. **Chosen, not measured**,
and it caps the gain: the line may use only +-7.2 of a +-12 corridor.

**By hand.** *Compute Racing Line* (panel, spline selected) makes, or replaces, one closed
poly **Curve** tagged `racing_line`, `oag_path` = the spline's index, one point per spline
point at its computed offset. It never renders. Edit it like any curve: move points
sideways (G, then X/Y along the track's width), add or delete points, or replace it with a
Bezier. Export reads it:

| What you did to the curve | What is written |
| --- | --- |
| nothing (every point where the operator put it) | the stored offsets, bit for bit |
| anything else | for each spline point, the curve cut by the plane through the point whose normal is its tangent (the cut nearest the point, going forward), the distance of the cut along the point's `lateral`, boxed to the same middle-40-percent box |

A curve that never crosses a spline point's cross-section is refused by name. Two racing-line
curves for one spline are refused. Delete the curve and the default is back. An imported
track whose file carries a nonzero `racing_line` arrives with the curve already made (a
file with the centre everywhere gets none), and a baked spline with no curve keeps the
imported records verbatim: **the computed default applies to Curve splines only**, so
importing and exporting a track never moves its line. To give an imported track a computed
line, select its spline and run *Compute Racing Line*.

Headless, the same two calls the panel makes: set `curve_obj.oag_auto_racing_line = False`
to opt out, or `bpy.ops.oag.compute_racing_line()` with the spline active to make the
editable curve (a builder that only wants the default needs neither).

## Art: meshes, textures, the sun and baked light

**Since 2026-10-29** the add-on writes and reads the optional art section
([ADR-0076](../architecture/adr/0076-a-track-file-carries-its-art-as-an-optional-section.md),
[track-file.md](../formats/track-file.md)); the reader of record is `oag_trackfile`, and
`crates/trackfile/tests/blender.rs` reads what the add-on wrote. Code:
`scripts/blender/oag_track/scene_art.py` (Blender side) and `artfile.py` (the format, no `bpy`).
A scene with no art mesh, no Sun lamp and no sky writes no art section: the file is what 1.0 wrote.

| In Blender | In the file |
| --- | --- |
| An untagged Mesh object that renders | one `oag/art/<n>` draw per material slot it uses, vertices split per face corner, transforms baked, in natural name order |
| The active colour attribute, read as `.color` (Blender keeps it **linear**; never `.color_srgb`), either domain | `COLOR_0`, the baked light; white without one |
| The active UV map | `TEXCOORD_0`, `v` flipped to the disc's v-down |
| The material's first Image Texture node: an image with custom properties `oag_host_entry` and `oag_host_name` (or **Make Host Texture** in the panel) | `[[art.texture]] host = { entry, name }`: a `Texture` node of a circuit on the host title's disc, by its full asset path. No pixels are exported; with a **Host texture folder** set the image shows the disc's picture, linked and never packed ([Host textures](#host-textures-showing-the-discs-pictures)) |
| Any other image | `[[art.texture]] image = "<file>.png"`, a PNG beside the manifest in every case ([Own textures](#own-textures-one-png-each)) |
| Material *Blend* (`oag_blend`), or from Blender when *auto*: alpha clip is `cutout`, *Blend* is `alpha`, else `opaque` | `oag_blend` |
| Alpha clip: a Math node set to **Greater Than** feeding the Principled BSDF's Alpha (Blender 4.2+), or the *Alpha Clip* blend mode on older versions | `oag_alpha_ref` = threshold x 255. Blender 5.2 silently turns `blend_method = 'CLIP'` into Hashed, so the node is the way |
| Material backface culling | `oag_culled` |
| Object *Shadow* (`oag_shadow`), *Layer* (`oag_layer`), *Lit* (`oag_lit`) | the same extras |
| Object *Shader* (`oag_shader`): a `[shaders]` name of the mod holding the track | `oag_shader`, drawn over the material; empty is none |
| Object *Pad plate* (`oag_pad`: `none`, `speedup`, `weapon`) | `oag_pad`: drawn with the host's pad models, so a weapon plate hides where weapons are off |
| **Place Pad Plates** (on a spline's panel, `bpy.ops.oag.add_pad_plates(material="", lift=0.3)`) | a plate object per pad Empty: a quad `lift` above the pad's origin over its box's lateral and forward extent, `oag_pad` the pad's kind, `oag_shadow` `receive`, the given material (else untextured, its baked colour a chosen blue for speed and amber for weapon). Run again, it replaces the plates it placed (`oag_plate_of`). Each is linked to its pad ([Pads per race mode](#pads-per-race-mode)) |
| The scene's *Sun* (`oag_sun`), else the only Sun lamp | `[art.sun]`: world +Z is the direction towards it, the lamp colour, *Intensity* (`oag_intensity`, default 1), the angle as `angular_diameter` in degrees, the shadow switch as `shadows` |
| Every other Sun lamp | an `[[art.light]]` directional row |
| The world's Background colour times its strength | `[art.ambient]` |
| *Sky* (a host circuit's `.vex` entry), *Lens flare* and its atlas image | `[art] sky`, `[art.lensflare] atlas` |
| The Art panel's *Draw collision* (`oag_draw_collision`) | `[art] draw_collision = true`: the flat-shaded floor and walls drawn under the art, for art that does not cover the road (`blender_loop` sets it: its art is a canopy and two plates) |
| A Curve spline's *Cover light* below 255 | `_OAG_LIGHT_SCALE` per spline point, see below |

**Intensity is not Blender's strength.** The file's `intensity` multiplies the colour the PSP hull
rig is built from, clipped to a byte, and a disc export writes 1.0; a Sun lamp's strength is
Cycles irradiance (the API default is 10). So the two are separate: strength lights the bake,
*Intensity* lights the ships.

**Cover light (chosen, not measured).** A spline point is covered when a ray straight up from 5
units above it hits art that casts (`oag_shadow` `both` or `cast`); its ambient byte becomes
the *Cover light* value, and so does its directional byte when a ray towards the sun is blocked
too. An uncovered point stays 255 whatever shades it. This is how a ship darkens under a roof or
in a tunnel (`oag_race::Course::light_scale_at`). Off (255) by default, so a track without it
keeps its bytes.

**Baking light into `COLOR_0`.** The format stores the result, never the method (ADR-0076
decision 9); the add-on has no Bake operator yet, so a builder script does it with Cycles,
headless: give each art mesh a `FLOAT_COLOR` colour attribute and make it active, swap each
material for a plain diffuse one of roughly the texture's albedo (a host texture has no pixels in
Blender unless the Host texture folder links them), hide the tagged collision from render (the floor lies in the road's plane and would
shadow it), then `bpy.ops.object.bake(type='DIFFUSE', pass_filter={'DIRECT', 'INDIRECT'},
target='VERTEX_COLORS')` with `scene.render.bake.target = 'VERTEX_COLORS'`. Diffuse without the
colour pass is the light alone; a Combined bake would bake the albedo in and the texture would
multiply it again. A vertex bake is only as sharp as the mesh is dense.

**What an import keeps.** Imported art carries the file's normals and texcoords as corner
attributes (`oag_normal`, and `oag_texcoord` as a 3-vector, because Blender takes any 2-float
corner attribute for a UV map) and each lamp's direction and colour, and writes them back
verbatim while what Blender holds still matches, as pads do. A lens flare's colour and direction
overrides travel as the scene properties `oag_lensflare_colour`/`oag_lensflare_direction`.

### Own textures: one PNG each

`scripts/blender/oag_track/images.py` names and writes every own image once per export, whatever
Blender holds it as; the texture row and the file come from the same pass, so they cannot
disagree. Each case is asserted by `just blender-fixtures` (`roundtrip.py textures`):

| The image is | The file beside the manifest |
| --- | --- |
| a PNG file on disk, unchanged | the file, byte for byte |
| a PNG packed in the .blend (the file may be gone) | the packed bytes |
| generated, painted, or a PNG edited since it loaded (`is_dirty`) | its pixels, encoded by `pngwrite.py` (the same bytes on every Blender version; `Image.save` is not) |
| a JPG, TGA, EXR or any other format | its pixels as an sRGB PNG: a byte image keeps the values it stores, a float image holds scene-linear light and is encoded to sRGB, an image whose colour space is Non-Color or Raw is written as it is. A premultiplied image (an EXR loads so) is un-premultiplied first, so alpha is straight; rows are flipped to top first |
| two images that would share a name | the first keeps `rock.png`, the next is `rock-2.png`; one image used by several meshes is one row |
| a file image with no file and nothing packed | refused, naming the image and the path; no manifest is written |

### Host textures: showing the disc's pictures

A host reference ships no pixels, so an imported track's host images start as 8 x 8
placeholders. To see the real pictures, export them from **your own disc image** and point the
add-on at them:

```sh
just export-host-textures data/images/pulse-psp-eu.chd path/to/hillside.track.toml data/host-textures
# or every texture of one circuit:
just export-host-textures data/images/pulse-psp-eu.chd 'Data\Environments\03_Track\track.vex' data/host-textures
```

(`cargo run -p oag-raceplay --example export_host_textures`; it reads a texture by the lookup a
race uses and names every one it cannot decode instead of standing one in. A track file's sky
circuit is exported whole, which is where the sky's six faces are.) The files land at
`<folder>/<title slug>/<circuit entry>/<texture name>.png`, lowercase with `\` a directory
separator (`foreign::art::host_export::texture_file`; the add-on's `images.host_file` spells the
same rule, and each side has a test pinning the same literal path). Then set **Host texture
folder** in the add-on's preferences. An import links each host image to its PNG as an external
file, and the Art panel's **Link Host Textures** does the same for a scene already open (a
`.blend` imported before the folder existed). A texture with no exported file keeps its
placeholder and the operator names it.

**Disc pixels never enter a .blend or a mod.** The images are linked, not packed, and three
guards keep it so (`images.py`):

- *A packed host image does not stay packed.* A one-second timer and every dependency graph
  update unpack any host image someone packed (*File > External Data > Pack Resources*, an
  image's **Pack**), because Blender's autosave and `quit.blend` write the session with no
  `save_pre`, so a recovery file would otherwise carry the disc's pixels. The window is the
  timer's second; the Pack operators themselves are not overridden.
- *A save made with Automatically Pack on does not pack them.* Blender runs the autopack after
  the save handlers, so `save_pre` switches it off for a save that holds a host image, unpacks
  the host images first, then packs the other images one by one as autopack would (an image
  whose file is missing is skipped, it cannot stop the protection). The file stores the switch
  as it was at the write, i.e. **off**; the user's setting is kept as the scene property
  `oag_autopack` (written into the file) and restored in the session after the save and on
  load. A save that fails leaves the switch off until the next save starts, which restores it.
  Opening such a file without the add-on shows Automatically Pack off.
- *A host image is recognised without its properties.* It is a host image while it carries
  `oag_host_entry` or `oag_host_name` (emptied too), or its file is under the host texture
  folder (the preference, or a folder linked this session). Deleting the properties does not turn
  it into an own texture: export refuses it by name, and the packing guards cover it.

Names are not trusted either: a host `entry` or `name` with a `..` or `.` part, a `:` (a drive
or stream), a NUL, or no part at all has no file on either side
(`images.host_file` returns None and the image counts as missing; Rust's `texture_file` returns
`None` and `export_host_textures` names it as skipped), so neither the link nor the export can
reach outside its folder. Export writes the same `host = { entry, name }` rows as before, with their `also` lists. Keep
the exported folder under `data/` (never committed) and out of a mod folder.
**Every title.** One circuit of each title exports whole, with a disc-backed test apiece
(`crates/raceplay/tests/host_export_ground_truth.rs`, "One circuit of each title"):

| Title (image given to the recipe) | Circuit tried | PNGs | Where the pictures are |
| --- | --- | --- | --- |
| Pulse PSP (`pulse-psp-eu.chd`) | `03_Track` | over 100 | embedded in the `.vex` |
| Pulse PS2 (`pulse-ps2-eu.chd`) | `03_Track` | 157 | the texture set before the `.vex` in the archive |
| Pure (`pure-psp-eu.chd`) | `01_Vineta_K` | 188 | embedded in the `.vex` |
| HD (`hdfury-ps3-eu-dec.iso`) | `03_Track` | 287 | `.gtf` files the `.rcsmodel`'s materials name |
| 2048 (its extracted folder, `data/extracted/vita/PCSF00007`; the encrypted `.pkg` is not read in place) | `altima` (`Data\art\published\environments\altima\track.vex`) | 204 | `.gxt` files, same |
| Omega (`omega-ps4-eu.pkg`) | `tech_de_ra` (`Data\environments\tech_de_ra\track.vex`) | 191 (about 1.5 GB) | `.gnf` files, same |

An HD-family circuit (a `.vex` whose geometry is in an `.rcsmodel` beside it) keeps names and no
texels in its `Texture` nodes (2048's and Omega's keep one `VexDummyTexture`), which is why it
first exported nothing ("not decodable": the export read only the `.vex`'s own texture block).
A host name with a directory is now the texture file it spells, read by the race's texture
lookup (`Archives::read_texture`) with no build, so a track naming one picture costs one read
and decode (Omega: 0.9 s and 0.3 GB, against 24 s and 1.9 GB for a whole circuit). The whole
list (`just export-host-textures` of a circuit entry, `oag_raceplay::list_host_textures`) is
what the circuit's build asks for, built as a race builds it (the race's water law, which adds a
2048 sea's normal map, and with its pictures: a material whose picture does not decode asks for
no lightmap, so a build without them lists 142 of Tech De Ra's 191;
`oag_livery::entry::scene_model_requesting`), so its host names are the paths the materials
spell (`/data/environments/03_track/hd_textures/dds/ds_speedup_cs.gtf`, with a leading
separator on a PS3 or PS4 path; a reference matches a name without case and with `\` and `/`
alike, and without the leading separator). The pictures are decoded by `oag_texture::decode` and
written with rows as the file stores them, which is the way up the race's 3D path draws a `.gtf`
(`docs/formats/hd-loading.md`, "A `.gtf`'s rows run bottom-up": only 2D consumers flip). PNGs are
compressed, since a PS4 circuit's pictures are gigabytes stored. A track file whose art names
such a host texture also draws it in a race, because `resolve_textures` takes the same table (read
off the code; no HD, 2048 or Omega host track exists to race, so no picture of it was checked:
the examples' hosts are all Pulse's).

Checked against the add-on with a copy of Hillside whose 15 host rows were pointed at HD, 2048
and Omega names (headless Blender 5.3, `roundtrip.py hostreal`): 15 of 15 host images linked on
each, never packed. **2048 and Omega: ported** (the same `psp2` path, each with its own test).
Not exported: HD, 2048 and Omega **skies** (HD's is a cubemap `.gtf` the circuit's materials do
not name); an open item of the track-art thread.

### Another platform's disc

A track made with one disc can miss pictures on another disc of the same title
([track-file.md](../formats/track-file.md#another-platforms-disc) has the rules). The game finds a
picture that only moved by itself. For the ones the other disc does not have:

1. Write the suggestions, with the disc the track was made with first:

   ```sh
   just suggest-host-textures path/to/x.track.toml data/images/pulse-psp-eu.chd data/images/pulse-ps2-eu.chd data/host-suggestions
   ```

2. Open `suggestions.png`. Each row is one missing picture, then the eight nearest of all the
   other disc's circuits. The rows and candidates are in the order of `suggestions.toml`.
3. Keep the candidates that fit in that row's `also` list and put the line in the track file, or
   put the list on the image in Blender: its **Also at** field takes `[["entry", "name"], ...]`.
4. Race the track on the other disc. The loader report (`RUST_LOG=warn,oag=debug`) names what is
   still missing.

The ranking compares the pictures at 24 by 24 pixels, by colour and by pattern, and their file
names: a part of a name few other pictures have counts most. The weights are chosen, not measured.
It is a list to choose from, never a choice: the tool changes no track file. An import and an
export keep `also` (`roundtrip.py host`). The output is disc content: keep it under `data/`.

### Hillside, the worked example (2026-10-29)

Hillside, the 12-point circuit in the example campaign, was re-skinned with all of the above from
a headless builder script that is not committed (its spline, collision, start and pads came out
bit-equal to the plain track's, so records and ghosts keyed `foreign:hillside` stay valid):

- Pulse 03_Track's textures by name: `GenericTrackTextures\_surface6_1`, `_wall6_1`, `_walltop6_1`
  for road and walls, `03_Track\Textures\Grass`, `SeaRock`, `Tree1low`, `_pod2_ceiling`, `Metalbase1`;
  03_Track's sky. Full asset paths, read off the disc with
  `cargo run -p oag-raceplay --example export_track -- <image> 'Data\Environments\03_Track\track.vex' <out>`
  (the generic road and wall set is not under the circuit's own `Textures` folder).
- Terrain either side (receive), 18 rocks and 46 crossed-quad trees (both; the trees `cutout` at
  a 0.25 clip, `oag_alpha_ref` 64, because Pulse's texel alpha tops out near half), a covered bend
  over spline points 84 to 94 on pillars outside the walls (both), amber chevrons as an own PNG
  (`alpha`, layer 1, lifted 0.3 above the road, receive).
- The Sun lamp where 03_Track's skycube paints its sun (format `(0.24, 0.31, -0.92)`, 18 degrees
  up, read off a frame aimed at it) so the baked shadows, the ships' light and the flare agree with
  the sky; a cool fill lamp at strength 0 (it lights the ships only); the world colour as ambient;
  an own 64 x 64 flare atlas in the 2x2 cell layout ([lens-flare.md](../rendering/lens-flare.md)).
- Cycles bake, 128 samples: the road at 2.8 vertices per 1,000 square units, terrain 0.6, an
  exposure of 1.35 so the road's median (0.23 linear) sits in 03_Track's own range for the same
  texture (about 0.23 to 0.55). Cover light 110 under the roof.
- In a race on Pulse PSP EU and USA the loader reports 77 meshes, 10 textures, the sky, the sun,
  the hull rig and the flare, and no texture that did not resolve.

### Motion: keyframes become glTF animation (2026-10-29)

ADR-0076 decision 10, code `scripts/blender/oag_track/scene_motion.py` (Blender side) and
`motionfile.py` (the format). Keyframe an art object or the sun lamp the ordinary way (location,
rotation, scale, in the Dope Sheet or with `keyframe_insert`); the export does the rest.

| In Blender | In the file |
| --- | --- |
| An art object whose action (its own or an ancestor's) moves it | its `oag/art/<n>` nodes carry their vertices in the object's **own** space and its pose at `frame_start` as glTF `translation`/`rotation`/`scale`; one channel per moving property per node |
| The scene's `frame_start` | time zero of the race clock; frame `f` is `(f - frame_start) / fps` seconds, `fps = render.fps / render.fps_base` |
| The object's `oag_anim` (default its name) | the glTF animation it belongs to: an object's material slots, and objects sharing a name, share one |
| *Motion* (`oag_loop`: `loop`, `clamp`) | the animation's `oag_loop` extra |
| *Start on* (`oag_on`, a channel `<mod id>/<name>`) | the animation's `oag_on` extra: it holds its first key until the channel fires ([track-file.md](../formats/track-file.md#channels-events-between-a-track-and-mods)). Objects sharing an `oag_anim` name must agree |
| *Start on value* (`oag_on_value`, a number) | the animation's `oag_on_value` extra: with *Start on*, only an event carrying exactly this value starts it (a checkpoint's gate number); empty starts on any. Objects sharing an `oag_anim` name must agree |
| *Back on*, *Back on value* (`oag_off`, `oag_off_value`) | the extras of those names, for what moves collision: the channel that plays the animation backwards ([track-file.md](../formats/track-file.md#moving-collision)). Needs *Start on* and *Motion* `clamp` |
| *Gives way after* (`oag_gives_way`, seconds) | the extra of that name, with *Back on*: how long a craft waits at the shut gate before it opens by itself. 15 is written as nothing, 0 is never |
| a trigger Empty's *Emit* (`oag_emit`) | the glb's `oag_emits` entry: the channel a craft entering it sends; the scene's *Channels published* (`oag_track_channels`, comma-separated) is the manifest's `[channels] publishes` and must name it |
| The sun lamp's rotation over time | an `oag/sun` node with the rest rotation and a rotation channel; `[art.sun] direction` is the direction at `frame_start`, turned in the race by the rotation from rest |

**Sampled, not copied (chosen).** The exporter evaluates every whole frame from `frame_start` to
the end of the latest action in the object's chain and decomposes `matrix_world`, so Bezier easing,
constraints, parents and drivers all arrive as the player should see them, in `LINEAR` keys, one per
frame. Copying Blender's keys would need Bezier handles (glTF's `CUBICSPLINE` is a different curve,
and the reader refuses it) and would miss everything that is not a key. Only constant runs are
thinned: a key that a straight blend would reproduce is kept, because whether it is dropped depends
on an `f32`'s last bits, which a re-import evaluates differently, and Blender blends quaternion
curves component by component, so a dropped rotation key would not come back. A property that never
changes (within 1e-5) gets no channel. Quaternions are kept on one hemisphere from frame to frame.
A minute at 30 fps is about 1,800 keys, 58 KiB per moving object.

**A loop wraps on its last key**, which is the pose at the last frame sampled: make the last frame
the first pose again (as the fixture's airship does) or the loop snaps.

**Import** sets each moving object to `QUATERNION` rotation mode, keys `location`,
`rotation_quaternion` and `scale` at the file's times with `LINEAR` (or `CONSTANT` for `STEP`)
interpolation, sets `oag_anim` and *Motion*, and picks the first frame rate of 24, 25, 30, 48, 50,
60 and 120 that puts every key on a whole frame (else keeps the scene's), so an export samples the
keys where they are. Blender 5.2 inserts keys as Bezier whatever the preference says; the importer
sets each curve's interpolation itself (through `bpy_extras.anim_utils`, actions are slotted). A
turning sun lamp gets the file's rest rotation as its own; for a file this add-on wrote that points
its +Z at the sun, for another the lamp may point elsewhere in the viewport while the export still
writes the file's direction (the import's cached direction).

**What moves, and what does not.** Art, the sun, and floors and walls of the collision (next
section). Pads, triggers, the start and the line never move. A turning sun turns the `mapped` shadows and a flare
that follows the sun; the baked `COLOR_0` and the ships' hull rig keep the pose at time zero.

### Moving collision

Keyframe a floor or a wall, or an object it hangs on, and it moves in the race's collision
([track-file.md](../formats/track-file.md#moving-collision) has the rules and advice on lifts).
Code: `scene_moving.py` and `movingfile.py`.

1. Tag the mesh `floor` or `wall` as usual, and give it location or rotation keyframes.
2. Parent its picture to it. The picture is then part of the same animation and needs no settings.
3. Set *Motion*, *Start on* and *Back on* on **the object that has the keyframes**. Colliders
   that hang on one keyframed object, or on an Empty, move by its one animation, named after it. For
   a gate that opens and shuts, keyframe the one way, set *Motion* to `clamp` and name both channels.
4. For a floor, clear *Takes craft along* to let it slide away under a craft.
5. In the scene, *Caught by a moving part* says whether a craft with no room left is put back or
   destroyed.

It is sampled every frame like the art, so easing, parents and constraints arrive as they look. The
object's scale goes into its vertices. What may not move is refused at the export by the object's
name: a mag floor, a reset surface, a pad, a trigger, the start, a line, and anything faster than
120 units a second or a loop that would jump.

### What the race sends by itself

The panel **Sent by lap and by the clock** in the *OAG* tab is the manifest's `[[channels.send]]`
([track-file.md](../formats/track-file.md#by-lap-and-by-the-clock)). Code: `scene_sends.py` and
`sendfile.py`.

1. Name the channel in the scene's *Channels published*, and in the gate's *Start on* or *Back on*.
2. **Add** a row. *Channel* is that name; the next field is `the leader's lap`, `each craft's lap` or
   `seconds after GO`.
3. *After* is how many laps are completed by then, or how many seconds. *Again every* repeats it; 0
   sends it once.
4. *Values*, for a choice: `1, 2, 3` sends one of them each time, and each gate has its own
   *Start on value*.

`roundtrip.py channels` proves the rows out and in again, and the refusals.

## Pads per race mode

What the file says is in [track-file.md](../formats/track-file.md#pads-per-race-mode). In Blender:

| In Blender | In the file |
| --- | --- |
| A weapon pad Empty's **Pad set** (`oag_pad_set`: `none`, `offensive`, `defensive`, `elim`, `elim_offensive`, `elim_defensive`) | `_OAG_PAD_SET`, written for a pad list only when one of its pads has a set |
| The **Pads per race mode** panel: one box per mode (**Add Mode**), *Choose weapon sets* and its four ticks, *Speed pads* (`host's rule`, `on`, `off`) | `[pads.<mode>]`. *Choose weapon sets* off leaves `weapon_sets` out; on with no tick is `weapon_sets = 0`; a box with neither is an empty table, which still counts as the track having a table |
| A plate's **Shows pad** (`oag_plate_pad`), set by *Place Pad Plates* and by import | `oag_pad_index`: that pad's position in its list, worked out at export |

A speed pad's set does nothing in a race (`weapon_sets` switches weapon pads, `speed` the speed
pads), so the picker shows on a speed pad only when a file brought one, and it is written back.

The link is an Object pointer, so renaming a pad keeps it and duplicating a pad with its plate
links the copy to the copy. A .blend whose plates carry `oag_plate_of` alone is linked by that
name. An art mesh marked **Pad plate** by hand has no link until *Shows pad* is set, and is
written without an index (as a disc export's plates are).

An export reports these as warnings and still writes the file:

- a plate whose pad was deleted (no index, so the plate stays drawn when its pad is off);
- a plate linked to a pad of the other kind (no index);
- a mode ticking a set no weapon pad is in, or choosing weapon sets for `detonator`, which does
  not read them.

A mode listed twice is refused. An import refuses a mode name it does not know, a mask outside
`0..=15`, an unknown `_OAG_PAD_SET` value and an index past its pad list.

`roundtrip.py pads` (in `just blender-fixtures`) authors the `blender_pads` fixture and asserts
the warnings and refusals; `crates/trackfile/tests/blender.rs` reads it and its re-export.

## Mod effects and triggers (2026-10-30)

- **Preview effect** (`oag.preview_effect`) reads a mod effect TOML ([mod-effect.md](../formats/mod-effect.md))
  onto the active object: the text becomes an editable Text datablock (`oag/effect/<name>`) and one
  particle system per emitter plays in the viewport (approximate: count, timing, speed, size; not
  colour or blend). **Export effect** parses the text, checks the shape and writes it back
  canonically. The text, not Blender's `float32` particle settings, is the truth.
- **Make trigger from mesh** (`oag.trigger_from_mesh`) turns each selected mesh's world bounds into
  an `oag/triggers/<mesh name>` Empty (unrotated, box centred on the bounds).
- `mod_*` custom properties on pad Empties, trigger Empties, spline objects and the scene export and import as the
  track format says. Proven headless on 5.2.3: `roundtrip.py props` (properties, trigger, make
  trigger, export, import, re-export equal bar the `.glb` name) and `roundtrip.py effect`
  (import then export gives an equal TOML, a Text edit exports, a broken text is refused); both run
  in `just blender-fixtures`. Nothing in the track-props code needed a fix.
- **Event channels (2026-10-30):** a trigger Empty's **Emit**, an object's **Start on** and the scene's
  **Channels published** (table above). `roundtrip.py channels` proves, on 5.2.3, that they survive export,
  import and a re-export (equal bar the `.glb` name), that a trigger naming a channel the track does not
  publish and a malformed name are refused by name, and writes `channels.track.toml`: the motion loop with
  its airship starting on a gate across the road past the start (raced headless; the wasm-extensions
  README's "And events between mods" has the screenshots). The committed fixtures are byte-neutral: the output of
  `loop` and `motion` equals what the unchanged add-on writes. (On 5.2.3 the
  `effect` step of `just blender-fixtures` failed an `assert` on the effect TOML's duration; on 5.3.1 it
  passes.)

## Cameras, a screen, effects and sections

What the format carries for the picture beside its meshes
([track-file.md](../formats/track-file.md#trackside-cameras-and-a-screen)) is plain Blender objects
and custom properties (Object properties, *Custom Properties*). An import makes them and an export
writes them, so both keep every part (`scene_scenery.py`).

| In the scene | In the file |
| --- | --- |
| A mesh's `oag_glow` (0 to 255), `oag_water` (true, or units per wave tile), `oag_scroll` (two numbers), `oag_section` (a section's `id`) | the same key on its art nodes |
| A mesh's `oag_shine`: an image, not a number | `oag_shine`, the image's texture row |
| A mesh's `oag_screen`: true, on one mesh only | `[art.screen]` |
| A mesh's `oag_start_board`: true, on one other mesh | `[art.start_board]` |
| A Camera object with a *Track To* constraint on an Empty | an `[[art.camera]]` row: the camera is the `eye`, the Empty the `aim`. A camera without one is not written |
| An Empty with `oag_effect` (the effect's name); its place, and its local +Z | an `[[art.effect]]` row: `position` and `up` |
| That Empty's `oag_bursts`, `{"every": 5, "at": [[0.5, 0.2]]}`, and `oag_light`, `{"colour": [1, 1, 1], "inner": 4, "outer": 40}`, as JSON text | its `bursts` and `light` |
| The scene's `oag_sections`: JSON text, a list of `{"id", "min", "max", "sees"}` in the format's axes | the `[[art.section]]` rows |

An export refuses what the reader refuses, the limit on bursts included. An object switched off for
rendering is not written. The visibility table is carried, not worked out: move a wall and it is the
author's job to make it again. `roundtrip.py scenery` (in `just blender-fixtures`) authors the
`blender_scenery` fixture and asserts the refusals.

## Import, and baked records

**Import OAG Track** reads a `.track.toml` + `.glb` into tagged objects. A spline arrives as a
Mesh of baked points (the `oag_*` attributes: tangent, down, lateral, progress, half width, AI
bound, racing line, section, flags, light scale), pads and the start as Empties, collision as one
object per collision mesh (`oag_node`, `oag_mesh`, `oag_name`, `oag_version`, and a per-vertex
`oag_scalar`). Exporting again writes **baked records back verbatim**: a spline Mesh is never
resampled, and a pad or start Empty that has not been moved writes its exact stored matrix
(`oag_to_world`, `oag_frame`; Blender decomposes a matrix into location, rotation and scale,
which is not bit-exact in `f32`). Move one and it is derived from the Empty like an authored one.

Blender's own glTF importer **cannot** open these files: Blender 5.2.2 raises on the pad
accessor `_OAG_TO_WORLD` (`MAT4`) while creating `oag/pads/speedup`, so nothing after it is
made. The add-on's importer is the way in. (The glb is also written by this add-on directly,
not through Blender's glTF exporter, which re-splits vertices and cannot emit the `u8`/`MAT4`
accessors the format needs.)

## A craft hull

`scripts/blender/oag_hull.py` writes and reads a craft hull of this project's own
([own-hull.md](../formats/own-hull.md)). It has no add-on panel; call it from the Python
console, or run it headless:

```python
import sys; sys.path.insert(0, "<repo>/scripts/blender")
import oag_hull
oag_hull.export_hull(bpy.context.selected_objects, "<path>/hull.glb")
oag_hull.import_hull("<path>/hull.glb")
```

```sh
blender -b --factory-startup --python-exit-code 1 --python scripts/blender/oag_hull.py -- export <scene.blend> <out.glb>
blender -b --factory-startup --python-exit-code 1 --python scripts/blender/oag_hull.py -- reexport <in.glb> <out.glb>
blender -b --factory-startup --python-exit-code 1 --python scripts/blender/oag_hull.py -- placeholder <out.glb>
```

The scene:

- **One mesh object per part**, named as the host mesh node (`shipShape`,
  `AirBrake_LeftShape`).
- **Material slots** named as the host texture's file name (`texture1.tga`).
- **An object named `shadowShape`** is the shadow occluder: a closed, low-poly shell.
- **Empties** named `engine_flare` or `ship_collision_fx<n>` move those anchors. Blender's
  `.NNN` suffixes are stripped.
- **The object's origin is the part's pivot.** On an airbrake it is the hinge, and the flap
  swings about the object's local X: lay the flap behind it (local `-Z`, engine axes) with local Y
  the surface's normal, and a positive deflection lifts it. A rotated hinge is fine; an imported
  part keeps its file matrix (`oag_matrix`) and writes it again while the object has not moved.
- **Axes are glTF's:** Blender `(x, y, z)` is engine `(x, z, -y)`. The nose points Blender
  `-Y`, up is `+Z`, the craft's left is `+X`, and 1 unit is 1 engine unit.
- **UV** `v` is flipped.
- **Vertex colour** comes from the active colour attribute as sRGB bytes, and is left out when
  the mesh has none (the host's own tint then applies).
- **Normals** are the corner normals, so sharp edges survive.

Vertices are split per corner only where position, normal, UV or colour differ (normals within
1e-3 rad are one). The glb is written by the script itself with the track add-on's buffer writer
(`oag_track.trackfile`), never through Blender's glTF exporter, which re-splits vertices. The same
scene writes the same bytes, and `reexport` of a written file reproduces it byte for byte.
Blender's stock glTF importer opens a hull glb too, as a look at it, but it does not keep the
file's normals and UVs for a byte-identical export.

### The Pulse Detonator hulls

The two hulls of the official mod `oag.detonator-pulse`
(`assets/mods/official/detonator-pulse/fallback/wipeout-pulse/Data/Ships/Detonator_Pulse/`)
are edited in Blender: `oag_hull.import_hull(<file>)` into a scene, edit the parts, then
`oag_hull.export_hull(objects, <file>)`, with the material slots named as the host's textures.
An imported hull keeps the file's normals and texture coordinates in the corner attributes
`oag_normal` and `oag_uv`, so untouched corners write back the same bytes; `just
blender-fixtures` checks that both files survive an import and export byte for byte.

To model against a disc hull, write it out as OBJ with its textures and node tree:
`cargo run -p oag-mesh --example export_obj -- <image>:<archive> <entry.vex> <out-dir>`
(`--locators`, `--swap` in the example's own docs). The output is disc content: keep it under
`data/` and never commit it.

## Race it

`oag-game --track-file name.track.toml` works in every build, and so does RACE REMIX's CUSTOM title (the files in
a track directory: `$OAG_TRACKS`, `data/tracks`, `tracks/` beside the program, `<data dir>/oag/tracks`; TRACK
`<title> (TRACK FILE)`; the `ballisticng` feature only adds Workshop rows to it;
[menus.md](../architecture/menus.md#race-remix-custom-tracks)). The race uses the host title's ship, rules and
physics, and draws flat-shaded collision unless the file has an art section. A file that will not read is listed dimmed with the reason.

## Proof (2026-10-12, art 2026-10-29)

| Check | Result |
| --- | --- |
| `just blender-fixtures` rebuilds the fixtures headless and compares them to the committed bytes | up to date, twice (the output is deterministic) |
| `oval.track.toml` imported by the add-on and exported again (`oval.reexport.*`) | `read(oval) == read(oval.reexport)` and every spline, vertex, pad, start and `max_spacing` float is bit-equal (`crates/trackfile/tests/blender.rs`) |
| A loop built from scratch in Blender: 8 Bezier control points, 64 samples, floor, walls, start, one pad of each kind (`blender_loop.*`) | reads, nothing unread, schema-valid (`schema.rs`) |
| Lone AI craft on Pulse's physics, 7,200 ticks (`trackfile_ground_truth`) | `blender_loop`: lap 3, no respawns; the re-exported oval: lap 4, no respawns (the committed oval: lap 4) |
| `oag-game --race --autopilot --track-file blender_loop.track.toml` | the player gets round at 127 speed; frames at ticks 400, 1200, 2400, 3600 read at 1280x720 |
| Racing line (2026-10-29), AI speed plan lap on Pulse EU, `--race --opponents`, centre then computed | `blender_loop` 2,383 -> 2,373 ticks (-0.4 %); the same loop at 0.35 scale 845 -> 835 (-1.2 %), at 0.2 scale 501 -> 506 (+1.0 %, slower); Hillside's shape (12 control points, rises to 90, half width 28, 160 points, no art) 3,447 -> 3,424 (-0.7 %): small, and not always faster (every plan verified clean) |
| Pad plates (2026-10-29): *Place Pad Plates* on the loop's two pads (`blender_loop.*`) | each plate tagged with its pad's kind, 0.3 above the pad over its box (`blender.rs`); raced to the weapon pad with `--autopilot --ticks 2375`, the amber plate draws in `--mode single_race` and not in `--mode time_trial` |
| Moving collision (2026-12-28): `roundtrip.py moving`, the example track (`blender_moving.*`) | a floor, a lift with a wall hanging on it and a gate read back with their pictures on one animation each (`blender.rs`, `what_moves_in_blender_moves_in_the_file`); the settings survive export, import and a re-export, every key within 1e-4 and every vertex equal; a mag floor, a reset surface, a pad and a gate that is too fast are refused by the object's name; the lone Pulse craft gets round it with everything moving (`trackfile_ground_truth`) |
| Motion (2026-10-29): the loop plus an airship box (two material slots) flying over the first straight and spinning, looping, and a sun turning 30 degrees and holding (`blender_motion.*`) | sampled at 30 fps, read back as keyed (`blender.rs`, `motion_authored_in_blender_reads_back_as_keyed`); imported and exported again, every key time equal and every value within 1e-6 (`blender_motion.reexport.*`); raced with `--autopilot --ticks 480` at `--anim-seconds` 0, 0.8 and 1.6 the airship is ahead, a quarter turn round, then half a turn round and farther along |
| Own textures (2026-11-24): an export of each case in the table above, `roundtrip.py textures` | file, packed, generated, float, data (Non-Color), JPG, TGA, painted-since-load, a name collision, one image used twice and a missing file each come out as asserted (a float 0.214 is byte 127 or 128, never 55; the second `rock.png` is `rock-2.png` with its own pixels) |
| Host textures (2026-11-24): generated stand-ins, then Hillside on Pulse PSP EU | stand-ins: import links 2 of 3 (the third has no file and keeps its placeholder), the panel's operator links the same files, with *Automatically Pack* on a save (an own image's file deleted) and reload leaves no packed host image (read back from the saved file; the .blend is compressed, so bytes cannot be searched), the own image is packed by the save and the user's setting survives, a host image packed by hand is unpacked before an autosave-style write (and is written when the guard is removed), deleting or emptying the host properties does not make it exportable, a `..`/drive/separator-only name is neither linked nor exported, export writes the unchanged `host` rows and no file for them. Hillside's 15 host textures: 159 PNGs exported from the disc (`crates/raceplay/tests/host_export_ground_truth.rs`), an import with the preference set (the add-on installed as an extension) links 15 of 15, none packed |
| Art (2026-10-29): the loop's canopy, checker, sun, fill light, ambient, sky and flare (`blender_loop.*`, `blender_checker.png`) | every mapping read back as authored (`blender.rs`); the loop imported and exported again is byte-identical (`blender_loop.reexport.*`); on Pulse PSP the art resolves with no miss in the loader report (`trackfile_ground_truth`) |

The Blender-driven part cannot run in CI (no Blender), so it is a local recipe whose output is
committed: `just blender-fixtures` (`--update` rewrites the fixtures). The gate reads the committed
files, so dropping the add-on's spline, start or ribbon fails a Rust test, and a stale fixture
shows as a diff the next time the recipe runs. A different Blender version may sample a curve
differently; regenerate with `--update` and review the diff.

## Open

- `oag_glow`, `oag_shine`, `oag_water`, `oag_scroll`, `oag_section`, the cameras, the screen, the
  effects and the visibility table have no control in the add-on's panel: they are custom properties
  ([above](#cameras-a-screen-effects-and-sections)).
- The racing line's gain is small (see Proof) and the box is a chosen cliff-avoider: a driver-aware
  line (one that weighs the original driver's lane model, or the speed plan's own lap time) could use
  more of the corridor. A tight track (0.2 scale of `blender_loop`) came out 1 % slower than the centre.
- Banking (a per-point tilt feeding `up`/`lateral`) and a per-point width; both need an authoring
  surface on the curve.
- More than one path and junction authoring beyond the scene property `oag_junctions` (a JSON list
  of `{"prev": [a, b], "next": [a, b]}`, `-1` for none) that the importer writes.
- A *Bake lighting* operator (ADR-0076 decision 9): the bake above lives in a script today.
- Motion: a parent's rotation about a pivot reaches the file only through the sampled world pose
  (fine for playback; the hierarchy itself is not written). The lens flare's own `direction`, when it
  has one, does not turn.
