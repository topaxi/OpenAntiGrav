---
status: re-first
titles: [pulse]
updated: 2026-12-25
summary: "Unbuilt in our driver: dodging incoming fire, slipstreaming; a ram arms no stun"
---

# The AI's six-stage plan (line-follower to a field of pilots) is complete; what remains unbuilt is the residual

The six AI stages of this project's driver are built ([ai.md](../../docs/gameplay/ai.md)).
Pad greed was built, measured and removed (ai.md, "Pads: built, measured, removed"): do not
rebuild it.

## Open

- **Dodging incoming fire is unbuilt** in this project's driver (mine and charge avoidance is in
  `crates/ai/src/driver/avoidance.rs`). `WeaponAi_Update` (`0x08851550`) is read for firing and
  absorbing ([weapon-ai.md](../../docs/ghidra/functions/psp-pulse-usa/weapon-ai.md)); whether the
  original reacts to an incoming projectile at all is not recorded there. Settle that before
  authoring a heuristic of ours. If it does, the wiring is a `Context` channel with the nearest
  inbound projectile, the shape `Hazard` gives `avoidance.rs`.
- **Slipstreaming**: the original's draft force, if it has one, is unread. (The `slipstream`
  official mod is ours and is a different thing.)
- **A ram only shoves.** `resolve_craft_pairs` discards its contact and nothing arms
  `stun_timer` or the victim's provocation; it waits on
  [craft-to-craft-collision-is-implemented-the-stun.md](craft-to-craft-collision-is-implemented-the-stun.md).

## Next Steps

1. Read whether any original AI function reacts to an incoming projectile.
2. Check whether the original applies a draft force.
