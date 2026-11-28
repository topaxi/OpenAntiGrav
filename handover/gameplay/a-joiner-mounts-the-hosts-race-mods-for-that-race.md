---
status: ready-to-wire
titles: [all]
updated: 2026-11-28
summary: "LAN and player-hosted joiners mount the host's race mods (ADR-0103); open: sharing a missing mod, server rooms, replays of a joined race"
categories: [tooling]
---

# A joiner mounts the host's race mods for that race

2026-11-28, the maintainer: "for online play when joining a game of the game creator/host, the
player with the same mods may join, even if not enabled, but the race will load and enable (the
sim related mods) them. Main use case, balance mods."

**Landed** (ADR-0103, `docs/tools/mods.md`, "Network races"): the room lists one entry per race
mod (content hash, picks, descriptive fields) plus an overall hash; a joiner needs each one
installed, on or off; the race mounts exactly that set; a missing mod is named. LAN and
player-hosted rooms. Tests: `race_mod_join_ground_truth`,
`net_hosted_ground_truth::a_guest_with_the_hosts_mod_off_races_it_in_a_player_hosted_eliminator`,
`mods_weapon_stats`, `race_layering_ground_truth`, `oag_net::race_mods`.

## Open

1. **Sharing the mod itself.** A joiner missing a listed mod is refused, with the mod named. The
   later, probably final, form (maintainer, 2026-11-28) is that **the host (and the server, for
   its rooms) sends the mod to joiners who lack it**, which matters most for custom tracks,
   where "install the same track first" is the whole barrier today. What that step has to
   settle:
   - **Identity is the content hash** (`oag_game::mods::race_mods::content_hash`), so a received
     mod is cached under its hash, reused for the next room, and never confused with a
     different build of one `id@version`.
   - **Consent and trust.** The joiner is asked before anything is fetched (name, size,
     author). A wasm simulation module runs sandboxed (`oag-modhost`), but a received
     mod is still code from a stranger: say so on the prompt, and keep received mods apart from
     the player's own folder (mounted for the race, not installed, unless the player keeps it).
   - **No game content travels.** A mod's fallback entries could hold files extracted from a
     disc; sharing those is distributing game content. Decide whether a shared mod may carry
     fallback entries at all, or only our own formats (trackfile glTF + TOML, tables patches,
     wasm), and refuse the rest.
   - **Redistribution is the host's check, not the player's.** Sending a mod is the host
     redistributing someone else's work, so the sender reads the mod's `license` itself and
     offers only mods whose licence allows it (or that opt in with a manifest flag); the joiner
     is not shown the licence.
   - **Transport and size.** Over the race link or the lobby, with a size cap and resume; a
     track with textures can be tens of MB.
   - **The server** serves the mods of its own rooms; a player-hosted room's owner serves its
     own.
2. **Server rooms hold no mods** (ADR-0103 decision 7). Giving `oag-server` mods also lets the
   referee judge a modded player-hosted race (decision 8).
3. **A replay of a joined race** rebuilds with the watching machine's switches
   (`Options::for_replay` sets no `race_layering`; a network race's end menu loads its WATCH
   REPLAY the same way, `Session::watch_last_race`). Both directions: a joiner with
   `oag.rebalance` off who joined a host with it on rebuilds without it, and one with it on
   (it ships on) who joined a host with it off rebuilds with it. The load's difference notice
   names the mod. Fix: for a room's recording, mount `Header::active_mods` from the installed
   mods where the game builds replay options. `ActiveMod` holds id and version only, so another
   build of one version would still be picked; exact identity needs the content hash in the
   replay header (an in-place v1 edit).
4. **The LAN page's HOST GAME is a Single Race** (`lan_params`), so `oag.rebalance`, an
   Eliminator patch, only matters in player-hosted Eliminator rooms.
5. **Hashing runs on the frame thread** when a LAN or online screen opens and at a network
   race's launch (`Session::launch_race`, `race_mods::content_hash` reads the mod's race
   files). Measured 2026-11-28 with the official mods installed and `oag.slipstream` on:
   `Mods::load` 3 ms, `race_facts` 0.5 ms, `race_layering` 1.4 ms. A mod with large track art
   would hitch; the fix is resolving on the load worker, as `mod_extensions::attach` does.
6. **The online room list hides a room the player cannot join** (`Rooms::list` filters by
   `can_race`, as it did before), so a player-hosted room whose mod is not installed is never
   shown and only a join by id names the mod. The LAN list names it on the row. Showing such a
   room dimmed needs a `RoomInfo` field (an in-place v1 edit) and a line on `online_screen`.

## Next Steps

1. Replay of a joined race (item 3): one sonnet lane, a few hours (confidence 50).
2. Mod sharing (item 1): plan first; several lanes.
