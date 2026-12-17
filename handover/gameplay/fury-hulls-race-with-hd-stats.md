---
status: ready-to-wire
titles: [hd]
updated: 2026-12-17
summary: "Idea: with a plain HD player in the room, Fury ships race with HD stats; their owner still sees the Fury hull"
categories: [gameplay, frontend]
size: M (60)
difficulty: medium (60)
---

# Fury hulls race with HD stats beside a plain HD player

Plain HD ships none of Fury's `_c1` and `_n1` craft, so it cannot simulate them, and today a player whose
install lacks a picked craft is held unready until the other player picks another one. The idea
(2026-12-17, for after the first release candidate) replaces that hold:

| In a room where someone lacks the Fury craft | the Fury player | the plain HD player |
| --- | --- | --- |
| sees on that craft | the Fury hull they picked | the team's HD hull |
| the craft races as | the team's HD craft | the team's HD craft |

A room in which everybody has the Fury craft stays as it is, Fury handling included.

## Open

- **One race for everybody.** Each seat's `team` sent to the race is the base id (`Feisar`), so handling, hull
  boxes and the HD grid family (`opponents_match_player_variant`) come from the HD craft on every machine. The
  Fury id is what the owner's own machine draws, and nothing else.
- **`Options::hull_variant` is not that switch as it stands**: `load::muzzle` reads the simulation's muzzles
  (Plasma, the Detonator cannon) through the same override, so a Fury hull drawn that way would move them on
  one machine only. The drawn hull needs a field the simulation never reads.
- **Who lacks what**: a joiner's hello carries its absent craft (bounded), so the lobby, a player's hosted room
  and a LAN host can settle the craft when the race is dealt. The same list closes the LAN case where one
  joiner lacks another joiner's craft and the start ends for everybody.
- **Text, approved**: `FURY SHIPS RACE WITH HD STATS`, one line in the room, only while somebody lacks the craft
  and this player picked a Fury one.
- Records: a lap flown on HD stats must not be kept as the Fury craft's.

## Next Steps

1. Split the drawn hull from the simulated one, with a disc test: one Fury and one plain HD machine, a
   `Feisar_c1` pick, equal state hashes to the finish, and each machine's drawn hull entry asserted.
2. The hello's list and the substitution where the race is dealt; then remove the hold and its text.
