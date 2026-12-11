---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-11
summary: "The gift Cannon's sound and ammo bar, Omega's refused-pad flash, and the prototypes' other authored abilities are read but not wired"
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
- **Prototype attributes** this engine does not read, table in
  [gift-cannon.md](../../docs/ghidra/functions/vita-2048-eu-v104/gift-cannon.md#the-five-prototypes):
  Auricom's `can_absorb="false"` (ours still lets it absorb), zero weapon slowdown and blast
  push, and `regenerate_health`. Their consumers are unread.
- `weapon_damage_multiplier` (0.8 to 0.95 on four prototypes) scales their weapon damage in
  the original; ours does not.
- An ungifted Cannon's absorb pays the share of the magazine left on 2048 and Omega
  (`Craft_AbsorbHeldWeapon`, `+0xac * rounds / +0xa8`); ours pays the whole figure.

## Next Steps

1. Route `NGP_CannonHeavy` and draw the `GiftCannon` bar on 2048 and Omega (about 2 hours).
2. Read the consumers of `+0x484`, `+0x494`, `+0x498`, `+0x49c`, `+0x4c4` and wire them
   (about half a day).
