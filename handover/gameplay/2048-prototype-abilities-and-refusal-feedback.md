---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-11
summary: "The gift Cannon's sound and ammo bar, the refused-pad cue and flash, and the prototypes' other authored abilities are read but not wired"
size: M (50)
difficulty: medium (45)
---

# 2048 prototypes: presentation and the other authored abilities

Left open by lane `2048-craft-weapon-set` (2026-12-11), which wired the `<WeaponSet>` gate and
the [gift Cannon](../../docs/ghidra/functions/vita-2048-eu-v104/gift-cannon.md).

## Open

- **Refused pad.** A person's craft that a classed pad does not answer should hear
  `NGP_DenyWeapon` and see a one-second HUD flash (`0x812b4306` -> `0x811963c6`; Omega calls
  the cue inside `0x01304c50`). Ours is silent. The flash's widget name is unread.
- **Gift Cannon presentation.** `NGP_CannonHeavy` for the heavy rounds, the layout's
  `GiftCannon` widget and 15 `GiftCannonBullet%d` ammo segments, and `WO_SUPER_CARTRIDGE`
  (ours ejects no casing at all). 2048 has no `NGP_` weapon cue routing in ours.
- **Prototype attributes** this engine does not read, table in
  [gift-cannon.md](../../docs/ghidra/functions/vita-2048-eu-v104/gift-cannon.md#the-five-prototypes):
  Auricom's `can_absorb="false"` (ours still lets it absorb), zero weapon slowdown and blast
  push, and `regenerate_health`. Their consumers are unread.
- `weapon_damage_multiplier` (0.8 to 0.95 on four prototypes) scales their weapon damage in
  the original; ours does not.
- An ungifted Cannon's absorb pays the share of the magazine left on 2048 and Omega
  (`Craft_AbsorbHeldWeapon`, `+0xac * rounds / +0xa8`); ours pays the whole figure.

## Next Steps

1. Route the two `NGP_` cues on 2048 and Omega (about 2 hours).
2. Read the consumers of `+0x484`, `+0x494`, `+0x498`, `+0x49c`, `+0x4c4` and wire them
   (about half a day).
