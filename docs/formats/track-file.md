# The track file (this project's own custom-track format)

**Status: designed and built (2026-10-11); the optional art section built 2026-10-29.**
Decision and rationale:
[ADR-0063](../architecture/adr/0063-the-own-track-format-is-glb-plus-a-toml-manifest.md), and
for the art section [ADR-0076](../architecture/adr/0076-a-track-file-carries-its-art-as-an-optional-section.md).
Code: [`oag-trackfile`](../../crates/trackfile). Nothing here is measured off an original
game: the layout is **chosen, not measured**. What *is* measured is that it carries a disc
circuit's race inputs unchanged (census below).

## Files

`<name>.track.toml` (the manifest) and the `<name>.glb` it names in `track.glb`, in the same
directory. Raced with `oag-game --track-file <manifest>` (host title's ship, rules, physics). Authored in Blender with [the add-on](../tools/blender.md), which writes and reads the art section too (its mapping from Blender: [Art](../tools/blender.md#art-meshes-textures-the-sun-and-baked-light)).

### Manifest (TOML)

| Key | Meaning |
| --- | --- |
| `[toml-schema]` | `location` ending `v1/track.tosd`, `version = "1.0.0"`: the kind and major, per [ADR-0064](../architecture/adr/0064-project-toml-files-declare-a-toml-schema.md) and [TOML Schema](toml-schema.md). Missing, another kind or an unknown major: refused by name. This replaced `track.format` and `track.version`; there is no minor. A key the reader does not know is read and reported as unread. |
| `track.id`, `track.title` | Identifier (keys records and ghosts as `foreign:<id>`) and display title. |
| `track.host` | The title whose disc the art borrows from, spelled as `oag_source::layers::slug` spells its name (`wipeout-pulse`, `wipeout-pure`, `wipeout-hd`, `wipeout-omega-collection`, `wipeout-2048`; a mod's `titles` vocabulary). **Required exactly when the art borrows** (a `host` texture or a `sky`), optional otherwise. A track that names one loads only with that title's disc as the track source; on another title it races as a Race Remix with the host's disc as the track source ([ADR-0076](../architecture/adr/0076-a-track-file-carries-its-art-as-an-optional-section.md) decision 13). The disc exporter writes its source's title. |
| `track.titles` | Optional. The titles the author offers the track on (same slugs); absent is every title. Checked against the craft's title (chosen, not measured). |
| `track.air_seconds` | Optional. Seconds a craft may stay in the air before it is put back, 1 to 60 (anything else is refused by name); absent is the rule of the game the track is raced in (4, or 8 in 2048, [leaving the track](../gameplay/leaving-the-track.md#the-circuit-decides)). For a track with a longer jump. |
| `track.trapped` | Optional. What happens to a craft that a moving part leaves no room: `put_back` (absent too: put back on the road, as after a fall) or `destroyed`. Anything else is refused by name ([below](#moving-collision)). |
| `track.glb` | The glb's file name, relative to the manifest. |
| `track.notes` | The producer's free text (what it chose, ignored, could not map). Printed in the loader report. |
| `spline.point_version` | The `WO Track` point version (`SHORT_POINT_VERSION` = `0x107` = 263 for importer output). |
| `[[spline.path]]` | `points` (count, checked against the glb), `entry`/`exit` (junction index, `-1` none), `max_spacing_bits` (the `f32` bit pattern, an integer so exact). |
| `[[spline.junction]]` | `prev`, `next`: two path indices each, `-1` none (primary, then alternate). |
| `[counts]` | `collision_nodes`, `speedup_pads`, `weapon_pads`, checked against the glb; `art_meshes` only when the track has art; `triggers` only when it has triggers. |
| `[props]` | Optional: the track's own properties for a simulation mod, name to number or bool ([below](#properties-and-triggers-for-simulation-mods)). Absent when there are none. |
| `[pads.<mode>]` | Optional: which pads a race of that mode arms ([below](#pads-per-race-mode)). Absent leaves the host title's rules. |
| `[channels]` | Optional: `publishes = ["<mod id>/<name>", ...]`, the event channels the track sends, and `[[channels.send]]` rows for what the race sends by itself ([below](#channels-events-between-a-track-and-mods)). Absent when it sends none. |
| `[preview]` | Optional: `pictures = ["one.png", ...]`, the stills a track screen shows of the circuit ([menus](../architecture/menus.md#own-circuits-in-pulses-track-creation)). Each is a file inside the track's folder (no `..`, never absolute), checked on read and write. Absent, the screen shows the outline alone. |
| `[loading]` | Optional ([ADR-0081](../architecture/adr/0081-screen-layouts-are-files-and-a-track-may-carry-its-loading-screen.md)): the track's own loading screen. All keys optional, each falling back on its own to the running title's: `layout` (a `screen = "loading"` [screen-layout file](screen-layout.md), relative to the manifest), `caption` (the circuit's name on the caption line), `feature_image` (a PNG, relative), `feature_title`, `feature_heading`, `feature_text`. A file must be inside the track's folder (no `..`, never absolute); naming any feature key makes the track the feature. Absent, the file is what it was. |
| `[art]` | Optional (ADR-0076). Absent, the file is byte for byte what 1.0 wrote. `sky`: a host circuit's `.vex` entry whose `Skycube` is drawn (it pins the disc, so `track.host` is required). `ambient`: linear RGB, the hull rig's ambient. `draw_collision`: `true` draws the flat-shaded floor and walls under the art (decision 16); absent is `false`, the art alone. |
| `[art.skybox]` | Optional, never with `[art] sky`: the track's own sky (ADR-0076 decision 14). `faces`: six `[[art.texture]]` rows in cubemap order `+X, -X, +Y` (zenith), `-Y` (nadir), `+Z, -Z`, `-1` for a face drawn as the gradient. `zenith`, `horizon`: linear RGB, both or neither, the gradient by elevation. At least one form; a face without a texture needs the gradient. Drawn on every title: `blender_loop` (its gradient, the checker overhead) raced with its own sky on Pulse PSP EU, Pure PSP EU, HD/Fury PS3 EU, Omega PS4 EU and 2048 (the decrypted base folder), 2026-10-29. |
| `[art.sun]` | `direction` (unit, towards the sun), `colour` (linear RGB), `intensity`, `angular_diameter` (degrees, 0 a point sun), all required when the table is present; `shadows`, absent meaning `true` (an authored sun is the shadow light; a disc export writes `false`). |
| `[[art.light]]` | Lights beyond the sun and the ambient. `kind = "directional"` is the only kind in 1.x: `direction` (unit, towards the light), `colour` (linear RGB), `intensity`. A disc export writes a circuit's second and later `DirectionalLight`s here (ADR-0076 decision 12). |
| `[art.lensflare]` | Pure's sun flare: `atlas` (an index into the texture rows), optional `colour` (linear) and `direction` (unit) overriding the sun's. Refused without a sun unless both overrides are given. |
| `[[art.camera]]` | A trackside camera: `eye` and `aim` ([below](#trackside-cameras-and-a-screen)). |
| `[art.screen]` | `mesh`: the name of the art mesh the running race is shown on ([below](#trackside-cameras-and-a-screen)). |
| `[art.start_board]` | `mesh`: the name of the art mesh the start is counted down on ([below](#the-board-over-the-start-line)). |
| `[[art.effect]]` | A particle effect of the host title in the scenery: `name`, `position`, `up`, optional `bursts` and `light` ([below](#particle-effects-in-the-scenery)). |
| `[[art.section]]` | The visibility table: `id`, `min`, `max`, `sees` ([below](#what-can-be-seen-from-where)). |
| `[[art.texture]]` | Exactly one of `image = "file.png"` (the author's picture beside the manifest; the only form a committed fixture may use) or `host = { entry = "...", name = "..." }` (a `Texture` node of a circuit on the host title's disc, by its runtime asset path, or by file name alone when `name` has no directory). `host` takes an optional `also = [{ entry = "...", name = "..." }, ...]`: where else the picture is, tried in order ([below](#another-platforms-disc)). |

No simulation float is in the manifest: a decimal float is an `f64` round trip. The art's
numbers are render-side only, so they are TOML floats (an integer reads too). `[props]`,
which a mod reads, and `track.air_seconds` are the exceptions: each value is written as its `f32` widened to `f64` (the shortest
decimal of that double), which reads back to the same `f32`.

### Glb (glTF 2.0 binary)

One scene, flat nodes, tightly packed little-endian accessors. Right-handed, Y up, world units.

| Node / mesh name | Primitive | Attributes |
| --- | --- | --- |
| `oag/start` | one `POINTS` vertex | `POSITION`, `_OAG_LEFT`, `_OAG_UP`, `_OAG_FORWARD` (VEC3) |
| `oag/spline/<i>` | `POINTS`, one vertex per control point | `POSITION` (pos), `_OAG_TANGENT`, `_OAG_DOWN`, `_OAG_LATERAL` (VEC3), `_OAG_PROGRESS`, `_OAG_RACING_LINE` (SCALAR), `_OAG_HALF_WIDTH`, `_OAG_AI_BOUND` (VEC2 left, right), `_OAG_SECTION_FLAGS` (u8 VEC4: section, flags, 0, 0), `_OAG_LIGHT_SCALE` (u8 VEC4), and optionally `_OAG_AI_BYTES` (u8 VEC4: lane band low, lane band high, speed-floor byte, 1 when the point carries them; absent reads as none), and optionally `_OAG_CAGE_A`, `_OAG_CAGE_B` (u8 VEC4 each: the collision cage's eight signed bytes `+0x68..+0x6f` in order, two's complement; absent reads as all zero) |
| `oag/pads/speedup`, `oag/pads/weapon` | `POINTS`, one vertex per pad | `POSITION` (informational: the pad's world centre), `_OAG_TO_WORLD` (MAT4, the row-major row-vector matrix as stored), `_OAG_MIN`, `_OAG_MAX` (VEC3), `_OAG_DISABLED` (SCALAR), and, only when some pad has a class, `_OAG_PAD_SET` (SCALAR: `0` no class, `1` offensive, `2` defensive, `+4` an elimination pad; absent means every pad has no class, [`pickups.md`, "2048's pad sets"](../gameplay/pickups.md#2048s-pad-sets)); node extras `oag_props`, one property object per pad, only when the track carries pad properties |
| `oag/triggers` | `POINTS`, one vertex per trigger | as a pad's, without `_OAG_DISABLED`; node extras `oag_names` (one string per trigger) and, when any trigger has properties, `oag_props` (one object per trigger) and, when any sends a channel, `oag_emits` (one string per trigger, `""` for none) |
| `oag/collision/<n>` | `TRIANGLES`, u16 indices, one primitive per mesh | `POSITION`, `_OAG_SCALAR` (per-vertex scalar, `1.0` when absent); node extras `oag_kind` (`floor`, `wall`, `reset`, `mag_floor`, `cage`, `track_wall`), `oag_name`, `oag_version`, and on a floor that moves `oag_carries` ([below](#moving-collision)) |
| `oag/sun` | no mesh; only a rest `rotation` | present exactly when an animation turns the sun (below) |
| `oag/art/<n>` | `TRIANGLES`, one primitive per draw | `POSITION`, `NORMAL`, `TEXCOORD_0` (v down, as the disc's), `COLOR_0` (VEC4 float: the baked light, RGB **linear** as glTF reads it, alpha coverage); node extras `oag_name`, `oag_texture` (texture row, absent for untextured), `oag_blend` (`opaque`, `cutout`, `alpha`, `additive`, `unblended`), `oag_culled`, `oag_lit`, `oag_shadow` (`both`, `cast`, `receive`, `none`), `oag_alpha_ref` (`0..=255`, the alpha-test reference; absent is the renderer's default), `oag_layer` (unsigned integer render layer, absent is `0`), `oag_glow` (`0..=255`, what the surface stamps into the bloom's glow mask on a host whose bloom reads one, Pulse; absent does not glow), `oag_shine` (a texture row drawn over the surface a second time as an environment map, absent is none), `oag_water` (true, or how many units one tile of the wave picture spans, 240 for true: drawn as this engine's own water ([water.md](../rendering/water.md), "Enhanced") unless the WATER setting is `off`, which leaves the texture; goes by the texture row, so every mesh with it is water), `oag_scroll` (`[u, v]`, texture widths a second the texture slides by on the race's animation clock, absent stands still; the picture alone slides, an `oag_shader` over it does not), `oag_pad` (`speedup` or `weapon`: a pad plate, below; absent is track art), `oag_pad_index` (with `oag_pad` only: which pad of that kind the plate shows, its position in `oag/pads/*`; out of range refuses the file), `oag_section` (the visibility section it stands in, below; absent is always drawn), `oag_shader` (a name in `[shaders]` of the mod holding the track file, drawn over the material: [`mod-shaders.md`](../architecture/wasm-extensions/mod-shaders.md), "A track surface"; absent is none; a non-string or empty value refuses the file) |

The cage bytes travel, but the `WO Track` header flag that turns the cage on
(`oag_vex::track::cage_flag`) has no field here, so a race on a track file runs no
collision cage ([collision-cage.md](../ghidra/functions/psp-pulse-usa/collision-cage.md#the-cage-is-a-contact-source-live-2026-10-20)).

A reader finds a collision node by its `oag_kind` extra (so a Blender object tagged with a
custom property qualifies whatever it is named), the rest by name. Mesh nodes without either
are counted as unread, never dropped silently. A non-identity node transform on a record is
refused (`Transformed`): bake it before export. The one exception is an art node an animation
moves (below).

### Pads per race mode

Ours, not measured; the law it mirrors is 2048's pad sets
([`pickups.md`](../gameplay/pickups.md#2048s-pad-sets)). A pad belongs to a set (`_OAG_PAD_SET`),
and the race picks which sets are on:

```toml
[pads.eliminator]
weapon_sets = 12   # bit 0 offensive, 1 defensive, 2 and 3 their elimination twins
speed = false      # the speed pads
```

The key is the race mode's name: `time_trial`, `speed_lap`, `zone`, `single_race`, `eliminator`,
`head_to_head`, `detonator`, `tournament`, `zone_battle`. A tournament leg with no `tournament` table takes
`single_race`'s. Both keys are optional. An unknown mode name or a mask outside `0..=15` refuses
the file; an unknown key inside a table is reported as unread.

- **Order**: Detonator replaces its weapon pads first (`weapon_sets` does nothing there; `speed`
  does), a mode without weapons hides them whatever the table says, then the table applies.
- **What wins**, per value: the campaign event's own (2048's `m_activeWeaponPads` and speed
  switch), then the track's, then the host title's mode default. It applies on **every** host
  title, not only the two that have pad sets. On a title without them, a mode the table does not
  name keeps every weapon pad.
- **A pad of no class is always armed**, so a mask only switches off pads that have a class.
- **A track with any `[pads]` table no longer takes speed pads from the `elim_` rule** (a 2048 or
  Omega Eliminator switching speed pads off because the track has `elim_` sets): the speed pads
  stay unless the event or the mode's `speed` says off, in every mode.
- A disarmed pad is neither drawn nor triggered, and a mod's pad list and pad properties hold the
  armed pads alone, each with its own properties.
- **A class limits what a pad hands out on every title**: a track file with at least one classed
  weapon pad is raced with the lists below on Pulse (PSP and PS2), Pure, HD/Fury, 2048 and Omega.
  A file that classes no pad, and every disc circuit, keep the title's own rule (pad sets on 2048
  and Omega, every weapon from every pad elsewhere).

| Class | Weapons |
| --- | --- |
| Offensive | Rocket, Missile, Quake, Cannon, Plasma, Shuriken, Repulser |
| Defensive | Turbo, Shield, Autopilot, Bomb, Mine, LeachBeam, Disruptor |

  The first five offensive and the six defensive are the 2048 lineage's
  ([`pickups.md`](../gameplay/pickups.md#2048s-pad-sets)). Shuriken, Repulser and Disruptor have no
  class in any original, so their place is a decision of this project, not a measurement:
  Shuriken and Repulser offensive (2026-12-28), Pure's Disruptor **defensive** (2026-12-29)
  because it does no damage (it is the predecessor of the Leech Beam, which 2048 and Omega class
  defensive).
- A weapon a title's table does not weigh never comes up. A mod's own pickup is in no class.
- On a title without pad sets, the mode picks no mask: the elimination twins and the race pads are
  all armed, each with its own class, unless the track's `[pads]` table says otherwise.
- A disc circuit exported to a track file keeps the classes its pads' names give it (HD's and
  2048's circuits have them), so the export is a marked file.
- **A classed pad is yellow (offensive) or green (defensive)** on every title, 2048's and
  Omega's colours (`ClassCycles::LINEAGE`), where its plate carries no picture of its own
  (2026-12-29). It takes the host's own weapon pad art, dimmed while the pad cools down:
  Pulse (PSP and PS2) and Pure draw the pad shape in the class's cycle, clamped to a flat
  colour. 2048 and Omega lend the disc's own yellow and green pads, with their material and
  glow. HD has no colour per class, so it lends its own pad and gives the
  lights its mask marks the class's cycle, dark while taken.
  An unclassed pad keeps the host's own colour. A textured plate is the author's and stands
  as it is. The add-on's own preview colour is unchanged (one amber).

The filtering is in the race load's simulation half, so `oag-server` applies it, and the extension
ABI is unchanged.

In Blender the set, the table and each plate's pad are authored in
[the add-on](../tools/blender.md#pads-per-race-mode).

Cross-title, checked against Omega: **ported**. Omega takes the same table and the same masks as
2048; its free Eliminator keeps the speed pads where 2048's drops them, so on an Omega host only
a track's `speed = false` (or an event) takes them (`track_pads_ground_truth`).

### Properties and triggers (for simulation mods)

A track file may carry **author-defined properties** for a [simulation
mod](../architecture/wasm-extensions/README.md#and-track-properties-2026-10-30) to read:
on a speed or weapon pad, on a trigger, and on the track itself. The engine gives none of
them a meaning. A property is a name and an `f32`; a bool is `1.0` or `0.0`. Refused by
name, on read and on write (`oag_trackfile::props`): a string, an empty name, two names on
one entity whose FNV-1a 32 hashes (the key a mod reads by) are equal, a pad property list
whose length is not the pad count, more than 64 triggers or more than 1,024 properties in
all (the ABI's caps, `oag_ext_abi::track`).

A **spline path** carries properties too: the glb spline node's `oag_props` extra is one
property object for that path (`Track::path_props`, one list per path or none). A mod reads them
off the path, and off every route that drives the path (the track region merges a route's paths'
properties), so a pit lane's `pit` finds its route (Checkpoint Circuit, the mod examples).

A **trigger** is a box placed like a pad (`_OAG_TO_WORLD`, `_OAG_MIN`, `_OAG_MAX`, local
space) with a name, but without a pad's vertical expansion: the box is the author's. A mod
hears a craft enter and leave it (`trigger-enter`, `trigger-exit`); the race does nothing
else with it.

In Blender ([the add-on](../tools/blender.md)): a custom property `mod_<name>` on a pad
empty (`oag/pads/<kind>/<i>`), on a trigger empty (`oag/triggers/<name>`, tagged
`oag_kind = "trigger"`, its box in **Box min** and **Box max**), on a spline object (tagged
`oag_kind = "spline"`) or on the scene is exported as `<name>`; anything else, a string or an array, is refused naming the object and the key.
A track without any writes none of these keys, so every earlier file is byte for byte what
it was (the disc exports in `trackfile_ground_truth` included). Round trip, refusals and the
schema: `crates/trackfile/tests/props.rs`.

### Channels: events between a track and mods

A **channel** is a name, `<mod id>/<name>` (the id of lowercase letters, digits, `.`, `-`, `_`; the
name the same without the `.`; at most 64 bytes), that travels as its FNV-1a 32 hash
(`oag_ext_abi::channel_key`, the hash a property's name has). A track sends and starts on them
with no module at all:

| Field | Meaning |
| --- | --- |
| `[channels] publishes` (manifest) | the channels the track sends. Repeats and names hashing alike are refused |
| `[[channels.send]]` (manifest) | optional: what the race sends by itself, by lap or by the time since GO ([below](#by-lap-and-by-the-clock)) |
| a trigger's `oag_emits[i]` (glb, on `oag/triggers`) | the channel a craft sends by **entering** trigger *i*; it must be in `publishes`. Raised for every craft, a person's or the AI's, on the tick it enters; the race raises it itself (`oag_raceplay::extensions`, `Beacons`) |
| an animation's `oag_on` (glb, see Motion) | the channel that starts it; any valid name, from a mod or from this track |
| an animation's `oag_on_value` (glb, with `oag_on`) | optional: start only on an event whose value equals this number (a finite float, compared exactly); absent starts on any value. A trigger's event carries `1` |
| an animation's `oag_off`, `oag_off_value`, `oag_gives_way` (glb, with `oag_on`) | optional, only where the animation moves collision: the channel, and the value, that plays it backwards, and the seconds after which it opens by itself ([below](#moving-collision)) |

Every module that runs in the race hears a trigger's channel on the next tick as an `Event::Mod`
whose `from` is `TRACK_SENDER`. The view starts each `oag_on` animation of art alone at the tick its
channel last fired (`Race::channel_started`), render only, and that is in no hash. An animation that
moves collision is started by the race itself, and its state is in the race's hash. Refused by name on read and write (`oag_trackfile::props`): a
malformed name, a trigger naming a channel the track does not publish. In Blender: a trigger's
**Emit**, an object's **Start on**, **Back on** and their values, and the scene's **Channels published**
([the add-on](../tools/blender.md)); `roundtrip.py channels` proves the round trip headless.
The manifest key is in `schemas/v1/track.tosd`.

#### By lap and by the clock

The race sends a channel by itself, with no trigger and no module
([ADR-0142](../architecture/adr/0142-a-track-sends-by-lap-and-by-the-clock.md)):

```toml
[channels]
publishes = ["me.track/shut", "me.track/open", "me.track/way"]

[[channels.send]]          # when the leader has completed two laps, and every three laps after that
channel = "me.track/shut"
on = "leader_lap"
after = 2
every = 3

[[channels.send]]          # half a minute after GO, once
channel = "me.track/open"
on = "go"
after = 30

[[channels.send]]          # every lap of the leader, a way for the next one
channel = "me.track/way"
on = "leader_lap"
after = 1
every = 1
values = [1, 2, 3]
```

| Key | Meaning |
| --- | --- |
| `channel` | one of `publishes` |
| `on` | `leader_lap`: the first craft to complete the lap. `craft_lap`: every craft that completes it, so a full field sends it eight times within seconds, and a gate follows the first ([below](#moving-collision)). `go`: the race's clock |
| `after` | how many laps have to be **completed**, 1 to 999: `after = 1` is the moment the second lap begins. For `go` the seconds after GO, 0 to 3600 |
| `every` | optional: and again every so many laps, or seconds from 1. Absent: once, and with `craft_lap` once for each craft |
| `values` | optional, 1 to 16 numbers: the race picks one for each send, and an `oag_on_value` or `oag_off_value` waits for its own. Absent: `1`, as from a trigger |

- The pick comes from the race's seed, the row's place in the file and which send of the row it is.
  It is the same on every machine, in a replay and after a rewind, and the same for every craft of a
  `craft_lap`. Another race has other picks. The same value may come twice in a row.
- A gate moves from the tick after the one that sent it, as after a trigger. With an order from a
  trigger in the same tick, `oag_on` wins.
- A module hears it on its next tick, about the craft whose lap it was (craft 0 for `go`), and art
  starts on it.
- Up to 16 rows. Refused with the row's number: a channel that is not in `publishes`, a number out of
  range, half a lap, a value that is not finite (`oag_trackfile::sends`).
- A lap cannot open a road that is shut: nobody completes one there. The loader's warnings about a
  gate that nothing opens count `go` and not laps.
- A build with no moving parts (the consoles) sends nothing.

### Motion (glTF `animations`, ADR-0076 decision 10, since 2026-10-29)

| Field | Meaning |
| --- | --- |
| A moving `oag/art/<n>` node's `translation`, `rotation`, `scale` | its rest pose (glTF's decomposed form; a `matrix` is refused). Its vertices are then in the node's own space. A rest pose on an art node no animation moves is refused (`Transformed`) |
| `animations[]` | glTF animations. A channel targets an art node, `oag/sun` or a floor or wall of the collision ([below](#moving-collision)); anything else is refused by name, path `translation`, `rotation` (`x, y, z, w`) or `scale` (the sun: rotation only). Samplers are float accessors, `LINEAR` (rotation by spherical interpolation, shorter arc) or `STEP`; `CUBICSPLINE`, normalised-integer keys and morph weights are refused. Times start at or after 0 and strictly increase; one channel per node property in the whole file |
| An animation's `extras.oag_on` | Optional: a channel name (`<mod id>/<name>`). The animation holds its first key until that channel fires (a trigger's `oag_emit`, or a mod's `emit`), then plays from the moment it did, on the same clock ([below](#channels-events-between-a-track-and-mods)). Absent: it plays from the clock's zero, as before |
| An animation's `extras.oag_on_value` | Optional, needs `oag_on`: a finite number. The animation starts only when the channel fires with exactly that value (a mod's `emit` value, such as Checkpoint Circuit's gate number; a trigger's event carries `1`); other values leave it holding its first key. Absent: any value starts it. Not a per-viewer filter: the scene is shared across split-screen views, so "only for the viewing player's craft" would need per-view animation state. Refused on read and write when not a finite number or without `oag_on` |
| An animation's `extras.oag_loop` | `loop` (absent too): wraps on the animation's length, its latest key; `clamp`: holds its last keys. Before a channel's first key it holds the first |
| `oag/sun`'s rotation | the sun's direction at time *t* is `[art.sun] direction` turned by the rotation from this rest rotation to the channel's rotation at *t*, so a lamp's own axis convention never enters |

The clock is the race's animation clock: the tick over 60, or `--anim-seconds`, never the wall
clock. `oag-trackfile` stores the keys bit for bit and samples nothing (it is in
`check-determinism`'s scan); the renderer samples (`oag_mesh::mesh::Keyed`, a third
`Motion` beside the `.vex` and `.rcsanimclip` forms, because their keys are evenly spaced and always
wrap). A file with no motion writes no `animations` and no `oag/sun`, byte for byte as before.

### Moving collision

Since 2026-12-28 ([ADR-0139](../architecture/adr/0139-a-track-file-may-move-its-collision.md)). A lift,
a gate, a sliding floor: an animation may move collision nodes, and the art of the same animation
moves with them. In a race both stand where the race's tick has them
([moving-collision.md](../physics/moving-collision.md#in-a-race)); a viewer's collision stands where
it starts. The loader report counts them (`moving collision: 4 object(s) in 3 animation(s), 0 of
them triggered`).

| Field | Meaning |
| --- | --- |
| A moving `oag/collision/<n>` node's `translation`, `rotation` | its rest pose. Its vertices are then in the node's own space. A `scale` or a `matrix` is refused, and so is a pose on a node no animation moves |
| `extras.oag_carries` | on a floor that moves: `false` lets it slide away under a craft, `true` or absent takes the craft along. A floor that rises lifts the craft either way. Refused on anything else |
| `extras.oag_name` | what every message calls the object |
| The animation's `oag_loop`, `oag_on`, `oag_on_value` | as for art, and the same for both. Without `oag_on` it starts at the race's first tick. With it, a start is ignored while it runs. When it has ended, another start plays it again if it ended where it began; one that ended elsewhere (a gate that stays open) has played its one time, unless something sends it back |
| The animation's `oag_off`, `oag_off_value` | Optional ([ADR-0141](../architecture/adr/0141-a-moving-part-may-be-sent-back.md)). A channel, and the one value it has to carry; without the value any will do. It plays the same keys backwards from wherever the animation is, and `oag_on` turns it forwards again, any number of times |
| The animation's `oag_gives_way` | Optional, needs `oag_off`. How many seconds a craft waits at the gate, shut for good, before it opens by itself: 1 to 600, **15** when absent, 0 for never ([how it is counted](../physics/moving-collision.md#in-a-race)) |

**A gate that opens and shuts** has `oag_on`, `oag_off` and `oag_loop = "clamp"`, and its keys say
one way only: shut at the first key and open at the last, or the reverse.

- An order takes effect at once, in the middle of a movement too: the gate turns round where it is,
  and needs as long for the way back as it has gone.
- An order to go where it is going already, or where it stands, does nothing. A full field that
  crosses one trigger sends eight orders within seconds, and the first of them counts.
- Both orders in one tick: `oag_on` wins, whichever craft gave which.
- A craft in the way of a gate that turns round is pushed or caught as by any other wall.

An animation is as long as the latest key of anything it moves, art included, so a collider and its
picture start again together. Names are the link: an animation that moves collision has a name no
other has. A viewer or a map takes the collision as it starts with `Track::stand_still`.

**What is refused**, on read and on write, with the object's name and what to change
(`crates/trackfile/tests/moving.rs`):

- a mag floor, a reset surface, a cage, a pad, a trigger, the start or the line that moves;
- any point faster than **120 units a second**. The message says how fast and between which seconds;
- an animation longer than **120 seconds**, by the last key of anything it moves, art included;
- a loop that ends somewhere else than it began;
- `oag_off` on a loop, without an `oag_on`, on an animation that moves no collision, or where one
  event would start the animation and send it back;
- `oag_gives_way` without an `oag_off`, or neither 0 nor from 1 to 600;
- `STEP` keys, an animated size, and two animations for one collider;
- more than 64 colliders that move.

**What gets a warning** and is read all the same (`Loaded::warnings`, in the loader report), for a
wall that waits for a trigger:

- it starts shut across the line, and has no trigger that opens it between the grid and itself,
  whichever way round a fork a craft takes. A gate across one arm of a fork whose other arm is open
  may be opened by anything the track sends, a lap too;
- its order shuts the only road, no trigger of the track sends what would open it, and it does not
  give way;
- it is across the line less than **3.5 seconds** after its order, which is what the fastest craft of
  any title needs to stop or to be through
  ([the figures](../physics/moving-collision.md#in-a-race)). Let the first keys stand still, and show
  a light or a sign that starts with them.

A module that sends the channel is not seen, so there the first two may be ignored. But an online room
and a room with more than one title run no modules: a gate that only a module moves stays there as the
file has it, or gives way.

**Advice for makers.** The figures are from the tests of the
[physics](../physics/moving-collision.md) with one craft of Pulse's.

- **Slow a lift down at the top.** A floor lifts and never pulls down, so a craft leaves a lift that
  stops dead. At 5 units a second nothing happens, at 30 the craft hops about 10 units, at 120 it
  flies over 120. Blender's own easing does this for you, as long as the last keys are not set to
  linear.
- **Let the race find the road open.** At time zero the line has to be drivable: a gate starts
  open, and a sliding floor starts where it joins the road.
- **Put a gate's trigger before the gate**, a good way before it. Opponents wait at a gate that is
  shut, know when one on the race's clock opens, and cannot know that a trigger is missing. A gate
  with an `oag_off` gives way to them after its seconds; at any other the race treats them as stuck
  after 20.
- **Leave 330 units of road before a fork** if one of its arms has a gate. Up to there an opponent
  changes to the open arm.
- **Opponents do not ride.** A floor on their line that is away at times is a gate to them, which
  they wait for. Do not lead their line over a lift that they would have to stand on.
- **Keep everybody out from under a lift.** Hang a wall on its open side that goes up with it, as the
  example does. A craft under it is caught as it comes down.
- **A wall costs shield**: a hit at 30, 60 or 120 units a second takes about 1, 2 or 4 of 100.
- **Leave a reset surface standing** under the whole way of a floor that slides over a gap.

The example is `blender_moving.track.toml` among the crate's fixtures, built by
`scripts/blender/moving_parts.py`: a floor sliding over a gap, a lift to a deck, and a gate. The
mod examples have it as `moving-parts`. Gates that open and shut again, by lap, by the clock, by a
trigger and from a module, are in the mod examples' `switchyard`, built by its own `switchyard.py`.

## What format 1.x carries no field for

`oag_trackfile::ABSENT`, named in every loader report and **drawn as nothing**: fog, point
lights, clouds, sound emitters, the Zone variant
(see [Zone mode on a track file](#zone-mode-on-a-track-file)). Keyframed node motion is carried
since 2026-10-29 (above). Of texture animation only a steady slide is (`oag_scroll`), and a disc
export writes none.

A file with **no art section** races on flat-shaded floor and wall collision, with no sky, sun
or lens flare, and its report says so. With one, the loader (`oag_raceplay::foreign::art`)
draws:

| Part | How |
| --- | --- |
| Art meshes | One draw each, vertices in file order, in the draw list its blend class names, each list ordered by `oag_layer` and then file order (a stable sort, `Model::sort_by_layer`), as the Pulse/Pure track model (`oag_mesh::mesh::Model`) is built. `oag_alpha_ref` is the draw's own alpha-test reference (`DrawCall::alpha_test_ref`, per draw as on the disc). A mesh whose texture does not resolve is **not drawn**, and the report counts it; if no mesh draws (a Pulse export raced on a Pure host), the collision is drawn flat-shaded. The model sphere (far plane, framing) is never smaller than the collision's. With `[art] draw_collision = true` the flat-shaded collision is drawn too, merged under the art into one model (`foreign::art::under_collision`, `oag_mesh::mesh::merge`), and the report says so: for a track whose art does not cover the road. |
| Pad plates | A mesh tagged `oag_pad` is drawn in the host's pad model of that kind (`Loaded::pad_model`, `weapon_pad_model`) instead of the track model, built the same way, so the disc's rule applies: a weapon plate is decoded in every mode and drawn only where the mode has weapons (`Scene::new`; the report says `drawing the track file's weapon pad plates` or `decoded but not drawing (weapons off in this mode)`). Visual only: what a pad does is `oag/pads/*`. A plate an animation moves is refused. **Which pad a plate shows** is `oag_pad_index`: a weapon plate whose pad the race leaves out ([Pads per race mode](#pads-per-race-mode), or 2048's sets) is not drawn, and every speed plate is hidden when speed pads are off. A weapon plate with no index stays drawn and the report says so when a pad is off. A disc export writes no index (checked: a Pulse or Pure circuit's pads have no class, so none is ever disarmed). Host-placed pads sit on the armed volumes only. A disc export writes each circuit's own plates (`mesh::build_pads`, `build_weapon_pads`) tagged, over the same texture rows. **The host's own pad art (2026-10-29, `foreign::art::host_pads`)**: a kind whose plates carry no texture (the add-on's `Place Pad Plates` with no material, which are coloured quads) or that has volumes and no plate at all takes the donor circuit's first pad of that kind (`mesh::build_pads_placed`, `build_weapon_pads_placed`) drawn once on each volume's frame, lifted 0.3 along its up (chosen, not measured: the add-on's default plate lift): the disc's texture, texture coordinates, blend and layer (no texture animation: [pads do not animate](pads.md#a-pads-texture-does-not-animate)), one `node_vertex_ranges` entry per volume so the weapon pads' colour cycle runs. The donor is the first circuit the art names (a host texture, then its sky), else the title's default circuit. A textured plate (a disc export's) stands untouched. A donor with more than one distinct pad payload of the kind (Pure's `01_Vineta_K` has 3 speed pads) draws its first node's and the report says so. A donor that authors none or will not read leaves the file's own plates drawn and the report names why. Pulse PSP and PS2 and Pure: **ported** (equal to the circuit's own first pad on every circuit of the image, `trackfile_ground_truth`). **HD, 2048 and Omega: ported** (2026-12-29, `load::borrowed_pads`, `pad_plate_look_ground_truth`): their pads are baked into the `.rcsmodel` in world space, so one pad of one circuit (`RaceDefaults::pad_donor`: HD's `02_track`, whose pads are all addressed and nearly flat; 2048's default circuit; Omega's `altima`) is cut out by its volume, levelled onto its own frame and stood on each volume of the file, turned half round where the donor authors it against the direction of travel (HD's weapon pads are raised blocks lit on one side, so an unturned copy shows its unlit backs; its speed pads are authored forward; measured against the circuit's own spline, `faces_back`) (a weapon pad takes the donor's first pad of its class by node name, `offensive` or `defensive`, never an `elim` twin; an unmarked one, and any on HD's donor, takes the first). Only the pad geometry and its own pictures are kept. On these three titles the choice is per pad, not per kind: a pad with a textured plate on it keeps the author's, every other pad takes the donor's, so none is invisible in a partly plated file. The donor is read on a thread of its own beside the livery and grid (`raceplay/src/load/borrowed_pads.rs`). Measured 2026-12-29, release, a track file with pads, five loads each way, 24 cores under other load: the whole load's best time is about 0.05 s longer on all three titles. The thread itself takes 0.2-0.9 s; 2048 and Omega never waited for it, HD waited 0.13-0.34 s of it (its speed and weapon pads are two builds of the donor model). The read adds about 0.45 s on 2048, 0.6 s on HD and 0.8 to 1.2 s on Omega to the load (release build, one desktop, warm cache) |
| Textures | `image`: the PNG beside the manifest. `host`: the named node of that circuit, decoded as the race loader decodes it (the PS2's external texture set included). A picture the disc in the drive keeps elsewhere is looked for ([below](#another-platforms-disc)). A miss is named by entry and name; nothing stands in. Rows no mesh or flare names are not resolved. |
| Sky | The named circuit's `Skycube`, through the disc circuit's own sky path. |
| Colours | `COLOR_0` is converted once, by sRGB's piecewise curve, to the gamma bytes the renderer draws (`byte / 255`), **rounded** to the nearest byte (chosen, not measured: the curve's last-bit error would drop an exact byte a step). Alpha is on no curve and is quantised the same way. A mesh with `oag_lit` set takes no byte grid: its colour is no PSP vertex colour (the `.vex` path gives such a vertex an invented grey no byte spells), so it is the curve's gamma float. All of it is `oag_raceplay::foreign::art::colour`, render-side: `oag-trackfile` stores the linear numbers untouched and does no `powf` (`check-determinism`). |
| Sun | Its direction is the `mapped` shadow tier's when `shadows` is set; otherwise that tier keeps the host title's axis. |
| Hull lights | Pulse and Pure on the PSP (the host title's `hull_lights` rule): the GE rig (`oag_mesh::hull_lights::HullLights`) from `[art.ambient]`, the sun as directional 0 and the directional `[[art.light]]` rows after it, four at most, each colour times its intensity converted to its gamma byte and clipped to `255`, built at the bare scale as `HullLights::from_track` builds a circuit's; a direction is taken as written. The craft's own darkening is the spline's `_OAG_LIGHT_SCALE` bytes, read through `oag_race::Course::light_scale_at` as on a disc circuit. On a side road they are that road's own (`oag_raceplay::branch_light`: the nearest road, height counted); on a disc circuit the ring's stand, as the original's do. An HD-family host's authored-light equation (`Light::authored`) is not fed the sun yet. |
| Lens flare | Pure's flare (`oag_fx::lens_flare`) along the sun, or its own `direction`, in the sun's colour unless the flare names one (converted from linear to the gamma float the ring law steps), with the atlas row's picture. |
| Motion | Each moving mesh becomes a node of the model's `anim_nodes` table, its vertices tagged with the slot (`GpuVertex::xform`), so the per-frame node matrices, the unculled moving-draw path and the `mapped` tier's moving casters take it as they take a disc circuit's `Anim Transform`. Meshes with identical rest pose and channels (one Blender object's material slots) share a node; past the table's 384 the rest stand at their rest pose, reported. The model sphere reaches every moving vertex at each key time. A turning sun turns the `mapped` shadows' direction and a flare without its own direction (`SceneryFx::sun`, `lens_flare_direction`); the hull rig keeps the pose at time zero. The loader report says `art motion: N animation(s), M mesh(es) on K node(s)`. |

What a mesh carries and the disc's draws have more of, so is lost by an export: texture
animation, geometry motion (an `Anim Transform`'s vertices are written at their time-zero
pose), level of detail (the finest tier is written), the per-frame depth order of list B
(`DrawCall::depth_point`), point lights (the hull rig's
`wopoint`/`wospot` slots), and the gantry's live panel, which is not part of the track model. The
render layer, the per-batch alpha-test reference and every `DirectionalLight` and `AmbientLight`
travel (since 2026-10-29), and so do the PSP glow stamp (`oag_glow`) and the extra shine pass
(`oag_shine`); the sun casts nothing on a disc export, whose shadows follow the host
title's own axis. The pad plates travel too (since 2026-10-29, `oag_pad`).

A race on a track file therefore has no start gantry and counts down on the HUD
([start-gantry.md](../rendering/start-gantry.md#a-start-with-no-gantry-2026-12-11));
there is no field for it.

## Another platform's disc

A title's discs do not all keep a picture in the same place, so a track made with one can miss
pictures on another. Pulse on the PSP and on the PS2 is the measured pair: of 158 pictures one
track borrows from eight PSP circuits, the PS2 disc has 120 where the file says, 8 of the rest
elsewhere, and does not have the other 30. A `host` row is looked up in this order
(`oag_raceplay::foreign::art`, `host_lookup.rs`):

1. The circuit and name it spells. The build root the PS2 disc's names carry (`Wipeout PSP\PS2\`)
   does not count.
2. Each place in its `also` list, in the list's order. This is the author's choice, so it may name
   another picture that fits as well as the same one.
3. The same asset path, spaces aside (`Dark Track Textures` is the PS2's `DarkTrackTextures`), in
   that circuit and then in every other circuit the file names, in file order. A `name` without a
   directory is not looked for: two circuits use one file name for two pictures.

What no rule finds draws nothing, and the report names it. The report also counts what the third
rule found. The lookup changes nothing on the disc a track was made with, where the first rule
answers every row. It is a matter of the picture alone: two players of one race may see different
pictures.

HD, 2048 and Omega: **checked, applies**: the first two rules are the same code. The third has
nothing to do there, because their pictures are files with one path for every circuit.

`just suggest-host-textures` ranks what the other disc has for each missing picture and writes the
`also` lists to choose from ([blender.md](../tools/blender.md#another-platforms-disc)).

Proof: `host_lookup_ground_truth` (both Pulse discs: every row found where the file says on the
PSP; on the PS2 one through `also`, one in another circuit, one with its folder spelled without
spaces, one missing).

## Trackside cameras and a screen

A `[[art.camera]]` row is a place a trackside camera stands, `eye`, and the point of the road it
covers, `aim`, both world space. The finish director and a wrecked craft's camera cut to the one
whose `aim` the craft is near, as they cut between a disc circuit's own cameras, and turn to follow
the craft. A track without rows keeps the engine's cameras that need no place.

`[art.screen] mesh = "<name>"` shows the running race on that mesh, filmed by a director of its own
that cuts between the track's cameras (`oag_raceplay::big_screen`, drawn by `scene::big_screen`).

- The mesh is one flat 16 by 9 rectangle with a texture, its texture coordinates running 0 to 1
  across it, `v` either way up. A name no mesh has, one two meshes share, a mesh without a texture
  or one that moves is refused.
- Its own texture is what it shows until the first picture, and what it goes on showing in an
  engine that does not know the key, in a race with no camera to film from, or in a mode without a
  screen. Author a picture that stands on its own.
- The picture is laid on a grid of lamps (`oag_post::led_wall`), so the mesh is lit by nothing
  else: set `oag_glow` for the light it throws into the bloom.
- **Frame cost only while it is in view**: the screen is filmed when a view of the frame stands
  before it, within 900 units, with it in the picture. A mod's `portal_view` goes first; the screen
  then holds its last picture.
- The race, its hash, a replay and the player's camera never see any of it.

## The board over the start line

`[art.start_board] mesh = "<name>"` puts the host title's own counting card on that mesh: `3 2 1 GO`
with the race's countdown, and in the laps after what the title's own circuits show there. The card
is the one the title's default circuit names, drawn and clocked by the path a disc circuit's board
takes ([start-gantry.md](../rendering/start-gantry.md#a-track-files-board)); a mode that swaps the
board on the disc swaps it here.

- The mesh is one flat 4 by 1 rectangle, its texture coordinates running 0 to 1 across it, `v`
  either way up. A name no mesh has, one two meshes share, a mesh that moves or the one that is the
  screen is refused.
- Its vertex colours tint the card, so leave them white. Its own texture is what an engine that does
  not know the key shows there.
- A title with no such card draws nothing there and the report says so: stand the board before a
  panel, not before a hole.
- The race, its hash and a replay never see it.

## Particle effects in the scenery

`[[art.effect]]` plays one of the host title's particle effects at a place in the scenery. The file
holds the **name**; the effect is read from the player's disc.

| Key | What |
| --- | --- |
| `name` | the effect's name in the host title's own circuits (`WO_...`). One the title does not have draws nothing and the report says so |
| `position` | where it plays, world space |
| `up` | the unit direction its emitters' own up axis points; downwards for a rain of sparks from a hanging cable |
| `bursts` | optional `{ every, at = [[start, length], ...] }`: a round of `every` seconds on the race clock and the bursts in it. Absent plays all race long |
| `light` | optional `{ colour, inner, outer }`: the light it throws on a craft while it plays, full inside `inner` and gone at `outer`. Drawn where the host lights its hulls from placed lights (Pulse and Pure on the PSP) |

**At most one burst may begin within any second** (`oag_trackfile::art::effect::MAX_STARTS_PER_SECOND`),
all effects of the file counted together, wherever they stand, and across the end of a round too; a
file that asks for more is refused. Effects with bursts share one `every`: rounds of different
lengths would drift until two bursts met. More than three flashes
in a second can hurt a player sensitive to them, and one burst may flare more than once. Bursts that
overlap or leave the round are refused as well.

The particles are drawn after the scene and fade out where they meet a surface
(`oag_fx_render::psys::soft`), so a big quad beside a wall ends in no hard line. The race never
reads any of it.

## What can be seen from where

`[[art.section]]` cuts the circuit into at most 64 sections, so that a stretch of road draws only
what can be seen from it. A file without the table draws all of its art, which is what a small
track wants.

| Key | What |
| --- | --- |
| `id` | the section's number, 0 to 63 |
| `min`, `max` | the box about its meshes, world space; a section whose box is out of view is not drawn |
| `sees` | the numbers of the sections that may be drawn from inside it; it always sees itself |

An art mesh names the section it stands in with `oag_section` in its node's extras. One without it
is always drawn, and a mesh an animation moves may not have one. A spline point names the section a
craft there is in with its `section_id`. The table becomes the section partition a Pulse circuit's
`section` nodes give (`oag_raceplay::TrackVisibility::of_track_file`), so the rules are that one's:
the craft's and the camera's own rows are joined with those two sections along the spline, a craft
off the road draws everything, and a trackside camera draws the row of the craft it follows. A row
has to cover what the trackside cameras near it see.

The table says nothing about collision, and an engine that does not know it draws everything.

## Census and round trip (2026-10-11)

| Check | Result |
| --- | --- |
| Disc circuits exported, written, read back, compared field by field (`trackfile_ground_truth`) | **80 of 80**: Pulse PSP EU, PSP USA and PS2 EU, every circuit of each `PI_Track` list, the reversed ones included. `ai`, `start`, both pad lists, every collision node's kind, name, version, vertices, triangles and vertex scalars equal; a second write of what was read is byte-identical. |
| Other titles' default circuits | Pure PSP EU, HD/Fury PS3 EU, Omega PS4 EU, a 2048 DLC `.vpk` and the 2048 base game (`altima`, from `data/extracted/vita/PCSF00007`) export and read back the same. The base `.pkg` itself is PFS-encrypted and is not read in place (`oag-disc` refuses it by name); `just play 2048` and this check read the package decrypted and extracted offline with its zRIF (`data/encrypted/keys/README.md`), which is how its base circuits are checkable (2026-10-29). |
| Art proof (ADR-0076), `every_*_circuit_exports_and_reads_back_the_same`, one test per image (2026-10-29) | **96 of 96** circuits: Pulse PSP EU and USA (24 each), PS2 EU (32), Pure PSP EU and USA (8 each). The track model rebuilt from the exported, written and read-back art equals the circuit's own (finest LOD tier): every draw in each list's order, its vertices' position, normal, colour, texture coordinate and `lit` flag bit for bit, its triangles, texture slot, blend class, culled flag and bounds. 162,366 draws, 17.4 M vertices, 16.1 M triangles; 12,718 used texture slots resolved by name and equal pixel for pixel (38 share an asset path with another node and still resolve to the same pixels); 96 skies; 14 Pure flares equal the circuit's own node and atlas. Since 2026-10-29 (landing 2a), through linear `COLOR_0` and back: each draw's layer and alpha-test reference too; the hull rig built from the file equals `HullLights::from_track` on the circuit on **96 of 96**; the whole vertex and index buffers equal the `.vex` build's on 76, and on the other 20 (the circuits with `LodGroup`s: Pulse PS2 13 and 16, PSP 03, 10, 13 and 16, forward and reversed) once the coarser tiers' vertices and indices, which `keep_nearest` leaves behind with no draw reading them, are dropped. All 14 Pure flares lie off the circuit's first directional light, so each carries its own `direction`. Since 2026-10-29 (`motion-pads`) the pad plates: the speed and weapon pad models built from the meshes tagged `oag_pad` equal `mesh::build_pads` and `mesh::build_weapon_pads` on the circuit draw for draw, by the same per-draw comparison and texel for texel (Pulse PSP EU 24 and 24, 1,701 draws; Pure EU 8 and 8, 194 draws). Raced from the file, 03_Track and 16_Track's pad models are the circuit's in vertices and triangles, a weapon plate lies within 10 units of every weapon pad volume, and Time Trial decodes the weapon plates without drawing them. |
| Workshop `Original` tracks (27) mapped, written, read back | 27 of 27 equal. |
| Lone AI craft, native circuit vs its exported file, world hash every tick, 3,600 ticks | identical on `03_Track` (Moa Therma) and `16_Track`; the hull rig the file's light builds equals the native load's (`loaded.light.hull`). |
| Lion's Den, `--ballisticng-track` vs its converted file, 3,600 ticks | identical. |
| The committed fixture (`tests/fixtures/oval.*`, a rounded octagon, 64 control points) | a lone AI craft gets round it: lap 4 in 7,200 ticks, no respawns, on Pulse's physics. |

**What does not survive a disc round trip**, all by construction:
`CollisionNode::node_index` (a position in a `.vex` tree; becomes the node's list position),
`CollisionMesh::chunks` (byte ranges into the disc payload; empty), and what the `.vex`
authors that the format has no field for (the absent list, and the art losses above). The
simulation reads none of them, which is why the world hash agrees with the art present too.

**Where the proof is not bit for bit, and why.** The buffers of a circuit with level of detail:
the art carries the finest tier only, the `.vex` build keeps the coarser tiers' vertices and
indices after dropping their draws, so the proof holds those circuits to buffer equality with the
leftovers removed. A draw under an `Anim Transform` (9,193 of them) is bounded by the
box of its placed vertices; the `.vex` build boxes it in anchor space and lifts only the
centre, a sphere up to about 8% wider or narrower, so these are compared against the box of
the reference's placed vertices instead.

## Cross-title (2048 and Omega)

The model is the loader's, which every title reaches through the same `track_inputs::resolve`:
**ported** for Pure, HD, Omega and 2048 (the default-circuit round trip above, each with its own
collision source, 2048's through `track_col.col`). Reading a file back races on a host title's
physics; HD, 2048 and Omega as hosts are not exercised (a Pulse image hosted every race).

The art section: **checked, applies, not wired** for HD, 2048 and Omega. Their circuits draw
from the `.rcsmodel` beside the `.vex` (HD's container, and 2048's re-cooked for Omega), whose
materials carry a shader table, lightmaps and blend factors the art material does not have a
field for; the exporter writes no art for them and says so in the notes
(`art not exported: this circuit's geometry is in its .rcsmodel`), and a host reference names
only a `.vex` `Texture` node. 2048 and Omega share that material model, so one lane serves both.

## How to race one

`oag-game --track-file <manifest>` and the RACE REMIX route below both work in every build, with or without the
`ballisticng` feature (CUSTOM lists own-format tracks either way; see
[menus.md](../architecture/menus.md#race-remix-custom-tracks)).

Put the `*.track.toml` and its `.glb` in a track directory (`$OAG_TRACKS`, `data/tracks`, `tracks/` beside the program,
`<data dir>/oag/tracks`; one level of subdirectory is read too), then RACE REMIX, TRACK TITLE
`CUSTOM`, TRACK `<title> (TRACK FILE)` (the manifest's own title), START
([menus.md](../architecture/menus.md#race-remix-custom-tracks)); or `oag-game --track-file <manifest>`.
A folder mod's `tracks/*.track.toml` is listed on CUSTOM the same way, on the titles the
mod is for, and a campaign can race it ([mods.md](../tools/mods.md#campaigns-pilots-and-tracks-campaigns-pilots-tracks)).
A manifest or glb that will not read is listed dimmed with the reader's reason. The format carries no
author field, so none is shown.

A track that borrows nothing from a disc (only its own images, or no art) races on any title. One
whose art borrows from a disc (`track.host`) races with that disc as the track source: on its host's
own title natively, on any other as a Race Remix, which the game arranges itself when this machine has
a disc of the host (`--track-file` on an HD disc with a Pulse disc present races Pulse's track side
under HD's craft and says so in the log). With no disc of the host the race is refused by name. RACE
REMIX's CUSTOM always takes the track side from the host's disc and lists a file whose host this
machine has no disc of dimmed. `track.titles`, when present, limits the titles whose craft may race
it.

### A race with no disc, in code

`oag_raceplay::track_race` builds a race on a `Track` with nothing read from any
disc, for a caller that has no title at all (a demo, a web page's background):
`setup(track, ship(), seed)` maps the track into the simulation as
`--track-file` does, `start(setup, view, craft)` keeps that many craft, all
flown by the AI with slot 0 on the autopilot, as an attract demo has it. The
ship, `ship()`, is ours, tuned so the AI laps at about 150 units a second and a
mag floor holds it through a vertical loop. The track's speed pads are armed.
The test `tests::track_race::every_craft_laps_a_track_file_with_no_disc` races
three craft on the fixture oval and sees each take its speed pad.

The ship is sized in a Pulse craft's proportions, measured on Pulse PSP EU
(`Data\Ships\<Team>\handlingstats.xml` and `Data\XML\HandlingStats.xml`, read
with `oag-wad cat ... --expand`; ratios only, no values carried): the hull's
`<Misc length>` is about a third of a 40-wide road (a quarter once the craft's
global `0.75` scale applies, `oag_physics::hover::TARGET_GLOBAL_SCALE`), its width
about a third of its length; the hover target is `0.75 * ride_height`, about a
tenth of the road's width; airborne gravity is `flight_gravity` units/s² times the
class scale (`docs/physics/airborne-ground-truth.md`), so a jump's airtime at a
given take-off speed and angle comes out as Pulse's.

A completed barrel roll's payout adds `Engine::turbo` to the thrust for
`roll_turbotime` (`oag_physics::ShipState::roll_payout_timer`). `ship()` takes
Pulse's own figure, `turbo="200"`, the same in all four of Assegai's
`<Engine>` classes on Pulse PSP EU: against our engine `amount` of `0.6`, about
Pulse's `0.564` class once scaled (`oag_gameplay::handling::ENGINE_AMOUNT_SCALE`),
the payout is about three times full thrust, as it is there. An earlier `0.3`
left a roll's payout with no visible boost.
`tests::track_race::the_no_disc_ship_is_boosted_by_a_rolls_payout` holds it.

The ship's grip, steering ramp, airbrake and engine response are fitted to a
mid-weight Pulse craft's, measured through the same race:
`track_ship_handling_ground_truth` (`oag-raceplay`, `just test-data`) flies both
through `track_race` on one flat floor with every reset trigger off, from held-thrust
cruise, and asserts each of ours within 10 % of the craft's, read off Pulse PSP EU
at run time. Every Pulse team's `mass` is 1, so mid-weight is the median full-lock
yaw rate of the eight teams in the class whose cruise is nearest ours: Qirex, Flash
class. Across the eight Flash craft the yaw rate runs 1.16 to 1.51 rad/s, the
settled slip 15.0 to 18.4 units/s, the airbrake-into-lock speed loss 11 to 16 % and
the thrust rise 1.05 to 1.80 s; the rest agree within 4 %. The fit, ours against
Qirex:

| Step input | Measure | Before | Fitted | Qirex Flash |
| --- | --- | --- | --- | --- |
| Full lock from cruise | s to 90 % yaw rate | 0.57 | 0.55 | 0.53 |
| | settled yaw rate, rad/s | 1.47 | 1.43 | 1.37 |
| | settled lateral slip, units/s | 56.2 | 16.9 | 17.1 |
| Lock released | s for the slip to fall to 1/e | 0.85 | 0.37 | 0.37 |
| One airbrake, 1 s | largest drift angle, deg | 14.5 | 9.0 | 9.0 |
| | speed lost against no airbrake | 0.0 % | 6.4 % | 6.2 % |
| Airbrake into full lock, 1 s | yaw rate, rad/s | 1.79 | 2.61 | 2.52 |
| | speed lost | -11 % (gained) | 14.5 % | 14.1 % |
| Thrust from rest | settled speed, units/s | 152.6 | 152.6 | 147.9 |
| | s to 63 % of it | 1.05 | 1.53 | 1.55 |

It was floaty because the ground grip was a fifth of Pulse's and the steering
ramp fell off at a quarter of the rate, so a turn built three times the sideways
slip and kept turning after the stick was released. Fitted by a grid over grip,
the ramp's fall-off, the airbrake's turn and `accelcap` (best maximum error 4.2 %):
`grip_ground` 11, steering `falloff` 700, `accelcap` 19 land near but not on
Qirex's; steering `gain`, the airbrake's `turn`, `slidegrip` and `drag` land on
Qirex's (the airbrake's `drag` is the term that decides whether an airbrake into a
turn slows the craft or, at our earlier 5, speeds it up). Turning `amount`, engine
`amount`, the airbrake's lateral `amount` and its ramp stay ours.

What such a caller draws without the view comes from the same code the game uses:
the barrel roll's drawing law is `oag_race::roll`, beside `oag_race::chase_rig`;
the chase view's field of view is `oag_raceplay::speed_widened_fov_deg` (the
original's speed widen), `boost_kicked_fov` and `step_boost_kick` (the boost
kick), which the game's own views call (`tests::chase_fov`); a craft's latest
wall or craft contact is `RaceSim::last_contact_of`, a per-tick output kept out
of `state_hash`
(`tests::track_race::a_wall_contact_is_reported_and_kept_out_of_the_state_hash`).

A race with no end that a destroyed craft must not leave short (an attract race)
can ask for the Eliminator's respawn in its own mode: `RaceSim::set_respawn_destroyed`
brings every destroyed craft back after the Eliminator's delay (2.3 s, 2.5 s for a
person's), with a full shield on the racing line, solid to other craft until then,
and the person's race not ended by the wreck; the kill credit and score stay the
Eliminator's alone. No title does this outside the Eliminator
([race modes](../gameplay/race-modes.md), "A destroyed craft is out of a single
race, not respawned"), so it is a caller's choice
(`tests::track_race::a_destroyed_craft_respawns_and_laps_on_when_asked`).

### Measuring a track's loops

```sh
cargo run -p oag-trackfile --example track_loops -- <manifest.track.toml> [side-view.csv]
```

For every spline path that turns over (its up vector points below the horizon),
prints the loop's height and extent in its own plane, where it exits against
where it entered, its lateral drift, the road's width through it, and the radius
of curvature against the turn; the csv is the side view, point by point. It reads
any track file, so a disc circuit exported to one
(`cargo run -p oag-raceplay --example export_track -- <image> <track or -> <out.track.toml>`,
written under `data/` and never committed) is measured the same way as one of ours.

### Measuring a track's gaps and pads

```sh
cargo run -p oag-trackfile --example track_gaps -- <manifest.track.toml>
```

For every spline path, the road a craft flies (the feeding path's tail, the path,
the next path's head, so a path joined by junctions is not closed on itself):
every stretch with no `Floor` or `MagFloor` under it (a ray along the point's
own down from 20 above, 40 long) with its length, the drop and the pitch at
both lips, then a point-by-point profile; and every speed pad's distance along
the path, its offset across and its box. On Pulse PSP EU's `13_Track` (Platinum
Rush) the tool finds one gap (no floor under nine consecutive points, the spline
running straight across; not yet confirmed against a picture), 54 units long on a 30-wide stretch, taken
off a ramp climbing at about 6.5 degrees, landing at the lip's height on a 6
degree downslope, with a speed pad on the take-off lip; pads are about a quarter
of the road wide and as long as wide, often in twos and threes side by side.

## Zone mode on a track file

`--mode zone` on a track file, RACE REMIX's MODE Zone on CUSTOM and a campaign `zone` event with
`file` all race the file's own loop and spline as the Zone circuit (2026-10-29; before it the loader
refused it by name). A disc keeps a Zone circuit's look in a file of its own (Pulse's `zone_` variant,
Pure's and HD's separate circuits), and a track file has no such file, so **nothing of that is borrowed
from a disc circuit and nothing is invented**:

| Part | On a track file |
| --- | --- |
| Geometry, spline, collision, start | the file's own |
| Craft, handling, speed ramp (the title's `<Zone>` start, increment and recharge), Zone HUD, ship and speech sound banks, stage names | the host title's own Zone ones, as for any Zone race |
| Zone circuit environment (a circuit's Zone meshes, lights, fog, `Skycube`) | drawn as nothing; the file's own art and sky, if it has them, stand |
| HD's `ZoneSky.gtf` (a title-wide Zone default) | drawn when the file carries no sky of its own; a file with its own sky keeps it and the report says the Zone sky is not drawn over it |
| HD's stage grade (`zonemode.effectsettings`, per-stage textures; title-wide) | applied over the file's model, as on an HD Zone circuit |
| The title's Zone start-gantry board, track sound emitters | not placed (a file has no gantry node or emitters; a gantry in its own art stands) |

The report carries `zone: a track file has no Zone variant, ...` and the schema's absent list.
Ground truth: `trackfile_ground_truth::a_zone_race_on_a_track_file_*` (Pulse: the autopilot flies the
ramp to zone 24 round the fixture and the example Octagon with no respawn; HD: the Zone sky and grade).
The autopilot is not a physics reference: it only shows the loop can be flown. On the Octagon it
clears zone 24 in a little over four minutes and wrecks at zone 626 (about 104 minutes).

**Cross-check, 2048 and Omega: ported.** `a_zone_race_on_a_track_file_loads_and_climbs_on_every_title`
loads the oval in Zone on Pure, HD, Omega, the 2048 base package and Pulse's PS2 disc, asserts the
report line and the title's `<Zone>` ramp, and the autopilot's zone counter climbs. Each title flies its
own Zone craft, ramp and HUD; only HD has a Zone sky or a title-wide grade to draw (a test of its own).
Checked, differs: Omega's and 2048's per-circuit Zone environments are not something a file can name,
so a file gets nothing of them (drawn as nothing, as above).

## Open

- **A grid on a bend can stand beside the road on Pulse's PS2 disc and Pure.** On the example
  `practice-octagon` one craft (two in a full field) starts 52 units from the road's middle with no
  ground under it, falls, and the distance rule puts it back before `GO`; the log names it
  (`put back: craft 0, distance`, at `debug`). Pulse's PSP disc walks its grid along the curve
  (`oag_gameplay::grid_walk`) and HD stands on the road there too. A track with a straight road behind
  its line has no such place. The offset is not traced. Omega and 2048 showed one put-back within
  7,000 ticks, not looked at.
- Authoring: [the Blender add-on](../tools/blender.md) writes this form (2026-10-12). Blender 5.2.2's own
  glTF importer cannot open the file (it raises on the pad `_OAG_TO_WORLD` `MAT4`); the add-on has its
  own importer. Banking and per-point width are not authored yet.
- Motion on a disc export: an `Anim Transform`'s geometry is still written at its time-zero pose;
  writing it as an animation is open.
- `oag_shadow` is not honoured by the `mapped` tier's moving casters (every opaque moving mesh casts).
- The absent list above, and what an export loses (texture animation, motion, level of detail,
  list B's depth order, point lights), as optional records in a later revision.
- An HD-family host feeding `[art.sun]` and `[art.ambient]` to its own authored-light equation
  (`Light::authored`); Pulse and Pure on the PSP light hulls from them since 2026-10-29.
