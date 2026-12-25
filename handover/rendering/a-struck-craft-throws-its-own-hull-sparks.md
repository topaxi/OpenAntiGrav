---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "Hull sparks: emitter roll unmeasured live; 7-11% brighter than the original; other weapon looks not re-shot"
categories: [gameplay]
---

# A struck craft's hull sparks: emitter roll unmeasured, ours 7-11% brighter

`Ship_Damage` (`0x088439ac`) throws the sparks; built as `oag_raceplay::hit_sparks`.
Pure, HD's Cannon spark and 2048/Omega are wired too (table in
[hull-sparks.md](../../docs/rendering/hull-sparks.md), "Other titles"). Evidence:
[shield.md](../../docs/ghidra/functions/psp-pulse-usa/shield.md), "`Ship_Damage`'s weapon branch throws the hit sparks".

## Open

- **Emitter roll, read but not measured live.** `ParticleSystem_DrawRolledQuads`: roll is a rate,
  aspect the constant `+0x4c8`, confidence 80. A live read of `particle+0x50` on a flipped and an
  unflipped keyframed particle would measure the keyframed sign. Keyframed emitters:
  `WO_LEACHBEAM_CHARGING`'s `RINGS`, `WO_MISSILE_EXPLO`'s `drift_down`, `WO_MODESTO_STEAM_A`,
  `WO_QUAKE`'s `debris`. `+0x4c8` is also `2`, `3` and `0.05` on class 6 and 7 streaks, unread.
- **Ours reads 7-11% brighter** per hit (up to 20% on the sixth overlapping hit), not decoded.
- **An emitter's particle draws one tick older than a template.** The original samples before it
  ages; ours does that for templates only. Not measured for emitters.
- **`.COLLISIONS` and the sparks are not gated on view visibility.** The original gates the whole
  call on `FUN_0883e37c` (`Craft_IsInVisibleSection`, `shield.md`); ours throws and sounds for
  every craft.
- **HD/2048/Omega: other weapons' hit sparks are not wired** (checked, applies; see the table in
  hull-sparks.md). HD's own `Ship_Damage` hull-spark branch is unread
  (lead: the `uWeaponDamageReceived` telemetry string).

## Next Steps

- Log `particle+0x50` and the byte at `particle+0x81` of one `WO_SHIP_COLL_SPARK_DAMAGE` smoke
  particle (random rate, coin) and of a `WO_MISSILE_EXPLO` `drift_down` (keyed) over three ticks.
- Read the class 6 and 7 batch routines (`FUN_08917c7c`, `FUN_08918160`) for their use of `+0x4c8`.
- Re-shoot Missile, Shuriken, absorb and ship-explosion looks against the original now that their
  templates are stretched, rolled and ride their instance. The Mine's and Plasma's whole-frame wash
  read whiter than the original's and are not re-measured.
- For the surplus: compare one locator's sprite alone (skip the original's
  `ParticleSystem_DrawParticle` for everything else) on a frame with no overlap.
- Read the `+0x2b0` constant block's consumer on a multi-cell template (none in the corpus) and the
  templates on child emitters (`Effect::skipped_templates`; zero on the collision sparks).
- Unread: whether one Plasma pickup fires a pair (two `PlasmaBlast_Construct`s a unit apart from
  one write of the fire bit) or the injected bit dispatched twice.
