---
status: blocked-maintainer
titles: [all]
updated: 2026-12-25
summary: "Web shader smoke: CLAUDE.md command line to add; Firefox local only, WebKit unchecked, NVIDIA headless draws white"
---

# The web shader smoke test: what is left

`just check-web-shaders` creates every WGSL module the web build emits in a headless Chromium and
fails on a compile error; the `web-shaders` CI job runs it on Chrome stable and beta. The record is
[web.md](../../docs/tools/web.md), "The shader smoke test" and "Shaders".

## Open

- **Add to the CLAUDE.md command list** (the maintainer's file):
  `just check-web-shaders # every WGSL module the web build emits, created by a real browser's compiler on a CPU adapter; skips loudly with no Chromium (scripts/check-web-shaders.py)`.
- **Firefox is local-only.** It accepts all 44 modules (so its naga and Tint
  differ) but gave no adapter under lavapipe on this machine, so a GPU-less
  runner cannot run it. `just check-web-shaders --browser all` on a machine
  with a GPU. A runner with a GPU, or a Firefox that accepts lavapipe, would
  close it.
- **Safari / WebKit's compiler is unchecked.** Nothing here shows a WebKit
  with WebGPU headless on Linux; a macOS runner with Safari 26 would.
- **Module creation is not pipeline creation.** A bind group layout that
  disagrees with a shader, an `override` given a bad value or a missing limit
  still needs a race. Creating each pipeline against its layout in the browser
  would need the engine's own pipeline descriptors, i.e. the web build itself;
  a headless race walk is the existing path (`scripts/web-screenshot.py`).
- **Tint stops at the first uniformity error per module.** A red run can hide
  a second; the three fixed here showed one at a time.
- **Headless Chromium on an NVIDIA card draws white.** It gives blank screenshots from the front end on; the Intel iGPU
  draws (`VK_ICD_FILENAMES=.../intel_icd.json`). No page error; not
  investigated.

## Next Steps

1. Add the CLAUDE.md line.
2. Decide whether a WebKit runner is worth it (a macOS job, Safari 26).
