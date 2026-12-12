# ADR-0113: A cross-disc race flies its craft by the craft's title

## Status

Accepted (2026-12-12). Extends [ADR-0112](0112-a-cross-disc-race-takes-its-weapons-from-the-crafts-title.md)
from weapons to flight, and supersedes, in part, the description in
[ADR-0034](0034-a-race-may-open-two-titles-at-once.md) of what a two-title race takes from the
track's title. ADR-0034's decision (any number of titles, no dispatch through any) stands.

## Context

A cross-disc race (RACE REMIX, or a mod campaign naming another disc's circuit) took the
craft's handling file from the craft's disc, and the engine around it from the circuit's: the
craft-body laws (`oag_title::craft_laws::CraftLaws`), the hover rig, the launch hover, the
`<Global>` handling values and the chase camera. Pulse craft on a Pure circuit flew Pulse's
handling under Pure's engine, which does not double its output and drags half as hard, and had
no start boost, since Pure's disc authors no `<StartBoost>`.

## Decision

On every cross-disc race, how a craft flies and is followed comes from the **craft's** title
and its disc:

- the craft-body laws, including the engine, drag, inertia, steering, wall and code-compiled
  launch laws;
- the hover rig (racing and Zone), the launch hover, the Autopilot's engine law and the
  opponents' Autopilot use;
- from `<Global>`: speed pad strength, `<GravityMul>`, `<Special>`, `<StartBoost>`, the
  `<Zone>` speed ramp, the global half of Pilot Assist and `<Collision shipWallCofR>`;
- the chase camera and the drawn hull's mode scale;
- the hull shine's light colour, the blast screen flash and the "now playing" display.

The **track's** title keeps what ADR-0112 lists, and of the above: from its `<Global>` the
weapon-pad refresh and the AI kill floor; and the collision cage's header flag, the reset
triggers, the Zone stages and the pads.

A single-disc race is one title on both sides, so nothing about it changes. Network races are
single-disc.

## Alternatives considered

**Keep the engine the circuit's.** A craft would fly differently on every game's circuits,
with a handling file tuned for another engine.

## Consequences

- Cross-disc lap times and records change. A campaign's medal targets on another disc's
  circuits were set against the mixed flight.
- A replay of a cross-disc race recorded before this change does not rebuild the same race.
- A craft flies over another title's road with its own title's hover probes and wall laws,
  which were measured on that title's circuits only.
