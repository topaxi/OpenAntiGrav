---
status: measure
titles: [omega, hd]
updated: 2026-12-26
summary: "Omega's craft flies and scrapes to the third decimal; open: the splash on HD, Zone's ray torque, what a bump costs"
size: S (8)
difficulty: medium (40)
---

# Omega's handling: what is left after it was measured

`docs/physics/omega-handling-ground-truth.md` has the measurement and
`docs/ghidra/functions/ps4-omega-eu/craft-update.md` the laws.

## Open

- **HD and 2048 against Omega's list**: read, in [omega-laws-on-hd-and-2048.md](omega-laws-on-hd-and-2048.md).
- **A Missile or Bomb that hurts the craft it struck alone** (`docs/ghidra/functions/ps4-omega-eu/weapon-hits.md`): HD's Bomb page
  already reads one struck craft.
- **Craft against craft** is matched on Omega, 2048 and HD, each by its own resolver (the three `craft-pair-contact.md` pages).
  Open on Omega: whether a pair is resolved from both sides as HD's is, and the damage a bump costs, read and not logged.
- **The nose turned under the 2048 rules** is ported from the read and no capture shows it: drive one front corner into a
  wedge on Altima.
- **Zone.** `oag_omega::race::ZONE_HOVER_RIG` carries the ray's gain and not its reach (`last distance + 7`) or its pitch
  torque; the torque is read whole (`docs/ghidra/functions/ps4-omega-eu/craft-update.md`, "The trailing ray, its reach and its
  torque", confidence 85) and wants two floats of per-craft state. No Zone race was flown on the original.
- **The field is slower.** With weapons off the last rival home takes 1 to 6 % longer than on the inherited
  laws (the page's table). Whether that is nearer the original's rivals was not measured.

## Next Steps

1. Omega: the pair capture again with the shield pools logged and the boxes' overlap computed, for the damage and the push.
