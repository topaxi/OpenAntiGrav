# ADR-0108: A title may add a page row of ours to its main menu

## Status

Accepted (maintainer's request, 2026-11-29). Amends
[ADR-0066](0066-the-menu-is-the-disc-plus-mods.md) decisions 1 to 3; the rest stands.

## Context

ADR-0066 makes a title's top level its disc's own rows, and puts every row of ours in the
built-in `oag-extras` mod. BENCHMARK and LICENCES are ours. Pulse's disc has an
`FE_EXTRAS` row with nothing built behind it, so both sit on a page of ours behind it.
Pure's disc has no such row, and its flat list showed both inline. The maintainer asked for
Pure to hold them behind EXTRAS, as Pulse does.

A row attached by a mod cannot do this. The EXTRAS page's BENCHMARK and LICENCES count as
present (`only_if_missing`) only when the page is reachable before any mod merges, so an
EXTRAS row from `oag-extras` would show both twice. The mod format also has no way to say
which titles a row is for, and "flat list" would take in 2048.

## Decision

1. `oag_title::MainMenu::added_rows` names rows of `assets/ui/menu.toml`'s `main` page that
   a title shows after its disc's rows although the disc authors none. It is per-title data
   ([ADR-0058](0058-per-title-behaviour-is-title-data-with-provenance.md)), and chosen, not
   measured.
2. `MainMenu::rows` stays the disc's list, whole, so the ground truth is unchanged.
3. Pure adds `extras`. No other title adds a row.

## Consequences

- A title's top level is its disc's rows, then the rows it adds, then what mods attach.
- A screen that has to show only the original reads `rows`, or draws the disc's screen
  (`--menu-page pure-main`).
- 2048 keeps BENCHMARK and LICENCES under OPTIONS: its disc has an `FE_EXTRAS` tile, which is
  where they would belong, as on Pulse.
