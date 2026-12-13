---
status: ready-to-wire
titles: [all]
updated: 2026-12-13
summary: "A track file cannot say which pads each race mode arms; plates and mod pad properties also ignore the pad filtering."
size: L (60)
difficulty: medium (60)
---

# Our own tracks cannot choose their pads per race mode

Goal: a track file reacts to the race mode the way 2048's circuits do (pads belong to sets,
the race picks which sets are on, speed pads can be off). Planned, nothing built. The design
below is **ours, not measured**; the law it mirrors is in
[`docs/gameplay/pickups.md`](../../docs/gameplay/pickups.md#2048s-pad-sets).

## Open

What a track file does today ([`docs/formats/track-file.md`](../../docs/formats/track-file.md)):

- A mode without weapons hides weapon pads. That already works.
- `_OAG_PAD_SET` (offensive, defensive, `+4` elimination) is read, but its mask only applies when
  the host title has `weapon_pad_sets` (2048, Omega). On Pulse, Pure or HD every pad is armed.
- A track cannot switch speed pads off or choose a mask per mode. It gets the title's inference:
  an `elim_` set on the track makes a free 2048 Eliminator drop all speed pads
  (`switches_pads` in `crates/raceplay/src/load/sim.rs`).
- The Blender add-on has no `_OAG_PAD_SET`, so a re-export drops the sets.

Two gaps in what already exists, both found by reading, neither reproduced:

- **Mod pad properties shift on filtered lists** (pre-existing). `load/sim.rs` passes
  `weapon_pads` after `arm_pad_sets` but `track_props` unfiltered, and `extensions/track.rs` pairs
  them by position. A track file with weapon-pad properties and sets, on a 2048 or Omega host,
  gives a mod another pad's properties.
- **Authored pad plates ignore the masks.** `oag_pad` plates only react to weapons off
  (`foreign::art::weapon_pads`), so a disarmed pad is still drawn. A plate does not say which pad
  it belongs to (`oag_plate_of` exists only in Blender). Host-placed plates have one vertex range
  per volume and can be hidden by index.

## Design

Two layers, as the original has: a pad belongs to a set, and the race picks the sets.

1. **Per pad:** `_OAG_PAD_SET` as it is. Speed pads need no set in the first version.
2. **Per mode:** an optional manifest table keyed by the race mode's CLI name:

```toml
[pads.eliminator]
weapon_sets = 12   # bit 0 offensive, 1 defensive, 2 and 3 their elimination twins
speed = false
```

- The track's table wins over the title default. It applies on every title, not only 2048 and Omega.
- No table: today's behaviour, so an exported 2048 circuit still behaves like 2048 on 2048.
- A track with a `[pads]` table no longer uses the `elim_` inference.
- Order: Detonator replacement, then weapons off, then the track's table.
- A campaign event's own value (a mod campaign, as `m_activeWeaponPads` in 2048) wins over the
  track's table.

Sets and masks, not a list of modes on each pad: an event can override a mask, but cannot
override a list baked into every pad without a second mechanism.

The filtering stays in the sim half (`load/sim.rs`) so `oag-server` gets it, and happens before
the extension region is encoded, so the extension ABI does not change.

A class (offensive or defensive) also limits what the pad hands out, only on titles with
`weapon_pad_sets`. Whether a track file's classes should limit draws on every title is a
separate choice; the plan leaves it as it is.

## Next Steps

1. Filter pad properties together with the pads in `load/sim.rs`, with a test that fails today
   (the `fixture.rs` oval, classed weapon pads with properties, 2048 rules).
2. `oag-trackfile`: the `[pads.<mode>]` table in the manifest and its `.tosd` schema (absent means
   no change, additive under ADR-0064). Refuse an unknown mode name or a mask above 15.
3. `oag-raceplay`: apply the table; test on the oval, Eliminator against Single Race, on a Pulse
   host and a 2048 host.
4. Plates: add a plate-to-pad link to the format (an `oag_pad_index` node extra), hide unarmed and
   switched-off plates, and hide host-placed plates by range.
5. Blender add-on: a set picker on pad empties, the mode table on the scene, both round-tripped;
   update the fixtures and `crates/trackfile/tests/blender.rs`. Then
   `docs/formats/track-file.md`, `docs/tools/blender.md` and
   `assets/mods/examples/.claude/skills/oag-mod-author/SKILL.md` in the same change (submodule).

Later, not planned here: art meshes and triggers that react to the mode (gates, shortcuts,
decoration), reusing the same mode names.
