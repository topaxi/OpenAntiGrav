---
status: ready-to-wire
titles: [2048, hd]
updated: 2026-12-23
summary: "2048 with both packs races HD/Fury on a LAN and online (Single Race, Eliminator, Tournament, Zone Battle)"
categories: [gameplay, frontend]
---

# 2048 with the HD/Fury DLC races HD/Fury over the network

**Requirement (decided 2026-12-21):** in network play, a 2048 player who has the HD and Fury DLC packs can
race players on Wipeout HD/Fury, as the originals could.

A Single Race, an Eliminator, a Tournament and a Zone Battle work from both sides, on a LAN and through a lobby. How, what was measured and what is refused:
[cross-play.md](../../docs/gameplay/cross-play.md), "Racing by HD's rules", and
[ADR-0130](../../docs/architecture/adr/0130-a-mixed-room-sends-the-servers-state.md).

## Open

- **`--connect` and a single-race `oag-server`** race one title; the lobby takes both.
- **Tournament, what is left.** Player-hosted mixed Tournament rooms were not driven or tested. A
  2048 LAN or online room with nobody from HD in it runs a Tournament on 2048's own rules (its
  RACE page offers one only for an HD craft), except on a server that holds only HD's disc, where
  it is the family's race. 2048 has no `Tournament C` circuit-per-race picker.
- **Zone Battle, what is left.** The boost stage the grid colours follow is the lowest-slot
  person's (`player = slot == primary_slot` in `zone_battle_boost`, read in code, not observed), so in
  any network room everyone's colours step with the host's boosts. 2048's Zone Battle HUD draws its
  standings rows with the name and the zone on top of each other, in single player too. 2048's own
  single-player Zone Battle flies without HD's Zone hover rig; whether the original 2048 uses it is
  unread. HD's Zone Battle captions draw as `IG_HUD_BOOST` and `IG_HUD_ABSORB` in any menu-launched
  race, offline too; `--race` draws `BOOST`; the cause is untraced. The 2048 end table of a mixed
  race's replay names the AI craft `SLOT n` where the live table named the teams.
- **Race mods** are refused in a mixed room.
- **Replays** of a mixed race play on the recorder's own title
  ([ADR-0131](../../docs/architecture/adr/0131-a-mixed-races-replay-carries-the-servers-states.md)).
  Not carried: name tags, and the sound or effect of an event this copy's one tick did not raise.
- **2048 in single-player** still reads `WeaponStats_Race_2048.xml` and `_Elimination_2048.xml` for HD-lineage
  races, where the original indexes the unsuffixed pair.
- **2048 ends a LAN race on our built-in results table, not on its own pages**, in a room of 2048 alone
  too. That is a choice, not a fault: `build_endrace_touch` keeps the table when several people raced,
  because 2048's pages sum up one person. `endrace` in the drive state stays empty for it.
- **Unread:** the cross-play track grid's circuit list, the grid size, `CrossPlayVITA`'s reader in HD 2.51.

## Next Steps

1. **Separately:** the 2048 title's table choice for HD-lineage races (small, ready once its single-player
   selector is confirmed live in Vita3K).
