# ADR-0112: A cross-disc race takes its weapons from the craft's title

## Status

Accepted (2026-12-10, maintainer: "Always the craft's title"). Supersedes, in part, the
description in [ADR-0034](0034-a-race-may-open-two-titles-at-once.md) of what a two-title race
takes from the track's title: weapon tuning moves to the craft's. ADR-0034's decision (any
number of titles, no dispatch through any) stands.

## Context

A race can open two discs: RACE REMIX, and a mod campaign whose events name another disc's
circuit (the official `pure-campaign`, Pulse craft on Pure's circuits). ADR-0034 gave the
track's title the "track, collision, environment, pads and weapon tuning". The loader did that
and more: the pickup table, the opponents' odds, the weapon code laws, the particle effects and
the cue banks all came from the circuit's disc, while the effect names, weapon model names and
HUD came from the craft's. Playing the PURE campaign on Pulse gave Pure's armoury, and the
mixture left effects and models unread (a Pulse effect name looked up on a Pure disc).

## Decision

On every cross-disc race, what a craft fires and is heard doing comes from the **craft's**
title and its disc:

- the weapon table (race, Eliminator and Detonator), pickup roster and mod `[weapon-stats]`
  and `[ai-aim]` patches that match it;
- the opponents' weapon odds (`WeaponAIstats.xml`) and fire terms, and the title's weapon code
  laws (`oag_title::weapons::Weapons`, except the pad stamp, below);
- weapon models, blasts, cockpit hit noise, cannon quads, and the Detonator's objects, layouts
  and pad rules;
- the particle effects a trigger throws, under that title's own particle laws;
- the race cue banks (weapons, ship, HUD and speech: one loader, one set), the countdown voice
  and contact cues, and the destroyed craft's sequence and its cues;
- HUD weapon icons (already the craft's).

The **track's** title keeps geometry, collision, pads (where they stand, their refresh, stamp
and 2048 pad sets), the scenery and weather effects the circuit names, the circuit's sound
emitters and `<VrFx>` flag, the destroy camera and the mode's circuit rules. Two reads stay
beside the craft's on purpose: the Eliminator's score rule and target are the track title's,
resolved against the craft's `WeaponAIstats.xml`, and the AI kill floor is read with the
circuit disc's `<Global>` tunables on the track title's own flag.

A single-disc race is one title and one archive set on both sides, so nothing about it changes.
Network races are single-disc (`craft_source: None`), so [ADR-0109](0109-a-network-single-race-takes-the-hosts-weapons-pick.md)
is untouched.

## Alternatives considered

**Keep the weapons the circuit's.** Rejected by the maintainer: the player picks a game's craft
and expects that game's weapons.

**Move only the weapon cues and keep the rest of the banks the circuit's.** The banks are one
loader over one title's names; splitting it would load two sets and mix an announcer the HUD
does not belong to. The whole set follows the craft, as the HUD does.

## Consequences

- A craft's weapons fly over another title's road with their own laws (probe lengths, plasma
  fall), which were measured on that title's circuits only.
- A mode the craft's title does not have the data for is refused (Detonator needs the craft's
  layouts), where it was checked against the circuit's. RACE REMIX's MODE row therefore lists
  the booted title's modes less those the picked craft and circuit cannot launch (the `modes_of`
  query), so Detonator is offered only with a craft title that holds its data.
- A replay of a cross-disc race recorded before this change does not rebuild the same race.
- A mod's simulation module, its effects and its sounds are still matched against the circuit's
  title.
