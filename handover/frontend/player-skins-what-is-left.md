---
status: parked
titles: [pulse, pure, hd, 2048]
updated: 2026-12-25
summary: "Player skins: showing them in LAN and online races with per-player blocking, in replays and their photos, and other titles."
size: L (40)
difficulty: medium (40)
---

# Player skins: what is left

A PNG in the skin folder works offline on Pulse PSP and PS2
([player skins](../../docs/gameplay/player-skins.md)).

## Open

- **ADD GAME does not take a skin.** A skin PNG with a known team, or a skin
  zip, dropped on ADD GAME, DLC OR MOD should be copied into the skin folder.
  It waits for `launcher-pack-collections`, which changes the same launcher and
  `skin_template.rs` files; the new launcher words are to be proposed first.
- **A skin's `description` is read and not shown.**
- **Zone skins.** `Zone.vex` has its own unwrap on both discs
  ([player skins](../../docs/gameplay/player-skins.md), "Modes"). Needs a second
  picture layout, a template for it and the PS2 placement.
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
- **A replay plays with the normal paint** (low priority). Wanted: the skin the
  race was flown with, in the replay and in a photo taken from it. The replay's
  header has `skin` and `livery` (`crates/replay/src/header.rs`) but no picture.
  Two ways: store the skin's name and a digest, and draw it when the player still
  has that file, or store the picture itself (up to 16 MiB), which also shows
  it to whoever gets the replay.

## Next Steps

1. Ask what the network settings should say before building them.
2. Decide how a picture travels (size limits, a digest to skip resending).
