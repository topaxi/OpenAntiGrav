---
status: re-first
titles: [2048]
updated: 2026-12-16
summary: "2048 destroy and missile-ending sounds play; open: ~SHIP_ONFIRE gate, named modes"
---

# 2048's destroy and missile-ending sounds: what is left

## Open

- `~SHIP_ONFIRE`'s gate `FUN_810006fc(&DAT_8153fc40, 0)` is read as HD's multiplayer gate, unread.
- Named modes hold `~SHIP_DESTROYED` for the player; not modelled (no 2048 front end starts one).

Evidence: [destroyed-sound.md](../../docs/ghidra/functions/vita-2048-eu-v104/destroyed-sound.md).

## Next Steps

1. Read `FUN_810006fc` on 2048.
