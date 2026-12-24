---
status: blocked-hardware
titles: [all]
updated: 2026-12-24
summary: "The macOS app has never run on a Mac and the iOS app has never been built by its job or run on a device"
---

# The macOS and iOS apps have never run

`release.yml` has a `macos` job (`oag-game` on `macos-latest`,
`scripts/build-mac-app.sh`, [`docs/tools/macos.md`](../../docs/tools/macos.md)) and an
`ios` job (`aarch64-apple-ios`, `scripts/build-ios-app.sh`, `continue-on-error`,
not published, [`docs/tools/ios.md`](../../docs/tools/ios.md),
[ADR-0065](../../docs/architecture/adr/0065-one-mobile-crate-for-every-phone-os.md)).
Both type-check on Linux. There is no Mac and no iPhone here.

## Open

- **iOS: the job has never run** (checked with `actionlint` only). Expect link-time
  surprises (frameworks, `cc`-built `-sys` crates, FFmpeg's `make` build).
- **macOS: no passing run is recorded.** `codesign` failed on every nightly from
  2026-11-11 (the `slipstream` mod under `Contents/MacOS`). The mods now stage under
  `Contents/Resources/mods` (`docs/tools/packaging.md`, "Official mods"), unverified
  until a nightly's `macos` job passes.
- **First launch on a device.** macOS: Metal adapter, window, CoreAudio, the
  Gatekeeper wording on macOS 15 (from Apple's published behaviour, unchecked).
  iOS: Metal adapter and features, `UIApplicationMain` via winit, CoreAudio
  session, the Files-app `Documents/data/images` path, the empty launch screen.
- **macOS Finder environment.** cwd is `/` and `PATH` is minimal; the portable lookup
  resolves inside `Contents/MacOS`. Searching next to the `.app` is not implemented.
- **iOS memory.** No BC on Apple's iOS GPUs, so textures are decoded on the CPU;
  TEXTURE COMPRESSION `auto` re-encodes them as ASTC
  (`docs/rendering/texture-compression.md`), never run on an iPhone. The first race on
  a circuit still draws RGBA8. A phone may not fit a race.
- **iOS input.** No gamepad (`gilrs` has no iOS backend), no on-screen keyboard, no
  safe-area insets.
- **Signing and publishing.** iOS: only the free Apple ID route (AltStore) is
  documented; TestFlight needs a paid account and an upload step. The nightly does not
  include the `.ipa` (add `ios` to `nightly.yml`'s download pattern and `release`'s
  `needs` once a run is green). macOS: the signing hook (`OAG_MAC_SIGN`, rcodesign) is
  unexercised; no universal binary (`x86_64-apple-darwin` plus `lipo`).
- `cargo clippy --target aarch64-apple-ios` trips `missing_const_for_thread_local` in
  `oag-gpu`; the desktop gate does not.

## Next Steps

1. Run both jobs once and read their logs.
2. Sideload the `.ipa` (ios.md, "Signing and installing"); have someone with a Mac
   open the macOS zip. Report the first screen.
