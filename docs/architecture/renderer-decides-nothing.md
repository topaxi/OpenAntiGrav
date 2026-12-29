# The renderer draws what it is told and decides nothing

A race rule (what a mode paints, which hull a slot flies, what a shield or an
effect depends on) is decided in a shared crate that every build links, and the
drawing code receives the answer. The console ports link only part of the
desktop's drawing code, so a rule that lives there is either missing on a console
or copied into it, and the copies drift.

So:

- A crate that draws takes data: a paint per slot, an entry name, a flag. It does
  not match a race mode or read a title's race rules to find one.
- A rule both a simulation and a picture need (a hull picks the muzzle and the
  mesh) has one function, in a crate or module that no feature gates away.
- A console port copies only for a console limit, listed with its reason in
  [`console-targets.md`](console-targets.md).

## The ratchet

`just check-render-rules` (`scripts/check-render-rules.py`) counts, per file, the
lines that match a race mode variant or read `title.race.` in the drawing crates
and in the console ports. A file may drop and never grow, and a new file may have
none. The number falls as rules move out.

It cannot see a rule written as a method call on a mode or as a trigger with no
mode in it (a camera's station choice, an effect's envelope). Those are found by
review.
