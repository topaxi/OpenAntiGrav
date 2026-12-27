# ADR-0136: A picture inside an original's program is read from the player's disc

## Status

Accepted (2026-12-27).

## Context

Some pictures exist only inside an original's program. Wipeout Pure's save icon is one: no file
of the disc's archives holds it, `PSP_GAME/SYSDIR/BOOT.BIN` does
([`save-notice.md`](../../ui/save-notice.md), "The icon"). The rule that nothing is copied out of
an executable would leave our own drawing in its place.

## Decision

Picture data that exists only inside an original's program may be read from the player's own
disc at run time, under all of these:

- data only: palettes and texels, never code;
- only the bytes of the picture are read, by a ranged read;
- they are checked against a hash before use, so a disc that does not match is not used;
- our own drawing stands in when the read or the check fails, and the loader report says so;
- nothing of it is committed: no texels, no palette bytes and no picture, also not in tests or
  documentation. Offsets and hashes are.

It lifts the rule for this case alone. Every new picture read this way is a title's data naming a
path, offsets and a hash (`oag_title::save_icon::ProgramPicture`).

## Alternatives

Our own drawing: not what the player's disc shows. Reading another title's disc for the same
pixels: a title then depends on a disc the player may not own.

## Consequences

A pressing with other offsets draws our own until its offset is added. A release where the
program is encrypted (`EBOOT.BIN` here) gives nothing.
