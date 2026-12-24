---
status: ready-to-wire
titles: [all]
updated: 2026-12-25
summary: "Our own UI text: french.toml lacks 301 and german.toml 153 of 864 ids; English literals are duplicated in hints.rs and wording.rs"
difficulty: medium (30)
kind: debt
---

# Our own UI strings: French and German gaps, and duplicated English literals

The strings we add (menu rows, loading words, key hints) come from
`assets/ui/strings/<language>.toml`, merged over the disc's table by `oag_game::strings`.
`just check-strings` gates that every id resolves in `english.toml` (864 ids).
`portuguesebr.toml` is complete (its review is [portuguese-br-review.md](portuguese-br-review.md)).

## Open

- **`french.toml` names 301 ids and `german.toml` 153 ids under `[untranslated]`**, so those show
  English. A gap may be filled by machine translation marked `human = false`.
- **`SIDESHIFT` has no settled French term** (`OAG_CONTROLS_SIDESHIFT`). Check it against a real
  French Wipeout release.
- **`english.toml` repeats every `OAG_HINTS_*` and `OAG_LOADING_*` literal that
  `crates/game/src/app/hints.rs` and `crates/game/src/loading/wording.rs` also carry as fallback**,
  and the table wins. A correct edit to one side alone goes unnoticed.

## Next Steps

1. Make `hints.rs` and `wording.rs` take their English fallback from `strings::built_in`, so there
   is one copy.
2. Fill the French and German gaps.

Screenshot traps: `pulse-psp-eu.chd` has no English plugin, so an English capture needs the USA
disc; a scratch `XDG_CONFIG_HOME` with a `settings.toml` naming `language` picks a language.
