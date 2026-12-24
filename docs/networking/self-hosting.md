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
- The machine's own public address, not one translated in front of it (a container with
  published ports): players behind a router are hosted only when the lobby can see how that
  router numbers their ports ([part 20](online-lobby.md#20-hole-punching-2026-12-17)).

## Start a lobby

```sh
./oag-server lobby --image /path/to/image-or-extraction \
  --listen '[::]:60000' --race-listen '[::]:60001' \
  --mods ./mods --hash-out lobby.hash
```

`--race-slots N` runs N races at once (default 1), one UDP port each, counted up
from the race port; a room that starts while all are taken waits in line, behind rooms of players
who have not just raced. Games that players host themselves take none of these places.

Give players the host's address, the port and the contents of `lobby.hash`: they enter
the first two under MULTIPLAYER, ONLINE, LOBBY, ENTER ADDRESS (or CHANGE LOBBY where the
default lobby was not reached), then the hash. The
lobby never reads mods beside its binary, so rooms get the official mods only
with `--mods`. A certificate that survives a restart is described in
[the lobby's certificate](server-certificate.md).

To keep someone out, give the lobby a moderation file (`--ban-file PATH`): an `addr` line
refuses an address entirely, a `key` line stops a player hosting. The format and what the
lobby writes there itself: [moderation](online-lobby.md#moderation).

## Is it running?

Start the lobby with `--status-out FILE`, then ask on the same machine:

```sh
./oag-server status FILE
```

```text
lobby: running
version: 0.5.0 (abc1234)
up: 2d 3h (as of 2026-12-17T09:00:10.060Z)
people: 4, rooms: 2, races: 1 (0 on players' machines)
race slot 0: Wipeout Pulse, 3m 12s
certificate ends: 2026-12-30T08:59:59.000Z
```

The exit code is for scripts: 0 the lobby is running or closing, 1 it stopped in order or
has not written for three intervals (15 s), 2 the file is missing, unreadable or of another
format. A lobby that was killed or hung leaves a file that goes stale. `--json` prints the
file itself.

The lobby rewrites the file every 5 s and at each change (people, rooms, races, closing),
atomically, and once more as it stops. It opens no port for this. **It holds no name,
address, key or token**, only counts, race titles, times, the build and when the
certificate ends, so a web server may publish it as it is. A file that cannot be written is
warned about once and does not stop the lobby.

## Stopping and updating

Ask the lobby to stop with SIGTERM or one Ctrl-C. It starts no new race, tells every room,
waits for the races under way and exits with status 0. A second signal, or
`--drain-timeout SECONDS` (by default 2,010, the longest a race can still take), ends the
races at once and exits with status 1 ([part 15](online-lobby.md#15-stopping-a-lobby-2026-12-17)).

To update, stop the lobby, wait for it to exit, then replace the binary. Not before: the
lobby starts every race from the path it was started from, so a new file there would run the
next room's race on the new build. Players need the new build too, since
[only identical builds play together](#only-identical-builds-play-together).

A supervisor must allow as long as the drain limit, or it kills the lobby mid-race:
`TimeoutStopSec=` for a `systemd` unit (its default is 90 s), `docker stop --time` for a
container. A player-hosted race is not waited for.

## Only identical builds play together

The lobby compares `oag_net::BUILD_VERSION`, the version plus the commit, and
refuses any other build by name
([the build string](online-lobby.md#the-build-string)). `./oag-server --version`
and `oag-game --version` print it after the program name. The server archive and
the game downloads of one release are built from one commit
([releases.md](../tools/releases.md#tags-and-versions)).
