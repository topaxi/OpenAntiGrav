# ADR-0103: An installed mod is enough to join, and the race mounts the host's set

## Status

**Accepted** (2026-11-28, maintainer). **Supersedes the join consequence of
[ADR-0083](0083-official-mods-are-a-public-folder-and-the-fingerprint-counts-race-changers.md)
decision 4** (a different fingerprint refuses the join) for LAN and player-hosted rooms. Which
mods count as race changers stays ADR-0083's, as extended by
[ADR-0100](0100-a-mod-carries-fallback-entries.md) and
[ADR-0102](0102-a-mod-sets-weapon-table-attributes-by-name.md). Builds on
[ADR-0092](0092-a-player-hosted-race-is-a-room-whose-owner-runs-the-race-host.md) decision 1
(a player-hosted room races the owner's edition). ADR-0083 is not edited.

## Context

The join check was one hash of `id@version`, picks and `[weapon-stats]` values of the mods that
were **on**. A player with `oag.rebalance` installed and turned off could not join a host with
it on, and the refusal could only say "other mods", since a hash names nothing. Two builds of
one `id@version` hashed alike unless a value or pick differed.

## Decision

1. **A room carries one entry per race mod it races**, on the LAN advert, the online edition
   and the race's own parameters (`RaceParams::mods`, so the race welcome, a player host's job
   and `fair::params_hash` carry it). An entry is:
   - a **content hash**: SHA-256 over the files that change a race (the simulation modules, the
     files under `fallback/`, `tracks/` and `campaigns/`, and the `[weapon-stats]` patches);
   - its **option picks** (the sim picks that are not the default);
   - for display only: `id`, `name`, `version`, `authors`, `repository`. No licence: it says
     nothing a player needs to join.
2. **The content hash is the identity.** Descriptive fields are never compared. Two copies of a
   version with different files are two mods; a renamed copy with the same files is one.
3. **An overall hash** over the sorted (content hash, picks) pairs replaces the old
   fingerprint for the quick compare. Equal: join. Different: the joiner is let in when every
   listed content hash is **installed**, on or off; else it is refused and the missing mods are
   named by name and id (the LAN list's line, the join error, the lobby's refusal).
4. **The race mounts exactly the host's set, for that race only.** Each machine, the host
   included, loads with its own installed copies of the listed mods and the mods that are on and
   change no race (presentation stays the player's). Its other race mods are left out. No
   switch is written and nothing a later load mounts moves. The picks are the host's.
5. **`[mod] network-races = false` mods are neither listed nor mounted**, as before.
6. **Network races still run no simulation module** (they never did). What a listed mod adds to
   a network race is its fallback entries and `[weapon-stats]`; a module or track mod is listed
   and required all the same, so the rule does not change when network races run modules.
7. **Server rooms are unchanged for now.** An `oag-server` holds no player mods: its rooms and a
   `--connect` to it list none, and its own rooms still require the same overall hash (none).
8. **The lobby's referee does not judge a player-hosted race that lists mods.** It holds none, so
   a re-simulation would run another race and could strike an honest host. The verdict is "not
   checkable". The challenge for a forged input needs no simulation and still applies.

## Alternatives considered

- **Keep one hash, add a list only for the message.** It still refuses a player who has the mod.
- **Switch the joiner's mods on.** It writes the player's settings, and has to undo them after a
  crash or a quit mid-race.
- **Identify by `id@version`.** Two builds of one version would race and desync.
- **Ship the files to the joiner.** The likely later step (it needs consent, a licence check by
  the sender and a size cap); the content hash is what a received mod would be cached under.
- **Let the referee re-simulate with the server's own mods.** The server holds none; giving it
  some is server mod support, which is not decided.

## Consequences

- A modded player-hosted race loses the anti-cheat re-simulation, not the forged-input check.
- Hashing reads a mod's race files when a LAN or online screen opens and when a race starts;
  a mod with large track art makes that a visible pause.
- A mod's menu, strings and rows can differ between players of one race.
- Not covered: a replay of a joined race rebuilds with the switches of the machine that watches
  it, and names the mod it is missing (ADR-0091's difference notice).
- The LAN page's HOST GAME is a Single Race, so `oag.rebalance`, which patches the Eliminator
  table, changes only player-hosted Eliminator rooms and single-player races today.

**Revisit if:** server rooms are given mods (decision 7 and 8 together), or mods are sent to
joiners.
