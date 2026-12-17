# Hosting your own server

A release carries `oag-server-<version>-linux-x86_64.tar.gz` beside the game's
downloads: the lobby and race server as one static x86-64 Linux binary, the
official mods and the licences. Its `README.md` is the short guide
([`packaging/server/README.md`](../../packaging/server/README.md) in the source).
Nightly builds carry no server: a server runs a released version.

## What it needs

- Your own game images, or extractions of them made on your machine
  ([part 6](online-lobby.md#6-the-server-extraction-and-the-build-string-2026-10-16)).
  The archive holds no game content.
- Two inbound UDP ports: 60000 for the lobby and 60001 for the race child. No TCP
  ([ports](online-lobby.md#ports)).

## Start a lobby

```sh
./oag-server lobby --image /path/to/image-or-extraction \
  --listen '[::]:60000' --race-listen '[::]:60001' \
  --mods ./mods --hash-out lobby.hash
```

`--race-slots N` runs N races at once (default 1), one UDP port each, counted up
from the race port; a room that starts while all are taken waits in line.

Give players the host's address, the port and the contents of `lobby.hash`: they enter
the first two under MULTIPLAYER, ONLINE, LOBBY, ENTER ADDRESS (or CHANGE LOBBY where the
default lobby was not reached), then the hash. The
lobby never reads mods beside its binary, so rooms get the official mods only
with `--mods`. A certificate that survives a restart is described in
[the lobby's certificate](server-certificate.md).

To keep someone out, give the lobby a moderation file (`--ban-file PATH`): an `addr` line
refuses an address entirely, a `key` line stops a player hosting. The format and what the
lobby writes there itself: [moderation](online-lobby.md#moderation).

## Only identical builds play together

The lobby compares `oag_net::BUILD_VERSION`, the version plus the commit, and
refuses any other build by name
([the build string](online-lobby.md#the-build-string)). `./oag-server --version`
and `oag-game --version` print it after the program name. The server archive and
the game downloads of one release are built from one commit
([releases.md](../tools/releases.md#tags-and-versions)).
