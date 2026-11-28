---
status: ready-to-wire
titles: [all]
updated: 2026-11-28
summary: "Joiners with the host race mods installed but off may join, mounted for that race; later the host shares missing mods"
categories: [tooling]
---

# A joiner mounts the host's race mods for that race

2026-11-28, the maintainer: "for online play when joining a game of the game creator/host, the
player with the same mods may join, even if not enabled, but the race will load and enable (the
sim related mods) them. Main use case, balance mods."

The first such mod is `oag.rebalance` (Pulse Eliminator's leech beam and Shield, lane
`mod-rebalance`, off by default). With today's rule a player who has it installed but off
cannot join a room whose owner has it on.

## What exists

- **The join check is one hash.** `Mods::content_fingerprint` (`crates/game/src/mods.rs`)
  hashes `id@version` plus each simulation option pick of every **on** mod that changes a race
  (ADR-0083 decision 4; `changes_a_race`), skipping `oag_mod::EXAMPLES`.
  `oag_net::discovery::content_fingerprint` hashes that list, and a different hash is
  `Compat::OtherContent` ("DIFFERENT MODS OR CONTENT" in the LAN list,
  `crates/game/src/lan_list.rs`). An installed but disabled mod counts as absent.
- **`[mod] network-races = false`** keeps a mod's fallback entries out of every network race
  and out of the fingerprint (`docs/tools/mods.md`, "Fallback entries").
- **A player-hosted room races the owner's edition** (title, pressing, mods, build), ADR-0092
  decision 1. The online server's own rooms race the server's content.
- **A hash says only "different".** Nothing tells the joiner which mods, so nothing can switch
  them on.

## Open

1. **Send a list of hashes plus an overall hash** (maintainer, 2026-11-28). The room (lobby
   listing, LAN advert and race setup) carries:
   - **one entry per race-changing mod:** a content hash of the mod's files (the simulation
     module, the weapon-stats patch, fallback entries) and its option picks, plus the manifest's
     descriptive fields beside them: `id`, `name`, `version`, `authors`, `repository`. Those let
     the lobby show what a room races and a refusal name what is missing. The licence is left
     out: it says nothing a player needs to join (maintainer, 2026-11-28). The hash is the identity: the
     descriptive fields are never compared, since `id@version` alone lets two different builds
     of one version race;
   - **an overall hash** over the sorted entries (and the picks), which replaces today's single
     fingerprint for the quick compare. Equal overall hash: join with nothing more to check.
     Different: the joiner walks the list to see whether it has every entry installed.
2. **The joiner's check.** For each listed entry the joiner needs a mod with that content hash
   **installed**, on or off. Missing one, or a different hash: refuse and name the
   mods (not just "OTHER MODS"). The joiner's own race-changing mods the host does not list are
   **not mounted** for that race, so its sim matches the host's.
3. **For that race only.** The race mounts exactly the host's set. The player's MODS settings
   (`[mods] disabled`) are not written, and the front end afterwards is as the player left it.
   Presentation-only mods stay the player's own choice (ADR-0083 decision 4 already leaves them
   out).
4. **Which mods.** The race-changing ones: simulation module, track, campaign, and from
   `mod-rebalance` the weapon-stats patch. `network-races = false` mods stay out entirely.
5. **Online server rooms.** The server is authoritative there, so it must hold and run the
   same mods. Decide whether a server room may offer mods at all in version one; if not, the
   rule applies to player-hosted rooms (where the owner's machine runs the race) and LAN.
6. **LAN.** Same rule, same code: the LAN host's advert carries the list.
7. **Not in this step: sharing the mod itself.** A joiner missing a listed mod is refused, with
   the mod named. The later, probably final, form (maintainer, 2026-11-28) is that **the host
   (and the server, for its rooms) sends the mod to joiners who lack it**, which matters most
   for custom tracks, where "install the same track first" is the whole barrier today. What
   that step has to settle:
   - **Identity is the content hash from item 1**, so a received mod is cached under its hash,
     reused for the next room, and never confused with a different build of one `id@version`.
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

## Next Steps

1. A short ADR superseding ADR-0083 decision 4's join consequence ("installed is enough, the
   race mounts the host's set"), written by the lane that builds it.
2. Wire it: the list in the advert and race setup (`crates/net/src/discovery.rs`,
   `crates/net/src/wire/online.rs`, `crates/game/src/online.rs`), the per-race mount in
   `oag-game`'s race options, the LAN list and lobby naming the missing mods.
3. Acceptance: a LAN test with two clients, the host with `oag.rebalance` on and the joiner
   with it installed and off; the joiner joins, both sims hash equal each tick, the joiner's
   Eliminator reads the patched leech beam, and after the race the joiner's MODS page shows it
   still off. A second case: the joiner lacks the mod and the refusal names `oag.rebalance`.

Size: one sonnet lane, about a day (confidence 40), after `mod-rebalance` merges.
