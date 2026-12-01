# A mod's particle effect (`effect.tosd`)

**Status: built (2026-10-30).** Our own format, **chosen, not measured**; the laws it plays
(emission, ageing, curves, blend) are the disc `.pob` effects' own, through the same
`oag_fx::psys::System`. Schema: `schemas/v1/effect.tosd` (ADR-0064). Reader:
`oag_fx::psys::parametric`. A mod declares its effects in `oag-mod.toml`:

```toml
[effects]
discharge = "fx/discharge.toml"
```

An entry may instead be `{ file = "fx/x.toml", as = "<trigger>" }`: the effect then plays on a disc
trigger in place of the disc's, with no module
([mods.md](../tools/mods.md#effects-that-take-over-a-trigger-effects-with-as)). The file format is the
same; `axis` and `shader` are not used there.

A module fires one with `fire-effect` and bit 15 of the argument set (`Command::FireModEffect`,
SDK `reply.fire_mod_effect(&craft, "discharge")`): the effect is named by its key in `[effects]`,
carried in the reply's string pool, so adding a file never renumbers the others; a key the manifest
lacks faults the module, naming it. `reply.stop_mod_effect` ends the surfaces
`fire_mod_effect_ahead` placed (`hooks.md`). It plays at the craft's nozzle (the hull's back end along the body's heading),
its cone axis `rear` (away from the nose) or `up`. Render-side only: never hashed, never in
the simulation; a race firing mod effects hashes like one firing none
(`tests::extensions::on::a_mod_effect_is_queued_under_its_mod_and_a_race_firing_one_hashes_like_one_firing_none`).

## Shape

```toml
toml-schema = { location = ".../v1/effect.tosd", version = "1.0.0" }
axis = "rear"            # or "up"

[[emitter]]              # at most 64; every emitter starts with the effect
name = "core"
duration = 3             # ticks emitting (looping = true: until stopped)
interval = 1             # ticks between emissions, or [min, max]
per-emission = [4, 6]    # particles, or one number
lifetime = [9, 3]        # centre, spread (ticks)
speed = [0.7, 0.4]       # centre, spread (world units per tick)
spread = 28              # cone half angle, degrees
drag = 0.93              # per-tick velocity factor
gravity = 0.0
live-cap = 64
blend = "additive"       # or "alpha-over"
size = [[0.0, 0.55], [1.0, 0.1]]   # half-size over life: a number or [age, value] keys
alpha = [[0.0, 1.0], [1.0, 0.0]]   # 0..1 over life
colour = [[0.0, "#ff6a48"], [1.0, "#600008"]]  # "#rrggbb" or stops over life
tint = "trail"           # optional: draw `colour` in the hue of the trail hit (below)
streak = 0.6             # optional: a bar from last tick's position to this one's, reaching this
                         # many half-sizes past each end (0 to 8); none draws a square
inherit-velocity = 0.5   # share of the velocity the effect is fired with that particles keep (0 to 1);
                         # only `trail-hitship` and `trail-hitship-red` carry one today
texture = "fx/glow.png"  # optional: a PNG or `.oagmask` of the mod, or a disc texture by name:
#   texture = { entry = "Data\\Environments\\16_Track\\track.vex", name = "energy_GLOW.tga" }
# none draws the soft round default
```

`speed` is signed: a negative centre throws a particle against the cone axis (the Smoke Trail Rockets mod lays
its trail that way, [own-rockets.md](../rendering/own-rockets.md)).

Ranges are the loader's (`parametric.rs`); the schema carries the shape. A file that fails to
read, parse or validate **draws nothing**, the load report names it
(`mod <id>: effect <name> left out: <why>; draws nothing`) and the race runs
(`a_mods_effect_files_are_loaded_and_a_broken_one_draws_nothing_and_is_named`).
Mod effects join the race's effect library after every title effect, so no title sprite moves.

A disc texture is found by the lookup a track file's host references use
(`oag_raceplay::foreign::art::host_texture`: a `Texture` node of a circuit on the player's disc, by
name); one that does not resolve, or is not plain RGBA8, refuses the effect by name
(`the_discharge_finds_the_discs_energy_glow_by_name`, Pulse PSP EU).

## Colour from the trail: `tint = "trail"`

On a `trail-hitship` or `trail-hitship-red` takeover (`[effects]` `as`), an emitter with
`tint = "trail"` has its colour table redrawn at load in the hue of the trail that raises that
trigger, so one file serves every title and platform
([pulse-absent-effects.md](pulse-absent-effects.md), "The trail's colour"). Each entry keeps its
luminance and its strength of colour and takes the trail's hue: **author the stops in a colour**,
since a white or grey stays white or grey. The sprite is not touched, so a coloured `texture`
multiplies in; draw a white mask. Anywhere else (any other trigger, `fire-effect`), and where the
race has no ribbon to read, the key does nothing and the authored colour draws.

The trail-hit triggers are open to any mod on any title: on HD, 2048 and Omega a takeover replaces
the title's own burst (2048's and Omega's, which their originals never fire, are otherwise off).
`trail-hitship` and `trail-hitship-red` (a Fury-skinned rival's trail) are claimed separately.

## Anchor

A `fire-effect`, the title's or the mod's, plays at the hull's back end along the body's heading
(`position - forward * length / 2`). The title's effects used to be placed through the hull
model's `+Z`, which put them near the nose (seen 2026-10-30 on Pulse PSP's Energy Turbo); both
now share the body anchor. The orange sparks at the nose of a craft scraping a wall are the
vanilla wall-scrape sparks (a run without the mod shows them).

## Drawn by a shader

An emitter with `shader = "<name>"`, a name in the mod's `[shaders]`, draws each particle through
that shader instead of a blend class: a quad facing the camera, `uv` `0..1`, the particle's colour
and alpha as `input.colour`. It takes the shader's own blend and texture, so a `texture` beside it
is refused; a name the mod has not got refuses the file; a shader that did not load draws nothing.
See [`mod-shaders.md`](../architecture/wasm-extensions/mod-shaders.md).

## Placed ahead: `fire-mod-effect-ahead`

The effect stands at the middle of the road `distance` ahead, lifted a little off the surface, and a
particle sprite is a billboard centred on that point. A half disc standing on the road is therefore
a PNG with its flat edge on the **middle row** and the disc in the upper half (the lower half is
under the road and the depth test hides it). The stage draws half-size in world units (a portal
of radius 12 is `size = 12`). On a pale circuit an `additive` sprite is nearly invisible: use
`alpha-over` in a deep colour. Seen on Pulse PSP EU `16_Track` and HD (the official mod
`oag.slipstream`, `slipstream_ground_truth`).

## Open

- Only billboard and streak emitters, cone directions and point spawns: no child emitters,
  spawn shapes or sprite atlases. A disc `.pob` effect is not yet describable in full.
- The Blender preview is approximate (`docs/tools/blender.md`).
- Without `inherit-velocity`, or on a trigger or command that carries no velocity, particles are
  left where they were emitted: a craft at 500 km/h outruns its own sparks, so a burst reads for a
  few ticks near the nozzle. Fire often (Energy Turbo fires every 2 ticks).
