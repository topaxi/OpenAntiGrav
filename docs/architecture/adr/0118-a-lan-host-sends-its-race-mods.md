# ADR-0118: A LAN host sends its race mods to a joiner that lacks them

## Status

**Accepted** (2026-12-16). Takes up "Ship the files to the joiner", the alternative
[ADR-0103](0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md) set aside
as the likely later step. [ADR-0117](0117-a-server-room-races-the-servers-data-mods.md) decision 5
stands: an `oag-server` and online rooms send nobody a mod. Neither ADR is edited.

## Context

A joiner who lacks one of the host's race mods was refused with the mod named. On a LAN the host
is already trusted (`docs/networking/README.md`, decision 3) and sits next to the joiner.

## Decision

1. **Only a LAN lobby sends.** The exchange runs on a joiner's link before its hello, with a first
   byte of its own. `oag_net::lobby::Lobby` answers it when the hosting game gave it the packed
   mods (`Shelf`); every other host reads it as a message that is not a hello and refuses the
   connection. The sender is behind `oag-net`'s `mod-share` feature, which the game turns on and
   `oag-server` is built without.
2. **Ask first.** The host offers each asked mod with its name, version, authors, package size,
   package SHA-256 and whether it holds code (a module or a shader). No package byte is sent until
   the player has said yes; the question opens on NO, and NO closes the connection.
3. **Only what may be handed on.** The host sends a mod only when its manifest names an SPDX
   expression a copy of a binary satisfies (the permissive licences and the Creative Commons
   family). The GPL family and MPL also oblige the sender to hand on source, which a package does
   not hold, and a `license-file` cannot be read: both are refused, as is no licence. The extras
   built into the game and texture packs (textures read from a disc) are never sent. The host
   names the mod and why; the joiner checks the licence of what arrived again.
4. **A package, not a folder.** An `.oagmod` of the mod's files without its author's working files
   (`guest/`, `target/`, `node_modules/`, dot-files), a file the manifest names always included. A
   mod holding a symbolic link is not packed.
5. **Everything received is hostile.** At most 64 MiB a package and 128 MiB a transfer, checked
   against the offer before a byte is asked for; a chunk past the offered size ends it. Before a
   manifest is parsed: no link, no name that is not a plain relative path, no duplicate or
   case-colliding name, at most 4,096 entries, every entry decompressing to the size it declares,
   and caps on one file, all files and the unpacked size per package byte. Then the package
   SHA-256, the mounting content hash
   (`oag_raceplay::race_mods::mounting::content_hash`), and name, version, authors and code flag as
   offered. It is kept as the one file it arrived as, written atomically, and never unpacked.
6. **It serves those races only.** A received mod goes in `received-mods` in the cache directory,
   named by content hash and file hash, which no mod search reads. It is not on the MODS page, not
   switched on, and contributes no menu, strings, settings or texture pack to anything else. It is
   mounted for the LAN race joined with it and for the rebuild of that race's recording, after its
   hashes are checked again. The folder holds 512 MiB; the least recently used leaves first.

## What protects what the content hash does not cover

The content hash covers the files that change a race. The rest of a package (effects, shaders,
sounds, icons, menu, strings) is covered by the package SHA-256 and the checks of decision 5,
which establish that it arrived as the host sent it and cannot leave the cache file. They do not
establish that the host is honest: inside the race, a received mod's effects and shaders draw as
an installed mod's would. That is the trust a LAN host already has, and why the question says when
a mod holds code.

## Alternatives considered

- **Send over the race or in the lobby after the hello.** The host's START would have to wait on,
  or cut off, a seat that is downloading.
- **Unpack the package.** Every name check would then guard a write.
- **A host setting.** Hosting with a mod on offers it; nothing is sent unasked.
- **Keep the received mod as the player's.** It would switch on another person's choice in the
  player's own races.
- **Refuse any mod with `fallback/` entries**, which could hold files read from a disc. It would
  refuse the mods this is for. The licence is the author's claim that the files are theirs to give.

## Consequences

- A mod author who puts disc content in a mod under an open licence gets it sent: nothing here can
  tell.
- A mod under the GPL or MPL, or with a `license-file`, has to be installed by hand.
- A network race runs no simulation module (ADR-0103 decision 6), so a received module arrives and
  is checked, and does not yet run.
- A package is compressed while joiners wait; a large mod delays the first offer.
- Two hosts whose mods share a content hash but differ elsewhere share the cached copy of the
  first.

**Revisit if:** network races run modules, servers or online rooms are to send mods, or a mod's
size makes resuming a transfer worth it.
