# 2048's unlock rules: the next event, the rank gate, the craft, DLC

2026-12-09, lane `2048-unlocks-re`. Ghidra `/2048/eboot-vita-2048-eu-v104.elf` (headless decompile
and disassembly), Omega `/omega/eboot-ps4-omega-eu.bin` for the cross-check; `SP.xml` read from the
v1.04 patch's `data1.psarc` (`data/xml/SP.xml`, 1,316,362 bytes) and from Omega's `data00.psarc`
(`Data/xml/SP.xml`, 1,527,577 bytes). Static reading only, no live run: nothing here scores above
the rubric's 84.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x812b0ad2` | `GameModeBase_GradeRaceResult` | 84 |
| `0x812b66c0` | `GameModeObjective_IsMet` | 80 |
| `0x812b5c98` | `Campaign_AnyKindUnlockable` | 72 |
| `0x812d12a2` | `ShipModelData_RegisterFields` | 84 |
| `0x812d1808` | `ShipModelData_PostLoad` | 80 |
| `0x812d16f6` | `ShipModelData_IsUnlocked` | 84 |
| `0x812d1802` | `ShipModelData_IsSeen` | 70 |
| `0x812d17fa` | `ShipModelData_MarkSeen` | 70 |
| `0x812d244e` | `ShipModelData_AnnounceUnlocks` | 72 |
| `0x810017cc` | `Team_IsFirstFive` | 70 |
| `0x81108b76` | `TrackSelectHD_ApplyDlcLocks` | 75 |

Earlier pages this one builds on: [canvas-music-wave.md](canvas-music-wave.md) section 3
(`GameModeBase_SetProgress` `0x812b3f90`, `GameModeBase_IsUnlockable` `0x812b3a76`,
`Campaign_UnlockEvents` `0x812b5b6c`), [xp-award.md](xp-award.md) ("When a hidden event is
promoted", `GameModeBase_MarkChain` `0x812b40ba`, `Profile_GetXPRank` `0x810133da`).

## Which result opens the next event

**The law (84).** An event's progress word (`+0x2d8`) is 0 unreached, 1 hidden and findable, 2
open, 3 passed, 4 elite. `GameModeBase_GradeRaceResult` (`0x812b0ad2`) grades a finished race
from its two objective blocks, pass at `+0x1b0` and elite at `+0x1c8`
(`GameModeObjective_IsMet` `0x812b66c0`: the block's state `+0x14 == 2`, and the two optional
sub-blocks at `+0xc`/`+0x10` likewise):

- pass met, elite met: `SetProgress(4)` (`0x812b0cd0`: `movs r1,#0x4`, `blx [vtable+0x70]`);
- pass met, elite not met or not authored: `SetProgress(3)` (`0x812b0cb6`, `movs r1,#0x3`);
- **elite met without the pass: nothing** (`0x812b0b46 cmp r7,#0` falls to `0x812b0b4c`, which only
  cycles a counter at `+0x31c` modulo `+0x320` when both blocks exist);
- neither: nothing.

The disassembly was read for the branch, not only the decompile: the only path to `movs r1,#0x4`
is through `r7 != 0`, and `r7` is set only when the pass block is met. `SetProgress` crossing from
below 3 to 3 or more opens `M_PNEXTEVENT` and `M_PBRANCHEVENT` at 2, and an event's
`M_PEVENTREQUIRED` is met at progress 3 or more (`IsUnlockable`). **So a pass opens the next event;
a finish without the pass opens nothing; an elite counts only with the pass.** The `m_options & 4`
branch of the same function (the 21 `MP_*` events, none on the campaign map) grades through
`0x812b0a9a` instead.

**Where the difference shows** (census of `SP.xml` v1.04, 80 events with both objectives): 38
`(POSITION, POSITION)` pairs whose elite (`Win`) implies the pass (`TopN`), 38 `BEAT_VALUE` pairs
whose elite is the stricter bar on the same metric, 2 `(FINISH, Win)`, and **2 `(Win,
Kill1Opponent)`: `2050 - Event 3-4` and `2050 - Event 6-4`**. Only those two can meet the elite
without the pass (one kill, not first). `2050 - Event 3-4` is also Piranha Speed's unlock event
(below).

**Ours (wired).** `oag_2048::campaign::evaluate_tier` returns `None` unless the pass is met, then
`Elite` if the elite is met too, else `Pass`. Tests: `an_elite_without_the_pass_earns_nothing`
(reverting the pass check turns it red). The map opens an event when its gate has any stored tier,
and a tier is stored only for a pass or an elite, which is the original's progress-3 test. The
storage mapping (Pass to Bronze, Elite to Gold in `records`) stays chosen.

**The end-race page** (`FUN_810ce17a`) asks `GameModeObjective_IsMet` of each block separately
for its tick and cross rows; ours draws the verdict from the same tier, so on the two events above
an elite-only race shows a fail where the original may tick the elite row. Not checked against a
frame.

**Omega: ported.** Omega's grader is `FUN_01597f50` (it calls `SetProgress`, vtable `+0xe0`, at
the end with 3 or 4): `4` needs `pass met & elite met` (`(int)param_1[0x51] == 2 & ... & bVar18`),
else `3` on the pass. Omega's `SetProgress` is `FUN_01598a50` (same shape: refuses a lower value,
awards XP 0 and 1, opens next `+0x3a8` and branch `+0x3b0` at 2). Omega's `SP.xml` carries the same
objective census (the same two `(Win, Kill1Opponent)` events). `evaluate_tier` grades an Omega
`--event` too.

## The rank gate

**The law (80, as read on canvas-music-wave.md and xp-award.md).** `Campaign_UnlockEvents`
promotes only events that are not chain members (`+0x2e5`, set by `GameModeBase_MarkChain` on every
event with a next or branch and everything reachable along them), at progress 0, whose
`IsUnlockable` holds: XP total `>= Profile_GetRankThresholdXP(M_RankRequired)` and the required
event at progress 3 or more. A hidden event (`m_options & 0x10`) goes to 1, any other to 2. A
chain member is opened only by `SetProgress` from its predecessor's pass, whatever its rank.

**What this pass adds: the rank applies to every non-chain event, not only the hidden ones.**
Census of `SP.xml` v1.04, `M_RankRequired` authored and non-zero: the 15 hidden side challenges
(10 to 50), **the ten `"* Speed Lap - Super P"` events (rank 15, required event `2050 - Event
9`)**, and `2050 - Event 3-1` (rank -5, a chain member: `2050 - Event 3` branches to it, so the
rank never decides it). So a Super Phantom speed lap opens when `2050 - Event 9` is passed **and**
the profile reaches rank 15.

**Ours (wired).** `oag_tables::mjolnir::campaign::unlocks::chain_members` folds the two edges; the map's
`MapEvent::rank_required` is `None` on a chain member. `Frontend::refresh_campaign_ranks` locks a
non-hidden event whose rank the profile has not reached, and `boot::reveals2048::refresh` feeds it
the profile's XP against the title's own `XPRanks.xml` at every map build (with the hidden events'
reveal). `--unlock-all` opens it. Test: `the_super_phantom_speed_laps_wait_for_rank_15` (inside
`the_xp_total_decides_which_hidden_events_are_revealable`): ten such events, `2050 - Event 3-1`
carries no rank, a Super P lap is Locked one XP short of rank 15 with its required event passed
and Open at rank 15. Dropping the refresh, or keeping the chain member's rank, turns it red.

**Omega: checked, applies, not wired.** Omega's `Campaign_UnlockEvents` (`0x015a1200`) has the
chain flag at `+0x3cd` and the same test (xp-award.md). Omega's map does not launch events.

## Which craft are open

**The table is data, in `SP.xml`.** The 21 `WOShipModelData` instances register six fields
(`ShipModelData_RegisterFields` `0x812d12a2`, offsets read off the `movs r2,#...` before each
registration call): `m_team` `+0x5`, `m_livery` `+0x15`, `m_prototypeLivery` `+0x25`,
`m_pCampaignUnlock` `+0x3c` (an event), `m_rankUnlock` `+0x40`, `m_rankARUnlock` `+0x4c`.
`+0x44` (unlocked), `+0x45` (seen) and `+0x46` (announce) are runtime.

**The law (84).** `ShipModelData_IsUnlocked` (`0x812d16f6`) evaluates once, while `+0x44` is 0:

```text
unlocked = (m_pCampaignUnlock != null && m_pCampaignUnlock.progress > 2)
        || (m_rankUnlock != 0 && m_rankUnlock - 1 < Profile_GetXPRank(xp))
```

and on a new unlock clears `+0x45` and sets `+0x46` (it also posts a Vita activity line,
`MSC_UNL_YHU` plus the team and livery labels). `ShipModelData_PostLoad` (`0x812d1808`) sets
`+0x44` and `+0x45` on a row with **neither** term and a team (Feisar Speed), and writes the row
into its event's `+0x7c` (which the event card's "pass to unlock" line reads; see
[campaign-event-card.md](campaign-event-card.md)). `m_rankARUnlock` has no reader in this law; it
equals `m_rankUnlock` on all 21 rows, so its reader, if any, gives the same answer.

The Select Team grid (`FUN_811067be`) stores `IsUnlocked` per cell at `+0x144`; the draw
(`FUN_8110700e`) halves the cell's alpha and adds `lock.gtf` when it is 0, and the update ignores a
tap on such a cell. `GameModeBase_IsShipTypeAllowed` reads the same list for the prototype's class.

The rows (EU v1.04, and Omega's `SP.xml`, identical):

| Craft | Opens on |
| --- | --- |
| Feisar Speed | always |
| Qirex Fighter | pass `2048 - Event 4-2` |
| AG Systems Agility | pass `2049 - Event 3-3` |
| Piranha Speed | pass `2050 - Event 3-4` |
| the five prototypes | pass their team's `P Ship Challenge` |
| Feisar Fighter, Qirex Agility, AG Systems Speed, AG Systems Fighter, Auricom Agility, Feisar Agility, Piranha Agility, Qirex Speed, Piranha Fighter, Auricom Speed, Auricom Fighter | rank 1, 3, 5, 7, 9, 13, 17, 24, 35, 41, 46 |

**At race end**, `GameModeBase_OnRaceEnd` (`0x812b4872`) runs `Campaign_UnlockEvents` and then
`ShipModelData_AnnounceUnlocks` (`0x812d244e`) over the list, which queues an unlock card for each
newly unlocked craft. Before that it queues the event-unlock cards: `Campaign_AnyKindUnlockable`
(`0x812b5c98`) is true when an event of the given kind (`+0x19c`) is at progress 0 and unlockable,
and kinds 5 or 6 show `Post_Race_Speed_Laps_Unlocked`, 4 `Post_Race_Prototype_Challenge_Unlocked`,
8 `Post_Race_A_Plus_Challenge_Unlocked`. A pass or elite on `2050 - Event 9` from progress 2 shows
`Unlock_Chrome_Skins`.

**Ours (wired).** `oag_tables::mjolnir::campaign::unlocks::ship_unlocks` reads the rows; `ShipUnlock::is_open`
is the law (a stored medal is a pass; the rank is `oag_tables::xp::Ranks::rank`, which counts the
thresholds reached as `Profile_GetXPRank` does). `boot::reveals2048::refresh` sets
`Frontend::set_team_unlocks` at every map build; the grid's padlock and tap refusal were already
written from the original and now receive the answer. `--unlock-all` opens every craft. A forced
craft (`M_PPLAYERSHIPMODELDATA`, the prototype challenges) still races. A saved
locked craft stays selected in the original and ours races it
([unlock-presentation.md](unlock-presentation.md), "The locked craft"). Test: `the_select_team_grid_locks_what_the_profile_has_not_opened` (a fresh
profile opens Feisar Speed alone; a pass on `2048 - Event 4-2` opens Qirex Fighter; rank 24 opens
Qirex Speed). Replacing the locks with an empty list turns it red. Unit tests in
`oag_tables::mjolnir::campaign::unlocks`; the title names its file, teams and liveries in `oag_title::Campaign::craft_unlocks`.

The cards, the "seen" flag (`NEW` badge), the locked craft's info text and the unlock movies are
[unlock-presentation.md](unlock-presentation.md).

**Omega: checked, applies, not wired.** Omega registers the same six fields
(`FUN_01770630`: `m_pCampaignUnlock` `+0x40`, `m_rankUnlock` `+0x48`, `m_rankARUnlock` `+0x58`)
and evaluates the same law inlined in `FUN_01771d90` (`2 < event+0x3c0`, and the rank found by
walking `DAT_0203a570` against the XP total `DAT_02039628+0x4dc`, compared as `rank - 1 <
reached`). Its `SP.xml` carries the same 21 rows. Omega ships no `Team_Definition.xml`, so there is
no grid to lock.

## The ship-unlock movies

`data/Videos/shipunlocks/<team>_<livery>.mp4` (20 files in the base `data.psarc`, one per craft).
The Select Team screen (`FUN_8113a3b0`) shows its `replay_unlock` / `replay_unlock_2` tiles only on
an unlocked cell (`+0x100 == 0`, from `ShipModelData_IsUnlocked`) and, from them, loads the cell's
movie into `team_unlock_video`'s `teamMovie`; the post-race `Unlocks2048` screen
(`Unlocks_Definition.xml`, `FUN_8111001c`) plays the same path for each newly unlocked craft.
Wired: [unlock-presentation.md](unlock-presentation.md), "The movie".

## DLC-mounted content

- **Campaign tiers** (read before, [frontend-campaign-map.md](frontend-campaign-map.md)): the HD
  and Fury tiers' buttons exist only with `g_bDlc1Mounted` / `g_bDlc2Mounted`.
- **The HD team grid** (`FUN_811067be`, second loop): each HD cell's open flag (`+0x1ac`) is 1 when
  either DLC is mounted, else `Team_IsFirstFive` (`0x810017cc`: Feisar, AG_Systems, Qirex, Auricom,
  Piranha). The HD grid is the HD/Fury campaign's, which exists only with a DLC mounted, so every HD
  team is open wherever the grid is reachable. Ours draws that grid
  ([team-grid.md](team-grid.md), "The HD grid") and locks no HD team: matches by construction.
- **The HD track select** (`TrackSelectHD_ApplyDlcLocks` `0x81108b76`, a 4 by 4 grid): both DLCs
  mounted, all 16 open; DLC 1 alone, the eight HD circuits (Anulpha Pass, Chenghou Project, Moa
  Therma, Vineta K, Metropia, Sebenco Climb, Ubermall, Sol 2); DLC 2 alone, Fury's (Modesto Heights,
  Talons Junction, Tech De Ra, Amphiseum, Zone 1 to 4) plus what `FUN_81001836` passes outside mode
  2 (unread); `FUN_81109dde` moves a selection off a closed circuit. Ours offers a pack's circuits
  only while it is mounted (`docs/formats/2048-dlc.md`), the same split; `FUN_81001836` is the one
  unread input.
- **Lobby modes** (`FUN_810a529e`, the online setup): without DLC 2 the `Eliminator` and
  `ZoneBattle` entries are removed from the mode list. Ours leaves Eliminator out of the LAN
  and online MODE rows without `dlc2.psarc` (`oag_title::AddOn::network_modes`; this engine has no
  Zone Battle), and a stored Eliminator hosts as a Single Race.

**No lock on 2048's own circuits was found** in the lobby: the setup screen and the track select
gate only the DLC sets above.

## Omega summary

| Rule | Omega |
| --- | --- |
| Pass opens the next event, elite needs the pass | ported (`FUN_01597f50`, `FUN_01598a50`) |
| Rank gate on non-chain events | checked, applies, not wired (`0x015a1200`; Omega's map launches no event) |
| Craft law | checked, applies, not wired (`FUN_01770630`, `FUN_01771d90`; no team grid) |
| DLC sets | checked, differs in shape: Omega's own HD track select (`FUN_01500560`, the same `Vineta_K`-first 4 by 4 table) keys on two flags `DAT_01f998ea` / `DAT_01f998eb` instead of the Vita's DLC mounts and opens Anulpha Pass, Chenghou Project, Moa Therma and Vineta K with the first clear; what sets the two flags is unread |
