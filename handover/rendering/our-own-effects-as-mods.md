---
status: ready-to-wire
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-01
summary: "Rockets landed; trail hits mod is a prototype on branch trail-hits-mod awaiting approval; shield and weather stay settings"
size: S (30)
difficulty: medium (40)
---

# Our own effects as mods

Asked 2026-11-28: can our opt-in visual extras (GRAPHICS ADVANCED rows) live as mods instead of
settings, the way Detonator moved into `official-mods`? Not queued yet ("not now").

## Open

**What each extra is made of today**

| Extra | Setting | Made of | Fits a mod? |
| --- | --- | --- | --- |
| Trail hits | none: the setting is gone | the official mod `oag.trail-hits` (`assets/mods/official/trail-hits`), our own sparks on `trail-hitship` | done as a **prototype on branch `trail-hits-mod`, look not approved, not gated** |
| Wingtip contrails | `graphics.wingtip_contrails` | HD's ribbon config and texture, borrowed from HD, 2048 or Omega | partly: a ribbon, not a `.pob`/mod effect; would need our own ribbon and a second key kind |
| Boost zoom ring | `graphics.boost_zoom` | HD's numbers driving our own code (`oag_raceplay::zoom`) | no: code |
| Own shield | `graphics.own_shield` | procedural shell off the hull (`oag_livery::own_shield`) and `own_shield.wesl` via a pipeline override ([own-shield.md](../../docs/rendering/own-shield.md)) | no: geometry is engine code; a mod would be a switch plus a shader |
| Enhanced weather | `graphics.weather = enhanced` (Pulse) | wet road, splashes, spray, lens drift in `oag_raceplay::scenery_fx::weather` and `oag_fx`, one fallback splash sheet | no: mod shaders reach no road surface and no weather state |

Own rockets landed 2026-11-30 as the official mod `oag.rocket-fx`
([own-rockets.md](../../docs/rendering/own-rockets.md)), on the `[effects]` `as` field designed
here ([mods.md](../../docs/tools/mods.md#effects-that-take-over-a-trigger-effects-with-as)). Its
puff sprites are ordinary files of the mod, not `fallback/` entries, so it stays out of the LAN
and replay identity; a later mod that needs `fallback/` takes that identity with it (ADR-0100).

`EffectHandles::lending` (`crates/raceplay/src/handles.rs`) has one shipping caller, mod
takeovers (`oag_raceplay::taken_effects`).

**No borrowing from another disc** (maintainer, 2026-11-28): where an extra is another title's
effect today (trail hits, contrails), the mod ships our own close match instead. So these mods
need no second disc, run on the one-disc web build, and need no `needs-titles`.

## Next Steps

1. **Trail hits: prototype awaiting the maintainer's eye** (branch `trail-hits-mod`). Once the
   look is approved, harden it: a test that the mod claims `trail-hitship` on all five titles and
   that `streak`/`inherit-velocity` parse and refuse out of range; docs (`own` effect page,
   `pulse-absent-effects.md` and `engine-trail.md` sections that still describe the lent burst and
   `graphics.trail_hits`); delete the now unused `oag_fx::psys::Tint` and
   `TrailLaw::ribbon_colour`; the full gate.
2. Later users: Detonator's EMP (borrows the Repulsor's look,
   `handover/gameplay/detonator-on-pulse-leftovers.md`), any new effect of ours.
3. Contrails only with our own ribbon and a ribbon key kind; shield, weather and the zoom ring stay
   settings unless the maintainer wants them per-mod or replaceable.
