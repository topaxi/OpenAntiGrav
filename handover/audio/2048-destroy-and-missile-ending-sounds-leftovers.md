---
status: re-first
titles: [2048, omega]
updated: 2026-12-16
summary: "2048 destroy sounds play; open: missile fuse vs 5.0 s, wall-detonation flag, ~SHIP_ONFIRE gate, named modes, Omega endings"
---

# 2048's destroy and missile-ending sounds: what is left

## Open

- The port fuses a Missile at Pulse's 3.0 s; 2048's pool (`0x811f981a`) tests age over 5.0. Which value 2048's
  own table or code wants is unchecked, so `MissileExpire` sounds at our time, not the original's.
- The wall detonation (flag `0x10`, `ROCKEXPLWALL`) has no cue in the port: the flag's setter is unread.
- `~SHIP_ONFIRE`'s gate `FUN_810006fc(&DAT_8153fc40, 0)` is read as HD's multiplayer gate, unread.
- Named modes hold `~SHIP_DESTROYED` for the player; not modelled (no 2048 front end starts one).
- Omega's Missile endings are unread (its program was not open).

Evidence: [destroyed-sound.md](../../docs/ghidra/functions/vita-2048-eu-v104/destroyed-sound.md).

## Next Steps

1. Read the Missile's fuse on 2048 (the test on `+0x50` at `0x811f9a1a`) against the port's source of 3.0.
2. Find the writer of flag `0x10` at `+0x3c` in `Missile_Update` (`0x811f5ef6`).
