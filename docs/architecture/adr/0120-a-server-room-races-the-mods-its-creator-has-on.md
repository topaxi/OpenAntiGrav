# ADR-0120: A server room races the mods its creator has on

## Status

**Accepted** (2026-12-16). **Supersedes decision 2 of
[ADR-0117](0117-a-server-room-races-the-servers-data-mods.md)** (the server races what a fresh
install has on), and the part of its decision 6 that reads the folder as that subset. Its
decisions 1, 3, 4, 5 and 7 stand, as does
[ADR-0119](0119-a-network-race-takes-only-the-same-mod-and-keeps-none-it-was-sent.md), whose
"a mod that ships off is therefore raced by no server room" no longer holds. Neither ADR is
edited.

## Context

A server room raced the `default-enabled` mods of the server's folder whatever its creator had on,
so a mod that ships off could be raced in no server room, and editing a manifest to switch it on
made the server's copy another version than every player's.

## Decision

1. **The folder of `--mods` is what a server can race, not what it races.** Every data-only race
   mod in it counts, whatever its `default-enabled` says. A mod with an `[extension]` is never
   mounted (ADR-0117 decision 3). There is no operator switch or option for the choice.
2. **A server room races the race mods its creator has on** for the room's title. The list is the
   one the creator's lobby hello already carries (`Edition::mods`: ids, versions, whole-mod
   hashes). No mod file is sent (ADR-0117 decision 5). For each:
   - the server holds the identical mod, file for file: it is raced, as the **server's own
     entry**, so nothing the client wrote about it reaches the room;
   - the server holds another version of that id: no room is made, the mod and the server's
     version are named, and the server's copy is not touched;
   - the server holds no mod of that id: no room is made, the mod is named;
   - it runs code, by the creator's hello or the server's own folder: it is left out of the room
     and the creator is told which.
3. **A creator with no race mods on gets a room without mods**, also where the folder holds mods
   that are on by default.
4. **The set is fixed when the room is made** and stays with the room when its owner changes. An
   edit to another title takes the editing owner's mods of that title, by the same rules.
5. **A hello carries which of the mods that are on run code** (`Edition::runs_code`), since a
   server that does not hold a mod cannot know it. A false claim only leaves the mod out.
6. **A list that repeats an id or a hash, or does not hash to the edition's overall hash, is
   refused.** Counts are bounded on the wire before anything is read.
7. **The lobby answers about mods with its own message** (`RoomMods`), so the game says it in the
   player's language.
8. A player-hosted room is unchanged: it races its owner's edition.

## Alternatives considered

- **An operator option naming what rooms race.** A second copy of the player's choice.
- **Race the matching mods and drop the rest.** The creator would fly another race than the one
  chosen, and find out at the first pickup.
- **Send the missing mod to the server.** Servers and online rooms send and receive no mod file.
- **A new field in `RoomSettings`.** The hello already carries the list, and a second one could
  disagree with it.

## Consequences

- The set is the creator's as of the lobby hello. A mod switched after connecting takes effect at
  the next connect, as for a player-hosted room.
- A creator with a race mod the server lacks cannot make a server room until they turn it off or
  host the room themselves.
- The referee mounts from the whole folder, so it can now judge a player-hosted race that lists a
  mod shipping off (ADR-0117 decision 6).
- A campaign or track mod the creator has on is listed and required like any race mod, though a
  server room never uses it, so the server's folder has to hold it too.

**Revisit if:** servers run simulation modules, or are to receive mods.
