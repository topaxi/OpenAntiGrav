# ADR-0134: The MODS list is in load order

## Status

**Accepted** (2026-12-25). Supersedes
[ADR-0098](0098-the-mods-page-is-a-list-of-mods-and-a-detail-page.md) decision 3, "mods that are on
are listed first". Its other decisions stand.

## Context

A player can now order the mods, and of two mods that set one thing the higher one wins
([mods](../../tools/mods.md#mod-order)). ORDER on a mod's detail page shows its place, `1 OF 3`,
counted over every installed mod, on or off. A list with the mods that are on first shows
another order than that number.

## Decision

The list shows the built-in mod, then the mods in load order with the winning one on top, then the
candidates that did not open. Neither a toggle nor entering the list again moves a row.

## Alternatives considered

- **On first, load order within each half.** "The higher one wins" stays true among the mods that
  are on, but a row's place and its ORDER number differ as soon as one mod is off.
- **Count ORDER over the mods that are on only.** The number of a mod changes when another is
  switched, and a mod that is off has no place to set.

## Consequences

- Which mods are on is read from the right-hand column, no longer from the place in the list. The
  whole row of a mod that is off, name and value, is drawn faded to make up for it
  ([the MODS page](../../ui/mods-page.md#the-order)).
