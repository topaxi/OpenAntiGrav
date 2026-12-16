---
status: ready-to-wire
titles: [all]
updated: 2026-12-16
summary: "LAN joiners get missing race mods (ADR-0118); open: modules in network races, frame-thread hashing, replay end-menu row"
categories: [tooling]
---

# A joiner mounts the host's race mods for that race

2026-11-28, the maintainer: "for online play when joining a game of the game creator/host, the
player with the same mods may join, even if not enabled, but the race will load and enable (the
sim related mods) them. Main use case, balance mods."

**Landed** (ADR-0103, `docs/tools/mods.md`, "Network races"): the room lists one entry per race
mod (content hash, picks, descriptive fields) plus an overall hash; a joiner needs each one
installed, on or off; the race mounts exactly that set; a missing mod is named. LAN,
player-hosted and server rooms (a server's data mods, `lobby --mods`, ADR-0117,
`server_mods_ground_truth`). Tests: `race_mod_join_ground_truth`,
`net_hosted_ground_truth::a_guest_with_the_hosts_mod_off_races_it_in_a_player_hosted_eliminator`,
`mods_weapon_stats`, `race_layering_ground_truth`, `oag_net::race_mods`. Replays mount the
recorded race mods and the online room list shows a room whose mod you lack
(`docs/formats/replay-file.md`, "Race mods"; `online_screen`).

## Open

1. **A LAN host now sends its mods** (ADR-0118, `docs/networking/README.md`, "The host's mods";
   tests `crates/net/tests/mod_share.rs` and `race_mod_join_ground_truth`). Open from it: the
   player-facing wording is machine-written and awaits approval (`OAG_LAN_MODS_*`); a network race
   still runs no simulation module, so a received one does not run (next lane, `net-race-wasm`);
   `--connect` to a LAN host does not ask and is refused by name as before; a mod's disc-extracted
   files cannot be told apart from its author's own.
2. **The LAN page's HOST GAME is a Single Race** (`lan_params`), so `oag.rebalance`, an
   Eliminator patch, only matters in player-hosted Eliminator rooms.
3. **Hashing runs on the frame thread** when a LAN or online screen opens, at a network race's
   launch (`Session::launch_race`) and when a replay is watched (`mount_for_replay`):
   `race_mods::content_hash` reads the mod's race files. Measured 2026-11-28 with the official mods
   installed and `oag.slipstream` on (watching a joined race also reads, checks and hashes each received package it needs, up to 64 MiB each, on that thread): `Mods::load` 3 ms, `race_facts` 0.5 ms, `race_layering`
   1.4 ms. A mod with large track art would hitch; the fix is resolving on the load worker, as
   `mod_extensions::attach` and `race_mods::attach` do.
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

## Next Steps

1. Run modules in network races (`net-race-wasm`).
