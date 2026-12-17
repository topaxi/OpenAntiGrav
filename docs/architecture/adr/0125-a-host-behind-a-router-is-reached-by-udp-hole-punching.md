# ADR-0125: A host behind a router is reached by UDP hole punching

## Status

Accepted (2026-12-17). It takes up the third row of the table in decision 2 of
[ADR-0092](0092-a-player-hosted-race-is-a-room-whose-owner-runs-the-race-host.md) and changes
nothing in the first. Numbers are **chosen, not measured** unless a line says otherwise.

## Context

A player hosts a race only if the lobby reaches their UDP port, so a player who cannot or does not
open one cannot host. Most home routers do let a packet in from somebody the machine behind them
has just sent to, and give one socket one outside port whoever it talks to ("one mapping per
socket"). With both, two machines can reach each other without a port rule, when somebody both can
talk to tells each the other's outside address.

What binds the design:

- The address that counts is the router's for **the socket that carries the race**. The lobby link
  of a game is another socket, so it shows the wrong port.
- A `quinn` endpoint can listen and dial from one socket. A browser chooses no socket.
- A router may forget a quiet mapping after 30 s.
- A lobby is open to strangers, so it must not be a way to find somebody's address or to have
  somebody send packets to a third person.

## Decision

### 1. The port check stays first; what is listed has been reached

An offer is checked as before: the lobby dials the offered port on the address the offer came
from. A host whose port is open, forwarded or mapped is listed on that, and nothing below happens
to it or its guests.

When the port does not answer and the offer asked for it (`HostRoom`'s `punch`, set on the host's
last try), the lobby sends the host a ticket (`OpenPath`). The host dials the lobby **from its
listening socket** and says the ticket. The lobby then:

1. opens a new socket of its own and tells the host that socket's port;
2. has the host send to it, which opens the host's router for it;
3. dials the host's observed address from it, pinning the host's certificate.

That is what a guest will do, from an address the host has never sent to before. A router that
gives each destination a port of its own fails it, because the host's outside port towards the new
socket is another one. The room is made and listed only when it succeeds. Otherwise the host reads
the refusal it reads today.

The alternative was to compare the host's outside port as seen at two lobby ports. It needs a
second open port on every lobby and judges less: equal ports do not show that a packet comes in.

### 2. Each guest's way is tried when they join

A host that passes says nothing about a guest's router. So a guest who joins such a room is a
member at once but reads as not ready, and is told to try (`TryPath`). Their game dials the host
the way it will for the race, hangs up and says how it went (`PathTried`). START waits for
them. A guest who cannot reach the host is out of the room within 22 s, with the reason
(`Refusal::NoPath`), and the room goes on. The countdown never runs with somebody in it whose way
is unknown.

Trying before the room takes them in was rejected: it would give the host's address to somebody
who is not in the room. Trying at the hand-off was rejected: the countdown has run by then, and
the others would race one short.

### 3. One way to meet, used for the trial, the race, a redial and REJOIN

A guest opens a new socket, dials the lobby from it and says a ticket: the trial's, or the seat
token of a race that is up. The lobby orders the host to send to the address it sees, and answers
with the host's. The guest dials that address **from the same socket**, pinning the certificate.

- The host sends ten packets of four bytes over 5 s, the first at once. Nothing answers one.
- The guest's handshake retries by itself at about 0, 0.3, 0.9, 2.1 and 4.5 s (an assumed round
  trip of 100 ms). Nothing waits for a clock the two would have to share.
- A redial and a REJOIN from a new process do the same again. A guest whose router gave them a
  new address is seen at it, because every dial shows the lobby the socket it uses. It needs no
  lobby session, only the seat token.
- The host's link to the lobby stays open while its room exists. Both ends of a link send an empty
  packet every 5 s, so the mapping is never quiet for 30 s. A link that closes or whose address
  moves is dropped and opened again, and a guest who asks meanwhile is told to ask in a second.

The host's link is not its lobby session: losing one does not cost the other, and the hosting
socket still closes with the race host.

### 4. Address families

The host opens one link to the lobby for each family both have. Each is checked on its own, and a
guest is sent to the one of the family they asked over, or asks again over their other. IPv6 has no
translation, but a home router's firewall lets in only who was sent to, and the same exchange
opens it. A guest with no family in common with the host is refused at the join.

### 5. Both behind one router

Nothing special is done. The guest dials the router's own outside address, which works where the
router sends such a packet back in ("hairpin") and is refused at the join where it does not. The
two can race on the LAN screen, without a lobby.

Handing out the host's private address to a guest seen at the same public address was rejected. The
lobby cannot observe a private address, so it would pass on what a host claims, and have a
guest send to it. One public address is also not one household: behind a carrier's translation it
is strangers, who would learn how each other's home network is numbered.

### 6. Who can make whom send what

- Every address handed out or sent to is one at which a QUIC handshake with the lobby was completed
  on a link that said a ticket the lobby issued. The address is read before the handshake, not from
  the connection later, because QUIC follows a moved peer before checking the new address.
- An address goes only to people in the same room. The room list names none. Who leaves, is
  removed or fails the trial has a dead ticket, and a seat's way closes for good when its person
  leaves. A banned address is refused before it can say a ticket.
- A seat's way is closed when the moderation file puts its person out, mid-race too; a kick is
  refused once a race starts, so a seated racer is never kicked.
- A seat's way is closed by the person's own LEAVE, so a session that leaves and hangs up in
  one breath does not pass for a crashed game.
- The lobby is the one party a host must believe: one the player chose could have the host send
  punches to any single address. That is bounded by the host itself, at 16 dials at once of 10
  packets of 4 bytes.
- What the lobby sends in step 1 to 3 goes to the address that has just proved itself, and what a
  host sends goes to the guest who has just asked. So neither can be aimed at somebody else. One
  guest request has the host send 40 bytes of payload, to that guest.

| Bound | Value | Where |
| --- | --- | --- |
| Hosts being checked at once, both ways together | 4 | `MAX_PROBES` |
| The lobby's own dials for one host | 4 | `MAX_REHEARSALS` |
| Answers to one trial ticket | 3 | `MAX_TRIES` |
| Joins of such rooms from one address or IPv6 /64 | 4 at once, then 1/s | `JOIN_BURST` |
| Joins one such room answers | 16 at once, then 1/s | `ROOM_JOIN_BURST` |
| Asks of one seat | 6 at once, then 1/s | `SEAT_BURST` |
| Dials a host sends for at once | 16 | `TRAINS` |
| Connections a full lobby still hears for a ticket | 16, 4 of them from one address or /64 | `PATH_RESERVE`, `PATH_RESERVE_PER_ADDRESS` |

A host's links count towards the lobby's connection limits. The reserve exists so a racer can come
back to a lobby that filled up meanwhile.

## Consequences

- A host without a port rule can host wherever its router keeps one mapping per socket, and is
  refused as before where it does not. Both routers must be of that kind: a guest behind one that
  is not cannot join such a room, and can join one whose host has an open port.
- People in a room learn the host's address earlier than before: at the join, not at the start. The
  host's game learns the address of each guest who tries. Both already happened in a race.
- A guest in a browser cannot join such a room. They are told so as any other guest is.
- The lobby has to have its public address on its own machine. Behind a translation of its own (a
  container with published ports), the socket of step 1 is seen at another port, and every check
  fails: hosts are then listed only by an open port.
- The way through the lobby is needed for the length of the race, not only at its start: with the
  lobby gone, a guest who loses the host cannot come back.
- A direct port check within 5 minutes of a host having been reached this way is not trusted,
  because the router may still be letting anybody in. A host who opened the port meanwhile is
  reached through the router until then, which works as well.
- The relay of ADR-0092 stays the answer for the remaining pairs, and stays unbuilt.
