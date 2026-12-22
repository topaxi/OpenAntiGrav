# How far a race cue is heard, and what becomes of it

`/pure/BOOT-psp-pure-usa.BIN` (this import is unrelocated: a `jal` prints `0x0002dddc` for
`0x08831ddc`; add `0x08804000`).

## The same law as Pulse, on a different record

The update is Pulse's
([Pulse's page](../psp-pulse-usa/emitter-range.md), "A playing sound follows its emitter and
ends out of range"), read again here (confidence 85):

| | Pure |
| --- | --- |
| Manager frame | `0x08830424` |
| Emitter update, latching at distance >= radius | `0x088321f8` |
| Request service, the same branches as Pulse's | `0x08832014` |
| Level: `min(1.25 * (radius - d) / radius, 1)` times the request volume, then the curve | `0x0883250c` |
| Gamma 1.7, set in the manager's constructor | `0x08830170`, curve built at `0x08830920` |
| `Sound_Play`, refusing a latched emitter | `0x08831ddc` |
| `SoundEmitter_Init`: radius 200 at `+0x28` | `0x08831d1c` |

## The radius of each call site

The craft's own emitter is `craft+0xd4` (`Craft_Construct`, `0x089261ac`), left at 200.

| Cue | Posted on | Radius | Site | Confidence |
| --- | --- | --- | --- | --- |
| `ROCKET`, `QUAKELAUNCH` | craft | 200 | `0x0892935c` (`0x08929dc0`, `0x08929d74`) | 75 |
| `MISSILE` | craft | 200 | `0x0885c884` | 80 |
| `MINELAUNCH` | craft | 200 | `0x0885bd0c` | 80 |
| `BOMBLAUNCH` | craft | 200 | `Bomb_Init` (`0x088580d8`) | 80 |
| `PLASMA` | craft | 200 | `0x0885df98` | 80 |
| `~SHIELD` | craft | 200 | `0x0892425c` | 80 |
| `EXPLSMALL`, `EXPLBIG` | craft, the player's too | 200 | `0x08923db4`, `0x089258b8` | 75 |
| `ABSORB` | craft | 200 | `0x08925e20` | 80 |
| `QUAKEHIT` | craft | 200 | `0x08926ae4` | 75 |
| `SPEEDUPPAD`, `TURBO` | a rival's craft; the player's goes to the manager | 200 | `0x0886b548`, `0x0886b600`, `0x0886b770` | 85 |
| `.COLLISIONS` | craft, the player's too | 200 | `ShipCollisionFx_Trigger` (`0x0888e340`) | 85 |
| `~ROCKETTVL`, `ROCKEXPLWALL`, `ROCKEXPLSHIP` | the rocket's own | 600 | `Rocket_Init` (`0x0885ee0c`), `0x088564f0` | 80 |
| `~MISSILETVL`, `MISSILEEXPWALL`, `MISSILEEXPSHIP` | the missile's own | 600 | `0x0885c884`, `0x088535f4` | 80 |
| `~PLASMATVL`, `PLASMAHITSHIP`, `PLASMAHITWALL` | the bolt's own | 600 | `0x0885e1f4`, `0x08854e00`, `0x088552a0` | 80 |
| `~MINERADAR`, `MINEEXPL` | the mine's own | 300 | `0x0885bd0c`, `0x08851f98` | 80 |
| `~BOMBRADAR` | the bomb's own | 150 | `Bomb_Init` | 75 |
| `BOMBEXPL` | the bomb's own | 600 | `BombPool_Detonate` (`0x0884f214`) | 80 |
| `~QUAKETRAVEL` | the wave's own | 600 | `Quake_Update` (`0x08879d54`) | 80 |
| `~ENGINE` | the flare's own | 200 | `ExhaustFlare_Init` (`0x0886b924`) | 85 |

The Disruptor's own emitter takes 600 (`Disruptor_Init`, `0x08859010`). The engine's is 200
where Pulse's is 50.

**Unsettled: `WEAPONPICKUP`.** No site was found.

## In the port

`crates/pure/src/emitter_ranges.rs`, read as Pulse's is. The port has no Disruptor cue and plays
`ROCKET` and `QUAKELAUNCH` for every craft; whether `0x0892935c` posts them for a rival is unread.
`EXPLBIG` and `EXPLSMALL` are loaded out of the ship bank by name (`DestroyedSound::BlowupAndBlasts`).
