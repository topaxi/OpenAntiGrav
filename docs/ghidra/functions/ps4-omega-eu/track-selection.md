# Omega's Track Select: Sol is raced in A and A+ alone

`/omega/eboot-ps4-omega-eu-v107.bin` (v1.07), read 2026-12-24. Static, and seen on the running game: with `B CLASS` or slower chosen, Track Select shows Sol
with a line of text under the hexagons that names the two classes, and does not take the confirm.

## The rule (confidence 92)

It is written in the program, not in a file. Every place compares the circuit's `PI_Track` name with the literal `sol` (`0x0189f211`) after two tests on the
2048-lineage mode the race box holds (`0x01e9f248`, null in HD's modes): its speed class at `+0x220` is at most `2`, and its kind at `+0x21c` is not `0`, Zone
([weapon-tables.md](weapon-tables.md)). So Sol is refused in D, C and B, in every mode of 2048's but Zone.

| Where | Address | What it does |
| --- | --- | --- |
| Track Select, the update | `0x015b51cc` | shows the text widget `SolHint` and hides the `>>>` glyph under the ring, or the other way round |
| Track Select, the confirm | `0x015b4112` | steps past the confirm: nothing is chosen, and no sound was found on that path |
| The Tournament's screen, the update and the confirm | `0x015b1279`, `0x015b0523` | the same two |
| The Tournament's screen, its random draw | `0x015af380` | builds the pool of circuits without it |
| The Tournament's screen, filling its race slots | `0x015b1bd0`, `0x015b1fac` | leaves it out of the title's list, and out of a stored tournament |

`sol` is the only name compared so: the two other names beside it in the program's data (`mall`, `altima`) are read by the race's own set-up (`0x015e194f`, `0x015e7f0e`),
where they pick a height. The track list (`data/plugins/tracks/definition.xml`) authors no class for any circuit. `SolHint` is a widget of `track_selection_definition.xml`
and its text the string table's `FE_TRACK_HINT_1`.

**A campaign event is not held to it.** `SP.xml` races Sol below A in `Sol Speed Lap - Flash` (class 1), `Sol Speed Lap - Rapier` (class 2), `E3_Demo2_HARD`,
`MP_Sol_Race_flash` and `MP_Sol_Eliminator_flash` (class 1); an event names its circuit itself and opens neither screen.

## Ours

`oag_title::race::ClassRule` on Omega's `RaceDefaults::class_rules`, asked by circuit folder, mode and class (`RaceDefaults::class_refusal`). Track Select shows the
rule's widget, with the text the player's own files hold for it, and takes no confirm, whether the player steps onto the circuit or a stored pick opens on it. A network Tournament's circuits and the attract demo's leave it out, and a lobby
refuses a room that asks for it. `--track` on the command line races it: that is ours.

**Chosen, not measured:** a Detonator race on Sol is open in every class; Omega has no Detonator on 2048's circuits.

## Cross-check

- **HD: checked, differs.** Its `Sol 2` is `07_Track`, which the compare does not match, and Omega's rule is asked under 2048's modes alone.
- **2048 (Vita): checked, no such rule found (confidence 70).** v1.04 (`/2048/eboot-vita-2048-eu-v104.elf`, static, 2026-12-26) holds neither `SolHint` nor `FE_TRACK_HINT_1`.
  Its three `sol` strings are entries of tables that pair a circuit's name with its picture (`0x81428d0c`, read once, at `0x81060c9c`, beside every other circuit's) or its number
  (`0x814b11d0`, `0x814ddf90`); none is compared alone. A compare by circuit number was not looked for. The original has no race box
  ([2048-campaign.md](../../../formats/2048-campaign.md)): an event names its circuit, class and craft, so there is no free pick to refuse. **Ours has a race box for 2048 and takes Omega's rule there** (chosen, 2026-12-26, for
  the reason below): Sol runs in PHANTOM, in the same modes; the TRACK row says so and START does nothing (`oag_2048::race::CLASS_RULES`). The campaign's events are untouched.

## Why Sol (a guess, not read)

Sol has gaps in its road that a craft has to jump. In this engine the weaker 2048 craft in D fall short at line samples 3556 to 3622 and at about 4325 and are put back, up to seven times in
12,000 ticks. A free pick of class and craft would let a player onto the circuit with a craft that barely makes the jumps; the campaign's events pick both. Nothing in the program states a reason.

## What a screen calls a class

2048's circuits are raced in D, C, B, A and A+ classes; HD's in Venom to Phantom. A screen names the rung for the circuit it is shown for.

| Rung | String id (`entries.xml`, English) |
| --- | --- |
| Venom | `Speed_Class_D_0` "D CLASS" |
| Flash | `Speed_Class_C_0` "C CLASS" |
| Rapier | `Speed_Class_B_0` "B CLASS" |
| Phantom | `Speed_Class_A_0` "A CLASS" |
| Superphantom | `Speed_Class_A_Plus_0` "A+ CLASS" |

Evidence, static, 2026-12-26 (confidence 85 for the rung order):

- Both 2048's English table (the base package and the patch) and Omega's (`data00`, `data09`) ship `Speed_Class_{D,C,B,A,A_Plus,E,F}_0`, `_1` and `_2` ("D CLASS", "D", "CLASS D").
- Omega `0x013da0b0` switches on the race box's class word (`0x02012800`): 0 takes `D_0`, 1 `C_0`, 2 `B_0`, 3 `A_0`, 4 A+. `0x01471920`, the network room's class area, cycles `D_0` to `A_0` the same way.
- Two places name the lowest rung otherwise, and neither is followed: the campaign card (Omega `0x015c6d40`, 2048 `0x812b26cc`) writes "C CLASS" for rungs 0 and 1, and Omega's class filter at `0x0144de60` has no 2048 name for Venom. Campaign cards keep their own words here, as they are the original's.
- Omega's Race Box was seen to offer C and above at the slow end; whether it offers D was not read. The rungs our RACE page offers are unchanged.

**Ours.** `oag_title::race::ClassNames` on 2048's and Omega's `RaceDefaults::class_names`, by circuit folder (`Data\art\published\environments\`, `Data\environments2048\`). `crate::class_names` in `oag-game` is the one place a label is chosen: the RACE page, a mod's two-title race page, the online room line, the records table, the replays list the campaign editor's event panel and the Cell Selection panel of an event. Only the words shown change; the stored value, record keys, replays, messages and `--class` keep VENOM to PHANTOM. HD's circuits, including those 2048 and Omega re-ship, keep HD's names. The Sol hint reads "SPEED CLASS A". The results screens, the loading screen and the HUD show no class.

**Cross-check with 2048: ported.** 2048 ships the same string ids and the same rule is on its `RaceDefaults`. **HD: checked, differs:** HD has no D to A+ names for its circuits.
