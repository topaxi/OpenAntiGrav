# Gameplay

> **Started.** Milestone M5. Four modes run, a `Weapon Pad` hands out a pickup,
> and a single race fields seven opponents that drive. What they still lack is
> the skill work, laps of their own, weapons and liveries - see [ai](ai.md).

## Pages

- [race modes](race-modes.md) - time trial, speed lap, Zone and single race:
  what each one does, what is recovered and what is approximated.
- [Detonator on Pulse](detonator-pulse.md) - this project's own Detonator on Pulse's Zone
  circuits, Pulse's mines and red weapon pads; every value chosen, not measured
- [pickups](pickups.md) - what a `Weapon Pad` hands out and what a craft does
  with it. Read its first table before anything else: the machinery around the
  grant is recovered in detail and **the grant itself is ours**.
- [projectile floor-following](projectile-floor.md) - how a rocket rides the
  track, and why wall-versus-floor is the **surface class of the hit**, never
  its angle. Read it before touching `Projectiles::advance`: the angle test it
  replaced let a rocket leave the circuit through the barrier on both titles.
- [2048's grid field](2048-grid-field.md) - which craft the opponents fly on 2048 and
  Omega: a grid never mixes the 2048-era and HD-derived rosters.
- [facing back](wrong-way.md) - the wrong-way warning and kill, and which road a craft
  is asked about where a circuit crosses itself
- [lap counting](lap-counting.md) - how a lap is decided, and why that is **our
  convention** rather than a recovery.
- [opponent AI](ai.md) - what drives the other seven craft in Pulse and Pure,
  recovered from their shipped tuning data, and **why this project keeps the
  steering and throws away the speed schedule**. Read it before touching
  rubberbanding: the original spreads the player coupling across *two* blocks
  and only one of them is called `RubberBanding`.

- [player skins](player-skins.md) - a PNG in a folder as one more look of a Pulse team's ship: the
  folder, the picture's layout and the limits
- [weapon lineage](weapon-lineage.md) - whose law, numbers, AI use, look and sound each
  weapon has on each title (measured, inherited, chosen, absent or not investigated), and
  the per-title fields the engine adjusts it with. Update it with any weapon change.
- [cross-play](cross-play.md) - 2048 with the HD and Fury packs against HD/Fury: what
  differs between the two copies, and what the originals' cross-play offers.
- [before the race: the flyby](race-intro.md) - the circuit's own camera animation that plays
  under the track-description panel before the countdown, what ends it, and what the original
  does meanwhile. **The camera is `start_grid.vex`'s `grid_camera1`**, not a `Camera` node.
- [leaving the track](leaving-the-track.md) - where craft leave the circuit in this
  engine, and the discriminating measurements against the original (ride height,
  airtime, walls, edges). Read it before tuning anything because "it is easier to
  fall off".

## Scope

- [x] Laps and finishing conditions, for the single-ship modes
- [x] Game modes: time trial, Zone, speed lap
- [~] Race rules: grid order is recovered, eight craft are **driven**, the field
      is **placed** - every craft counts its own laps through `oag_race::Standing`
      - and the player's place is **on the HUD**. What is missing is a lap *time*
      per craft and a position for anyone but the player
- [~] Game modes: **single race** fields a driven grid; tournament and
      Eliminator do not exist
- [~] Weapons: a pad hands out a pickup and Turbo has an effect; the other
      twelve do not
- [ ] Speed classes and how they scale handling and top speed
- [ ] Teams and their stat differences
- [ ] Progression and unlocks
- [ ] Shield energy, absorb, and the risk/reward loop around holding a weapon

The energy pool is live: wall contact and craft-to-craft bumps spend it
(`oag_physics::damage::apply_contact` and `apply_pair`, the same `0.035 * |p|` law,
[contact-response.md](../ghidra/functions/psp-pulse-usa/contact-response.md#measured-2026-11-11-an-unshielded-craft-to-craft-bump-charges-the-energy-pool)), Zone's perfect-zone recharge
and absorbing a pickup pay it back, and the HUD's `ShieldBar` follows. What is
missing from that loop is the *risk* half - no weapon damages anybody yet, so
holding a pickup rather than absorbing it costs nothing. See
[pickups](pickups.md).

## Prerequisites

Requires [binary understanding](../reverse-engineering/methodology.md) (M2) and
the [verification harness](../reverse-engineering/verification-protocol.md) (M3).
Rules are cheap to guess at and expensive to guess wrong, so they get read from
the binary rather than inferred from play.
