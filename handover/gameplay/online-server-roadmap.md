---
status: blocked-maintainer
titles: [all]
updated: 2026-12-17
summary: "Online server roadmap: race slots landed; open are the host protocol, journal resume and cheaper rooms"
categories: [tooling]
---

# Online server roadmap: three versions toward a journal-backed server

2026-11-17, lane `net-design`. A design lane: no code changed. The review of today's server,
the target, the three versions, the lobby and race boundary and the hosting plan are in
[`docs/networking/server-roadmap.md`](../../docs/networking/server-roadmap.md). The lobby's
own leftovers (spectate, chat, invite-only, quick match, the recorded pad stream) stay in
[the lobby thread](online-lobby-server-spike.md).

## Open

0. **Lobby session grace (landed on `net-flake`).** The lobby used to drop a person the poll it
   read their link's close, so a reconnect whose hello arrived a poll later found no session and
   the hand-off was never re-sent (the takeover test hung under load; reproduced
   deterministically by closing the old link first). A person with a seat in the running race now
   keeps their session `SEAT_GRACE` (30 s, `crates/net/src/online/server.rs`, chosen not
   measured) after the close. Still open: a person without a seat, or after the race, is dropped
   at once; the lobby keeps a dropped seat visible in its room for the grace.
1. **Eight decisions, ranked, at the top of the page.** The first three gate the lanes
   below: the journal is the session (V1, V2), a returning player takes the craft back
   (V1), a race stays a process and a race host becomes an agent (V2). None is an ADR yet;
   the page says which would become one.
2. **Measured on localhost only** (2026-11-17, the page's "Performance"): server CPU 3.1 to
   4.3 percent of a desktop core a room, 32 to 36 MB a race process on Pulse, HD and Omega,
   a client's download 50 KB/s at 2 people and 83 KB/s from 4 on. All four titles, two
   races at once included, were measured on the remote host on 2026-12-17
   ([online-lobby.md](../../docs/networking/online-lobby.md) part 16). Not measured: an
   8-person room. Seen there and open: a link loss under 30 s freezes the picture with no
   RECONNECTING overlay. The rooms-per-1-GB table
   is an estimate that rests on one remote figure (15 to 20 percent of the core for two
   people).
3. **Findings of the 2026-11-17 review**, each cited on the page. Closed: far-future inputs
   (`MAX_INPUT_AHEAD`), `Resend` (once a second), the transport's queues (`LinkLimits`, `IN_*`,
   `DATAGRAM_RATE`), caps on connections; lobby message rate, race-port joins per address and
   reliable reads a pass (`net-strangers`, 2026-12-17; census in
   [the lobby page](../../docs/networking/online-lobby.md), part 14). Open: rooms are capped
   only by connections; a state hash that disagrees is only logged, on the client; the loss
   cover halves in a full room; part 14's "Not covered".
4. **Hosting.** The existing 1 GB VPS carries today, V1, V2 (3 slots) and V3 (about 6). The
   step-up triggers, the path to several hosts and a price comparison (looked up
   2026-11-17, unverified against the providers' own pages) are in the page's
   "Infrastructure".
5. **Load peaks on an extraction (fixed, `net-mem`, 2026-11-17).** The remote's 542 MB race
   load and 380 MB lobby start were the extraction's sparse `Data.wad` read whole (twice in the
   race). `oag_assets::sparse` now keeps only the range table: 572 to 18.5 MB and 383 to 9.7 MB
   locally (`docs/networking/online-lobby.md`, "Server memory while loading"), so the
   rooms-per-1-GB memory column holds while loading too. The V1 bar (lobby plus two races in
   about 430 MB) holds by about 3x even at its worst case, two loads at once included
   (`server-roadmap.md`, "Rooms on a 1 GB VPS"); no stagger rule is needed for memory. Open:
   whether a load on the one vCPU stalls a racing room's ticks (CPU, not measured). Still open: the musl build's peaks on
   the remote host are not re-measured (expect the same, the buffers are the allocator's
   requests); HD, Omega and 2048 extractions were not measured (same code path, larger
   archives, so a larger "before"); the circuit `.vex` (5.1 MB on Pulse) is read twice and held
   twice during the load (`crates/raceplay/src/load/track_inputs.rs`). Measure with
   `/proc/<pid>/status` `VmHWM` of `oag-server --image <extraction> --listen 127.0.0.1:0` once
   it prints `listening on`.
7. **Anti-cheat for player-hosted races (landed on `net-anticheat`, 2026-11-18).** ADR-0092
   decision 7 items 1 to 4: the params hash in the hand-off, signed checkpoints, the client's
   fraud proof and the lobby's re-simulation, signed inputs and the host's challenge. A proven
   case is a strike, not a ban (maintainer 2026-11-18): two strikes from distinct races and
   distinct reporters within 7 days ban the key, for 1 h doubling per later ban up to 30 days,
   all of it dated lines in the moderation file that survive a restart (ADR-0092 decision 6,
   `docs/networking/online-lobby.md` part 12 "Moderation"). Measured: 0.87 s and about 35 MiB to judge a five-minute two-person Pulse race
   (`server-roadmap.md`, "Anti-cheat: what it costs"). Still open: decision 8's resync (a
   client reports at its first covered mismatch instead), item 5 (withheld inputs, report
   only), a REJOIN RACE game signs its inputs but keeps no watch on the host (the record has
   no params hash or host key), no
   report row on the room screen. Old strike and ban lines are dropped and server seeds drawn
   at random since `net-strangers` (ADR-0124).
6. **Lobby and race boundary.** Already split in code (`rooms.rs` has no I/O, the `Runner`
   seam, the job on standard input, the hand-off with port and hash); tied to one machine
   by a hand-off with no host, pipes, the lobby opening the images, one slot. The page's
   "Lobby and race server: the boundary" names the host protocol (`Register`, `Launch`,
   `Up`, `Health`, `Over`, `Stop`, `Drain`).

8. **Decision 6, the lobby's certificate (landed on `server-certificate`, 2026-12-17).**
   `lobby --cert-chain/--cert-key`, reloaded on change; an empty certificate field checks the
   name against bundled Mozilla roots ([the lobby's certificate](../../docs/networking/server-certificate.md),
   ADR-0122). Open: not tried against a public authority's certificate or on a remote host; no
   expiry warning at load; no revocation check; the race
   server alone (`oag-server --connect`) still takes only a hash.
9. **The menus' connect step (landed on `online-lobby-screens`, 2026-12-17)**
   ([online-lobby.md](../../docs/networking/online-lobby.md), "The menus' connect step"). Open:
   `lobby.oag.topaxi.com` does not exist yet; a version refusal cannot say which side is older
   (needs a comparable build number in `Rejected`); the lobby's own refusal texts are English; the
   translations were not checked by a person; touch and a physical pad were not walked.

9. **Race slots (landed on `net-race-pool`, 2026-12-17).** `lobby --race-slots N` (default 1)
   runs N races at once, race `k` on `--race-listen`'s port plus `k`
   (`docs/networking/online-lobby.md`, part 5; measured in `server-roadmap.md`, "Two races at
   once"). Open: not measured on a 1 vCPU host or with three slots; V2's host protocol (typed
   messages, `Register`/`slots`) is not built, the lobby still runs its own children.

10. **The stranger's client (landed on `net-strangers`, 2026-12-17).** Ships, circuits, names,
    bans, seeds, failure text and the ban file
    ([the lobby page](../../docs/networking/online-lobby.md), part 14; ADR-0124). Open: the
    refusals are English only; a player-hosted
    room's circuit and ships are not checked against the host's content.

11. **Stopping in order (landed on `net-drain`, 2026-12-17).** SIGTERM or Ctrl-C drains
    ([the lobby page](../../docs/networking/online-lobby.md), part 15). Open: not tried under a
    real `systemd` unit or on Windows; a player-hosted race going on without its lobby is read
    from the client's code, not run; a `--online` host's race ends with its lobby link
    (`keep_lobby_open` drops `Hosting`); the final room snapshot at exit has no test that goes
    red without its flush on loopback; the refusal sentence is English only; `oag-server`
    without a subcommand (one race) still ends at once on a signal.

12. **Status file and held names (landed on `net-status`, 2026-12-17).** `lobby --status-out`
    with `oag-server status`, and a quit or relaunched game is not told its name is in use
    ([self-hosting](../../docs/networking/self-hosting.md#is-it-running),
    [the lobby page](../../docs/networking/online-lobby.md#a-name-after-its-game-is-gone-2026-12-17)).
    Open: a window close on the menus' ONLINE path was not walked (the `--online` window close
    and the menus' own quit were), and no test goes red without `exiting()`'s goodbye; not tried across a real network; the web client, when built, needs its own
    way to prove its key; a LAN host was not looked at for held names.

## Next Steps

Each is one drive lane unless split. Hours are estimates. None starts before decisions 1
to 3 are answered.

1. **V1a, a seat can be taken back** (landed on branches `net-rejoin` and `net-redial`: the host reseats a token whose seat left, the Autopilot hand-back over the held pickup, `Kind::Presence` replay events; `NetPlay` redials by itself (`oag_net::redial`), keeps `rejoin.toml` while a race runs, offers REJOIN RACE from ONLINE after dialling the race, and a one-person room's away seat is stepped by the driver; `server-roadmap.md`, V1 "Landed (item 1)"). Still open: the offer at boot rather than at ONLINE, the lowest AI level for an away seat, a game-level look at the countdown in a window. The real-process kill and relaunch of `oag-game` against `oag-server` landed as `net_rejoin_ground_truth` (accept, decline, ended race; `server-roadmap.md`, V1 "Real processes").

2. **V1b, limits, health and the lobby's loose ends** (landed on branch `net-v1`: the host's input and resend bounds, the race child's `health` lines and the lobby's 5 s quiet timeout, the takeover re-send, the refusal-before-close ordering. Landed on branch `net-v1b`: lobby caps per address and in all, the race host's join cap and hello timeout, bounded transport queues, the datagram budget, the one-line-a-second warning limit (`server-roadmap.md`, V1 "Landed (item 2, the rest)"). Still open: the client's desync report and end-of-race summary and the hand-off's host field; `PROTOCOL` did not change) (`oag-wire`, sonnet, about 23 h).
   The bounds of the page's "Robustness" list on the host and the lobby; `Health` lines
   from the race child and a hang timeout; the client's desync report and end-of-race
   summary; the takeover re-sends a pending hand-off (the lobby thread's item 5); the
   hand-off gains a host; the refusal-before-close ordering. Acceptance: the flood, hung
   child and takeover tests named on the page, and the flaky refusal test 200 runs in a
   row under load.
3. **V2a, the host protocol** (`oag-wire`, opus). Several slots with a port range landed
   (Open item 9); what is left is the typed messages over the pipes and the host component
   they describe.
4. **V2b, the journal and resume** (`oag-wire`, opus, about 20 h). The journal file; a
   killed or hung race child replaced by one that replays it; the lobby's identity and
   rooms kept on disk; race children adopted after a lobby restart. Acceptance:
   `net_ground_truth`, a race child SIGKILLed at tick 600 resumes and both clients finish
   with 0 bad hashes; the lobby killed mid-race and the room still shows its board.
5. **V2c, operations** (`oag-wire`, sonnet, about 13 h). A systemd unit, a deploy script,
   the metrics lines and an operations page under `docs/networking/` (`oag-server status`
   landed, item 12).
   Then the lead or the maintainer measures three two-person rooms at once on the 1 GB VPS.
6. **V3, cheaper per room** (`oag-perf`, opus, about 50 h; may split wire from timing).
   Wire 3 (acknowledged ranges, compact inputs), no allocation in the tick, a tick loop
   woken by arrival, the adaptive buffer, and this page's measurement kept as an
   `OAG_SWEEP` sweep, written first so the before is recorded. Acceptance: the four
   numbers under V3 on the page.
7. **After V3**, each its own lane, in order: race hosts on other machines and region
   placement, spectators from the journal, the simulation fingerprint, replay download,
   early relay if decision 7 is yes.

**Re-running this page's measurement** until V3 keeps it as a sweep: build the server
alone (`cargo build --release -p oag-net --bin oag-server`), start
`oag-server --image SRC --people N --listen 127.0.0.1:PORT --max-ticks 3600 --hash-out F`,
start N `oag-game SRC --connect 127.0.0.1:PORT --cert-hash @F --net-bot --no-audio --size
640x360 --screenshot OUT --ticks 4200` with the three `XDG_*_HOME` variables in a scratch
directory, and read fields 14 and 15 of `/proc/PID/stat` and `VmRSS` of `/proc/PID/status`
once a second while the server's `tick` lines advance. The game client must be built from
the same tree: an older binary is refused at the tick-0 hash.
