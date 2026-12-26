# The save notice

While a save is slow, a small line says so; a save that fails says so and can be tried again.

## What the originals show

Read from the discs' own UI XML and string tables. No original was run, so the confidence is in what
the files say, not in how they look on screen.

| Title | Where | What | Confidence |
| --- | --- | --- | --- |
| Pulse PSP | Pause and front-end `SaveSettingsProperly` screens | A screen titled `MSC_SAVING_PROFILE`; no input; a redirect ends it when the write ends | 85 |
| Pulse PSP | Race end, `Race End Save` | A screen with no text widget, only redirects | 85 |
| Pulse PSP | Save failed or card changed | Dialog `MSC_MSG_AUTOSAVE3`/`4` with `FE_CONTINUE`; autosave is then off, with no retry | 85 |
| Pulse PSP | Memory Stick access | `TRC_MS_ACCESS` promises an access icon; the art and its in-race place were not located | 40 |
| Pulse PS2 | Pause save | `MSC_SAVING_PROFILE` and `MC_AUTOSAVING` | 85 |
| Pulse PS2 | Strings | `TRC_SAVING`, `TRC_SAVE_OK`, `TRC_SAVE_PROF_AGAIN` and others read `Not Used`; `MC_SAVE_FAIL_RETRY` is "Save failed, retry?" | 90 |
| Pure | Race end | Lines "Autosaving profile", "Profile autosaved", "Autosaving ghost ship", "Ghost ship saved" | 85 |
| HD/Fury, Omega | Pause and race end | As Pulse's screens | 80 |
| 2048, Omega | Strings | `MSC_PROFILE_AUTOSAVING`, `TRC_SAVE_PROF_AGAIN`, `TRC_SAVE_GHOST_AGAIN`; no screen in the read XML places them | 60 |

No XML read authors a duration or a place for any of it.

2048 and Omega carry the same ids, so one [`SaveWords`](../../crates/title/src/save_words.rs) table
serves them and HD/Fury (checked, applies; ported).

## What the engine does

The model is [`oag_ui::save_notice`](../../crates/ui/src/save_notice.rs): plain state over ticks,
with no thread, clock or file, so another build's writer can feed it.

- A save still running after 30 ticks (0.5 s) raises the line. It stays at least 60 ticks, then says
  saved for 60 ticks. A shorter save shows nothing. These times are chosen, not measured.
- The line is raised by the records, ghost, settings and automatic replay writers.
- A failure of those, of the race music's place, of a pilot file or of KEEP shows at once, however
  fast it was.
- A failure is asked about, with two answers, once the menus are on top with no other prompt open,
  never while something is driven. Trying again writes the same data; the other answer and Escape
  leave it. A failure at quit is only logged.
- The disc's words are used where the booted title has them (the table above); settings, replay, pilot
  and KEEP failures have no disc wording, and a title with none reads the project's own
  `OAG_SAVE_*` strings.
- In the menus the line stands flush in the lower right corner. Where a footer hint or the menu
  ticker reaches that corner, it stands directly above them. In a race, whose HUD has the lower
  corners, it is a tab at the top edge, centred, low enough to clear the split screen pickup icon.
  The place is chosen, not measured; it was looked at on Pulse, Pure, HD/Fury, 2048 and Omega.
- The line is part of the live window's overlay, so a headless capture never carries it.
- Writes on the frame thread (settings changed in a menu) cannot show a running line, only a failure.
  A web build writes inline, so it shows failures only.
- The campaign editor and photo mode keep their own messages.

## Testing a slow or failing save

A debug build reads three variables; a release build ignores them.

| Variable | Effect |
| --- | --- |
| `OAG_TEST_SAVE_FAIL=settings,records` | The first write of each named source fails |
| `OAG_TEST_SAVE_DELAY_MS=900` | Every writer waits before it writes |
| `OAG_TEST_SAVE_STUCK=records` | The source reads as being written for good |

## Open

- The retry of a pilot file, of KEEP and of the race music's place has no test.
- A console build draws the line with `save_notice::bounds` and `draw`; none does yet.
