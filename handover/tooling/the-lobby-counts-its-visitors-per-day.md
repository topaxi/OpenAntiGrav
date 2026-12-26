---
status: ready-to-wire
titles: [pulse, pure, hd, 2048]
updated: 2026-12-25
summary: "The lobby server logs races only: count visits, opened rooms and rooms left without a race per day, without names or addresses"
size: S (75)
difficulty: easy (70)
---

# The lobby counts its visitors per day

## Open

`oag-server lobby` writes a line when a race starts and ends (`crates/net/src/online/server.rs`), and its status file holds
the present moment only (`crates/net/src/online/status.rs`). Somebody who opens the online menu, finds nobody and leaves is in
neither, so whether people look for a race and find none cannot be told.

## Next Steps

1. Totals per UTC day in the lobby: connections, most people at once, rooms opened, rooms closed without a race, races
   started and finished, player-hosted races. **Numbers only**: no name, address, key or client id, not even hashed. A person
   who connects twice counts twice; say so where the numbers are explained.
2. The connection of a server's own check (`--check`, a monitor's probe) must not count as a visit, or say that it does.
3. One `info` line at the day's end and at a clean stop, and the running day kept in the state folder so that a restart
   does not lose it (`oag-io`'s atomic write). Not in the public status file.
4. Test with the lobby's own clock across a day boundary and a restart; no wall-clock sleep.
5. The private server repository's `just stats` then prints today and the last seven days. The live server gets it with the next
   released version only.
