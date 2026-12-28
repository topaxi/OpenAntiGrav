---
status: parked
titles: [all]
updated: 2026-12-28
summary: "A website button opens the game, which asks, downloads and installs a mod, circuit or skin. Designed, not started."
size: M (50)
difficulty: medium (50)
---

# Website links that install into the game

A mod, circuit or skin on the website gets a button that opens the game, which shows what it is,
asks, downloads and installs it.

## Settled

- **The link names an item, never an address:** `openantigrav://install/<kind>/<name>`. The game
  looks the name up in a list the website serves (name, author, size, SHA-256, file address), so
  another site's link cannot make it fetch an arbitrary file. The plain download stays beside the
  button: without the game the link does nothing.
- **The game asks before it downloads**, checks the hash, and never installs during a race.
- **Android share target too** (`ACTION_SEND` for PNG, zip and octet-stream, which is what Android
  calls a `.oagmod`). Not `VIEW` for zip or PNG files: the game would be offered for every one.
- **`https://` links (App Links) wait for the website's final domain.** Installed apps know only the
  host they were built with, and it is `openantigrav.pages.dev` today. They work by path
  (`pathPrefix="/install/"`, `/.well-known/assetlinks.json` per host), so no file domain is needed;
  the link goes to a page that also serves people without the game.

## Open

- The game has no HTTP download code. `oag-install` places a file once it is there; the launcher
  already takes mod archives by their contents (`docs/tools/mods.md`).
- A circuit is several files, so it travels as a zip. Whether the launcher takes one that is not
  inside a mod is not checked.
- Release, nightly and dev builds side by side: one scheme makes Android ask which to open; a
  scheme per build (`openantigrav-nightly`) needs a button each.
- Whether the browser hands over a link to the site it is already on: try on a phone before
  choosing between a path and a subdomain.
- Player-facing words, for approval before they are built.
- The list has to stay at its old address after a domain move, for games already installed.

## Next Steps

1. Android: the scheme's `intent-filter` in `scripts/build-apk.sh` on the existing `singleTask`
   activity (so a running game gets `onNewIntent`), the share target, download, question, install.
2. Website: the list and the button on the mods page.
3. Linux (`MimeType=x-scheme-handler/openantigrav;`, `Exec=oag-game --open %u`) and Windows
   (`HKCU\Software\Classes\openantigrav`), where the AppImage and the zip register themselves.
4. macOS and iOS.
