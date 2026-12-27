# What a weapon does to a craft on Omega (2026-12-22)

Damage, push, slowdown and destruction, read in the 1.07 patch executable (Ghidra headless, image base `0x01000000`; 1.07
addresses unless marked "base") and watched on the running original: every craft's energy, weapon slot, timers and velocity polled
through whole races.

## Names

| 1.07 | Base | Name | Confidence | Evidence |
| --- | --- | --- | ---: | --- |
| `0x01309ad0` | `0x012fa3f0` | `Ship_TakeDamage` | 92 | the ships' `vtable+0x60`; the shield states, the weapons-off half, the kill floor, state 4 at zero; `0x017b6dc0` is the 2048 ship's own |
| `0x0132b3c0` | not located | `Ship_DrainPendingDamage` | 92 | slot `+0x104` into `vtable+0x60` with source `2`, then cleared; the Shield flag flashes the shell instead |
| `0x01322370` | `0x012f2080` | `Ship_UpdateWeaponSlot` | 92 | calls the drain, pays the absorb out of `+0x108`, spends the push at `+0x120`; both ship classes call it |
| `0x013505c0` | not located | `Bomb_HitCraft` | 85 | kind `6`; the only damage a Bomb does |
| `0x01380870` | not located | `MissileManager_Update` | 80 | kind `1` |
| `0x01379d70` | not located | `MineManager_Update` | 80 | kind `4` |

## The slot

A hit is posted into the struck craft's weapon slot (`ship+0x5ea0`) and drained once in its next update:

| Slot | What | Slot | What |
| --- | --- | --- | --- |
| `+0x104` | pending damage | `+0x130` | pending slowdown, s |
| `+0x108` | pending energy (absorb, LeachBeam) | `+0x134` | LeachBeam thrust factor |
| `+0x120` | pending push | `+0x138`, `+0x13c` | weapon kind, attacker |

Kinds: `0` Rocket, `1` Missile, `2` Plasma, `3` Cannon, `4` Mine, `6` Bomb, `7` LeachBeam.

## Damage

`Ship_TakeDamage(amount, craft, source, kind)`, source `0` wall, `1` craft, `2` weapon:

- nothing in the ship states 2, 4, 5 and 6, with the flag `0x1000`, or while `ship+0x7714` runs;
- `amount *= 0.5` in a race without weapons;
- energy `-= amount`, clamped to the pool of the race's difficulty. **No class, no difficulty and no player-or-rival factor** is
  applied; the firer's own `weapon_damage_multiplier` was, when the hit was posted;
- **a rival left under the kill floor is destroyed outright**, and the floor drops by its step
  ([ai-kill-floor.md](../ps3-hdfury-eu/ai-kill-floor.md));
- at zero or below, ship state 4.

A wall or craft contact costs `0.035` of its impulse per ring record with friction (the ring walk of `0x01304ab0`), as on Pulse. Confidence 92.

The race table was read out of memory (table `0`, Single Race): the slowdown cap `1.3` s and

| | Rocket | Missile | Plasma | Cannon round | Mine | Bomb | LeachBeam a trip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Damage | `10` | `15` | `60` | `1` | `5` | `15` | `1.5` (twice the first) |
| Slowdown, s | `0.8` | `1.0` | `1.3` | `0.1` | `0.1` | `1.0` | thrust `x 0.4` |

which is what this engine loads from the disc. Live, `-15.0` a Missile, `-10.0` a Rocket, `-60.0` a Plasma, `-1.0` a round, `-5.0` a
Mine, `-15.0` a Bomb.

## Who a blast hurts

**The craft it struck, alone.** Every hit function adds damage and slowdown to one slot. The Rocket, the Missile and the Plasma then
walk the field and post a push to every craft but the firer whose nose is inside `blastradius`; the Bomb does so to every craft, its layer
included; the Mine pushes only the craft that tripped it. A Missile that runs out of life or walls, and a Bomb that is not touched, hurt
nobody. Confidence 90 (five functions, one pattern).

This engine did that for the Rocket, the Plasma and the Mine and gave a Missile's or a Bomb's full damage and slowdown to **every craft
within 30 units**, the firer too, on every title.

## The push

    each blast    slot+0x120 += (nose - point)/d * (1 - d/blastradius) * blastforce
    the drain     if slot+0x120 != 0 and no Shield runs and weapon_blast_force_multiplier > 0:
                      p = left row * |slot+0x120| * (which side it points to)
                      v += p * multiplier / mass ;  stun += 0.5 s
                  slot+0x120 = 0

HD's and Pulse's law ([rocket-craft-blast.md](../ps3-hdfury-eu/rocket-craft-blast.md#the-push-2026-11-26-projectile-leftovers)): **a hit throws
the craft sideways by the full length of the push, whatever side it came from.** Live, a Missile on a Piranha at 96 units/s: the posted push
`(-18.2, 0.2, -4.4)`, `18.7` long; the next frame the craft's sideways speed goes from `-2.5` to `-21.2`, its forward speed is unchanged and the
stun reads `0.500`. Confidence **95**. This engine pushed an Omega craft straight away from the blast, with no stun.

## Slowdown and stun follow each other

The slowdown drain (in the ship update, `0x01306165`) adds `slot+0x130 * weapon_slow_down_multiplier` to `craft+0x660` and clamps it at the
cap. In `Craft_Update`, both timers cut the thrust unless a Turbo runs, and

    if slowdown > 0:   no grip                      0x01343677
    elif stun > 0:     no grip ; stun -= dt
    else:              grip

so **the stun waits for the slowdown**, and the step that ends the one is the first of the other. Live, after that Missile: the slowdown runs from `1.000` to `-0.011` over 1.0 s with the stun at `0.500`
throughout, then the stun runs down, and the throttle and the grip come back `1.52` s after the hit. Confidence **95**. This engine counted
both down together: `1.0` s. Pulse's listing has the same nesting
([engine.md](../psp-pulse-usa/engine.md#the-slowdown-mechanic-recovered-end-to-end-craft0x2e0-is-the-weapon-slowdown-timer)), and this engine does
not follow it there; not changed here.

## Destroyed

State 4 for `0.30` to `0.32` s, state 5, then state 6 when the wreck is slower than `sqrt(0.5)` units/s after six seconds (`0.703` and `0.596` read
at the two that settled) or 20.0 s after the hit (19.69 s in state 5; ours counts 20 from state 5). The energy stays at `-1`. **A destroyed rival is
out**: none came back in a Single Race.

## Absorb

`0x01317830` and `0x017bc510` pay the weapon's own `absorb`, the Cannon's by the rounds left, into the pool, clamped. Rivals do it: gains of `20`, `25`
and `30`, the table's own figures, were seen live. Confidence 88.

## A race, side by side

Talon's Junction forward, Venom, Single Race, weapons on, the player parked, the energy of all eight read throughout. Four races:
one on Easy, one with the level word set to Medium and two to Hard before the race loaded.

**The original destroys rivals with weapons.** On Hard, 41 s into the log, a rival's Plasma took AG Systems from `63.3` to `3.3` and so to nothing, no hand of ours in it, and the
floor went from 30 to 20. The other three races killed nobody: it is one hit in a few races, not every race. Three hits written into rivals' slots in that race checked the floor:

| Rival | Before | Hit | After, share of the pool | Floor | Result |
| --- | ---: | ---: | ---: | ---: | --- |
| Assegai | `92.3` of 95 | `60` | 34 % | 40 | destroyed, floor 30 |
| Piranha | `88.9` of 105 | `60` | 28 % | 20 | lives at `28.9` |
| Mirage | `81.8` of 100 | `75` | 7 % | 20 | destroyed, floor 10 |

So one Plasma ends any Hard or Medium rival that has lost a few points, until the first kill lowers the floor. The kills this engine's field
tests see on Vineta K and Talon's Junction are that hit. Over seeds 1 to 8 on this circuit at Hard, four of this engine's races lose one rival each.

## What each law on Omega rests on

| Law | Now | Before |
| --- | --- | --- |
| Damage, floor, weapons-off half, pools by difficulty | own, live | inherited from HD, same |
| Contact damage | own, read | inherited from Pulse, same |
| Push, stun | own, live | **chosen, wrong** |
| Slowdown and its cap | own, live | inherited from Pulse, same |
| Stun after slowdown | own, live | **inherited, wrong** |
| Missile and Bomb splash | own, read | **inherited, wrong** |
| Rocket, Plasma, Mine: struck craft alone | own, read | inherited from Pulse, same |
| LeachBeam: per trip, first trip doubled, thrust factor | own, read (the trip itself 75) | inherited from HD, same |
| Absorb | own, live | inherited from Pulse, same |
| Destroyed sequence | own, live | inherited from HD, same but for the 0.3 s |
| Fire decision | own, read ([weapon-ai-fire.md](weapon-ai-fire.md)) | - |
| Cannon flight, Autopilot, Turbo, lay points of Mine and Bomb, Quake's mine trip | **inherited, unverified** | - |

## The other titles

**2048 vs Omega: not checkable here**: the Vita executable is not on this machine. Its push is still the chosen immediate one; its hit function posts
the same vector (`0x8120680e`), so the same drain is the expectation. **HD: checked for the Bomb, applies, not wired**: its hit credits
one struck craft ([detonator-bomb.md](../ps3-hdfury-eu/detonator-bomb.md)), and this engine splashes both weapons on HD, Pure and Pulse still. HD's
Missile and its stun were not looked at.
