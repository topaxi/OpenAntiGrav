# ADR-0117: A server room races the server's data mods

## Status

**Accepted** (2026-12-16). **Supersedes decisions 7 and 8 of
[ADR-0103](0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md)**
(server rooms are unchanged; the referee does not judge a player-hosted race that lists mods).
The rest of ADR-0103, which this extends to server rooms, stands. ADR-0103 is not edited.

## Context

An `oag-server` held no mods, so its rooms raced with none, and a player with any race mod on
was refused. The official `oag.rebalance` is on by default for Pulse, so a fresh install could
not join a server room at all.

## Decision

1. **`oag-server lobby --mods DIR` names the server's mods folder.** Without it the server has no
   mods. Nothing else is read: not `OAG_MODS`, not the game's search path, no player's switches.
2. **The server races what a fresh install has on**: the mods of the folder whose manifest says
   `default-enabled` (the default for a mod that does not say). No switch is written and there is
   none to set: the operator decides by what is in the folder and what each manifest says. Of
   those, a server room lists the race mods of its title, by ADR-0103's own rules
   (`network-races = false` is not listed).
3. **The server runs no mod code.** A mod with an `[extension]` is left out, on or off, and the
   lobby says so in one `warn` line naming it. `oag-server` links no `oag-modhost`
   (`just check-deps` rule 6 already forbids `wasmtime`). "For now": a later decision may give the
   server a module host.
4. **A server room is treated as a player host's room.** The client uses exactly the room's set
   for that race: installed is enough, on or off; its other race mods are left out. A person who
   lacks one of the room's mods is refused with the mods named. A server with no mods therefore
   takes a person with a race mod on, and the race runs without it.
5. **No distribution by a server or in online play.** An `oag-server` sends nobody a mod, and no
   mod is sent for an online room, its own or a player-hosted one. LAN play is outside this
   decision.
6. **The referee judges a player-hosted race whose listed mods are all in the server's folder**,
   mounting them, and answers "not checkable" when one is not.
7. **One code path hashes and layers a mod** for the game and the server,
   `oag_raceplay::race_mods::mounting`, so the two cannot drift.

## Alternatives considered

- **Every mod in the folder, `default-enabled` or not.** The release's folder holds mods that
  ship off; a server would force them on every player.
- **A per-mod switch for the operator.** A second copy of the game's settings to keep; the folder
  already is the choice.
- **List the code mods and run their data only.** A mod that is half run is another mod than the
  one a player host races under the same content hash.

## Consequences

- A server operator who wants an off-by-default mod raced has to edit its manifest, which is a
  different file than the release's but the same content hash (descriptive fields and switches are
  not hashed).
- A campaign or track mod that is on in the folder is listed and required, though a network race
  of a server room never uses it (ADR-0103 decision 6). Keep such mods out of the folder unless
  meant.
- A client needs the same files: a server running a newer Rebalance than the game's release
  refuses that release by name until the player updates the mod.
- The server's mod files are read at start and again by each race child; a folder changed between
  the two makes that race fail with the missing mod named.

**Revisit if:** the server runs simulation modules, or servers or online rooms are to send mods.
