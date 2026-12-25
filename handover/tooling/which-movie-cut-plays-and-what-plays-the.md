---
status: re-first
titles: [pulse]
updated: 2026-12-25
summary: "What selects which of the three 260-frame reels plays, and what plays them, is unread in the boot path"
categories: [tooling, frontend]
---

# Which of the three 260-frame reels plays, and from where

The three dev/pub reels are identified as regional cuts
([frontend-boot.md](../../docs/architecture/frontend-boot.md#the-devpub-reel)); `--reel` plays the
European one (chosen, confidence 75).

## Open

- What selects the cut. The disc's region does not: Pure's USA disc ships the same three.
- Where the reel is played at all: it is not opened during boot.
- Their filename: no name produces hashes `b1ba72c3`, `41fbd22f`, `3d2c85f8`, and no XML names
  `IntroMovie1`'s movie
  ([frontend-video.md](../../docs/ghidra/functions/psp-pulse-usa/frontend-video.md), "Not
  determined").

## Next Steps

1. Read where `IntroMovie1`'s state gets its filename.
