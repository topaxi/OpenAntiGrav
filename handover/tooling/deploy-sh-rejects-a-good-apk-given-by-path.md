---
status: ready-to-wire
titles: [all]
updated: 2026-12-04
summary: "just deploy android FILE can reject a good APK: grep -q under pipefail SIGPIPEs unzip, reported as no AndroidManifest.xml"
categories: [tooling]
size: S (90)
difficulty: easy (90)
---

# `just deploy android <apk>` rejects a good APK

## Open

`scripts/deploy.sh`, `validate_artifact`: `unzip -l "$f" | grep -q ' AndroidManifest.xml$'` under
`set -o pipefail`. `grep -q` exits at the first match, `unzip` then dies of SIGPIPE (141) and the
pipeline reads as no match. Seen 2026-12-04 on a 32.6 MB, 167-line listing: `unzip` returned 141
in 6 of 6 `bash -c` runs and the recipe failed both times it was tried. The forms that build
(no argument, a revision) do not call the check.

Workaround: `scripts/deploy-to-android.sh --serial S --apk FILE`.

## Next Steps

1. Read the whole listing before matching (for example `grep ... >/dev/null` instead of `-q`),
   and look for the same shape in the other deploy checks.
