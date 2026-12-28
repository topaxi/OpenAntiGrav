# ADR-0139: A track file may move its collision

## Status

Accepted (2026-12-28). Supersedes one clause of
[ADR-0076](0076-a-track-file-carries-its-art-as-an-optional-section.md) decision 10, "Visual only
in 1.x. Collision, pads and the spline never move". The rest of that decision stands, and so does
the clause for pads and the spline.

## Context

A track file could move its pictures and the sun. A lift, a gate or a sliding floor needs collision
that moves with the picture, and that is simulation state: it has to be the same on every machine,
in a replay and after a rewind. No original moves a collider
([moving-collision.md](../../physics/moving-collision.md#what-the-originals-ship)), so nothing
here follows one.

## Decision

1. **One glTF animation moves both.** A channel may target a collision node as well as an art mesh.
   The colliders' keys are kept apart from the art in the model (`Track::movers`), because the
   simulation never reads the art.
2. **Floors and walls move.** Mag floors, reset surfaces, pads, triggers, the start and the line do
   not. Their volumes are used by rules, by the pad sweep and by the opponents as fixed places.
3. **They move and turn, by `LINEAR` keys, and keep their size.** A `STEP` would put a wall inside a
   craft.
4. **No point goes faster than 120 units a second**, the speed the contacts were tried at in every
   class of every title. At most 64 colliders move, because every query asks each.
5. **A loop ends where it began**, or it is refused.
6. **A place is a function of the race's tick and the animation's start alone.** A trigger's channel
   starts one (`oag_on`). While it runs, another start is ignored. After it ends it plays again if
   it ended where it began, else it has played its one time.
7. **The author decides two things.** For each floor, whether it takes a craft along (`oag_carries`,
   default true). For the track, what happens to a craft that a part leaves no room
   (`track.trapped`, `put_back` by default, or `destroyed`).
8. **What breaks a rule is refused when the file is read**, with the object's own name and what to
   change. The Blender add-on refuses it at the export with the same words.

## Alternatives

- *A second file or table for the motion.* The author would keep two animations in step by hand.
- *Slowing a part that is too fast.* The picture would then leave its collision, or the author's
  timing would change without a word.
- *Any speed, with more steps a tick.* It costs every race with a moving part, for a wall nobody
  can react to: 120 units a second crosses a road in a third of a second.
- *Moving pads.* Wanted for a lift, and left for later: a pad is a fixed box in the pad sweep, the
  mode rules and the opponents' plans.

## Consequences

- A reader from before this refuses such a file by its transformed node. It does not race it wrong.
- Collision in the file is no longer all in world space. Whoever reads `Track::nodes` for a map or a
  viewer calls `Track::stand_still` first.
- A file without moving collision is byte for byte what it was.
- The limits are chosen, not measured. A track that needs a faster wall has no way round them.
