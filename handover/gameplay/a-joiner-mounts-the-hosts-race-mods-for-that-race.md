---
status: ready-to-wire
titles: [all]
updated: 2026-12-17
summary: "Network races need the same mod file for file (ADR-0119); LAN races run modules, online off (ADR-0121); open: replay end-menu row, stack depth"
categories: [tooling]
---

# A joiner mounts the host's race mods for that race

2026-11-28, the maintainer: "for online play when joining a game of the game creator/host, the
player with the same mods may join, even if not enabled, but the race will load and enable (the
sim related mods) them. Main use case, balance mods."

**Landed** (ADR-0103, `docs/tools/mods.md`, "Network races"): the room lists one entry per race
mod (whole-mod and content hashes, picks, descriptive fields) plus an overall hash; a joiner needs
each one installed file for file, on or off (ADR-0119); the race mounts exactly that set; a missing mod is named. LAN,
player-hosted and server rooms (a server room races what its creator has on, out of
`lobby --mods`, ADR-0120, `server_mods_ground_truth`, `online/rooms/tests/creator.rs`). Tests: `race_mod_join_ground_truth`,
`net_hosted_ground_truth::a_guest_with_the_hosts_mod_off_races_it_in_a_player_hosted_eliminator`,
`mods_weapon_stats`, `race_layering_ground_truth`, `oag_net::race_mods`. Replays mount the
recorded race mods and the online room list shows a room whose mod you lack
(`docs/formats/replay-file.md`, "Race mods"; `online_screen`).

## Open

1. **A LAN host sends its mods** (ADR-0118, ADR-0119, `docs/networking/README.md`, "The host's
   mods"; tests `crates/net/tests/{mod_share,mod_identity}.rs`, `race_mod_join_ground_truth`). Open
   from it: the `OAG_LAN_MODS_*` wording other than `_USE` awaits approval; `--connect` to
   a LAN host does not ask and is refused as before; a mod's disc-extracted files cannot be told
   apart from its author's own.
   A server room's creator chooses its mods (ADR-0120). Open from it: the
   `OAG_ONLINE_SERVER_*` wording and the `--connect` "another version" sentence await approval;
   the lobby's other refusals are still sent as English text.
2. **The LAN page's HOST GAME is a Single Race** (`lan_params`), so `oag.rebalance`, an
   Eliminator patch, only matters in player-hosted Eliminator rooms.
3. **Watching a replay still hashes on the frame thread** (`mount_for_replay`, the content hash of
   each installed race mod, the first time): LAN and online screens read the mods on a worker and
   later calls only stat.
4. **A replay needs every recorded race mod, read by the mode or not**: a Detonator replay
   recorded with `oag.rebalance` on is refused without it. Recording only the mods whose tables the
   race reads would loosen that; ADR-0103's rooms list all of them.
5. **The REPLAYS row's note is clipped** past about 45 glyphs on Pulse, and a detail panel darkens
   half of it, so with two mods missing only the first id reads in full. Not new with the mods line.

6. **A network race's end menu has no WATCH REPLAY** while the link is up
   (`WatchReplayOffer::networked`): `finish_race_loading` takes the `self.net` branch before the
   replay viewer's, and the viewer stage would not step the finished race's link. The recording is
   watched from REPLAYS. Offering the row needs the hand-over (and its `poll_start` gate) to let a
   watch through, a decision on the finished race underneath, and a two-process test.

7. **Modules run in LAN races, online leaves them out** (ADR-0121, `oag_net::venue`,
   `docs/architecture/wasm-extensions/sandbox.md`). Turning online on is the maintainer's word, not a
   lane's. Owed before that: a call-depth counter that traps at one depth on every processor
   (`determinism-and-state.md`, "Stack depth is the open risk"), and a host-local failure (pool, mmap)
   that ends the race for one machine instead of faulting the module. Nice to have: a limit on a
   module's function count (1 MiB of tiny ones compiles for 14 to 20 s on a loaded machine), a pixel
   limit on a received PNG, an AArch64 run of `oag-modhost`'s and `module_race_ground_truth`'s tests,
   the cost of `use_csdb` there.

## Next Steps

1. A fixed call-depth limit in `oag-modhost`, the same on every processor (item 7).
