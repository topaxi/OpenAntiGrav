---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-12
summary: "The gift Cannon's ammo bar, Omega's refused-pad flash, and the prototypes' slowdown and blast-push attributes are not wired; can_absorb, regenerate_health and weapon_damage_multiplier are"
size: M (50)
difficulty: medium (45)
---

# 2048 prototypes: presentation and the other authored abilities

Left open by lane `2048-craft-weapon-set` (2026-12-11), which wired the `<WeaponSet>` gate, its
refusal cue and flash, and the [gift Cannon](../../docs/ghidra/functions/vita-2048-eu-v104/gift-cannon.md).

## Open

- **Refused pad on Omega.** The cue plays; the `DenyPickup` flash needs Omega's two sheet
  positions (the twin of 2048's `0x811963c6`, near its `0x012b8e90` HUD binder).
- **Omega's gift in HD-lineage modes.** Whether the grant's mode-class test passes there is
  unread, so ours may arm the prototype where the original does not.
- **2048's other race cues are silent** in ours (`weapons.bnk` is version 5 and only the track,
  engine and refusal paths look names up by hash; `docs/formats/2048-audio.md`).
- **Gift Cannon presentation.** `NGP_CannonHeavy` for the heavy rounds, the layout's
  `GiftCannon` widget and 15 `GiftCannonBullet%d` ammo segments, and `WO_SUPER_CARTRIDGE`
  (ours ejects no casing at all). 2048 has no `NGP_` weapon cue routing in ours.
- **Wired 2026-12-12** ([prototype-abilities.md](../../docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md)):
  `can_absorb`, `<Misc regenerate_health>` and `weapon_damage_multiplier`. Still open from that page:
  - `weapon_slow_down_multiplier` (`+0x498`) and `weapon_blast_force_multiplier` (`+0x49c`):
    consumer unread. Next address: the craft vtable (`0x81516618`) slot `+0x30` implementation
    behind `Pilot_ApplyPendingHit` (`0x811bd214`); `0x812c5979` is a thunk to `0x812ccb82`.
  - `+0x494`: authored by neither reader the handover named; subtracts shield per second in
    `Craft_Update`'s other arm (`0x812cbde8`). Attribute unknown.
  - The Eliminator's absorb arm in ours does not honour `can_absorb`; the damage-off recovery
    is 4 a second on both titles where 2048's law is 10 a second to a floor of 20.
- An ungifted Cannon's absorb pays the share of the magazine left on 2048 and Omega
  (`Craft_AbsorbHeldWeapon`, `+0xac * rounds / +0xa8`); ours pays the whole figure.

## Next Steps

1. Route `NGP_CannonHeavy` and draw the `GiftCannon` bar on 2048 and Omega (about 2 hours).
2. Read the consumers of `+0x498` and `+0x49c` (above) and wire them (about 2 hours of reading).
