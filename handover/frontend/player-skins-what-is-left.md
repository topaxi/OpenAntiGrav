---
status: parked
titles: [pulse, pure, hd, 2048]
updated: 2026-12-25
summary: "Player skins: showing them in LAN and online races with per-player blocking, and other titles."
size: L (40)
difficulty: medium (40)
---

# Player skins: what is left

A PNG in the skin folder works offline on Pulse PSP and PS2
([player skins](../../docs/gameplay/player-skins.md)).

## Open

- **Network races.** Nobody else sees a skin and the player races the normal
  paint. The original shows other players' skins and lets one player be blocked
  ([custom-skins.md](../../docs/ghidra/functions/psp-pulse-usa/custom-skins.md)).
  Needs: sending the picture, a "don't show others' skins" setting, blocking one
  player. The setting and the block are new player-facing words.
- **Pure** declares no `PI_ModelSkin` in its definition. Where its own skins
  come from, and its hull slots, are unread.
- **HD/Fury** paints a hull from a livery folder; a player picture would be one
  more source of those textures, with each team model's layout to measure.
- **2048** takes variants as ship directories; same shape as HD, unread.
- **A pick is written to disk only when another setting changes** (team, variant
  and skin alike): pre-existing, seen while testing this.

## Next Steps

1. Ask what the network settings should say before building them.
2. Decide how a picture travels (size limits, a digest to skip resending).
