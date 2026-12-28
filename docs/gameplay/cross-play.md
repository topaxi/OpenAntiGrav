# Cross-play: 2048 with the HD and Fury packs against HD/Fury

Measured 2026-12-22. The requirement is that a 2048 player with the HD and Fury
packs can race HD/Fury players over the network. This page records whether the
two copies can simulate the same race, and what the originals' front ends say.

**Answer: no, not from each player's own copy, even under one rule set.** The
two copies differ bit for bit in collision, spline, pads and muzzles on every
shared circuit or craft, so under agreed rules the two copies start equal and
part at tick 1. **So the server sends its state and the clients adopt it**
([ADR-0130](../architecture/adr/0130-a-mixed-room-sends-the-servers-state.md)),
and the two race each other on a LAN and through a lobby: see "Racing by HD's rules" and
"Online rooms" below.

## What was compared, and how

Sources: the HD/Fury EU disc (unpatched; its update chain adds no model, table
or physics file, [hd-updates](../formats/hd-updates.md)) and 2048 `PCSF00007`
(base, patch 1.04, both DLC packs). Both were read through this engine's own
loader (`load_sim`), with the same mode, team, class, people and seed, and the
resulting `SimSetup` compared value by value. A difference below is one in what
**our readers** hand the simulation. It is not a byte comparison of the files and
not a reading of either original's loaded memory.

Coverage: all 8 HD and 4 Fury circuits in both directions and Zone 1 to 4 (28
layouts, present on both), and 12 teams, three skins and four classes (72 craft
loads a side).

## Inputs that differ (confidence 90 that our readers see them)

| Input | Difference |
| --- | --- |
| Collision | 2048 ships each circuit's collision as `track_col.col`, HD as `.vex` nodes. No layout is bit-identical; most vertices differ by rounding, up to about 0.01 units. |
| Collision, larger | Surface-distance gaps above 1 unit on Chenghou Project (forward, maximum 105), Metropia (both, 93), Moa Therma (forward, 4.6), Modesto Heights (both, 340), Sebenco Climb (both, 174), Talon's Junction (forward 12, reverse 1406) and Tech De Ra (both, 898). The cause (authored change, or a gap in one of our two readers) is not established. |
| Collision, surface tag | Chenghou Project reverse: 540 triangles sit in the same place with a different surface type (MagFloor among them). |
| Racing line and spline | 2048 is AiTrack version 263, HD 262. Positions differ by rounding (maximum 6e-5, half widths 1.3e-4), except on Moa Therma: forward one stretch differs by up to 0.69 units, and reversed one path has a control point more on one of the two discs. On the original's grid walk that stands the reversed field 0.17 to 0.21 units apart; every other shared circuit's within 0.0001 (`crossplay_rules_ground_truth`). 2048 lacks HD's per-point band and speed floor bytes. |
| Pads | Counts and pad sets are equal on all 28. Order differs on most, box floats are rarely bit-identical, and some origins move: Sebenco Climb up to 80 units, Moa Therma about 35, Anulpha Pass 13, Chenghou 11. |
| Muzzles | Differ on all 72 craft loads, up to 2.5 units. |
| Handling | Identical, parsed, in all 72 loads. The `_c1` `handlingstats.xml` of Assegai, EG-X, Feisar and Icaras differ only by an `<Assist>` block that 2048 adds. |
| Armament, chase camera, class, zone and cannon flash values | Identical in all 72. |
| Class gravity, start boost, wall restitution, weapon pad refresh, AI kill floor, finished thrust, start position | Identical. |

`original_tables` also differs: 2048 authors a split-screen throttle multiplier
of 0.94 and four law switches. These are a title's rules, not circuit data.

### State hash (confidence 90)

Both measurements are scratch runs on Vineta K and Anulpha Pass, not committed
tests.

A natively loaded HD race and a natively loaded 2048 race, each under its own
title's rules, have different tick-0 state hashes (`vineta_k`:
`0x62c813a9673e5fa0` against `0xb25fa0da68411463`; `anulpha_pass` differs too).
`crates/net`'s client refuses a join at that comparison (`client.rs`, "this race
starts at state"), so a room of one title refuses the other.

Under one rule set the picture changes. An HD race with 2048's collision, spline,
line, course, pads, muzzles, weapon tables, pilot assist and original tables
swapped in **matches HD at tick 0 and parts at tick 1**, on both circuits. A
client doing this would pass the join check and then drift, and nothing pulls it
back: its "confirmed" state is its own re-run of the server's inputs. That is
what the sent state is for.

One group at a time, thrust held for 600 ticks with eight craft: collision alone
parts at tick 1 on Anulpha Pass and not within 600 on Vineta K; the spline alone
at tick 416 and 281; pad state at tick 1. No weapon was fired, so the muzzle and
weapon groups were not exercised.

### Global tables

| Input | Difference |
| --- | --- |
| Weapon values our loaders hand each side today | 2048's title reads the `_2048` pair; see "Weapon tables" below. |
| Pilot assist (`extreme`), HD to 2048 | `la_dist_max` 60 to 75, `la_dist_vel_mul` 0.35 to 0.4, `max_ang_vel` 3 to 2, `max_torque` 1000 to 600, `spring_mul` -100 to -15, `torque_mul` 60 to 50. |
| `Data\XML\HandlingStats.xml` | Files differ (3682 bytes HD, 4516 2048). The class gravity, start boost and wall restitution read from it are equal. |
| `AIRaceStats*.xml`, `AIControlStats.xml` | Files differ (6776/8436 bytes for the base file, about 2000/2075 per class, 659/813 for control). No loaded `SimSetup` field differed because of them; the files' values were not compared. `AIDuelStats.xml` and `WeaponAIStats.xml` are identical. |
| Ubermall `stats.xml` | 1768 bytes HD, 450 2048. The differing values were not examined. |
| `DetonatorLayouts\PatternFile.xml`, `Rankings.xml` | Differ (16108/16224, 12990/17515 bytes). Detonator is outside cross-play's modes; rankings not examined. |

Craft, pads and geometry above are what a mixed race would read from each copy.
Zone differences (stage table, and the handling table below) lie outside
cross-play's race types.

## Racing by HD's rules

A mixed room races HD's rules (decided 2026-12-22). 2048 loads its own files for
them: the pack's circuits and craft, the unsuffixed weapon tables, and HD's laws
off `oag_hd` (`oag_2048::cross_play::RULES`).

**What holds, on real discs** (`crossplay_rules_ground_truth`,
`crossplay_ground_truth`):

- On all 24 shared layouts the two titles agree on every rule at tick 0
  (`RaceSim::rules_hash`), in a Single Race and in a Zone Battle. The Fury Zone
  circuits are left out: a mixed room runs no Zone, and a Zone Battle is flown
  on the racing circuits.
- Craft against craft is HD's own resolver on every machine: `every_pair_of_seats_in_a_mixed_room_meets_by_hds_law`
  drives each pair of the eight seats into each other in a room loaded from either disc, five sets of teams, and the two
  leave the same contact bit for bit (velocity, turn, place, impulse). 2048's own races weigh the craft and
  resolve a pair once; a mixed room does neither.
- Pads pair one to one on every layout, nearest centre to nearest centre, at
  most 2.35 units apart. (The census above compared box origins.) The two copies
  list them in different orders, so a state names a pad by its place.
- A race that adopts another's state every tick equals it bit for bit in
  everything sent, in both directions, over 1,800 ticks.
- Two clients, one of each title, over a 100 ms link that loses 2 % of its
  datagrams, race two laps of Sebenco Climb with eight craft and weapons on.
  Every confirmed tick on each client (over 4,400 compared a race) equals the
  server's bit for bit, and both show the same finishing order. The **drawn**
  picture is a prediction ahead of that: its largest error was 6.5 units, and the
  client on the server's own title needed nearly as many corrections (173 and 201
  with HD hosting), so this is ordinary latency and not the second copy.

**What a seat sees jump** (2026-12-28, loopback, no loss, HD/Fury hosting,
`measure_what_a_room_of_two_titles_sees_jump`). Every client takes the server's state, so its
AI craft are moved by corrections too, and the glide covers them as well as people's craft
(drawing only, same `correction::SNAP_DISTANCE` cut-off;
[online lobby](../networking/online-lobby.md)). Held by
`a_room_of_two_titles_glides_the_opponents`. Opponents, the 2048 client:

| Round trip | Glide on | Largest jump | Frames over 2 units, a craft and minute |
| --- | --- | --- | --- |
| 60 ms | people's craft only | 4.53 | 3.03 |
| 60 ms | every craft | 3.04 | 0.43 |
| 150 ms | people's craft only | 8.27 | 3.65 |
| 150 ms | every craft | 2.23 | 0.11 |

The HD/Fury client moved less either way: 3.04 and 0.54 before at 60 ms, 2.38 and 0.11 at 150 ms;
3.04 and 0.43, 1.97 and 0.00 after.

**Two copies of the game, from the menus** (2026-12-22, one machine, real
sockets, `--net-bot` flying): HD hosting Anulpha Pass reverse and 2048 hosting
Moa Therma, Rapier, four laps each, 117 and 139 seconds. Both ended with the same
eight-row board on both machines.

**Both are paid loyalty**, each for their own craft's team, under the law their own title pays
offline (2026-12-22, one machine, 2048 hosting Moa Therma in an HD craft, HD joining): the 2048
host was paid +90 on Triakis and the HD player 90 on Assegai, on the Results screen
([persistence](../architecture/persistence.md#network-races)). The host's machine shows the
built-in results table, the HD player HD's own screen with their own place.

### Which craft a room offers

2048's own five teams are in no HD title. So 2048's LAN HOST GAME page adds the
twelve HD/Fury teams to its TEAM row while the circuit, mode and class are ones
the family shares, and a 2048 player who joins a room open to both titles asks for the HD craft
they last stored, or for none, which takes the host's. HD rooms and pages do not
change. A 2048 host in one of 2048's own craft is joinable by 2048 alone.

### An Eliminator

A mixed room runs Single Race, Eliminator, Tournament and Zone Battle
(`oag_hd::cross_play::MODES`), by HD's rules.
2048 races HD's awards (`ScoreRule::fury`), HD's flip and a target of 200 to 600 by 20
(`oag_hd::cross_play::ELIMINATOR_TARGET`), the steps of HD's Racebox slider, which 2048 has no
copy of; its own cross-play form offers 200 to 600. Its `+N` popups stay 2048's own look. The
weapon table is the unsuffixed `WeaponStats_Elimination.xml`, equal on both copies. 2048's own
single-player Eliminator is untouched: a fixed target of 200 and its own flip.

- **The rules hash covers what an Eliminator is won and flown by**: the target, the score law, the
  flip, the wrong-way kill, the delayed fire and the destroyed craft's return. Before it did, a
  2048 copy that ignored the room's target passed the join check.
- **The sent state needs nothing new**: a craft's kills, score, deaths, shield, state and its
  place in the respawn, and the last craft that damaged each, were already in it. A state is about
  1,540 bytes a tick in an Eliminator against about 1,300 in a Single Race, still two datagrams.
- **2048's RACE page shows `TARGET`** where the room is open to HD (an HD craft on a shared
  circuit, on HOST GAME or CREATE GAME). A 2048 room in one of 2048's own craft has none, as before.
- **A plain HD (PSN, no Fury) copy races it too**, as it already races an Eliminator in an HD
  room of this engine (its data carries the unsuffixed table). The original offers Eliminator
  with the Fury pack only; 2048 needs both packs here, so it always has it.

Verified 2026-12-22 on real discs: `an_eliminator_starts_alike`,
`a_2048_follows_hds_eliminator` and `an_hd_follows_2048s_eliminator` (every tick equal after the
state, with kills and returns), and `..._both_finish_the_same_eliminator` in
`crossplay_ground_truth` (each way, 100 ms and 2 % loss, to a target of 200: every confirmed tick
equal, the same board on both).

**Two copies from the menus** (2026-12-22, one machine, real sockets, `--net-bot` flying): a
2048-created room on an HD server image to a target of 200, and an HD-created room on a 2048
server image to 220. Each ran about nine and a half minutes and ended with the same eight-row
board on both machines. HD shows its own results page, 2048 the built-in table. A 2048 LAN host
with a target of 260 was joined by HD, and both raced to 260.
Each side is paid loyalty once, for its own craft's team, under its title's law (a 2048-created
run: +510 on Triakis for the 2048 player).

**The results screens.** A scored race has no finishing times, so the built-in table's last column
reads `POINTS` (in a 2048 room of one title too). HD's `Line1` (place, kills, deaths) is about this
machine's person: in a network race every person has a highlighted row, and it took the first one,
so a guest read the host's line, in an HD room too. The row is found by the place taken at the
finish.

Omega: **checked, applies** to the points line (it draws HD's results page from the same code);
the circuit naming is 2048's alias table only, and Omega, whose names are string-table ids, is
unchanged. Omega is in no mixed room.

### What 2048's screens call a circuit and a craft

2048's sixteen HD-lineage circuits are titled by the title's own track alias table, as its event
cards and online game list are, with the `FE_REVERSE` word on a reverse, on the track rows, the
room form, the lobby and the room list (`boot::tiers2048::list_name`). The built-in results table
names a craft nobody flew by its team, not by grid slot
([split-end-race.md](../ui/split-end-race.md)). A Zone Battle's table reads each craft's ZONE and
PERFECT, headed with the disc's `IG_HUD_ZONE` and `ER_PERFECT`, in place of LAPS, BEST and TIME.
Omega, for 2048's Zone Battle HUD: board rows **ported** (the same ground-truth check passes) and
the speed class name **ported**; its end table and replay names are not checked (no Omega race was
watched to its end).

### What a mixed room refuses

- 2048 without both packs, and any title outside the family.
- Every mode but Single Race, Eliminator, Tournament and Zone Battle, a class HD does not have, and a
  circuit the family does not share.
- Race mods.

A 2048 player without the packs reads `HD AND FURY PACKS NEEDED` on the room's row,
and so does a player the host turns away because somebody lacks them
(`Control::LacksContent`, a refusal of its own so that the game can say it in the
player's language).

### What the lobby says

In a room open to both titles every 2048 player, the host or owner included, reads
`HD SHIPS AND CIRCUITS ONLY` under the rows (`session/family.rs`). HD/Fury
players do not: nothing of theirs stays out. It shows from the moment the room
opens, and holds from then on: a 2048 joiner asks for an HD craft before any HD
player is there, and the host turns one of 2048's own craft away, because a craft
like that in the room would keep HD players out.

### A Zone Battle

2048 flies HD's Zone Battle on its own files (`oag_2048::cross_play`): `DuelStats.xml`, the pack's
`Zone Battle` handling under `hdships` and its barrier models, with HD's boost stage wrap (`0`;
2048's own wraps to `1`), HD's Zone hover rig (its snap and no brakes), and HD's `ZONE TARGET`
steps, 15 to 55 by 5 opening on 30 (`oag_hd::cross_play::ZONE_TARGET`; 2048 has no Racebox for the
mode, its own cross-play form offers 15 to 55). The stats, the tuning, the barrier block and the
handling are equal on the two copies: `rules_hash` covers them, and matches on all 24 shared
layouts. 2048's own single-player Zone Battle is unchanged: it flies without the Zone hover rig,
which is unmeasured there.

- **The sent state carries the whole Zone Battle field**: each craft's zone, bar, passive clock,
  perfect zones and void flag, the standings, the live target and its count-down, the boost stage,
  the standing barriers, the laps and deaths the rules watch, and each AI's bar (it draws from the
  sent generator). About 1,660 to 1,750 bytes a tick, 2,088 at most seen, two datagram parts. A
  full pool of sixteen barriers is about 800 bytes of that, so a state may take a third part, which
  the dialled link's 360 a second still takes.
- **The room's zone target reaches every machine.** A LAN or online room sends the RACE page's
  pick; `0` is the title's default. It also covers a room of one title, which before raced the
  default whatever the row said, as did a first Zone Battle launched offline from the RACE page.
- **2048's RACE page shows `ZONE TARGET`** where the room is open to HD, on HOST GAME and CREATE
  GAME, as it shows the Eliminator's `TARGET`.
- **A plain HD (PSN, no Fury) copy cannot fly it**, in an HD room or a mixed one: it ships no
  `Zone Battle` handling file, so its load of such a race fails (seen with `--race`), and its menus
  leave the mode out (read in the code that lists modes, not seen on screen).
- **2048 keeps its own look**: its Zone Battle HUD and barrier models.

Verified 2026-12-23 on real discs: `a_zone_battle_starts_alike`,
`every_shared_circuit_starts_a_zone_battle_alike_*`, `a_2048_follows_hds_zone_battle` and
`an_hd_follows_2048s_zone_battle` (the field equal every tick, to a winner), and
`..._both_finish_the_same_zone_battle` in `crossplay_ground_truth` (each way, 100 ms and 2 % loss, a
target of 25: every confirmed tick equal, the same winner and board on both, and both replays play
back).

Omega: **checked, applies, not wired**: it ships the mode and these files' names, and is in no
mixed room.

### A Tournament

A mixed room runs a Tournament of 2 to 8 races, each by HD's rules, and both titles read the same
standings ([tournament.md](../networking/tournament.md)). `oag_2048::cross_play::RULES` takes HD's
free Turbo and HD's Tournament flag.

## Online rooms

A lobby says what it serves and each client says what it holds: its `Edition` carries the
cross-play family when this machine has the family's content, and nothing else about the
family is sent (`crates/net/src/wire/online.rs`). The lobby believes it only for a title that
names that family (`online/rooms/family.rs`), so a client cannot open a room into a family its
edition is not part of. The room rule is the LAN's: an HD/Fury room on a shared circuit, Single
Race and a shared class is open to both; a 2048 room is open when its owner flies an HD craft on
a shared circuit.

- **The list** shows both titles the room with its own title and its circuit named as the reading
  install names it. A 2048 without the packs sees an HD room dimmed with
  `HD AND FURY PACKS NEEDED`.
- **One disc is enough.** The server runs a mixed room on the image it has: it names the family
  circuit and the client loads its own entry for it (`Rooms::racing`). A server with neither
  title refuses the room as before. An extracted server bundle (`oag-server extract`) mounts no
  add-on packs, so a 2048 bundle carries no family.
- **A room opens its settings to the family only while every pick can be flown.** A 2048 owner's
  CREATE GAME page offers the HD teams on a shared circuit, as HOST GAME's does. In a room open
  to both, a joiner with one of 2048's own craft picked readies in a stored HD craft, else the
  owner's.
- **Refusals are the lobby's** (`Refusal::LacksContent`, `Refusal::FamilyOnly`), said with the
  LAN's two lines. A server that lacks the room's title takes no setting outside the family and
  no creator mods. CREATE GAME on such a server with a craft outside the family makes no room and says
  `HD SHIPS AND CIRCUITS ONLY`, because its maker could never start it. A stored HD pick on a
  circuit HD does not share falls back to one of 2048's own craft.
- **A player-hosted room** works the same way: the host's machine runs the race and the lobby's
  referee re-simulates it on the host's title.
- **A dropped player** takes their seat back by token and adopts the server's state, as at any
  tick.
- **Upload** was about 115 KB/s for each person in an eight-craft race (`--net-bot`, loopback,
  2026-12-22), and about 120 datagrams a second each way. The dialled link takes 360 a second
  and the listener's 120 with a burst of 120, the same as a room of one title.

Verified 2026-12-22 on one machine over loopback: `online_crossplay_ground_truth` (a server with
the HD disc alone and one with the 2048 package alone, the guest dropping and rejoining mid-race),
and three runs of two real games from their menus (each title owning the room on the other's
server image, and an HD player hosting). Each ended with the same finishing order and times on both
machines, and each player was paid loyalty for their own team.

### Differences left

- The host's own disc supplies the pilot assist values and the split-screen
  throttle multiplier. Assist is off in a network race.
- A mixed race's replay plays on the title that recorded it, not on the other one
  ([ADR-0131](../architecture/adr/0131-a-mixed-races-replay-carries-the-servers-states.md)). A
  client that dropped out and rejoined keeps the race up to where it dropped, unless its title is
  the host's.

## Watching a mixed race again

Every machine keeps a replay of it, and the replay plays back, seeks and re-runs for a screenshot
as the race that person saw, on their own copy
([ADR-0131](../architecture/adr/0131-a-mixed-races-replay-carries-the-servers-states.md), sizes
and seek times there). The host's is an ordinary replay. The other title's holds each server
state it took beside the inputs. `crossplay_ground_truth` plays both clients' files back and
compares every tick's state hash with the live client's.

## Weapon tables: 2048 ships HD's own (confidence 90)

2048 ships five `WeaponStats` files: `Race`, `Elimination` and `Detonator` with
no suffix, and `Race_2048` and `Elimination_2048`.

The unsuffixed `Race` and `Elimination` tables **parse equal to HD/Fury's** in
every value, apart from one extra `SuperPhantom` pickup row
(`crossplay_tables_ground_truth`). `Detonator` differs additionally in the first
EMP speed (1.0 in HD, 2.0 in 2048).

The 2048 executable loads all five into one array (`FUN_81012980`, at
`0x81577748`) and indexes it with a global at `0x8157775c`. The HD-lineage race
managers that `RaceManager_ConstructByMode` (`0x8115f3de`) builds, multiplayer
ones included, write index 0 (race), 1 (elimination) or 2 (detonator). Indices 3
and 4, the `_2048` pair, are written by `FUN_812af3e6`, `FUN_812bf3f0` and code
at `0x812c35a2`. `FUN_812af3e6` is called from `0x812bd270`, `0x812bf3f0`,
`0x812c4e2e` and `0x812bdf2e`, each in a vtable at slot 36 of classes built apart
from the race managers (one by `GameModeAttract_Construct`), and from two sites
outside any function. **So an HD-lineage multiplayer race reads the unsuffixed,
HD-equal tables (confidence 60: static, when those virtual methods run was not
traced).**

This engine's 2048 title picks `_2048` for every race
(`crates/2048/src/lib.rs`), HD-lineage ones included. Against HD, that pair
halves most slowdown times, raises the leech beam repair from 2 to 30, lowers
Eliminator rocket damage from 30 to 20 and adds a gift cannon.

**One class more (2026-12-23).** 2048's copy authors a `superphantomspeed` on the Quake, as it
authors a fifth class of pickup odds. A mixed room never runs that class, so the rules it compares
at the start leave both out (`WeaponStats::for_class`). The Quake's own travel and the place a Mine
or Bomb is laid at are HD's in a mixed room (`oag_2048::cross_play::RULES`), whatever 2048's own
races do.

## What 2048's cross-play offers (confidence 85 unless noted)

From `data2.psarc`'s `NEWGUI/Definition.xml` and English `entries.xml`, and the
build's own code.

- The tutorial text: "play online Multiplayer games against PlayStation Vita
  system and PlayStation 3 system players in the same game".
- Race types (`CP_RaceType`): Single Race, Tournament, Eliminator, Zone Battle.
  No Zone, Time Trial or Detonator.
- Speed classes (`CP_SpeedClass`): D, C, B, A.
- Eliminator target 200 to 600, Zone Battle target 15 to 55, laps 3 to 20.
- **Eliminator and Zone Battle are removed from the list unless DLC pack 2
  (Fury) is mounted** (`FUN_810a529e`, the `g_bDlc2Mounted` test).
- The `GameModeChoice` screen places the `crossplay` tile whether or not either
  pack is mounted (`FUN_811237c0`, layout only; confidence 60, its greying by the
  online check is in [game-mode-choice-layout](../ghidra/functions/vita-2048-eu-v104/game-mode-choice-layout.md)).
- The tile's click handler (`0x81124bee`) writes 1 to `0x8153fee8` and 3 to
  `0x8153feec`. The HD and Fury campaign builders write the same 1, the
  `multiplayer` tile (`0x81124870`) writes 0 and 1. The team screen reads the
  first word to pick HD against 2048 craft. **So cross-play selects the HD
  content set (confidence 70, static).**
- Zone-family handling for a team under `hdships` comes from
  `data\art\published\hdships\Zone\handlingstats.xml`, and Zone Battle from
  `Zone Battle\handlingstats.xml` (`Team_LoadHandlingStats`, `0x810bfd54`,
  confidence 85). This engine's 2048 title reads the `Zone Battle`
  file for that mode (`oag_2048::race::ZONE_BATTLE`) and no `Zone` one (`zone_handling: None`).

Not read: the track grid's circuit list, the grid size, and whether either
original predicted other craft or only exchanged their state.

## HD 2.51's side

The disc executable has no cross-play string; 2.51 adds `CrossPlayVITA`
(`0x0063f9c8`, pointer slot `0x0072fa78`, TOC `0x00727408`), which fits the
[patch listing](../formats/patches.md). It sits in a table beside `Mode`,
`Track`, `Class`, `Weapons` and `GameAvailability`, so it may be a session
attribute (below 50). Its reader was not found: TOC-relative and `lis` pair
searches over the code returned nothing, and the Ghidra program is read-only, so
no script could list references. 2.51 ships an executable only, so it changes no
circuit, craft or table.

## Omega

Omega's executable holds the same five `WeaponStats` paths and the string
`crossplay`. **Checked, applies**: the same file set ships, and this engine's
Omega title already reads the unsuffixed race table. Omega's own index selector
was not read. **Omega is not part of this pair** (decided 2026-12-22): it carries
no family, so a mixed room refuses it as another title.
