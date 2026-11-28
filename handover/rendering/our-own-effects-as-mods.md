---
status: ready-to-wire
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-11-28
summary: "Own rockets as a mod via an `as` trigger field on [effects]; trail hits become our own close match, never borrowed; shield and weather stay settings"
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
| Trail hits | `graphics.trail_hits` | HD's trail-hit burst read off an HD disc, lent to `Trigger::TrailHitship` on Pulse, Pure, 2048 and Omega (`crates/raceplay/src/load/view.rs`, `.lending(Trigger::TrailHitship, ...)`) | **yes, once it is our own**: write a close match of HD's burst as our own effect file; never borrowed from another disc (maintainer, 2026-11-28) |
| Wingtip contrails | `graphics.wingtip_contrails` | HD's ribbon config and texture, borrowed from HD, 2048 or Omega | partly: a ribbon, not a `.pob`/mod effect; would need our own ribbon and a second key kind |
| Boost zoom ring | `graphics.boost_zoom` | HD's numbers driving our own code (`oag_raceplay::zoom`) | no: code |
| Own shield | `graphics.own_shield` | procedural shell off the hull (`oag_livery::own_shield`) and `own_shield.wesl` via a pipeline override ([own-shield.md](../../docs/rendering/own-shield.md)) | no: geometry is engine code; a mod would be a switch plus a shader |
| Enhanced weather | `graphics.weather = enhanced` (Pulse) | wet road, splashes, spray, lens drift in `oag_raceplay::scenery_fx::weather` and `oag_fx`, one fallback splash sheet | no: mod shaders reach no road surface and no weather state |

`EffectHandles::lending` (`crates/raceplay/src/handles.rs`) has two shipping callers, own rockets
and trail hits.

**The missing mod API** (maintainer, 2026-11-28): no new table. `[effects]` already names a
mod's own effect files (`lock = "fx/lock.toml"` in the tether example); an entry gains an
optional `as` naming the disc trigger it takes over. The bare string stays the shorthand for an
effect a module plays and that replaces nothing:

```toml
[effects]
lock = "fx/lock.toml"                                                  # shorthand, unchanged
rocket-flight = { file = "fx/OAGRocketFlight.toml", as = "rocket-flare" }
rocket-hit-track = { file = "fx/OAGRocketImpactTrack.toml", as = "track-blast" }
rocket-flight-psp = { file = "fx/OAGRocketFlightPSP.toml", as = { trigger = "rocket-flare", title = "wipeout-pulse", platform = "psp" } }
trail = { file = "fx/trail.toml", as = [
  { trigger = "trail-hitship", title = "wipeout-pulse" },
  { trigger = "trail-hitship", title = "wipeout-pure" },
] }
```

`as` is an object, a list of objects, or a bare string (maintainer, 2026-11-28):

- The object is `{ trigger, title?, platform? }`. `trigger` is required; `title` (the manifest's
  slug, the spelling `titles` and `fallback/<title>/` use) and `platform` (`psp`, `ps2`) are
  optional.
- A bare string is the shorthand for `{ trigger = "<string>" }`.
- No `title` means every title in the manifest's `titles`. No `platform` means every pressing;
  only Pulse has two today.
- A list lets one file take over several triggers or titles.
- The fields are enums in `mod.tosd` (ADR-0064), so a schema-aware editor completes and checks
  them. The reader also refuses a title outside the manifest's `titles` and a platform the title
  has no pressing for, naming the entry in the load report: a schema cannot express either rule.
- Two entries claiming the same title, platform and trigger: the more specific one wins
  (title and platform over title over neither). Two equally specific ones is a manifest error.

The alternative is slipstream's per-title tables (`[pickup.titles.wipeout-pulse]`). Rejected for
`as`: it would split one effect's file from its triggers.

**No borrowing from another disc** (maintainer, 2026-11-28): where an extra is another title's
effect today (trail hits, contrails), the mod ships our own close match instead. So these mods
need no second disc, run on the one-disc web build, and need no `needs-titles`.

## Next Steps

1. **Rockets as an official mod** (sonnet `oag-wire`, half a day to a day, confidence 50): the
   `{ file, as }` form of `[effects]` in the manifest reader, `mod.tosd`, `docs/tools/mods.md` and
   the mod-author skill, with the trigger names listed; move the `OAGRocket*` files into
   `official-mods`; drop the `graphics.own_rockets` row and setting. Acceptance: the existing
   own-rockets tests and pairs unchanged with the mod on, and the disc's effect with it off.
2. **Trail hits as our own effect** (a day, confidence 30): author a close match of HD's trail-hit
   burst in the mod-effect format, judged against an HD pair; ship it as a mod with `as =
   "trail-hitship"`; drop `graphics.trail_hits` and its HD-disc read.
3. Later users: Detonator's EMP (borrows the Repulsor's look,
   `handover/gameplay/detonator-on-pulse-leftovers.md`), any new effect of ours.
4. Contrails only with our own ribbon and a ribbon key kind; shield, weather and the zoom ring stay
   settings unless the maintainer wants them per-mod or replaceable.
