# ADR-0115: Online lobbies do not offer a title whose official servers still run

## Status

Accepted (2026-12-15).

## Context

HD and 2048 were opened to online play once their official servers closed. Wipeout
Omega Collection's official servers still run. An online lobby of ours that raced Omega
would compete with a live official service and split its community.

## Decision

Online play does not offer a title unless it is `Title::online_by_default`
(`oag_title`); the field is `false` for Omega alone, and its doc carries this reason.

- `oag-server lobby` lists no room in such a title, creates none (a room the server would
  run, or a player-hosted room whose host says it has the title) and accepts none. A
  client may still connect. A client asking for one is refused with `Refusal::NotOffered`,
  and its ONLINE screen shows `OAG_ONLINE_NOT_OFFERED` ("Omega is not offered online at this
  time. Play online with the official Wipeout Omega Collection on PlayStation."). The
  refused names come from every title this build knows
  (`oag_net::online::rooms::not_offered_online`), so a lobby given no Omega image refuses
  Omega too. An image of such a title given to the lobby is skipped with one `info` line
  saying why.
- An operator opts in with `--offer-titles-with-official-servers`. The project's own
  hosted lobby never sets it.
- LAN and direct play are private play and are unaffected.
- The decision is revisited when a title's official servers close, the trigger that
  opened HD and 2048 online: its field flips to `true`.

## Alternatives considered

**Filter the lobby's images only.** A client with an Omega disc could still host an Omega
room on a lobby with no Omega image, so the check lives in the rooms, not in the command.

**A title-name test in the lobby.** It would be per-title branching in code
(`just check-title-branching`); the policy is `Title` data instead.

**A new wire refusal.** Would move the protocol; `BadSettings` already means "this server
cannot race that".

## Consequences

Omega owners cannot race online on the project's lobby, only on LAN or a lobby whose
operator opted in. A self-hoster who opts in takes responsibility for that choice. The
flag name states the reason so it is not read as "allow Omega"; a later title in the same
position needs data only.
