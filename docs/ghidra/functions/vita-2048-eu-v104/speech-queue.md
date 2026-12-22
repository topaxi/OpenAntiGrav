# 2048's speech queue

`/2048/eboot-vita-2048-eu-v104.elf`, static, 2026-12-21. Nothing here was captured live. Only
`SpeechManager_Post` is named (`names.tsv`); the queue functions stay `FUN_`.

| Address | Reading | Confidence |
| --- | --- | --- |
| `0x812678c0` | `SpeechManager_Post(manager, bank, name, priority, variables)` | 85 |
| `0x81267598` | the queue half: priorities 0 and 1 | 85 |
| `0x812676c8` | the manager's update: ages the waiting lines and starts the next | 80 |
| `0x81265344` | starts ducker event `n` out of the table `AudioConfig_Load` fills | 80 |

- **Priority 2 or more (or negative)**: the playing line is keyed off and the new one starts.
- **Priority 0 or 1**: starts if nothing plays. Otherwise it takes one of eight slots, with a time to live of
  `1.5` s (priority 0) or `5.0` s (priority 1) from `0x814c5ee4`. With no free slot it replaces the
  oldest priority-0 line, else (a priority-1 post) the oldest priority-1 line.
- **The update** expires dead entries, and once the playing handle has ended takes the oldest
  priority-1 line, else the oldest priority-0 one.
- **Who posts what**: the countdown's `ready`, `go`, `321_NGP` and `Go_NGP` are priority 2
  ([countdown-voice.md](countdown-voice.md)), so the named modes' countdown goes through this queue too.
  `HBEAT` is posted straight to SCREAM, outside it. The Zone class and milestone lines are priority 1
  ([gearbox.md](gearbox.md)).

## No duck under speech

Every line the manager plays also starts ducker event 2, which the engine's event table at `0x81521a58`
calls `Speech`. `data/audio/sound/GlobalAudioConfig.xml` leaves its `<DuckerEvent name="Speech">`
**commented out** (with the note "Speech event is not currently active"), and no track's `AudioConfig.xml`
defines it, so `AudioConfig_Load` leaves the slot empty and `0x81265344` does nothing for it. Confidence 85:
**the original does not duck the engine or music under speech.**

What the file does author is one set of **group volumes per game state** (`ParameterMaps`,
`ParameterMapRaceNormalZone` among them: engine group `user7` 0.42, environment `user8` 0.3, speech
groups 1.0). This port applies them, each sound in its bank record's own group
([group-volumes.md](group-volumes.md)).

## What the port does

`oag_sound::sfx`'s `speech_queue.rs`, on a title with a `StreamedSpeech` table (2048): countdown lines cut,
every other posted line (Zone, pickup, summary and
race lines) waits, as the original's priority 1 does ([race-voices.md](race-voices.md), 2026-12-22). Omega: not checkable, its speech is
Wwise and its queue unread.

**Zone `ready` and `go` do not audibly overlap.** `ready`'s audio ends on `go`; the later voices in the
list run to tick 321 but are silent after 271.
