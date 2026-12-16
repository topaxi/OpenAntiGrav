# ADR-0119: A network race takes only the same mod, and keeps none it was sent

## Status

**Accepted** (2026-12-16). **Supersedes decision 2 of
[ADR-0103](0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md)** (the
content hash is the identity) for network races, and **decision 6 of
[ADR-0118](0118-a-lan-host-sends-its-race-mods.md)** (the received-mods folder, its 512 MiB limit
and least-recently-used rule). The rest of both stands. Neither ADR is edited.

## Context

A race mod was identified by the files that change a race, so two copies that differed in a
string, an icon, an effect or the version number raced together as one mod. A mod received over
the LAN was kept in a cache and served later races.

## Decision

1. **A network race needs the same mod, file for file.** Each entry gains a **whole-mod hash**:
   SHA-256 by path and content over the files a package of the mod holds (ADR-0118 decision 4,
   `oag_mod::share::shipped_files`), so a folder, a `.zip` and an `.oagmod` of one mod hash the
   same. LAN, server rooms and online rooms compare it; player settings are no part of it and
   option picks are compared as before.
2. **A copy that differs is refused as another version**, told apart from a mod that is not
   there at all by its id.
3. **A replay still compares the content hash** (the files that change a race); a recording does
   not store the whole-mod hash. An edited string does not refuse a recording.
4. **A LAN joiner may take the host's copy instead.** Its own installed copy is not changed,
   switched or mounted for that race.
5. **What is received is held in memory and never written to disk.** It goes with the
   connection and the race joined over it: at the end, on leaving, on losing the host, on a
   failed load, and with the process. There is no folder to clean at the next start, nothing a
   second running game could delete from under the first, and no open file to fail to delete.
   Another race asks and sends again. The checks of ADR-0118 decision 5 all stand.
6. **A joined race's recording, whose mod is gone, opens in POSE VIEW** when it has a pose
   track, naming the mod; without one it is refused by name.
7. **Hashes are cached in memory by each file's size and modification time**, and a LAN or
   online screen reads the mods on a worker. Nothing is persisted, so a restart reads again.

## Alternatives considered

- **Write the package to disk and delete it afterwards.** It needs a guard on every exit path,
  a start-up sweep for a killed process and a lock so that sweep spares a second running game.
  Not writing has none of these failure modes, and a transfer is bounded at 128 MiB.
- **Hash every file of the folder.** A git checkout, a build directory or a `.DS_Store` would
  make two copies of one release differ, and a folder would never match its package.
- **Leave the manifest's switches and descriptions out.** "The same" would again need a list of
  what does not count.

## Consequences

- **The manifest is hashed as it is.** An `oag-server` operator who edits `default-enabled` in a
  mod's manifest now serves a different mod, and every player with the release's copy is told
  they have another version. ADR-0117's note that such an edit keeps the hash no longer holds;
  the way to race an off-by-default mod on a server is for players to take the same edit, so it
  is in practice not available.
- Files a desktop writes into a mod folder that are not dot-files (`Thumbs.db`, `desktop.ini`)
  make the copy another version, as they travel in a package.
- A checkout that rewrites line endings differs from the released files.
- A second race with the same host downloads again.
- A joined race's recording cannot be rebuilt once the received mod is gone.

**Revisit if:** servers or online rooms are to send mods, or transfers become large enough that
resending them hurts.
