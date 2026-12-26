# oag-server

The OpenAntiGrav lobby and race server, for x86-64 Linux. It is one static
binary.

## What you need

- Your own game images. This archive holds no game content.
- Two open UDP ports: 60000 for the lobby and 60001 for the race.

## Start a lobby

    ./oag-server lobby --image /path/to/your-image.chd \
      --listen '[::]:60000' --race-listen '[::]:60001' \
      --mods ./mods --hash-out lobby.hash

Repeat `--image` for each game you want to host. `--mods ./mods` offers the
included official mods to rooms; leave their files unchanged.

One race runs at a time and other rooms wait in line. `--race-slots 2` runs two
at once; each race needs its own port, here 60001 and 60002.

Players need your address, the port and the contents of `lobby.hash`. The hash
changes each time the lobby restarts.

For a certificate that stays the same, see
`docs/networking/server-certificate.md` in the source repository.

## Is it running?

Add `--status-out lobby.json` to the command above, then `./oag-server status lobby.json`
says whether the lobby is up, who is on it in numbers and when its certificate ends, and
exits non-zero when it is not running. The file holds no player's name or address.

## Visitors

The lobby counts visits, rooms and races each UTC day, numbers only, in
`~/.local/state/oag/lobby-visits.json` (`--visits-file` names another).

## Stopping

SIGTERM or Ctrl-C lets running races finish (at most `--drain-timeout` seconds, 2010 by
default) and starts no new one; a second signal stops at once. Under `systemd`, set
`TimeoutStopSec` to at least that long.

## Versions must match

Players can only join with a game build identical to the server. Run
`./oag-server --version` and `oag-game --version`: the two lines must read the
same after the program name. Use the game and server from the same release.
