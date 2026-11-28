---
status: re-first
titles: [omega]
updated: 2026-11-28
summary: "Omega Language Selection: the band sits low in a window and the browser, not in --screenshot; cause open"
---

# The language picker's band sits low in a window

## Open

- On Omega's Language Selection the selected row's translucent band is drawn between
  `English` and `Français` in a desktop window (Xvfb, lavapipe, `--no-audio`) and in the
  web build, while `--screenshot --until "Language Selection"` of the same binary and
  package draws it on `English` (2026-11-28, main 8ca1511de plus the web package lane,
  which changed no front-end drawing). Not looked into: why the two paths differ.
- The band is `Frontend::language_band` (`crates/ui/src/frontend/rows.rs`), placed from
  `row_ink`; what each path hands it is the first thing to compare.
- Omega's picker also lists `Portugus` and `portuguesebr` where the headless HD picker
  lists `Português` and `Português (Brasil)`. Not looked into.
- HD in a window was not checked.

## Next Steps

1. Screenshot HD's and Omega's picker in a window and headless, then compare what
   `language_band` is handed on each path.
