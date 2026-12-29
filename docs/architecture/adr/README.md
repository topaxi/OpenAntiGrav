# Architecture decision records

An ADR records a decision that was hard to make and would be expensive to
revisit: the context at the time, what was chosen, what was rejected, and what
it costs.

ADRs are **immutable**. When a decision changes, write a new ADR that supersedes
the old one, and mark the old one superseded. The point is that a reader can
reconstruct why the codebase is the way it is, including the parts that turned
out to be wrong.

| ADR | Title | Status |
| --- | --- | --- |
| [0001](0001-rust-workspace-and-wgpu.md) | Rust workspace and wgpu | Accepted |
| [0002](0002-determinism-model.md) | Determinism model | Accepted |
| [0003](0003-no-ecs.md) | Plain data-oriented world, no ECS | Accepted |
| [0004](0004-asset-pipeline.md) | Load from originals, normalise per platform | Accepted |
| [0005](0005-ghidra-conventions.md) | Ghidra naming and documentation conventions | Accepted |
| [0006](0006-no-copyrighted-content.md) | No copyrighted content in the repository | Accepted |
| [0007](0007-fixed-timestep-vs-original.md) | Keep a fixed timestep, and diverge from the original | Accepted |
| [0008](0008-av1-movie-cache.md) | Cache movies as lossless AV1, and decode them in process | Superseded by [ADR-0105](0105-movies-decode-in-process-as-they-play.md) |
| [0009](0009-multi-game-fanout.md) | Fan out to other games by verified layer, not by date | Accepted; the no-abstraction-at-n=1 item superseded by [ADR-0022](0022-title-packages.md) |
| [0010](0010-movie-decode-thread.md) | Decode movie frames on a worker thread, one per movie | Accepted |
| [0011](0011-authored-pvs-before-frustum-culling.md) | Cull with the track's authored PVS, before the view frustum | Accepted; placement and padding rules superseded by [ADR-0014](0014-authored-section-placement.md) |
| [0012](0012-wgsl-upscalers-not-native-fidelityfx.md) | Port the FSR upscalers to WGSL rather than driving the native SDK | Accepted |
| [0013](0013-anti-aliasing-architecture.md) | Separate anti-aliasing by class, and gate spatial passes against the upscaler by render scale | Accepted; its row shape superseded by [ADR-0041](0041-one-row-for-what-resolves-the-frame.md), its 4x-only MSAA by [ADR-0114](0114-msaa-levels-are-the-adapters.md) |
| [0014](0014-authored-section-placement.md) | Place draw calls by their authored section group, and pad with bits, not masks | Accepted; union rule refined by [ADR-0015](0015-ordered-visible-set-union.md) |
| [0015](0015-ordered-visible-set-union.md) | Order the visible-set union, and never rejoin authored alternatives | Accepted |
| [0016](0016-platform-native-h264-decode.md) | Platform-native H.264 decode as an accelerated path, on Linux first | Superseded by [ADR-0017](0017-gstreamer-native-video.md) |
| [0017](0017-gstreamer-native-video.md) | GStreamer for platform-native H.264 decode, not a hand-rolled `libva` decoder | Superseded by [ADR-0105](0105-movies-decode-in-process-as-they-play.md) |
| [0018](0018-audio-mixer-architecture.md) | Own the mixer, and treat cues as a per-tick output | Accepted |
| [0019](0019-atrac3plus-out-of-process.md) | Decode ATRAC3+ out of process, into the movie cache | Superseded by [ADR-0101](0101-libavcodec-decodes-every-disc-codec-in-process.md) where `libavcodec` is linked (its movie clock rule stands); still the fallback |
| [0020](0020-gamma-authoritative-colour-space.md) | Gamma is the authoritative colour space; nothing linearises | Accepted |
| [0021](0021-region-independent-dlc.md) | Mount downloadable content independently of region | Accepted |
| [0022](0022-title-packages.md) | Title packages, and title as a data axis rather than a code axis | Accepted; supersedes [ADR-0009](0009-multi-game-fanout.md) item 3; item 4 partly superseded by [ADR-0023](0023-boot-sequence-as-title-data.md) |
| [0023](0023-boot-sequence-as-title-data.md) | The boot sequence is a measured table per title | Accepted; supersedes [ADR-0022](0022-title-packages.md) item 4 in part |
| [0024](0024-in-process-codecs-and-ffmpeg-as-a-last-resort.md) | Decode in process where a light library exists; `ffmpeg` is the last resort | Accepted; narrows [ADR-0019](0019-atrac3plus-out-of-process.md) to ATRAC3+; its `ffmpeg` category is superseded for ATRAC3+ and Bink audio by [ADR-0101](0101-libavcodec-decodes-every-disc-codec-in-process.md) |
| [0025](0025-a-boot-chain-carries-its-provenance.md) | A boot chain carries its provenance: measured, or only declared | Accepted; narrows [ADR-0023](0023-boot-sequence-as-title-data.md) |
| [0026](0026-hd-authored-lighting-is-linear.md) | Wipeout HD's authored lighting is computed in linear light | Accepted; narrows [ADR-0020](0020-gamma-authoritative-colour-space.md) |
| [0027](0027-three-mix-buses.md) | Three mix buses and a master row, split on the original's own lines | Accepted; supersedes [ADR-0018](0018-audio-mixer-architecture.md)'s two-bus item |
| [0028](0028-camera-motion-blur-first.md) | Ship camera-reprojection motion blur first, under the strength row the full design specified | Accepted as the stepping stone; technique superseded by [ADR-0030](0030-velocity-buffer-motion-blur.md) |
| [0029](0029-primer-capture-and-craft-focus-mask.md) | A capture renders a primer frame, and the craft are masked out of the camera blur | Accepted; the focus mask superseded by [ADR-0030](0030-velocity-buffer-motion-blur.md), the primer capture and cap stand |
| [0030](0030-velocity-buffer-motion-blur.md) | The velocity buffer lands - measured per-draw motion replaces camera reprojection and the focus mask | Accepted; supersedes [ADR-0028](0028-camera-motion-blur-first.md)'s technique and [ADR-0029](0029-primer-capture-and-craft-focus-mask.md)'s mask |
| [0031](0031-wait-briefly-for-the-mixer-lock.md) | The audio callback waits out a held mixer lock, and ramps the buffer it still loses | Superseded by [ADR-0032](0032-render-ahead-into-a-ring.md); its ramps stand |
| [0032](0032-render-ahead-into-a-ring.md) | A thread renders ahead into a lock-free ring and the callback only copies out | Accepted; supersedes [ADR-0031](0031-wait-briefly-for-the-mixer-lock.md) and [ADR-0018](0018-audio-mixer-architecture.md)'s `Output` shape |
| [0033](0033-external-key-material-for-decryption.md) | External key material lives under `data/keys/`, gitignored, and its absence is never an error | Superseded by [ADR-0116](0116-no-decryption-of-pure-dlc.md) (2026-12-15) |
| [0034](0034-a-race-may-open-two-titles-at-once.md) | A race may open two titles at once; nothing dispatches through either | Accepted; clarifies [ADR-0022](0022-title-packages.md); weapon tuning superseded by [ADR-0112](0112-a-cross-disc-race-takes-its-weapons-from-the-crafts-title.md), flight by [ADR-0113](0113-a-cross-disc-race-flies-its-craft-by-the-crafts-title.md) |
| [0035](0035-a-craft-pick-may-fall-back-to-a-title-that-reships-the-same-roster.md) | A Race Remix craft pick may fall back to a title that reships the same roster | Accepted |
| [0036](0036-ui-composites-at-presentation-resolution.md) | The UI composites at presentation resolution | Accepted; its seam item superseded by [ADR-0038](0038-a-stage-with-no-scene-draws-at-presentation-resolution.md) |
| [0037](0037-dynamic-resolution-varies-a-viewport-not-an-allocation.md) | Dynamic resolution varies a viewport, not an allocation | Accepted |
| [0038](0038-a-stage-with-no-scene-draws-at-presentation-resolution.md) | A stage with no scene draws entirely at presentation resolution | Accepted; supersedes [ADR-0036](0036-ui-composites-at-presentation-resolution.md)'s seam item |
| [0039](0039-camera-jitter-post-multiplies-onto-the-view-projection.md) | Camera jitter post-multiplies onto the view-projection, after the frustum and the motion snapshot | Accepted |
| [0040](0040-the-dynamic-resolution-budget-is-a-share-of-a-frame.md) | The dynamic-resolution budget is a share of a frame, not a measured frame | Accepted; its budget formula superseded by [ADR-0042](0042-the-dynamic-resolution-budget-subtracts-what-it-can-measure.md) |
| [0041](0041-one-row-for-what-resolves-the-frame.md) | One row for what resolves the frame, and MSAA on an axis of its own | Accepted; supersedes [ADR-0013](0013-anti-aliasing-architecture.md)'s row shape; its MSAA values superseded by [ADR-0114](0114-msaa-levels-are-the-adapters.md) |
| [0042](0042-the-dynamic-resolution-budget-subtracts-what-it-can-measure.md) | The dynamic-resolution budget subtracts what it can measure | Accepted; supersedes [ADR-0040](0040-the-dynamic-resolution-budget-is-a-share-of-a-frame.md)'s budget formula |
| [0043](0043-hd-bloom-joins-the-scalable-budget.md) | `hd_bloom` joins the scalable budget | Accepted; extends ADR-0042 |
| [0044](0044-the-residual-is-a-learned-upper-bound.md) | The residual is a learned upper bound, not a constant | Accepted; extends ADR-0042 and ADR-0043 |
| [0045](0045-fsr3-splits-into-a-scaled-and-a-presented-reading.md) | FSR 3.1 is timed in two halves, and only one of them is fixed | Accepted; extends ADR-0042 |
| [0046](0046-test-referenced-traces-are-tracked-in-git.md) | A trace a test names is tracked in git | Accepted; narrows ADR-0006 for one file class |
| [0047](0047-database-state-beyond-names-is-captured-not-replayed.md) | Database state beyond names is captured, not replayed | Accepted; extends ADR-0005 |
| [0048](0048-eu-is-the-psp-pulse-re-target-of-record.md) | `psp-pulse-eu` is the Ghidra target of record; `psp-pulse-usa` corroborates | Accepted |
| [0049](0049-race-records-are-a-chosen-schema-captured-outside-the-tick.md) | Race records are a chosen schema, captured outside the tick, at two sites | Accepted |
| [0050](0050-format-crates-split-by-format-family.md) | Format crates split by format family, and why that is not the console axis | Accepted; extends ADR-0022 |
| [0051](0051-the-composition-root-splits-below-itself.md) | The composition root splits below itself, and the build-time argument does not survive a second time | Accepted; extends ADR-0050 |
| [0052](0052-world-and-race-tick-widen-to-n-players.md) | `World` and `Race::tick` widen to N players ahead of split screen, multi-window or network play | Accepted; extends ADR-0003 |
| [0053](0053-screen-filters-are-loadable-wgsl-after-the-composite.md) | Screen filters are loadable WGSL files, run after the UI composites and before the grade, per title | Accepted; extends ADR-0036 and ADR-0041; its one-strength-for-every-preset item superseded by [ADR-0097](0097-a-screen-filter-that-moves-pixels-runs-at-full-strength.md) |
| [0054](0054-a-touch-front-end-is-a-second-axis-not-a-menuskin-variant.md) | A touch front end is a second axis on `FrontEnd`, not a `MenuSkin` variant | Accepted; extends ADR-0022 |
| [0055](0055-replays-are-inputs-and-a-ghost-is-poses.md) | Replays are inputs and hashes, and a ghost is drawn from poses | Accepted; opens M7, creates `oag-replay`; its full-race viewer paragraph, whole-race pose track and "recording is optional" superseded by [ADR-0087](0087-a-replay-and-photo-mode-share-one-timeline.md) |
| [0056](0056-a-render-side-port-of-the-particle-generator.md) | A render-side port of the original's particle generator | Accepted; `oag_fx::ranrot`, render-only |
| [0057](0057-the-workspace-after-the-2026-10-05-splits.md) | The workspace after the 2026-10-05 splits | Accepted; extends ADR-0051, supersedes ADR-0050's `.pob` placement |
| [0058](0058-per-title-behaviour-is-title-data-with-provenance.md) | Per-title behaviour is `Title` data with provenance, never a title comparison | Accepted; narrows [ADR-0022](0022-title-packages.md) item 4, extends [ADR-0025](0025-a-boot-chain-carries-its-provenance.md) |
| [0059](0059-render-shaders-are-wesl-compiled-to-wgsl-at-build-time.md) | Render shaders may be WESL, compiled to plain WGSL at build time | Accepted after a trial in `oag-mesh` and `oag-post` |
| [0060](0060-every-render-crate-shader-is-wesl-with-one-shared-module-set.md) | Every render-crate shader is WESL, with one shared module set | Accepted; supersedes ADR-0059 convention 5 |
| [0061](0061-two-asset-layers-around-the-disc.md) | Two asset layers around the disc: a player override and a project fallback | Accepted; extends [ADR-0021](0021-region-independent-dlc.md) |
| [0062](0062-unity-content-is-a-generic-reader-with-a-content-layer-on-top.md) | Unity content is a generic reader with a content-specific layer on top | Accepted; relates to [ADR-0061](0061-two-asset-layers-around-the-disc.md) |
| [0063](0063-the-own-track-format-is-glb-plus-a-toml-manifest.md) | This project's own track format is a glTF binary plus a TOML manifest | Accepted; builds on [ADR-0062](0062-unity-content-is-a-generic-reader-with-a-content-layer-on-top.md) |
| [0065](0065-one-mobile-crate-for-every-phone-os.md) | One mobile crate holds the glue for every phone OS | Accepted; the entry points stay in `oag-game` |
| [0066](0066-the-menu-is-the-disc-plus-mods.md) | The main menu is each title's own, plus rows that mods attach | Accepted; a mod is a folder, `.zip` or `.oagmod`, our own rows are the built-in `oag-extras`; decision 4 superseded for declarative content by [ADR-0082](0082-a-mod-owns-pages-settings-queries-and-one-launch-action.md) and for wasm screens by [ADR-0080](0080-a-wasm-mod-may-own-a-screen-and-save-a-small-blob.md); decisions 1 to 3 amended by [ADR-0108](0108-a-title-may-add-a-page-row-of-ours-to-its-main-menu.md) |
| [0067](0067-a-multi-window-race-is-one-device-and-one-submission-per-window.md) | A multi-window race is one device and one submission per window | Accepted; a window per person, closing a seat window hands it to the AI, desktop only |
| [0068](0068-a-window-holds-a-list-of-seats.md) | A window holds a list of seats | Accepted; amends 0067: a window is one seat or a split of several, `--windows` deals people, `--window-seats` spells them |
| [0069](0069-remote-craft-are-predicted-in-one-timeline-and-corrected-on-a-threshold.md) | Remote craft are predicted in one timeline and corrected on a threshold | **Proposed**, not accepted: the S24 cost, weapons and an analog human stream are open |
| [0070](0070-the-network-transport-is-webtransport.md) | The network transport is WebTransport | Accepted for the maintainer's decision (WebTransport, UDP only if it fails); the crate, certificate pinning and inputs-not-state wire are **Proposed**; decision 3 superseded for a lobby with certificate files by [ADR-0122](0122-a-lobby-may-present-a-certificate-authoritys-certificate.md) |
| [0071](0071-weapons-are-predicted-simulation-with-a-discrete-state-correction-trigger.md) | Weapons are predicted simulation, with a discrete-state correction trigger | **Proposed** (2026-10-19); answers ADR-0069 condition 2; first consequence superseded by [ADR-0109](0109-a-network-single-race-takes-the-hosts-weapons-pick.md) |
| [0073](0073-an-unreachable-resolution-target-falls-to-the-floor.md) | An unreachable resolution target falls to the floor | **Proposed** (2026-10-19); supersedes ADR-0042's hold-when-unreachable half |
| [0074](0074-curated-screenshots-may-be-published-no-content-may-be-shipped.md) | Curated screenshots may be published, game content may not be shipped | Accepted (2026-10-20); adds a publishing permission beside ADR-0006, which stands |
| [0075](0075-dynamic-resolution-sheds-the-blur-gather-before-pixels.md) | Dynamic resolution sheds the blur gather before pixels | **Proposed** (2026-10-25); a second, discrete controller output beside ADR-0040/0042/0044/0073, which stand |
| [0076](0076-a-track-file-carries-its-art-as-an-optional-section.md) | A track file carries its art as an optional section | **Proposed** |
| [0077](0077-a-custom-campaign-compiles-to-the-titles-own-grid.md) | A custom campaign is a mod file that compiles to the title's own grid | Accepted |
| [0078](0078-a-mod-is-turned-off-by-id-live-and-the-built-in-never.md) | A mod is turned off by id, live, and the built-in never | **Proposed**; its LAN-fingerprint consequence amended by [ADR-0083](0083-official-mods-are-a-public-folder-and-the-fingerprint-counts-race-changers.md); its decision 6 superseded by [ADR-0098](0098-the-mods-page-is-a-list-of-mods-and-a-detail-page.md) |
| [0079](0079-extensions-are-sandboxed-webassembly-guests-behind-two-worlds.md) | Extensions are sandboxed WebAssembly guests behind two worlds: a sim world of copies in and bounded commands out, and a HUD world that reaches no state | **Proposed** |
| [0080](0080-a-wasm-mod-may-own-a-screen-and-save-a-small-blob.md) | A WebAssembly mod may own a screen in a third, frontend world and save one small blob; supersedes ADR-0066 decision 4 for wasm screens only | **Proposed** |
| [0081](0081-screen-layouts-are-files-and-a-track-may-carry-its-loading-screen.md) | Screen layouts are files (`screen-layout.tosd`, a split HUD or a loading screen), and a track may carry its own loading screen in its manifest | **Accepted** |
| [0082](0082-a-mod-owns-pages-settings-queries-and-one-launch-action.md) | A mod owns pages, settings, queries and one launch action | **Accepted** (2026-11-02); supersedes ADR-0066 decision 4 for declarative content, ADR-0080 stays for wasm screens |
| [0083](0083-official-mods-are-a-public-folder-and-the-fingerprint-counts-race-changers.md) | Official mods are a public folder, and the fingerprint counts only mods that change a race | **Accepted** (2026-11-02); amends ADR-0078's LAN-fingerprint consequence; decision 4's join consequence superseded by [ADR-0103](0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md) |
| [0084](0084-the-target-is-held-to-what-the-display-shows.md) | The resolution target is held to what the display shows | **Accepted** (2026-11-04); replaces ADR-0044's "cannot ask a surface" premise |
| [0085](0085-comparison-originals-live-in-a-private-repository.md) | Comparison originals live in a private repository | **Accepted** (2026-11-05); extends ADR-0074 |
| [0086](0086-a-lead-session-may-push-to-the-private-repository.md) | A lead session may push to the private repository | **Accepted** (2026-11-05); replaces point 5 of ADR-0085 |
| [0087](0087-a-replay-and-photo-mode-share-one-timeline.md) | A replay and photo mode share one `Timeline` over a copy of the race, built from keyframes in memory | **Accepted** (2026-11-07); supersedes ADR-0055 for the full-race viewer, the whole-race pose track and recording by default only |
| [0088](0088-the-replay-viewer-and-photo-mode-switch-both-ways.md) | The replay viewer and photo mode switch both ways at a tick the player chose | **Accepted** (2026-11-08); departs from ADR-0087 decision 5 for photo mode alone; holds the binding plan for shared keys, triggers and the right stick |
| [0089](0089-a-mod-may-ship-turned-off.md) | A mod may ship turned off | **Proposed** (2026-11-03); amends ADR-0078's "on until named" and ADR-0083's "enabled unless named" |
| [0090](0090-a-title-package-may-depend-on-the-title-it-inherits-from.md) | A title package may depend on the title it inherits from | **Accepted** (2026-11-11); amends ADR-0022's independent-tables reading (Omega -> HD, never the reverse or a cycle) |
| [0091](0091-a-modded-race-records-its-inputs-and-its-header-names-the-modules.md) | A modded race records its inputs and its header names the modules | **Accepted** (2026-11-16); supersedes ADR-0087 decision 7's "modded races record nothing" and the phase-2 "no replay" rule of ADR-0079 |
| [0092](0092-a-player-hosted-race-is-a-room-whose-owner-runs-the-race-host.md) | A player-hosted race is a lobby room whose owner runs the race host | **Proposed** (2026-11-17); version one built: an opened port probed by the lobby, a key pair per player, a ban file |
| [0093](0093-a-custom-campaign-keeps-a-bounded-run-state-and-its-mod-sets-bounded-modifiers-at-race-start.md) | A custom campaign keeps a bounded run state, and its mod sets bounded modifiers at race start | **Accepted** (2026-11-20; proposed 2026-11-19); merged after the atomic-write ADR link; narrows the README's "no replacing a disc table" row; choice screen and stats split into ADR-0094; nothing built |
| [0094](0094-a-campaign-run-offers-a-choice-between-races-and-shows-the-mods-stats.md) | A campaign run offers a choice between races and shows the mod's stats | **Proposed** (2026-11-20); split out of ADR-0093; editable until merged to `main`; nothing built |
| [0095](0095-every-file-under-the-profile-folder-is-written-atomically.md) | Every file under the profile folder is written atomically | **Accepted** (2026-11-20); one temp-file-and-rename helper (`profile::write`), flushed, web one `setItem` |
| [0096](0096-dynamic-resolution-probes-a-rise-a-falling-clock-hides.md) | Dynamic resolution probes a rise a falling clock hides | **Accepted** (2026-11-26); a second way to rise beside ADR-0042's loop, kept only when the clock paid for the step |
| [0097](0097-a-screen-filter-that-moves-pixels-runs-at-full-strength.md) | A screen filter that moves pixels runs at full strength | **Accepted** (2026-11-27); supersedes ADR-0053's strength item |
| [0098](0098-the-mods-page-is-a-list-of-mods-and-a-detail-page.md) | The MODS page is a list of mods, and each mod has a detail page | **Accepted** (2026-11-27); supersedes ADR-0078 decision 6; its decision 3 superseded by [ADR-0134](0134-the-mods-list-is-in-load-order.md) |
| [0099](0099-a-run-context-and-an-activity-stack-own-navigation.md) | A run context and an activity stack own navigation | **Accepted** (2026-11-28); WATCH REPLAY mid-Tournament returns to the leg's end menu; map in `navigation-map.md`; migration steps 1 to 4 built (`RunContext`, the tournament on it, the activity stack, WATCH REPLAY pushed); step 5 measured and its fallback built (a finished race under its replay sheds its scene and takes the viewer's back; HD fits on the S21, `memory.md`); decision 6 superseded by [ADR-0104](0104-menu-screens-are-entries-on-the-activity-stack.md) |
| [0100](0100-a-mod-carries-fallback-entries.md) | A mod carries fallback entries, and a backported mode ships as an official mod | **Accepted** (2026-11-27); extends ADR-0061 |
| [0101](0101-libavcodec-decodes-every-disc-codec-in-process.md) | libavcodec decodes every disc codec in process on desktop and Android | **Accepted** (2026-11-28); linked unmodified under the LGPL, on by default on Linux, Android, iOS and Windows (MinGW); MSVC, macOS and web keep the `ffmpeg` child or none; supersedes [ADR-0019](0019-atrac3plus-out-of-process.md) and ADR-0024's `ffmpeg` category for ATRAC3+ and Bink audio; decisions 2 and 4 superseded by [ADR-0106](0106-no-build-needs-the-ffmpeg-executable.md) |
| [0102](0102-a-mod-sets-weapon-table-attributes-by-name.md) | A mod sets weapon-table attributes by name | **Accepted** (2026-11-28); adds to ADR-0100 and ADR-0083 |
| [0103](0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md) | An installed mod is enough to join, and the race mounts the host's set | **Accepted** (2026-11-28); supersedes ADR-0083 decision 4's join consequence for LAN and player-hosted rooms; decisions 7 and 8 superseded by [ADR-0117](0117-a-server-room-races-the-servers-data-mods.md); decision 2 superseded for network races by [ADR-0119](0119-a-network-race-takes-only-the-same-mod-and-keeps-none-it-was-sent.md) |
| [0104](0104-menu-screens-are-entries-on-the-activity-stack.md) | Menu screens are entries on the activity stack | **Accepted** (2026-11-29); supersedes ADR-0099 decision 6 |
| [0105](0105-movies-decode-in-process-as-they-play.md) | Movies decode in process as they play; no transcode, no movie cache | **Accepted** (2026-11-29); ADR-0101 decision 8 built: `libavcodec` decodes every movie a packet at a time, the `ffmpeg` executable pipes pictures on MSVC and macOS; supersedes [ADR-0008](0008-av1-movie-cache.md) and [ADR-0017](0017-gstreamer-native-video.md); decision 3 superseded by [ADR-0106](0106-no-build-needs-the-ffmpeg-executable.md) |
| [0106](0106-no-build-needs-the-ffmpeg-executable.md) | No build needs the `ffmpeg` executable | **Accepted** (2026-11-29); every native build links `libavcodec` (the Windows release cross-built with `cargo-xwin`); the resolver, download and child paths are deleted; supersedes ADR-0101 decisions 2 and 4 and ADR-0105 decision 3 |
| [0107](0107-the-web-decodes-disc-codecs-through-a-separate-libavcodec-module.md) | The web decodes disc codecs through a separate libavcodec module | **Proposed** (2026-11-29); `oag_av.wasm` (the same FFmpeg and shim on `wasi-libc`) loads on first use per realm; H.264 stays on WebCodecs; extends [ADR-0101](0101-libavcodec-decodes-every-disc-codec-in-process.md) and [ADR-0105](0105-movies-decode-in-process-as-they-play.md) to the browser |
| [0108](0108-a-title-may-add-a-page-row-of-ours-to-its-main-menu.md) | A title may add a page row of ours to its main menu | **Accepted** (2026-11-30); `MainMenu::added_rows`, used by Pure for EXTRAS; amends [ADR-0066](0066-the-menu-is-the-disc-plus-mods.md) decisions 1 to 3 |
| [0109](0109-a-network-single-race-takes-the-hosts-weapons-pick.md) | A network Single Race takes the host's WEAPONS pick | **Accepted** (2026-12-03); default on, every other mode keeps its own rule; supersedes the first consequence of [ADR-0071](0071-weapons-are-predicted-simulation-with-a-discrete-state-correction-trigger.md) |
| [0110](0110-the-fire-law-follows-the-driver.md) | The fire law follows the driver | **Accepted** (2026-12-08); the original driver fires on `FireLaw::Original`, ours on `FireLaw::Ours`; the original driver without `WeaponAIstats.xml` falls back to `Ours` |
| [0111](0111-the-original-driver-gets-the-originals-rescues.md) | The original driver gets the original's rescues | **Accepted** (2026-12-08); no `Beneath` rescue for a field the original driver flies |
| [0112](0112-a-cross-disc-race-takes-its-weapons-from-the-crafts-title.md) | A cross-disc race takes its weapons from the craft's title | **Accepted** (2026-12-10); table, odds, code laws, models, effects and cue banks follow the craft; supersedes the weapon-tuning clause of [ADR-0034](0034-a-race-may-open-two-titles-at-once.md) |
| [0113](0113-a-cross-disc-race-flies-its-craft-by-the-crafts-title.md) | A cross-disc race flies its craft by the craft's title | **Accepted** (2026-12-12); craft laws, hover, `<Global>` handling values and chase camera follow the craft; extends [ADR-0112](0112-a-cross-disc-race-takes-its-weapons-from-the-crafts-title.md) |
| [0114](0114-msaa-levels-are-the-adapters.md) | The MSAA levels offered are the adapter's | **Accepted** (2026-12-13); 2x, 8x and 16x where supported; supersedes the 4x-only part of [ADR-0013](0013-anti-aliasing-architecture.md) |
| [0115](0115-online-lobbies-do-not-offer-a-title-whose-official-servers-run.md) | Online lobbies do not offer a title whose official servers still run | **Accepted** (2026-12-15); Omega is LAN-only unless a self-hosted lobby opts in |
| [0116](0116-no-decryption-of-pure-dlc.md) | The engine does not decrypt Wipeout Pure's DLC | **Accepted** (2026-12-15); a plain `pi.wad` mounts for Pure only, an encrypted one is skipped with one warning; supersedes [ADR-0033](0033-external-key-material-for-decryption.md) |
| [0117](0117-a-server-room-races-the-servers-data-mods.md) | A server room races the server's data mods | **Accepted** (2026-12-16); `oag-server lobby --mods DIR`, no mod code, no distribution by servers or online rooms; supersedes decisions 7 and 8 of [ADR-0103](0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md); decision 2 superseded by [ADR-0120](0120-a-server-room-races-the-mods-its-creator-has-on.md) |
| [0118](0118-a-lan-host-sends-its-race-mods.md) | A LAN host sends its race mods to a joiner that lacks them | **Accepted** (2026-12-16); asked first, licence-gated, kept outside the player's mods; servers and online rooms send nothing (ADR-0117 decision 5); decision 6 superseded by [ADR-0119](0119-a-network-race-takes-only-the-same-mod-and-keeps-none-it-was-sent.md) |
| [0119](0119-a-network-race-takes-only-the-same-mod-and-keeps-none-it-was-sent.md) | A network race takes only the same mod, and keeps none it was sent | **Accepted** (2026-12-16); whole-mod hash for LAN, server and online rooms; a received mod is held in memory only |
| [0120](0120-a-server-room-races-the-mods-its-creator-has-on.md) | A server room races the mods its creator has on | **Accepted** (2026-12-16); the server's `--mods` folder is what it can race, matched file for file, refused when missing or different; supersedes ADR-0117 decision 2 |
| [0121](0121-a-network-race-runs-its-mods-code-and-online-play-leaves-it-out.md) | A network race runs its mods' code, and online play leaves it out | **Accepted** (2026-12-17); one path for every network race, on for LAN, off online by one constant that is no setting; supersedes ADR-0103 decision 6 |
| [0122](0122-a-lobby-may-present-a-certificate-authoritys-certificate.md) | A lobby may present a certificate authority's certificate | **Accepted** (2026-12-17); `lobby --cert-chain/--cert-key`, reloaded on change, clients check the name against bundled Mozilla roots; supersedes ADR-0070 decision 3 for such a lobby |
| [0123](0123-the-engine-owns-what-is-drawn-and-wgpu-draws-it.md) | The engine owns what is drawn, and wgpu draws it | **Accepted for steps 1a and 1b only** (2026-12-17), the rest proposed; engine-owned materials and draw lists in four steps, then stop; no wgpu wrapper without a named second backend; would supersede ADR-0001's wgpu clause; steps 6 to 8 superseded by [ADR-0133](0133-a-port-draws-the-engines-data-with-its-own-renderer.md) |
| [0124](0124-an-address-ban-refuses-everything-and-ban-history-is-kept-for-90-days.md) | An address ban refuses everything, and ban history is kept for 90 days | **Accepted** (2026-12-17), the retention lengths **Proposed**; an `addr` ban refuses the connection, IPv6 by /64, spent lines are dropped; supersedes two clauses of ADR-0092 decision 6 |
| [0125](0125-a-host-behind-a-router-is-reached-by-udp-hole-punching.md) | A host behind a router is reached by UDP hole punching | **Accepted** (2026-12-17); the lobby tries the way before it lists the room, each guest's is tried as they join, and only addresses the lobby has shaken hands with are handed out; builds ADR-0092's third reachability row |
| [0126](0126-oag-mesh-splits-into-a-data-crate-and-a-gpu-crate.md) | `oag-mesh` splits into a data crate and a GPU crate | **Accepted** (2026-12-20); resolves ADR-0123's open choice 2 early: `oag-mesh` links no wgpu, `oag-mesh-render` draws |
| [0127](0127-adr-0123-step-2a-is-accepted.md) | ADR-0123 step 2a is accepted | **Accepted** (2026-12-20); `Material` and its lowering for the HD, Pulse and Pure loaders; steps 2b, 3 and 4 stay proposed |
| [0128](0128-adr-0123-steps-2b-3-and-4-and-model-held-materials-are-accepted.md) | ADR-0123 steps 2b, 3 and 4, and a `Model` that holds `Material`s, are accepted | **Accepted** (2026-12-20); order 2b, 3, the `Model` step, 4; steps 5 to 8 stay unaccepted |
| [0129](0129-adr-0123-step-5-the-frame-as-data-with-stereo-3d.md) | ADR-0123 step 5, the frame as data, with stereo 3D as its milestone | **Accepted** (2026-12-21); step 5 without a second backend, with HD/Fury's stereo law; steps 6 to 8 stay gated |
| [0130](0130-a-mixed-room-sends-the-servers-state.md) | A room of two titles races one title's rules, and the server sends its state | Accepted |
| [0131](0131-a-mixed-races-replay-carries-the-servers-states.md) | A mixed race's replay carries the server's states beside the inputs | Accepted |
| [0132](0132-the-resolution-budget-subtracts-every-pass-it-can-time.md) | The resolution budget subtracts every pass it can time | **Accepted** (2026-12-23); extends ADR-0042, replaces ADR-0044's cap on the whole reserve |
| [0133](0133-a-port-draws-the-engines-data-with-its-own-renderer.md) | A port draws the engine's data with its own renderer | **Accepted** (2026-12-23); supersedes steps 6 to 8 of ADR-0123 |
| [0134](0134-the-mods-list-is-in-load-order.md) | The MODS list is in load order | **Accepted** (2026-12-25); supersedes ADR-0098 decision 3 |
| [0135](0135-a-texture-file-names-pictures-as-the-disc-does.md) | A texture file of our own names pictures as the disc does | Accepted |
| [0136](0136-pictures-inside-a-program-are-read-from-the-players-disc.md) | A picture inside an original's program is read from the player's disc | Accepted |
| [0137](0137-a-picture-only-track-module-does-not-mark-a-race-modded.md) | A picture-only track module does not mark a race MODDED | Accepted |
| [0138](0138-a-seat-on-another-pressing-follows-the-server.md) | A seat whose circuit data differs follows the server | Accepted |
| [0139](0139-a-track-file-may-move-its-collision.md) | A track file may move its collision | Accepted, supersedes a clause of 0076 decision 10 |
| [0140](0140-a-track-file-places-cameras-a-screen-and-effects.md) | A track file places cameras, a screen, effects and what is seen from where | Accepted |
| [0141](0141-a-moving-part-may-be-sent-back.md) | A moving part may be sent back | Accepted, supersedes decision 6 of 0139 |
| [0142](0142-a-track-sends-by-lap-and-by-the-clock.md) | A track sends by lap and by the clock | Accepted |

## Format

```markdown
# ADR-NNNN: Title

## Status
Accepted | Superseded by ADR-MMMM

## Context
What was true when this was decided.

## Decision
What was chosen.

## Alternatives considered
What was rejected, and why.

## Consequences
What this costs, including the bad parts.
```

The "Consequences" section must be honest about downsides. An ADR that only
lists benefits is advocacy, not a record.
