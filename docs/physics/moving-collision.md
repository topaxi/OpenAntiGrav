# Collision that moves

No original moves a collider (below), so this is the engine's own. A world can hold parts that
move: a lift, a gate, a sliding wall. The queries answer for them; no circuit has one yet, because
a track file cannot say so.

## What the originals ship

Collision that stands still, on every title:

- 2048 and Omega: one triangle list per circuit in world space, with no transform, node or
  animation field, in all 38 files of each ([2048-collision.md](../formats/2048-collision.md)).
- Pulse: every collision node sits at the root with an identity transform
  ([collision.md](../formats/collision.md)).
- HD and Fury, 2048 with both packs, and Omega: of the 221 collision nodes in the 169 `track*.vex`
  files under their `environments` directories, none hangs under an `Anim Transform` (`0x3c0`).
  Read 2026-12-28 with `oag-view --nodes`, walking each collision node's parents to the root.
  Confidence 95.

## The two halves of a world

`oag_physics::CollisionWorld` is a still half behind an `Arc` and an optional moving half behind
another. A race holds the world by value, so a query takes one pointer step to the triangles.
A snapshot copies two pointers. Moving the parts replaces the moving half alone, so a snapshot
keeps the places it was taken with.

A part keeps its triangles and their tree in its own space, and the ray is taken into that space:
nothing is rebuilt when a part moves. Its colliders are numbered after the still ones, and a tie
goes where the title's order says (`Tie`), so the order of hits is fixed.

## Where a part stands

`Path::place` is a function of the ticks since the part's start, and nothing else. A replay, a
rewind and another machine therefore get the same place from the same tick.

- Positions blend linearly. Turns blend component by component, the short way round, and are
  brought back to length one: `sqrt` and arithmetic, no trigonometry.
- An animation's length is rounded to whole ticks and a repeat wraps in ticks, so every round is the
  first one to the bit. The keys are read at the share of the length, so the last key is reached.
- A part's speed at a point is that point's way since the last tick
  (`CollisionWorld::velocity_at`).

## The feature

The moving half and its check are behind `oag-physics`'s `moving-parts`, which `oag-raceplay`
passes on. The game and the server turn it on, because they open track files. A console build
leaves it off, and its queries ask nothing.

## What it costs a race without parts

Instructions of 900 ticks of an eight-craft race, weapons on, counted by `valgrind
--tool=callgrind` on the `dist` profile (2026-12-28), against the tree before the split:

| | Pulse | HD |
| --- | --- | --- |
| Feature off, `oag_physics::collide` | +0.00 % | +0.00 % |
| Feature off, whole tick | +0.01 % | -0.02 % |
| Feature on, `oag_physics` | +0.31 % | -0.28 % |
| Feature on, whole tick | +0.11 % | -0.18 % |

With the feature on the queries are inlined into their callers differently, so `collide` alone
cannot be compared. The `release` profile cannot answer this at all: its many codegen units move
inlining about with every edit, by several per cent.

The race's state hash at every 300th of 5,400 ticks is the same before the split, with the feature
off and with it on, on ten races over Pulse (PSP and PS2), Pure, HD, 2048 and Omega.
`moving_parts_ground_truth` pins that a part out of reach changes no tick of a Pulse or an HD race.
