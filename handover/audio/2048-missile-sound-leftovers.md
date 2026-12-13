---
status: re-first
titles: [2048]
updated: 2026-12-13
summary: "Which Vita call site writes cue variables is unread, and only the Missile's three weapon lists are walked; the rest are uncensused"
size: S (60)
difficulty: medium (50)
---

# 2048 weapon cue lists: what is left after the Missile

[2048-audio.md](../../docs/formats/2048-audio.md) ("The Missile's two voices and the lock tone") covers what landed.

## Open

- **Vita cue variables.** The Missile's guard reads variable 2 and the port assumes zero (confidence 60, HD's live read). The writer on the Vita side is unread.
- **The other lists.** Only `NGP_MissileFire`, `~NGP_MissileTravel` and `~NGP_MissileLock` are walked (`HashedCues::list_tick`); the other 2048 weapon cues play one waveform. Which of them author guards, several voices or loops is not censused (`NGP_Plasma` and `~NGP_Plasmatvl` bind two waveforms each).

## Next Steps

1. Census `Weapons_NGP.bnk`'s weapon cues for `0x22` guards and multi-voice branches with `Bank::cue_timelines_modelled` under `WalkModel::vita`.
2. Walk the ones that key more than one voice, one at a time, with a level measurement each.
