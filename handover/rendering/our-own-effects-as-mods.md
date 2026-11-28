---
status: ready-to-wire
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-11-28
summary: "Own rockets and HD's borrowed trail hits could be mods through one [effects] trigger key; shield, weather and the zoom ring stay settings"
size: M (40)
difficulty: medium (40)
---

# Our own effects as mods

Asked 2026-11-28: can our opt-in visual extras (GRAPHICS ADVANCED rows) live as mods instead of
settings, the way Detonator moved into `official-mods`? Not queued yet ("not now").

## Open

**What each extra is made of today**

| Extra | Setting | Made of | Fits a mod? |
| --- | --- | --- | --- |
| Own rockets | `graphics.own_rockets` | three effect files in the mod-effect format plus four puff masks under `assets/fallback/Data/Psys/OAGRocket*` ([own-rockets.md](../../docs/rendering/own-rockets.md)); `oag_raceplay::own_rockets::load` lends them to `Trigger::RocketFlare`, `TrackBlast` and `CraftBlast` | **yes**: the data is already mod-shaped and a mod may carry it under `fallback/<title>/` ([ADR-0100](../../docs/architecture/adr/0100-a-mod-carries-fallback-entries.md)) |
| Trail hits | `graphics.trail_hits` | HD's trail-hit burst read off an HD disc, lent to `Trigger::TrailHitship` on Pulse, Pure, 2048 and Omega (`crates/raceplay/src/load/view.rs`, `.lending(Trigger::TrailHitship, ...)`) | **yes, with a borrow form**: the `hd-medals` mod already borrows across discs (`needs-titles`, `source = { title = "wipeout-hd" }`) |
| Wingtip contrails | `graphics.wingtip_contrails` | HD's ribbon config and texture, borrowed from HD, 2048 or Omega | partly: a ribbon, not a `.pob`/mod effect; needs a second key kind |
| Boost zoom ring | `graphics.boost_zoom` | HD's numbers driving our own code (`oag_raceplay::zoom`) | no: code |
| Own shield | `graphics.own_shield` | procedural shell off the hull (`oag_livery::own_shield`) and `own_shield.wesl` via a pipeline override ([own-shield.md](../../docs/rendering/own-shield.md)) | no: geometry is engine code; a mod would be a switch plus a shader |
| Enhanced weather | `graphics.weather = enhanced` (Pulse) | wet road, splashes, spray, lens drift in `oag_raceplay::scenery_fx::weather` and `oag_fx`, one fallback splash sheet | no: mod shaders reach no road surface and no weather state |

`EffectHandles::lending` (`crates/raceplay/src/handles.rs`) has two shipping callers, own rockets
and trail hits.

**The missing mod API**: a manifest key naming which effect takes over which trigger, in two forms:

```toml
[effects]
rocket-flare = "OAGRocketFlight"                                # an effect file in the mod
trail-hitship = { title = "wipeout-hd", effect = "<HD name>" }  # borrowed; needs that disc
```

A borrowed entry implies `needs-titles`, so the one-disc web build hides such a mod with the rule
that already hides `hd-medals`. A data-only mod (rockets) runs on the web, which runs no mod code.

## Next Steps

1. **Rockets as an official mod** (sonnet `oag-wire`, half a day to a day, confidence 50): the
   `[effects]` key, own-file form, in the manifest reader, `mod.tosd`, `docs/tools/mods.md` and the
   mod-author skill; move the `OAGRocket*` files into `official-mods`; drop the
   `graphics.own_rockets` row and setting. Acceptance: the existing own-rockets tests and pairs
   unchanged with the mod on, and the disc's effect with it off.
2. **Trail hits as a second mod** (adds half a day, confidence 40): the borrowed form; drop
   `graphics.trail_hits`.
3. Later users: Detonator's EMP (borrows the Repulsor's look,
   `handover/gameplay/detonator-on-pulse-leftovers.md`), any new effect of ours.
4. Contrails only with a ribbon key kind; shield, weather and the zoom ring stay settings unless
   the maintainer wants them per-mod or replaceable.
