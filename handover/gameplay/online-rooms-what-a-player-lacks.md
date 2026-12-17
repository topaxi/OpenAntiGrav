---
status: blocked-maintainer
titles: [hd, pulse]
updated: 2026-12-17
summary: "Rooms: wording for a lacked ship, the fresh Fury ship, add-on teams, the 8 s drop and three small gaps"
categories: [frontend]
size: S (50)
---

# Online rooms: what is left after the lacked circuit and ship

What landed is in [online-lobby.md](../../docs/networking/online-lobby.md) part 17.

## Open

1. **A plain HD player cannot race a fresh Fury player.** The fresh Fury pick is `Assegai_c1`
   (`FRESH_PROFILE_VARIANT`), which plain HD does not ship. The hold shows `DIFFERENT MODS OR CONTENT`
   to plain HD and only `WAITING FOR: NAME` to the owner. A decision: the wording, whether the owner is
   told why, or which variant a fresh pick starts on.
2. **A whole add-on team** flown by another person, in a player-hosted or LAN room, is not checked.
3. **The 8 s drop.** The server drops a player it has heard no input from for 8 s. Measured: a loss of
   6.5 s is survived, 10 s ends the race for that player, while a loss past the QUIC idle timeout
   redials and finishes. A shorter loss is punished harder than a longer one.
4. **A room everyone has left while its race runs** stays listed, dimmed, nameless, `(0/8)`.
5. **A Join screen opens with no highlighted row** until a direction is pressed (`Join::new`).
6. **Plain HD's Ship Select offers Fury variants it does not ship** offline too (not tried offline).

## Next Steps

- 1: wording or default, then wire. 2: extend `catalogue::Team::absent_variants` to whole teams.
- 3: decide the seat's silence limit against the redial's. 4 to 6: wire.
