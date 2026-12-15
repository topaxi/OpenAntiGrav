# oag-install

Puts a game file where the search path reads it. It plans (how much room the
copy needs, how much is free, whether a move is a rename on the same volume),
then copies or moves under a staging name in the target folder, hands the
staged files to the caller's recogniser and only then renames them into place.
The original is removed last, and only for a move. A cancelled or failed run
leaves the original as it was and nothing in the folder that could be taken for
a game.

It knows no title and no format: what counts as a game is the caller's
`accept` closure. A file arrives through the `Source` trait, so a platform whose
files are not paths (Android's document picker) supplies a reader of its own.
Std plus `fs4` for the free-space query; a leaf.
