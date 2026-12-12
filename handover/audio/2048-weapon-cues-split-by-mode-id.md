---
status: parked
titles: [2048]
updated: 2026-12-12
summary: "2048's named-mode weapon cue path (legacy names) is unreachable from its own front end; not wired, reopen only if a named id is found reachable"
difficulty: easy (20)
---

# 2048's weapon cues: the named-mode path

[weapon-cue-sites.md](../../docs/ghidra/functions/vita-2048-eu-v104/weapon-cue-sites.md) reads 2048's call sites: events post `NGP_` names, a named mode (id below `0x17`) the legacy ones. 2048 ships no race box, so the original's front end starts no named mode and `WEAPON_CUES` is exact.

## Open

- **Reopen only if** a shipped screen is found to set a named id (callers of `FUN_810a1e50`, `FUN_810a4ae2`, `FUN_810f041e`, `FUN_81077462` unwalked). Then add a mode axis to `oag_title::HashedCues` (as `CountdownVoice.event`), legacy rows, tests.
- **The seven field-named posts** (`0x8129beec`, `0x8121e4a8`, `0x811c5c3a`, `0x812cd154`, `0x812cec3e`, `0x812d3876`) are unread; the three hit cues' "never posted" is 75 because of them.
