# ADR-0124: An address ban refuses everything, and ban history is kept for 90 days

## Status

**Accepted** (2026-12-17) for decisions 1 and 2; **Proposed** for the lengths in decision 3.
Supersedes two clauses of
[ADR-0092](0092-a-player-hosted-race-is-a-room-whose-owner-runs-the-race-host.md), decision 6:
"Bans cover hosting only" and "the history stays in the file so the next ban is longer".
Key bans, strikes and ban lengths are unchanged.

## Context

A public lobby meets clients nobody vouched for. An address ban stopped only hosting, so the
same person could still join rooms and spoil them. One person is usually given a whole IPv6
/64, so a ban or a per-address limit on a single IPv6 address is walked round at once. The
ban file kept every line for ever, addresses included, which are personal data.

## Decision

1. **An `addr` ban refuses the whole lobby**: the connection, before the hello, with
   `Refusal::Banned`, so a session token takes nothing back. A person already connected whose
   address is added to the file is put out within 2 s. A race already running in its own
   process is not cut. A `key` ban still stops hosting only.
2. **An IPv6 address is banned and counted by its /64**, everywhere the lobby counts by
   address (bans, connections, hosted rooms, the race port's waiting room). An IPv4 address a
   dual-stack socket reports as `::ffff:a.b.c.d` is that IPv4 address.
3. **A line that weighs nothing is dropped.** A key's timed bans, all of them together, 90
   days after the last one ended (`BAN_HISTORY`): only their count is read, so only a key that
   has been clean that long starts at one hour again. An address's timed ban as soon as it
   ends, since nothing reads it afterwards. A strike older than the 7 days it counts in
   (`STRIKE_WINDOW`). The lobby rewrites the file atomically when it starts and once a day.
   Permanent bans, comments and lines that do not parse are kept.

## Alternatives considered

- **Keep the address ban to hosting and add a second line kind.** Two words for what an
  operator means by one.
- **Ban a single IPv6 address.** It ends at the next address of the same /64.
- **Keep the history and drop only the addresses.** Key strikes name reporters by their keys,
  which is personal data too.
- **Never drop.** The doubling is the only reader of old bans; 90 days keeps it for anyone who
  cheats again within a season.

## Consequences

- People who share an address (a household, a carrier's NAT) or a /64 are banned and limited
  together. On an IPv6 LAN with one /64 the 16-connection limit is for the whole LAN.
- A patient cheater gets a short ban again after 90 days.
- The lobby now rewrites a file the operator edits. It re-reads the file's time and length
  just before writing and leaves it for the next day if they moved; an edit saved in the
  instant between that check and the rename would be lost. The rewritten file has the
  permissions the atomic write gives a new file.
