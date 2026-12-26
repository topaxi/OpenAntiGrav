---
status: measure
titles: [omega, hd]
updated: 2026-12-22
summary: "Omega's craft flies and scrapes to the third decimal; open: the same list on HD (walls, clip, stun, splash), Zone's ray torque, what a bump costs"
size: S (8)
difficulty: medium (40)
---

# Omega's handling: what is left after it was measured

`docs/physics/omega-handling-ground-truth.md` has the measurement and
`docs/ghidra/functions/ps4-omega-eu/craft-update.md` the laws.

## Open

- **HD against the same list.** HD's craft pages were written off a listing the decompiler truncated, and Omega's
  thirteen differences were never looked for there. The cheapest three: the wall point rate (Omega's rows run left,
  up, forward; ours for HD takes right, up, back, which flips two of its three signs), the vertical
  damping on a half contact, and the airbrake that never pushes. A yawing idle craft on HD's grid
  (`hd-handling-against-rpcs3.md`) may be the fourth. `Craft_Update` is at `0x000f1958`.
- **HD against the wall and weapon list of 2026-12-22.** HD, 2048, Pure and Pulse keep what they had, and four of Omega's laws sit in
  code HD shares by lineage: one contact a hull point at its depth along the probe, the opening clip that slows
  (`docs/ghidra/functions/ps4-omega-eu/box-mesh-contacts.md`), the stun that waits for the slowdown, and a Missile or Bomb that
  hurts the craft it struck alone (`docs/ghidra/functions/ps4-omega-eu/weapon-hits.md`). HD's Bomb page already reads one
  struck craft. Pulse's own listing has the stun waiting too (`engine.md`, "The slowdown mechanic"), and
  `oag_physics::forces` does not.
- **Craft against craft on Omega** is read and matched (`docs/ghidra/functions/ps4-omega-eu/craft-pair-contact.md`). Open: the push against a
  measured depth, a separating contact inside the 0.5 gate, the damage a bump costs (the team collision multipliers
  `0.005`/`0.035` are parsed and have no reader in the text), and the same law on 2048 (its Vita binary is not here) and HD
  (resolver unread; HD keeps Pulse's).
- **The nose turned under the 2048 rules** is ported from the read and no capture shows it: drive one front corner into a
  wedge on Altima.
- **Zone.** `oag_omega::race::ZONE_HOVER_RIG` carries the ray's gain and not its reach (`last distance + 7`) or its pitch
  torque; the torque is read whole (`docs/ghidra/functions/ps4-omega-eu/craft-update.md`, "The trailing ray, its reach and its
  torque", confidence 85) and wants two floats of per-craft state. No Zone race was flown on the original.
- **The field is slower.** With weapons off the last rival home takes 1 to 6 % longer than on the inherited
  laws (the page's table). Whether that is nearer the original's rivals was not measured.

## Next Steps

1. HD: read the four sites above, then `hd_air_pose_walk` on a capture with a wall scrape.
2. Omega: the pair capture again with the shield pools logged and the boxes' overlap computed, for the damage and the push.
