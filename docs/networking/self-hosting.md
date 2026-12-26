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

## Visitors per day

The lobby counts what happens on it each UTC day. **Numbers and dates only**: no name,
address, key, client id or hash of one reaches the counts, the file or the line, and
none of it is in the public status file.

| Field | Counts |
|---|---|
| `connections` | people whose hello the lobby welcomed as new. **The same person again counts again** (a second launch, a reconnect without its session token, a player's key ending its own earlier session); a session token taking its own session over does not |
| `peak_people` | the most held at once, a lost link not yet noticed included, and whoever is still connected when a day begins |
| `rooms_opened` | rooms made, run by the server or by a player |
| `rooms_closed_without_race` | rooms closed that no race ever came up in (a race that failed to load is none). A room still open when the lobby stops is not closed |
| `races_started` | races that came up and were handed to their people; each leg of a Tournament is one |
| `races_finished` | those that ended with a result board (a crash, a cut or a race everybody left before any result has none). One that crosses midnight starts on one day and finishes on the next |
| `player_hosted_races` | those of `races_started` a player's machine ran |

**A monitor's check is a visit only if it says hello.** A connection that only completes
the handshake, the lobby's own probe of a hosting port, the path a guest opens to its
host, a refused hello (a ban, a full lobby, a wrong build) and `oag-server status`, which
reads a file, count as nothing. The lobby has no check of its own that says hello.

One line is logged at `info` when a day ends, and one at a clean stop:

```text
lobby: day 2026-12-26: connections=4 peak_people=2 rooms_opened=2 rooms_closed_without_race=1 races_started=1 races_finished=1 player_hosted_races=0
lobby: stopping, so far on day 2026-12-26: connections=4 ...
```

### The file

`lobby-visits.json` beside the log folder: `$XDG_STATE_HOME/oag/lobby-visits.json`
(`~/.local/state/oag/` when unset), `~/Library/Logs/oag/` on macOS,
`%LOCALAPPDATA%\oag\` on Windows. `--visits-file FILE` names another; `--visits-file ''`
keeps the counts in memory and the log only. Two lobbies of one user need two files.

One line of JSON, days oldest first, at most 31 of them. A day the lobby never ran on
is absent.

```json
{"format":1,"days":[{"day":"2026-12-26","connections":4,"peak_people":2,"rooms_opened":2,"rooms_closed_without_race":1,"races_started":1,"races_finished":1,"player_hosted_races":0}]}
```

`jq -c '.days[-7:][]' FILE` prints the last seven counted days; today (UTC) is the last
entry only if the lobby has run today.

It is written atomically, at most every 5 s while something changes, when a day begins
and at a clean stop, so a killed lobby loses at most its last 5 s. A restart goes on from
it. It never stops the lobby: a write that fails (a full disk, a folder that cannot be
made) is warned about once and retried, a file that does not read is kept as
`lobby-visits.json.damaged` and counting starts afresh, and one that cannot be opened at
all is left alone.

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
