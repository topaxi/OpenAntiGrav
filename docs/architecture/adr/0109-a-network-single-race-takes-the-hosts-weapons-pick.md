# ADR-0109: A network Single Race takes the host's WEAPONS pick

## Status

Accepted (2026-12-03, maintainer). Supersedes the first item of
[ADR-0071](0071-weapons-are-predicted-simulation-with-a-discrete-state-correction-trigger.md)'s
Consequences; the rest of ADR-0071 stands.

## Context

ADR-0071 says a network race's weapons are the room's setting, and that LAN hosts keep the
originals' race, weapons on. LAN then raced a Single Race only. It now offers every network
mode, and the originals have no weapons in Time Trial, Speed Lap or Zone
([race setup](../../formats/race-setup.md)): their race box greys the row and forces the value.
The maintainer decided on 2026-12-03 that a network Single Race, LAN and online alike, takes
the `WEAPONS` pick as the race box does, on by default.

## Decision

1. In a Single Race the host's `WEAPONS` pick travels (`RaceParams::weapons`,
   `RoomSettings::weapons`), on unless turned off. LAN reads the RACE page's row; an online
   room's row on the room screen and on ROOM SETTINGS is the same setting.
2. Every other mode keeps its own rule (`oag_race::Mode::weapons_enabled`): off in Time Trial,
   Speed Lap and Zone, on in an Eliminator. The lobby and `oag-server` hold this, so a client
   cannot ask for another.
3. `oag_net::race::room_weapons` is that rule, once.

## Consequences

- An online room of Time Trial, Speed Lap or Zone can no longer be given weapons, which it
  could before.
- The room screen shows no WEAPONS row outside a Single Race.
- `oag-server --no-weapons` means something only in a Single Race.
