---
status: re-first
titles: [hd]
updated: 2026-10-06
summary: "HD Cannon and Detonator recharge fields are unused; which of three race weapon tables a PS3 loads"
---

# HD races play HD's own weapon table; these blocks are authored and unread

An HD race plays HD's own `Data\XML\WeaponStats_Race.xml` and `_Elimination.xml`
([weapon-stats.md](../../docs/formats/weapon-stats.md#wipeout-hd-and-fury-their-own-tables-and-which-copy-a-race-reads),
`crates/tables/tests/hd_weapons_ground_truth.rs`).

## Open

- Three race copies disagree on the LeachBeam and the Bomb's shot count; a race reads `DATA00`'s because that is our mount order. What a PS3 loads is unmeasured (same question as `skin.xml`'s copies).
- Authored and unused: the Cannon's `recharge_time` and the Detonator Cannon's
  `round_recharge_time`/`recharge_pause`. (`LightBarrier` is parsed now, for Zone Battle.)
- Omega's HD-named tables add a fifth `SuperPhantom` pickup class nothing reads.
- The HD weapon behaviour is Pulse's law, inherited, not measured on HD.

## Next Steps

- Decide whether `Weapon::from_type` should report an unknown `type` (EMP) to the loader so the
  absence is visible.
- Read HD's Cannon recharge law (`CannonManager_Construct`).
