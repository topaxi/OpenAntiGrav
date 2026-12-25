# Which weapon table an Omega race reads

2026-12-24. Every address is the 1.07 patch executable's ([patch-v107-addresses.md](patch-v107-addresses.md)); static,
nothing was watched live. No name is applied and there is no `names.tsv` row.

**In one paragraph.** Omega loads five weapon tables at start-up and each race manager picks one by number. HD's modes pick HD's
three, and the 2048 modes, which race the ten `environments2048` circuits, pick 2048's two. The 2048 race table slows a struck craft for about half as
long, a LeachBeam pays its owner fifteen times as much, and a pad at Flash gives a person half the Turbos.

## The five

Loaded in order from `0x0167ef29` into the array at `0x020ea680`; every reader takes entry `[0x020ea6a8]` of it. Confidence 95.

| Index | File | Picked by |
| --- | --- | --- |
| 0 | `WeaponStats_Race.xml` | `SPArcade` (`0x012b6ac1`), `SPTournament` (`0x012c8f51`), `SPTimeTrial` (`0x012c5d01`: Time Trial and Speed Lap), `SPZone` (`0x012cad19`), `SPNitro`, `SPFreePlay`, `Demo`, and `MPArcade`, `MPNitro`, `MPTimeTrial`, `MPTournament` |
| 1 | `WeaponStats_Elimination.xml` | `SPElimination` (`0x012befc1`), `MPElimination` (`0x0128d670`) |
| 2 | `WeaponStats_Detonator.xml` | `SPDetonator` (`0x012bb731`) |
| 3 | `WeaponStats_Race_2048.xml` | the 2048 modes' shared set-up `0x015d2a00` (`0x015d2b01`), called by `GameMode_ArcadeRace` (`0x015d7d25`), `GameMode_ArcadeTournament` (`0x015d98bd`), `GameMode_CheckPointRace` (`0x015dac86`) and first by the Eliminator |
| 4 | `WeaponStats_Elimination_2048.xml` | `GameMode_EliminatorRace` (`0x015dd81c`, over the 3) and `GameMode_ZombieRace` (`0x015e528a`) |

The index follows the mode, not the circuit; a mode id below `0x17` is HD's and any other 2048's
([free-lap-turbo.md](../vita-2048-eu-v104/free-lap-turbo.md), "Omega"). Confidence 92.

| Race on a 2048 circuit | The original | Ours |
| --- | --- | --- |
| Single Race, Tournament | 3 | `Race_2048` |
| Eliminator (and `GameMode_ZombieRace`, which we have not) | 4 | `Elimination_2048` |
| Time Trial, Speed Lap (`GameMode_SpeedLapRace`, set-up `0x015e22a0`), Zone (`0x015e8300`) | not set: the last race's stands | `Race_2048`, **chosen**: no weapon is held in any of the three |
| Detonator | no such mode | `Detonator`, the title's own |

## What differs

Every attribute of the two files, `Race` to `Race_2048`; anything not listed is equal.

| Attribute | HD | 2048 | Read by us |
| --- | ---: | ---: | --- |
| `slowdown_time`, Rocket, Repulser, Shuriken | `0.8` | `0.4` | yes |
| `slowdown_time`, Missile, Bomb | `1.0` | `0.5` | yes |
| `slowdown_time`, Quake, Plasma | `1.3` | `0.7` | yes |
| `slowdown_time`, Mine, Cannon round | `0.1` | `0.05` | yes |
| `repair`, LeachBeam | `2` | `30` | yes |
| pad odds for a person (`human`) at Flash: Autopilot, Bomb, Mine, Turbo | `7`, `7`, `9`, `16` | `3`, `10`, `10`, `8` | yes |
| pad odds for a person, LeachBeam, all five classes | `4` | `3` | yes |
| the `GiftCannon` block | absent | present | yes ([gift-cannon.md](../vita-2048-eu-v104/gift-cannon.md)) |
| `screen_shake_amount`, `screen_shake_time`, on Rocket, Missile, Quake, Plasma, Mine, Bomb and both Cannons | absent | `0.2` or `0.3`, for `0.3` or `0.6` s | yes |
| `recharge_time`, Cannon | `0.5` | absent | no, and neither does the original: only its handling parser names the word (`0x012f3f47`) |

`Elimination` to `Elimination_2048`: a Rocket's `damage` `30` to `20`, the `GiftCannon` block and the same screen shake; nothing else. **No damage differs in the race tables.**

## The screen shake

**It is the shake every weapon hit already gives, with another size and length (confidence 93, static).** When a weapon hits the craft a person
flies, `Ship_TakeDamage` calls `0x0131f9b0` (from `0x0130adbe` on HD's ship and `0x017b78a8` on 2048's), which arms the camera shake
`0x013af4f0(magnitude, seconds, camera, seat, 1)` at `0x0131fae4`:

- on an HD mode, `0.6` for `0.6` s (`0x0185fee0`) whatever the weapon: Pulse's literal, and ours;
- on a 2048 mode (`0x0131fac3`), the struck kind's `screen_shake_amount` and `screen_shake_time` out of the race's own table, through the
  jump table `0x0186f40c`: Rocket `+0x38`, Missile `+0x74`, Plasma `+0x144`, Cannon `+0xc8`, Mine `+0x1ac`, Quake `+0xa0`, Bomb `+0x17c`, the time four bytes on.

A LeachBeam (kind `7`) arms none on either. The amount has the units of the `0.6`: the envelope starts at a quarter of it and is an eighth at three
tenths of the time. The arm multiplies it by a figure of the craft's own (`handling+0x4bc`, unnamed here) on every mode. So a hit on a 2048 circuit shakes
the view half as hard as on an HD one, or a third as hard and for half as long from a Cannon round.

Wired for Omega alone (`oag_title::weapons::Weapons::hit_shakes_from_table`): `WeaponStats::hit_shake` reads the pair and `oag_raceplay`'s hit sparks arm the shake with it. A weapon the table leaves out, and every weapon under a table
that authors none, keeps `0.6` for `0.6` s. A hit that reaches an online player only through a correction does not say what struck, so it keeps that too (**chosen, not measured**).

## Ours

`oag_title::Title::weapon_tables` answers by circuit: the family's `CircuitLineage::weapon_tables` (Omega's `Environments2048`), else the title's
own. A named table that is missing or does not parse leaves the race with no weapon table and a line in the load report; no other table
stands in for it. Tests: `each_circuit_family_reads_its_own_weapon_tables` and `omega_weapon_tables_ground_truth`.

## Open

- **The shake's per-craft factor.** The arm multiplies the size by a float at `+0x4bc` of the block the craft's `+0x6a18` leads to through `+0xc8` (`0x013af61a`). Which attribute
  fills it, and whether a craft authors anything but `1`, was not read; ours applies none.
- **A LeachBeam's hit on an HD circuit.** The program steps over kind `7` before it looks at the mode (`0x0131fab0`), so it arms no shake there either; ours still arms `0.6`
  for `0.6` s, as on every title whose table authors no shake.
- **The Gift Cannon's own pair** has no reader in that function.
- **2048's own title**: it authors the same fields, so the law probably applies there; not checkable without its program ("Cross-check").

`WeaponAIStats2048.xml`, the 2048 modes' fire odds, is **left unread on purpose**: it is HD's file and an `EliminatorAIStats` row, and the decision skips that row's
scales in every 2048 mode ([weapon-ai-fire.md](weapon-ai-fire.md), "The game-mode object"). Ours fires the same odds from the unsuffixed file.

## Cross-check

- **2048 (Vita): its own title already reads the `_2048` pair**, chosen by the suffix. Omega's `GameMode_*` classes are 2048's, and here they pick that
  pair, which raises it from a guess to an inference (85); the Vita's own index was not read.
- **HD: checked, differs.** It has one family of circuits and reads the unsuffixed three. Pulse and Pure ship no such pair.
- **The screen shake on 2048: probably applies, not checkable here, not wired.** Its two `_2048` tables author the same pairs and its parser stores them (the Quake's at `+0xa0` and
  `+0xa4`, [quake-wave.md](../vita-2048-eu-v104/quake-wave.md)). The reader that arms the camera was not looked up in the Vita's program, which was not at hand, so 2048's own
  title keeps `0.6` for `0.6` s (`Weapons::hit_shakes_from_table`). HD, Pulse and Pure author no pair and keep the literal.
