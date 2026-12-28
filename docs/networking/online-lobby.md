# Online lobby: Omega's flow, what a server needs, the v1 plan

Research for a first online lobby server (2026-10-16). Part 1 is read off Wipeout
Omega Collection's own front end (PS4, patch v1.07). Part 2 maps it onto
[`oag-net`](README.md). Part 3 is the shadPS4 attempt and the firmware question.
Part 4 is the architecture plan, which is **chosen, not measured**; it has no
confidence scores. Part 5 is what the first spike built, after the decisions
of 2026-10-16, which replace part 4's recommendations. Every other claim carries a score from the
[rubric](../reverse-engineering/confidence-rubric.md).

Parts 1 to 4 are research and changed no code. Part 5 is the spike that followed.

## 1. Omega's online screen flow

### Where it comes from

Omega's front end is HD's `PI001` plugin carried forward ([`omega-status.md`](../formats/omega-status.md)).
The online screens are in `data09.psarc` of the day-one patch, under
`data/plugins/frontend/gui/`: `online_definition.xml` (login and community),
`network_definition.xml` (create, join, lobby, settings) and the lobby widgets named
in them. Read with `scripts/psarc.py cat <archive> <path>` (digest-matched, see
[`psarc.md`](../formats/psarc.md)); the strings are `data/plugins/languages/english/entries.xml`.

**Reachability, and why it matters (confidence 90).** The screen graph has to be read
with XML comments and `<? ... ?>` author notes removed, and with `<aEntry>`/`<aList>`
(a disabled element: the `a` prefix) ignored. Done that way and walked from
`mainmenu_definition.xml`'s `Main Menu`:

- `multiplayer_definition.xml` (`Multiplayer`, `Join Game`, `Lobby`, `Network Sync`,
  `Online Settings`, `Create Single Race` and its siblings) is **not reachable**. It is
  byte-identical to HD's copy (18,226 bytes, both), authored at 480-wide coordinates
  (`x="240"`): Pulse-era legacy, not Omega's online flow. Do not model it.
- **There is no quick match.** `Play Now` (a `UnityPlayNow` item that searches and
  joins) is inside an XML comment in Omega's `network_definition.xml`, with no live
  reference. HD's copy is live. Omega's `OnlineMainMenu` offers exactly three entries
  (CREATE GAME, JOIN GAME, ONLINE STATS); `ONL_CON_EULA`, `ONL_CON_ANNOU`, `ONL_M_BL`
  and `PRO_STATS` are `<aEntry>`, disabled.
- The online flow re-uses the local race-setup screens (`Track Creation`, `Tournament C`,
  `Team Selection`) and diverges at `Team Selection`'s redirect (below).

Some screens are reached only from code (`LobbyCommand` modes, `KickFromGame`,
`FrontendLaunchMPGame`, `ScoreSyncRoot`): XML-unreachable does not mean dead for those.

### The flow (live path)

| Step | Screen (file) | What it does | Evidence | Conf. |
| --- | --- | --- | --- | --- |
| 1 | `Main Menu` ONLINE (`mainmenu_definition.xml`) | `FE_ONLINE` redirects to `NetLoginPage` | the `<Redirect>` entry | 95 |
| 2 | `NetLoginPage` (`online_definition.xml`) | A `<PsnConnection>` item; success goes to `NetConnectionRedirect`, failure back to `Main Menu`. The player sees an INFO dialog "Connecting..." | XML; live: shadPS4 shows exactly this dialog after Main Menu > ONLINE > X (part 3) | 95 |
| 3 | `OnlineMainMenu` | Three entries: CREATE GAME (`ONL_CRGAM`), JOIN GAME (`ONL_JGAM`), ONLINE STATS | XML | 90 |
| 4a | `MP Select` (`network_definition.xml`, a `RaceBox` screen) | The create-game settings page, below | XML | 90 |
| 4b | `Game List` | 4 columns (`RB_HOST`, `FE_GAME_MODE` the content pack, `RC_RT` the mode, `RC_SC` the speed class), `<GameList MaxRows="10" Columns="4">`; the list is filled by code; the title is `ONL_CRJ_GLIST` ("JOIN GAME" list). `FilterList` (a RaceBox screen, not reachable from XML) holds the filters: Game, Mode, Class, availability (`MSC_ANY` on each) | XML | 85 |
| 5 | `CreateMPGame` / `JoinMPGame` | A `<PsnConnection>` item in `create` or `join` mode; success to `Team Selection`, failure to `OnlineMainMenu`; `JoinMPGame` also a `LobbyCommand mode="join"` | XML | 90 |
| 6 | `Team Selection` (`team_selection_definition.xml`) | `TeamRedirect`: `Main Menu->Mode == FE_ONLINE` goes to `GameLobby`, otherwise `Team Launch Transition` (the local path) | XML, three copies | 90 |
| 7 | `GameLobby` | The waiting room, below | XML + strings | 85 |
| 8 | `FrontendLaunchMPGame` | `LobbyCommand mode="loadgame" forward="Launch Game" back="GameLobby"`: the race starts | XML | 85 |
| 9 | After the race | `return_to_lobby` is an EndRace menu block (`FE_RETURNING_TO_LOBBY`); `ScoreSync` goes to `Race Records`; a ranked game ends in `RankedGameEnd` (`LobbyCommand mode="kick"`) | XML and a string in the executable | 70 |

`LeaveGame` (`LobbyCommand mode="leave"`, forward `ModeResolver`) and `LeaveConfirm`
("Are you sure you want to leave this game?") leave from the lobby; `ModeResolver`
sends the player back to `OnlineMainMenu`.

### Create game: `MP Select` options (confidence 90, XML as shipped)

| Option | Values | Default |
| --- | --- | --- |
| Game (`MSC_WOHD`, `msc_wo48`) | the title's own content pack: HD, or 2048 | `MSC_WOHD` |
| Mode | `Arcade` (Multiplayer Single Race), `Eliminator`, `NitroBattle` (Zone), `Tournament`; the 2048 pack's own list is Arcade 2048, Elimination 2048, Tournament 2048 | Arcade |
| Class | venom, flash, rapier, phantom | venom |
| Weapons | on / off | on |
| Weapon hints | on / off | |
| Pure racing (`GreenMode`) | on / off | off |
| Availability (`GameAvailability`) | PUBLIC (0), INVITE ONLY (1); a PARTY-only variant (2) is a separate list | PUBLIC |
| Barrel rolls (`OnlineBarrelRolls`, label `MAN_2_BR`) | `FE_ON` / `FE_OFF`, On listed first, no `default` attribute | not authored |
| Pilot assist allowed (`OnlinePilotAssist`, label `FE_PILOT_ASSIST_ALLOWED`) | `FE_ON` / `FE_OFF`, On listed first, no `default` | not authored |
| Laps (`NumberOfOnlineLaps`, `RC_LAPS`) | slider 3 to 20 step 1 | HD's `MP Select` says 3, Omega's does not say |
| Eliminations (target) (`NumberOfEliminations`, label `IG_HUD_TARGET`) | slider 50 to 600 step 25 | 200 |
| Zone target (`NitroTarget`, global `NumberOfNitroLevels`, label `FE_ZONE_TARGET`) | slider 15 to 55 step 5 | 30 |
| Max players | the list is `<aList>`, **disabled**: the room size is fixed in code | 8 (the lobby draws `playerList0..7`, `RankIcon0..7`) |
| Respawns | `<aList>`, disabled | |

A **track** is not on this page: `MP Select`'s redirect goes to `Track Creation` (a
Tournament goes to `Tournament C`), the local track pages. Game name and password
(`GameDetails`, `EnterGameName`: ONL_CG_GAME_NAME, ONL_CG_GAME_PASSWORD) exist but are
not reachable from the live graph (**checked**: no live reference; a password feature
Omega shipped switched off).

### The lobby: `GameLobby` (confidence 85 for the layout, 70 for the behaviours that are strings only)

Widgets: eight player rows (name, flag, rank, team logo, ship, voice icon),
"CURRENT SETUP" (mode, class, weapons, weapon hints, laps icons), an `ONL_GAMEINFO` panel
and a `LobbyCountdown`/`lobbytimer` item. Options (`GameOptions` menu): **SELECT TEAM**
(`ONL_TEAM_SELECT`, goes to `Team Selection`), **EDIT SETTINGS** (`ONL_LOB_EDIT`, goes to
`Edit Settings`, the same page as `MP Select`, then `ApplySettings`), **INVITE FRIENDS**
(`Friend Invites`), **START RACE** (`ONL_LOB_STARTRACE`).

Behaviour, from strings in `entries.xml` (each a **single-source string**, so 70):

- Start gate: "You cannot start this race until at least %d players are in the lobby"
  (`ONL_LOB_STARTFAILED`), "WAITING FOR PLAYERS", "STARTING IN", "STARTING RACE IN:",
  "Waiting for:" (a list of players not yet ready), "EXTEND TIMER".
- Ready is **ship choice, with a timeout**: "Please select a ship or you will leave the game"
  (`ONL_KICK_COUNTDOWN`), "You failed to choose a ship in time" (`ONL_KICK_TEAM`).
- **Host migration**: "%s has been made host of this game", "You have been made host of this game",
  "Lost connection with host", "The host has terminated the game"
  (`ONL_CRJ_HOSTTER`, back to the list).
- Compatibility kicks: "The host has changed the settings and has picked content that you
  do not have" (`ONL_KICK_CONTENT`), "This game has already started" (`ONL_KICK_MISSED_START`),
  blocked-list conflicts both ways, "Cannot join game. Game is full."
- **Spectate**: `ONL_SPECTATE`, "JOIN AS SPECTATOR", "RACE IN PROGRESS" (a lobby can be open
  while a race runs).
- All players leave: "All other players have left the game. Returning to Main Menu."
- Chat: a `Chat Warning` screen and "ONL_CHAT_BAN" exist (text and voice are a PSN feature).

### What the executable adds (confidence in each line)

Searches of Omega's base `eboot.bin` (v1.00; the patch executable is not in the Ghidra
project) for `Frontend\Items\*.cpp` source-path strings:

- `LobbyCommand_Item.cpp`, `LobbyCountdown_Item.cpp`, `LobbyTeamDisplay_Item.cpp`,
  `PsnConnection_Item.cpp` and `UnityCommandPlayNow_Item.cpp` are the item classes the
  XML above names (**95**, same strings). A `WOLobbyStateManager::SetMPSeed` string
  (`0x018327c9`) says the lobby state carries a **shared MP seed** (confidence **70**:
  the name only; nothing read at the call site). It maps onto our `RaceParams::seed`.
- **Rooms are NP Matching2 through NP Toolkit v2** (confidence **80**): 27
  `SCE_TOOLKIT_NP_V2_MATCHING_*` strings (create/join/update "system session", room
  attributes, `..._USER_IS_ALREADY_IN_A_ROOM`, `..._ROOM_DESTROYED`). Those are the
  library's own limits, **not Omega's design** (8 integer search attributes, 512 bytes
  of room attributes).
- **RakNet is linked** (`Code\Network\raknet\RakPeer.cpp`, `ReliabilityLayer.cpp`,
  `RakNetSocket2.cpp`, `Command_StartRakNet`; **90** that it is linked). That the race
  traffic itself runs over it is an **inference (60)**: the PSN room layer would carry
  discovery and signalling, not 8 ships at 60 Hz. The `ID_LOBBY2_*` and `ID_XBOX_LOBBY`
  strings are RakNet's own enum names, compiled in with the library; they say nothing
  about Omega.
- The shared seed and the `loadgame` command (step 8) fit a lobby that **fixes the race
  parameters and the seed, then every machine loads and simulates**; nothing found says
  whether Omega used lockstep or state sync (the networking README's 40-confidence
  inference stands).

### Checked against HD and 2048 (the project rule for Omega front-end findings)

- **HD's `MP Select` rows, read 2026-10-19** (`DATA00.PSARC`, `DATA05.PSARC`, `DATA06.PSARC` of the
  EU disc): the same `OnlineBarrelRolls`, `OnlinePilotAssist`, `OnlineRespawns` (disabled
  `aList`) and `NumberOfOnlineLaps` rows with the same ids and values; `DATA00` also holds
  `Eliminations` and `NitroTarget` (50 to 600 step 25, 15 to 55 step 5 default 30, the same as
  Omega's), `DATA05` and `DATA06` do not. **Checked, same rows**: Omega's room settings are HD's.

- **HD: differs.** HD's `network_definition.xml` has 50 screens against Omega's 30
  (26 shared), `online_definition.xml` 31 against 20 (17 shared). HD has its own
  account and server layer (`Eula`, `UniverseList`, `ChannelList`, `Login`, `Logout`,
  `PatchGame`, `ServerDataSync`, `OnlineUserName`, `AutoLogin`, `InitAdhoc`, `InitLan`,
  `MPMainMenu` with an ONLINE-or-LAN choice) and a live `Play Now`. Omega dropped them for
  PSN (`NetLoginPage` is a `PsnConnection`), added `NetConnectionRedirect`, `NetLocation`,
  `Reconnect` and four VR warning screens, and commented `Play Now` out. The create page,
  game list, lobby and edit-settings screens are the shared core (**ported by
  inheritance**: Omega copied HD's). Confidence 85.
- **2048: checked, applies in part.** `MP Select`'s Game list names `msc_wo48` and the 2048 mode
  list, so a 2048 pack can be hosted from Omega's lobby; 2048's own (Vita) front end has no
  `network_definition.xml` (touch front end, [`2048-frontend.md`](../formats/2048-frontend.md)).
  Not wired.

## 2. What a lobby server needs (mapped onto this project)

What Omega delegates to PSN and a host console, and what the project has:

| Need | Omega | This project today | Gap |
| --- | --- | --- | --- |
| Room record (settings, members, owner) | PSN room with attributes | `RaceParams` (`oag_net::wire`), fixed at process start | a `Room` that holds the settings before the race is loaded; the settings are the `MP Select` table above, mapped to `RaceParams` fields (`mode`, `class`, `weapons`, `track`, `seed`, `people`) |
| Room list | `Game List`, 4 columns, filters Game/Mode/Class | LAN `discovery` adverts + `compat` | a list message with host, mode, class, members, a join verdict |
| Quick match | none (commented out) | none | **optional**; label chosen |
| Join | `JoinMPGame`, full/started/blocked/content kicks | `Host::join`, `Control::Reject{reason}` | reasons as named rejects: full, started, content, version |
| Ready | choose a ship within a timeout | `Control::Ready` (the client's tick-0 hash) | a lobby-phase ready that is not the tick-0 hash |
| Start | host presses START; min players; countdown; extend timer | `Lobby::take` + `Host::seat` (LAN START) | min-players rule, countdown, extension |
| Host authority | the creator; migrates when they leave | server-authoritative, no host (trust model) | a **room owner** role for settings and START only; the sim authority is the server |
| Seed / content / version | shared MP seed; `ONL_KICK_CONTENT` | tick-0 hash compared at join; `fingerprint` | exchange fingerprint **before** the race loads: image, mods, build |
| Spectate / late join | JOIN AS SPECTATOR | none | later |
| After the race | `return_to_lobby`, rematch | the server exits when everyone finished | a return-to-lobby message and a reset |
| Chat | PSN | none | out of v1 |
| Identity | PSN account | none | **a name and a session token** (chosen) |

The existing `lobby.rs` (waiting connections) and `serve.rs` (race loop) are the LAN
equivalent; online adds rooms and the owner role and keeps the same `Host`.

## 3. ShadPS4 on Omega (2026-10-16)

### Result (measured)

shadPS4 0.20.0 boots Omega (the v1.07 `eboot.bin` and archives, the base `param.sfo`)
to the title screen with **no firmware modules at all** (HLE only), on the AMD
RX 7800 XT with RADV, and a virtual pad walks it to `PRESS ANY BUTTON TO START`,
CAMPAIGN SELECT, MAIN MENU (CAMPAIGN, RACEBOX, ONLINE, OPTIONS, RECORDS), and ONLINE
leads to the `NetLoginPage` INFO dialog "Connecting...", which never resolves (confidence
**90**; the screens agree with the XML above, which makes the live path a measured one
up to step 2). Everything after is gated behind NP sign-in, so steps 3 to 9 are
read, not seen.

The compatibility report ([shadps4-game-compatibility#487](https://github.com/shadps4-compatibility/shadps4-game-compatibility/issues/487),
CUSA05670, "Nothing") describes an **NVIDIA** failure: `vk_scheduler.cpp:155 Device lost
during submit` from v0.6.0 to v0.10.0, with AMD users reporting menus. This result
fits that (an AMD device here), and not more: it does not say the NVIDIA bug is fixed.

### The recipe that worked (and what did not)

- A game folder with `eboot.bin`, the `dataNN.psarc` archives (base `data00` to `data04`
  and the patch's `data05`, `data07`, `data08`, `data09`), `sce_module/`, the `.plt`
  files and `sce_sys/`. **Hard-link or copy**: symlinks that leave the folder fail
  (`/app0/../..` is resolved inside the guest and the executable "does not exist").
- `sce_sys/param.sfo`, `playgo-chunk.dat`, `pic1.png` and friends are **not in the
  extracted folder**; they are plaintext entries (ids `0x1000` to `0x12c0`) of the
  `.pkg`'s entry table. Without `playgo-chunk.dat` the game parks after `scePlayGoOpen`.
- **Xvfb has no DRI3**: RADV cannot present, and lavapipe runs out of device memory
  (`vk::Result=ErrorOutOfDeviceMemory` at the first compute pipeline). What worked is a
  headless wlroots compositor on the render node: `WLR_BACKENDS=headless
  WLR_RENDERER=vulkan WLR_RENDER_DRM_DEVICE=/dev/dri/renderD128 sway -c <conf>`, and
  `SDL_VIDEODRIVER=wayland` for the emulator (`pixman` in the compositor gives
  `ErrorSurfaceLostKHR`).
- **Input**: a uinput pad is seen, but the game ignored it until
  `SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS=1` was set. `scripts/uinput-pads.py` works.
- Isolation: set `HOME` and the three `XDG_*` variables together, or shadPS4 asks (a
  `zenity` dialog) to migrate saves from "the old location" of the real profile; a
  `zenity` shim on `PATH` that prints `Do nothing` answers it. Silence audio with
  `SDL_AUDIODRIVER=dummy`; **audio was not checked at the mixer** (no `pactl` probe).

### Firmware: what Omega needs, and what the emulator says it has

- `SYSTEM_VER` in the `param.sfo`: base `0x02700000`, patch `0x04700000`: the console
  firmware the title was built for is **2.70 and 4.70** (**95**, read off the SFO).
  The patch's `PUBTOOLVER` is `0x03380000`.
- The log shows the game loading these through `sceSysmoduleLoadModule`: NpTrophy,
  MsgDialog, ErrorDialog, SaveDataDialog, PlayGoDialog, AppContent, DiscMap, PlayGo,
  Audio3d (twice), NpToolkit2 (its own `sce_module/libSceNpToolkit2.prx`, which loads and
  starts), Json2, Hmd, HmdSetupDialog, Remoteplay, ShareUtility, SocialScreen.
- **Stubs** (843 `Stub resolved` lines): 436 are `libSceNpToolkit2` symbols and 285
  `libSceJson2`, then `libSceLibcInternal` 49, `libkernel` 16, ShareUtility 15,
  SocialScreen 10. The NpToolkit2 count is unexplained: the patch's own PRX loaded and
  started and the count is identical with the base's older PRX, so those are imports the
  emulator does not satisfy, not a missing file (cause not isolated; **open**).
  `libSceJson2.sprx` is on the quickstart's list of firmware modules; NpToolkit2 is
  not (the game ships it).
- shadPS4's own HLE implements part of `sceNpMatching2` (create/join/search room, signalling
  info, 1,282 lines), so the room layer is not absent; sign-in (`NpManager`, 6 stubs)
  and Toolkit are what stop the walk.
- The project's guide ([shadps4.net/quickstart](https://shadps4.net/quickstart/))
  lists 26 modules to place in `sys_modules` (the `libSceAudiodec*` family,
  `libSceCesCs`, `libSceFont`, `libSceFontFt`, `libSceFreeType*`, `libSceJpegDec/Enc`,
  `libSceJson`, `libSceJson2`, `libSceLibcInternal`, `libSceNgs2`, `libScePngEnc`,
  `libSceRtc`, `libSceRudp`, `libSceSystemGesture`, `libSceUlt`, `libSceWkFontConfig`,
  `libSceXml`, `libSceAt9Enc`). Omega reached its menus without any of them: they
  improve fidelity (LLE) where HLE is missing, they are not a boot requirement here.
  `libSceJson2` and `libSceLibcInternal` are the two that intersect Omega's stub list.
- **Where the modules come from.** The official guide documents one route: FTP the
  `/system/common/lib/` folder off **your own console**, with a server that decrypts. It
  mentions no firmware update file and no other source, and says nothing on legality.
  **No legitimate route without a console was found**, and none is claimed: an update
  file (`PS4UPDATE.PUP`) is encrypted and nothing found shows shadPS4 reading it.
  Never fetch modules from unofficial mirrors. For the online screens, firmware is the
  smaller problem: PSN sign-in cannot succeed on an emulator, so a lobby test needs
  our own server speaking whatever the title connects to, which is a different project
  (the game's room layer is NP Matching2 on Sony's servers).

## 4. Plan: v1 architecture (chosen, not measured; superseded by part 5)

**Superseded (2026-10-16):** the choice is a WebTransport lobby, a forked race child
the clients reconnect to, name plus token identity, every title in one process and exactly
one game slot. Part 5 is what was built; the options below stay as the reasoning that led
to the question.

**Goal (2026-10-16):** a first spike of a server for a remote host, following
Omega's lobby flow where possible; one binary; one concurrent game, everyone else waits.

### Constraints that decide it

- **One UDP port.** The test host filters inbound UDP except one port (60000), IPv6
  only (`[::]`), glibc 2.35 (the README's "Running a server on another machine").
- **QUIC cannot be split across processes.** `oag_net::wt::Listener::bind` owns the port
  and the identity's certificate; a connection is not transferable to another process.
  So a forked race child cannot accept the players the lobby already holds.
- `Host` is a plain struct, taking `Box<dyn Link>`s (`Host::join`/`seat`); `serve::run`
  is a blocking loop. `lan.rs` already moves lobby connections into a `Host`
  (`Lobby::take`, `Host::seat`), in one process.
- A race is loaded (`race::load`: image, track) **before** the host listens. A lobby must
  defer that to START, or keep a warm process.

### The options for "lobby and game"

1. **Same process, race in a thread (recommended for v1).** One `Listener` on 60000, one
   certificate, one hash. The lobby accepts, collects settings, and at START builds the
   `Race` on a worker thread and moves the seated `Link`s into a `Host` there. Queued
   players stay connected to the same endpoint, so the queue is live. A panic is caught
   at the thread boundary and tears the room down, not the lobby; an abort or OOM takes
   both. Put the runner behind one function (settings in, finished-or-failed out) so (2) or
   (3) can replace it.
2. **Fork or exec a race child that inherits the bound socket.** The parent stops
   reading UDP; the child builds its own endpoint over the inherited descriptor with the
   **same certificate** (passed in), so clients re-handshake and the hash is unchanged. It
   gives the crash isolation wanted and is the shape of "spawn the game
   elsewhere" later. Cost: **the lobby is deaf while the race runs** (one socket, one
   reader), so queued players are dropped and must reconnect and re-queue (a token makes
   that cheap).
3. **Lobby on TCP, race child owns UDP 60000.** Lobby as an HTTPS or WebSocket service
   behind the host's existing webserver; on START, it spawns `oag-server` for the race, which
   binds 60000 with a fresh certificate, and the lobby sends each client `address + cert
   hash` (what `README.md` already calls "the handoff"). Queue and room state survive any
   race failure; one slot fits the single open port exactly. Needs a TCP port on the host
   and a second protocol alongside `oag-net`'s.

**The later shape** (containers): the lobby allocates a game per room on its own
address and port (a range, or one address each), and hands out `address + cert hash`. That
is (3), with a spawner behind the same message. (2) does not scale to it; (1) does not
isolate.

### Recommended build, in order (the thread's Next Steps)

1. A `Room` model: owner, settings (the `MP Select` table, with the max people 2 to 8),
   members, state `Open -> Countdown -> Racing -> Finished`.
2. `Control` messages (in `oag_net::wire`, v1 edited in place, no version bump
   pre-release): `ListRooms`, `CreateRoom`, `JoinRoom`, `EditSettings`, `Ready`,
   `Start`, `Leave`, `Kick`, the room snapshot pushed to members, and named rejects
   (`Full`, `Started`, `Content`, `Version`, `Blocked`).
3. The content check **before** the race loads: build, title, image fingerprint, mods.
4. The owner role: settings and START only; migrates to the next member on leave
   (Omega does, evidence above); the race stays server-authoritative.
5. One game slot: a FIFO of rooms or players waiting for the slot; a room that wants to
   start while a race runs shows "RACE IN PROGRESS" and its position.
6. The runner seam (1), a thread, with the failure path: a race that dies returns every
   member to the room list with a reason.
7. A scripted client (the existing `--net-bot`) to join, ready and race to the end; then
   `oag-game` front-end screens modelled on Omega's `OnlineMainMenu`, `Game List`,
   `MP Select` and `GameLobby` (with pointer support, per the project rule).

### Open decisions (ranked)

1. **Is a TCP port available for the lobby on the host (for example behind the
   webserver)?** If yes, option 3 is the best v1 (the lobby survives a race crash, the queue is
   live, the race child owns UDP 60000). If no, option 1. Recommendation: ask; build option 1
   behind the runner seam either way, because it is the least code.
2. **Fork versus thread for the race.** Option 1 is a thread, not the fork
   originally described: a fork cannot take the lobby's QUIC connections (above). Recommendation: thread
   for v1; move to a child process when the host opens a second port.
3. **Identity.** Omega has PSN accounts; we have none. Recommendation (chosen): a
   player-chosen name plus a per-session token, no accounts, no password rooms (Omega ships
   them off). The trust model (no client anti-cheat) already allows it.
4. **Which title or titles the server hosts.** Omega's lobby lists the content pack as a
   room attribute (`Game`: HD or 2048). Recommendation: one title per server process in v1
   (the image it was started with), advertised in the room list.

## 5. The spike (2026-10-16, built)

Everything here is **chosen, not measured**: Omega's lobby is the model for the order of the
screens and for the rules, the bytes and the numbers are ours.

### The decisions it follows (2026-10-16)

1. The lobby speaks **WebTransport**, the transport the race already uses: UDP, not TCP.
2. The race is a **forked child** (`oag-server race`, exec of the same binary, not `fork()`:
   forking a process with a live tokio runtime is unsafe) and the **clients reconnect** to it.
   The lobby hands each client the race's **port and certificate hash** (not an address: the
   lobby, bound to `[::]`, does not know its public one; the client combines the host it
   dialled with the port).
3. **Identity** is a chosen name (1 to 24 characters, unique, case-blind) plus a session token
   the lobby issues in its welcome. No accounts. A hello carrying a connected session's token
   and name takes that session over (a reconnect after a dropped link); a relaunched game has
   no token and proves its player key instead
   ([a name after its game is gone](#a-name-after-its-game-is-gone-2026-12-17)).
4. **All titles in one process**: `--image` is repeatable, each opened with
   `oag_source::title::open_source`. A room is in one title. A client's hello carries, per title
   it can race, an `Edition` (title, the image's platform, the race mods it has on with their
   overall hash, which of them run code, and the id and whole-mod hash of every race mod it has installed), and the
   **room list shows only rooms it can join**: its edition against the room's by
   `oag_net::discovery::differs`, the one decision LAN discovery's `compat` also makes, where the
   room's edition is its player host's own or, for a server room, the server's build and platform
   with the mods the room was made with. A join or a room
   into a title or platform it lacks is refused `Content` and says which. Mods need only be
   installed file for file, on or off
   ([ADR-0119](../architecture/adr/0119-a-network-race-takes-only-the-same-mod-and-keeps-none-it-was-sent.md)):
   the race mounts the room's set
   ([ADR-0103](../architecture/adr/0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md),
   [ADR-0120](../architecture/adr/0120-a-server-room-races-the-mods-its-creator-has-on.md)). The one
   room listed that cannot be joined for its content: a room whose mods the person has not installed,
   or has another version of, shown dimmed with `RoomInfo::missing` and `RoomInfo::differing` naming them. A room
   of another build of the game is listed dimmed too, naming nothing; a title difference hides a room.

   **A server's mods.** The folder `lobby --mods DIR` names is what the server **can** race: every
   data-only race mod in it, whatever its `default-enabled`
   ([ADR-0120](../architecture/adr/0120-a-server-room-races-the-mods-its-creator-has-on.md)). A
   room races the race mods its **creator** has on, fixed when it is made (`online/rooms/choice.rs`):
   one the folder holds file for file is raced as the server's own entry; another version or an
   unknown id makes no room and is named (with the server's version), and the server's copy is not
   touched; a mod that runs code (`[extension]`) is left out and its creator told. A creator with
   nothing on gets a room without mods. The answer is the `RoomMods` message, said in the player's
   language. Without the flag the server holds no mod; the server sends and receives no mod file.
   The folder's manifests are not to be edited: an edited copy is another version than every
   player's ([ADR-0119](../architecture/adr/0119-a-network-race-takes-only-the-same-mod-and-keeps-none-it-was-sent.md)).
   **The build is compared too** (6 below): a hello from another build is refused by name.
5. **Race slots** (`--race-slots N`, default 1: the one game slot decided 2026-10-16). `N`
   rooms race at once, each on its own race child and UDP port. A room whose owner presses
   START while every slot is taken waits in line and is told its place (`Queued { position }`,
   1 is next): first come, first served, except that an address that is racing or just raced waits
   behind the others ([whose room is next](server-roadmap.md)). A start that fails on the server's
   side is tried twice more before the room is told. When a slot frees (the race finished, crashed or went quiet, or everyone left
   the room before it launched), the front room is re-validated (still at the minimum, still
   everyone ready) and counts down in that slot; a room that no longer qualifies is skipped with
   a note, not left blocking. A player-hosted room takes no slot.

**After a race the players return to their room** (chosen; the menus were the alternative). The
client's lobby link stays open for the whole race (`oag-game --online` hands the link to a thread
that polls it and prints "back in the room: REASON"), so the lobby can push the queue and the end
of the race, and everyone is back in their room with picks cleared and the race's reason in
the room's note ("every person has finished", "--max-ticks reached", "the race process exited
with exit status: 2: error text", "timed out after 60s waiting for ...").

### Where it lives

| Piece | Path |
| --- | --- |
| Wire messages (tags `0x20..`, disjoint from `Control` 1 to 8 and `Datagram` `0x10`/`0x11`) | `crates/net/src/wire/online.rs` |
| Rooms: every rule, no I/O | `crates/net/src/online/rooms.rs` |
| The service over WebTransport | `crates/net/src/online/server.rs` |
| The race behind a seam: `Runner`, `ChildRunner` (exec), `ThreadRunner` (tests), `run_race` | `crates/net/src/online/race_proc.rs` |
| A lobby client over any `Link` | `crates/net/src/online/client.rs` |
| `oag-server lobby`, `oag-server race` | `crates/net/src/bin/oag_server/` |
| `oag-game --online` | `crates/game/src/online.rs`, `crates/game/src/app/cli/extra.rs` |

`oag-server` with no subcommand is the standalone race server it always was. Rule 6 of
`just check-deps` holds: the lobby is `oag-net` without the `client` feature, and the one new
dependency is `ring`'s random source, already linked.

### The wire messages

Client to lobby: `Hello { protocol, name, titles, token, key, proof }` (magic `OAGL`), `ListRooms`,
`CreateRoom(settings)`, `JoinRoom { room }`, `Edit(settings)` (owner), `Ready { team, livery, ready, assist }`
(a pick is the ready, as Omega's ship choice is; `livery` is the ship's skin,
[race-setup.md](../formats/race-setup.md#skins-in-a-network-race); `assist` is the Pilot Assist level this person flies
with, an index into `Level::ALL`), `Start` (owner), `Leave`.

Lobby to client: `Welcome { token, name, titles }`, `Rooms(list)`, `Room(snapshot)` (pushed on
every change, owner first), `Left { reason }`, `Handoff { host, port, cert_hash, token, name }`
(`host` is empty for the lobby's own host), `Rejected { code, text }`.

Named refusals (`Refusal`): `Full`, `Started`, `Content`, `Version`, `NoSuchRoom`, `NotOwner`,
`NeedPlayers`, `NotReady`, `BadName`, `NotInRoom`, `InRoom`, `BadSettings`, `Kicked`, `Banned`,
`Unreachable`, `BadHost`. The messages of a player-hosted room are in part 12.

### Notes in the player's language

The lobby writes its refusals and room notes in English. The client says the
sentences it knows from its own string table (`fixed_line_id` in
`crates/game/src/lan_list.rs`, `crates/game/src/online_screen/notes.rs`) and
shows any other as sent, so no message changed for it. Every room note and end
reason the lobby, a race server or a player host writes is built from
`oag_net::online::notes` (or `ended`, `rooms`), and
`online_screen::notes::tests` fails on one the table does not know: **a new
note goes there, with its three translations**. The reasons for being sent out
of a room (the host left, removed by the host) are said the same way, and so is why
a player-hosted room was closed (caught cheating, may not host).

Refusals are built in `oag_net::sentences` (the lobby, a race server, a LAN host and
the player host use the same functions), and the client's table for them is
`crates/game/src/online_screen/notes/refusals.rs`;
`every_refusal_is_said_in_each_language` fails on a sentence without a line in German,
French and Brazilian Portuguese, so **a new refusal goes in that module**. A sentence that
wraps another ("refused: ...") is matched before one that opens with a name, or the
wrapper's words are taken for part of the name. Text a person or the system wrote stays as
written: an operator's reason, and a player host's load error, which follows a translated
sentence. Also English still: decode errors and protocol misuse, and the units in a ban's
time left.

The LAN list keeps why the last join failed on a line of its own under the rows
(`lan_list::browse_screen`): a highlighted host row's own line replaces the hint.

Room settings (`RoomSettings`): title, track, class, mode, max players (2 to 8), AI fill, laps,
weapons, barrel rolls, Pilot Assist allowed and the zone target (part 9). Weapons are Omega's
`Weapons` row (`RB_WEAP`, default on), a choice in a Single Race alone ([ADR-0109](../architecture/adr/0109-a-network-single-race-takes-the-hosts-weapons-pick.md)),
and are predicted simulation ([ADR-0071](../architecture/adr/0071-weapons-are-predicted-simulation-with-a-discrete-state-correction-trigger.md)).
A score Eliminator's target travels too (part 9).

A game client that dials the lobby (`--connect`) is refused by name ("this is the online
lobby, not a race"); a lobby client that dials a race port gets the race host's own malformed
refusal.

The race hello gained a **seat token** (`Control::Hello.token`, v1 edited in place, no version
bump). A race child started with a job (`Host::expect_seats`) seats each hello by its token, so
seat 0 is the room's owner whatever order the clients reconnect in, and a stranger without a
token is refused by name.

### The rules (rooms.rs, each with a unit test)

- The owner is the room's creator and the next in join order when they leave ("... has been
  made host of this game" is the room's note, Omega's string). Only the owner edits settings
  and presses START.
- START needs 2 people (`--min-players`; Omega's lobby says "at least %d players" without the
  number) and every pick made; a refusal names who is being waited for.
- An edit that changes the settings clears every pick (as `ApplySettings` re-opens the lobby)
  and removes a member who lacks the new title ("picked content that you do not have", Omega's
  `ONL_KICK_CONTENT`).
- Taking a pick back, or dropping below the minimum, while queued or counting down cancels the
  start and returns the room to `Open` with the reason.
- The countdown is `--countdown-ms` (3000 by default); the room's snapshot carries the milliseconds
  left once a second.
- A room whose members all left while its race runs stays until the race is reported over, so its
  slot is not freed early.

### The race child

`oag-server race --image I --listen ADDR --join-timeout S --max-ticks N` reads one hex line
(`RaceJob`: the `RaceParams` plus `(name, token)` per seat) off **standard input**, not argv (and
keeps reading it: the lobby holds the pipe open and its end of file stops the race, part 7, so a
hand-piped `echo LINE | oag-server race` stops at once),
where any local user could read the tokens. It loads the race, binds, prints `listening on ADDR`
and `cert-hash HEX`, seats the people by token, waits for them to load (**`--join-timeout`, 60
s: the race then starts with whoever has loaded, the rest flown by our AI, and ends with the
names missing only when nobody has, so a no-show never holds a slot; a player-hosted race also
ends there if its host's own game has not loaded**), runs the
race, prints `race-over REASON` and exits 0; a failure prints `error: WHY` on stderr and exits 2.
The lobby reads both pipes on threads for the whole race (a full pipe would stall the child and
look like a frozen race), kills a child that does not come up within `--load-timeout` (120 s) and
kills the child when its handle drops. A race is stopped at `--max-ticks` (30 minutes by default), or once nobody plays it.

**A server race nobody plays is ended after 5 minutes** (300 s, chosen, 2026-12-24; the lobby
has no flag for it, `oag-server race --idle-timeout` is what the lobby passes its child, 0 is
never). Nobody playing is the server's own reading of the inputs it applied: no
person's button changed and no stick or airbrake moved more than 0.1 from where it last counted
(so the noise of a resting stick keeps nothing alive and a slow drift still counts). Inputs
arriving unchanged, as a game sends them every frame, are not play.

- **Kept alive** by any one person's change, a finisher's included. A person lost within the
  30 s grace holds the end off, and a return starts the 5 minutes again.
- **Longer than any real race stretch, on purpose.** A slow beginner, a Zone run and a
  Tournament leg all change a control far more often. Ending late is preferred to ending a
  real race; a stick that drifts past 0.1 keeps a race until `--max-ticks`.
- **The players still connected** read THE RACE ENDED EARLY, and the room's note says the same.
  The server's log adds `idle: no input changed for N ticks`.
- **Server slots only.** A player-hosted race and a LAN race take no slot and are never ended
  for this.
- **Tournament.** Each leg is its own race, so a room whose people stay connected and touch
  nothing holds a slot 5 minutes a leg, 8 legs at most, the slot free between legs.
- **Tests:** `host::tests` (limit, noise, steering alone, drift, finisher, grace and return),
  `tests/leaving.rs` (a server race ended, a player-hosted one not).

### Ports

Two UDP ports, both configurable, both listening on `[::]` (dual stack): the lobby
(`--listen`, **60000**) and the race child (`--race-listen`, **60001**). With `--race-slots N`
the race of slot `k` (from 0) listens on `--race-listen`'s port plus `k`, so a host opens `N` race
ports, 60001 to `60000 + N` by default. A range that passes 65535 or holds the lobby's port (on an
address the lobby's overlaps) is refused at start. Port 0 gives every race a free port of its own.
Nothing else is needed; no TCP.

### Run it locally

```sh
cargo build --release -p oag-net --bin oag-server
cargo build --release -p oag-game
target/release/oag-server lobby --image data/images/pulse-psp-eu.chd \
  --listen 127.0.0.1:60000 --race-listen 127.0.0.1:60001 --hash-out /tmp/lobby.hash
# prints: hosting Wipeout Pulse (PSP) ..., lobby listening on 127.0.0.1:60000, race port 60001,
#         lobby cert-hash <64 hex digits>

# Ada makes a room and starts when two are ready; Bob joins the first joinable room.
target/release/oag-game data/images/pulse-psp-eu.chd --no-audio --net-bot \
  --online 127.0.0.1:60000 --lobby-hash @/tmp/lobby.hash --online-name Ada --online-team Feisar \
  --online-create --online-track 'Data\Environments\01_Track\track.vex' \
  --screenshot /tmp/a.png --ticks 600
target/release/oag-game data/images/pulse-psp-eu.chd --no-audio --net-bot \
  --online 127.0.0.1:60000 --lobby-hash @/tmp/lobby.hash --online-name Bob --online-team Qirex \
  --screenshot /tmp/b.png --ticks 600
```

(Drop `--no-audio --net-bot --screenshot --ticks` to play in a window.)

Measured on 2026-10-16 with those commands (debug builds, the lobby run with `--max-ticks 300`) on localhost: both clients welcomed, room made and
joined, countdown 500 ms, the child forked, both reconnected with their tokens as seats 0 and 1,
0 bad state hashes, the race stopped at 300 ticks, and both clients printed "back in the room: --max-ticks reached" while the lobby freed the slot. `--online-team TEAM@LIVERY` flies a skin, as `--seat-team` spells it (`Feisar@livery2`). The team is the id the title's files give and the lobby compares it as written: 2048's end in the craft slot (`Feisar2048\3`, not `Feisar2048`).
`--online-room N` joins a named room; `--online-max`, `--online-class`, `--online-mode`,
`--online-start-at` set the room.

### Deploying to a remote host (not done by the spike)

The host needs the binary and one extraction per title, no disc image (part 6), and, for
modded rooms, a copy of a mods folder such as the release's official mods (`--mods DIR`).

1. Build (or take the release's server archive, [self-hosting.md](self-hosting.md)): `scripts/build-server-portable.sh musl target/portable/oag-server` (static, any x86-64
   Linux) or `scripts/build-server-portable.sh 2.35 ...` (glibc 2.35). The lobby execs itself for
   races, so the one binary is all that travels.
2. Extract on your own machine, from your own images (part 6):
   `oag-server extract --image data/images/pulse-psp-eu.chd --image data/extracted/vita ... --out data/server`.
   Copy each `data/server/<name>/` folder to the host.
3. Open **UDP 60000** (the lobby) and **UDP 60001** (the race child) inbound. Nothing else.
4. Run `./oag-server lobby --image <extraction> [--image <extraction> ...] --listen '[::]:60000'
   --race-listen '[::]:60001' --hash-out lobby.hash` with the four `XDG_*` variables in a
   directory of its own. The race child inherits the environment. A whole image or an unpacked
   folder works in place of an extraction, so a host that has the disc can use it. Add
   `--mods <folder>` for the mods server rooms can race (each room races those its creator has
   on), and leave its files as released: an edited manifest refuses every player with the
   release's copy.
5. Give the players the host name, `60000` and the contents of `lobby.hash`. The lobby's hash
   changes on every restart; the race child mints its own and the lobby passes it on. With a
   certificate authority's certificate for the name (`--cert-chain`, `--cert-key`) players need
   the name alone, and no hash ([the lobby's certificate](server-certificate.md)).

**Memory and start time with mods** (2026-12-16, static musl release build, Pulse PSP EU whole
image, 24-core workstation, 7 starts each, two passes; the figures are a resident set, not a
minimum for the host):

| | without `--mods` | `--mods assets/mods/official` |
| --- | --- | --- |
| Lobby start to "lobby cert-hash" (median) | 19 to 33 ms | 26 to 38 ms |
| Lobby idle resident set | 15 to 16 MB | 16 to 17 MB |
| Race child peak (`VmHWM`), two people | 27 MB | 27 MB |
| START to race hand-off, server pinned to one CPU and capped at 430 MB (100 ms of it the countdown) | 236 to 240 ms | 248 to 283 ms |

### Measured over the internet (2026-10-16)

The deploy steps above, run for real on a remote x86-64 host (1 core, 1 GB) reached over **IPv6 only**, with the musl build and a lean Pulse (PSP, EU) extraction (257 MB on disk, copied in 4 s).
From here the round trip is about 10 ms.

- **Ports.** Echo listeners run as an ordinary user on `[::]`: inbound UDP **60000, 60001, 60002 and 60010
  arrive; 4433, 8443, 40000 and 50000 do not**. The lobby on 60000 and the race child on 60001 need nothing
  opened. The filter is upstream of the host (an unprivileged user cannot read its rules), and a 60000-range
  allow is the likely shape.
- **Race.** Two `oag-game --online --net-bot` clients from here, an IPv6 literal as the host: welcomed, room
  made and joined, 3 s countdown, child forked, both seated by token on 60001, **0 bad hashes** over 600
  ticks and over a 1,800-tick run to the lobby's `--max-ticks`, after which both printed "back in the room:
  --max-ticks reached" and the lobby freed the slot. QUIC rtt 9.3 to 16.8 ms (mostly 10-11), loss 0.0%,
  jitter 1-6 ms, rx 49 KB/s and tx 10 KB/s per client at steady state, 0 to 2 corrections a minute. The first
  second stalls (confirm latency 2 s at tick 30, 70-100 ms by tick 335) while the debug-profile clients
  finish loading.
- **Server cost** (2 people, no opponents, no weapons): the race child 9.5 MB resident and 15-20 % of the one
  core, the lobby 6 MB and 1-4 %. One race at a time fits easily on this host.
- **Build string.** A client built with another `OAG_GIT_HASH` is refused with the named text. This found a
  bug: the lobby hangs up right after a refusal, `LobbyClient::poll` returned the close before the caller read
  `refused`, and the client printed "the lobby closed: ... bye" with no reason. `poll` now hands the refusal
  over first (`a_refusal_that_arrives_with_the_close_is_still_read`). The flake that remained on a real
  socket was in the transport: a dropped `WtLink` closed the session at once and discarded the refusal
  still in flight, and the datagram reader could report the close ahead of the reliable queue. A link now
  finishes its stream and waits up to 1 s for the peer to acknowledge it before closing, only the reliable
  reader reports the close, and a poll reads the close before it drains the queue.
- Everything was removed from the host afterwards (processes killed by pid, files deleted, listing checked).

### Measured over the internet (2026-11-17)

The same deploy and the same measurements as above, a month later, on `main` at `411d5bd6e` (which has the `net-v1`
limits: a seat buffers under 120 future inputs, one resend answer a second, a silent race child stopped after 5 s).
The remote host is the same kind (x86-64, 1 core, about 1 GB, shared with other services) and was reached by its **host
name**, which resolves to the host's own IPv4 and IPv6 addresses (no CDN in between, `server-roadmap.md`, "The
connection path and network floods"). The server was the musl build (zig 0.17.1 from the `ziglang` wheel as the C
compiler) with the same lean Pulse (PSP, EU) extraction (184 MB), run as in the deploy steps with `--max-ticks 1800`.
From here the round trip is about 10 ms.

- **Race.** Six pairs of `oag-game --online --net-bot` clients (a lobby, a room, a 3 s countdown, a child on 60001, each
  seat by token) through the host name on UDP 60000 and 60001: four pairs over **IPv6** (the client picks the AAAA
  record first when this machine has IPv6, shown with `strace` as `sendto` to `AF_INET6`) and two over the host's
  **IPv4 literal** (a name cannot be forced to IPv4 from here). **0 bad hashes in all twelve clients**, all six rooms
  freed their slot at `--max-ticks reached` (the client prints "back in the room" in only some runs because it exits at
  its own `--ticks`; the lobby log is the record). The lobby log has no warning, refusal or limit line over the six races.
- **Network** (steady state from tick 300, per client): QUIC rtt 9.1 to 17.9 ms (mostly 10-11), loss 0.0 %, jitter 0.0 to
  11 ms (a client with 7-11 ms in two of twelve, the rest 0 to 6), rx 50.1 KB/s and tx 8.1 to 10.3 KB/s, 0 to 6
  corrections a minute (cumulated over a 30 s race, so coarse). The first second stalls as in October (confirm latency
  about 0.9 s at tick 30). IPv4 and IPv6 rows are the same within the spread.
- **Against October** (rtt 9.3-16.8 ms, rx 49 KB/s, tx 10 KB/s, 0-2 corrections a minute, loss 0.0 %): the same row for
  row, so the limits cost nothing measurable on a well-behaved pair. rx is 2 % higher and tx slightly lower; the
  corrections range is wider because the October figure was read from the periodic lines, not cumulated.
- **Server cost** (2 people, no opponents, weapons on): the race child 8.1 to 9.0 MB resident and 11 to 15 % of the one
  core averaged over the race (peaks of 26 to 43 % while it loads), the lobby 2.5 to 3.4 MB and 1 % (October: 9.5 MB,
  15-20 %; 6 MB, 1-4 %). Sampled with `top` every 5 s on the host.
- **A name behind the CDN proxy does not reach the game ports.** A client pointed at a CDN-proxied name on port 60000
  prints `Error: connecting to <proxied name>:60000: no answer in 5s` after 5.1 and 5.4 s (two tries).
- **Client build.** The clients were debug-profile builds with `debug-assertions` off. With them on, a client in any
  online race panics at about tick 30 in `debug_assert_eq!(recording.base + recording.poses.len() as u64, tick + 1)`
  (`crates/raceplay/src/replay/recording.rs`, the end of the lap recorder), both seats, on a local lobby on localhost too (12 vs 13
  there, 33 vs 68 against the remote host): a hypothesis (not read out of the code, about 55 %) is that the recorder
  assumes contiguous ticks and the online client, which stalls and replays ticks, does not give it that. Not a network
  finding; the simulation hashes are unaffected (0 bad). A release build never evaluates the assertion.
- Everything was removed from the host afterwards (the one lobby killed by pid, its directory and a stray pid file deleted,
  the home listing checked).

### Measured over the internet, with the limits (2026-11-17)

The same deploy and measurements a third time, on `main` at `a3ffedfe5`, which has `net-v1b`'s limits (the lobby's 64
connections and 16 per address, the race host's 48 waiting for a hello, bounded transport queues, a datagram budget of
120 a second with a burst of 120 per link and direction, one repeated warning a second). The remote host is the same kind
as before (x86-64, 1 core, about 1 GB, shared with other services), reached by its host name over the same path; the
server is the musl build with the lean Pulse (PSP, EU) extraction (184 MB), run with `--max-ticks 1800`. The clients were
**release** builds (`oag-game`, `--no-audio --net-bot`, one `--release` build with `debug-assertions` off).
From here the round trip is about 10 ms.

- **Race.** Five pairs and one four-person room of `oag-game --online --net-bot`, name by name through UDP 60000 and
  60001: **0 bad hashes in all fourteen clients** (every `net:` line, `bad 0`), all six rooms ended at `--max-ticks reached`
  and freed the slot. The lobby log (the race child writes into it too) has 16 lines in all: the start banner and, per
  race, one `races:` and one `race is over:` line. **No warning, refusal, budget, cap or queue line.**
- **Network** (per client, `net:` lines from tick 300, one a second-ish): QUIC rtt 9.2 to 14.8 ms (mostly 10-12), loss 0.0 %,
  jitter 0.0 to 11.1 ms, rx 50.1 KB/s and tx 7.8 to 10.1 KB/s in a pair; in the four-person room rx 77.9 KB/s and tx
  9.6 to 9.7 KB/s. Corrections cumulate to 1 or 2 over a 30 s race in a pair and 1 to 4 in the room of four. The first
  second stalls as before (confirm latency about 0.9 s at tick 30, 66-83 ms by tick 200 and 80-100 ms after).
- **Against the earlier rows** (2026-11-17, before the limits: rtt 9.1-17.9 ms, loss 0.0 %, rx 50.1 KB/s, tx 8.1-10.3 KB/s,
  0-6 corrections a minute): the same row for row, so the limits cost nothing measurable on a well-behaved pair.
- **Datagram rate against the budget.** The client prints UDP datagrams a second (`rx ... d/s`, `tx ... d/s`, the transport's
  packet counters, so an upper bound on the application datagrams the budget counts: it includes acknowledgement-only
  packets). Over the 14 clients: **tx mean 60 to 73, peak 79 a second; rx mean 61 to 71, peak 92 a second** (the peaks are
  the first seconds, while the client catches up). Against 120 a second that is **at least 34 % headroom on tx and 23 % on rx
  at the sampled peak, and about 45 % at the steady mean** in a pair. In the room of four the means are rx 66 to 71 and tx 63
  to 68, peaks rx 77 and tx 77: **four people cost no more datagrams than two** (a snapshot carries more bytes, not more
  datagrams), so the headroom at 4 is the same, rx 78 KB/s instead of 50. The sampling is one reading per second, and a
  burst inside a second is absorbed by the bucket's 120. An over-budget datagram is dropped **silently** (`wt.rs`, the
  reader task has no counter and no log), so the lobby log's silence alone does not prove none was dropped; the proof is
  the client counters above (the budget is read on both ends) together with 0 bad hashes and no stalls after the first second.
- **Server cost** (sampled with `top` every 4 s and `/proc/<pid>/status` every 0.25 s on the host): the race child 9 to 13 MB
  resident and 11 to 17 % of the one core averaged over the samples of a race in a pair, 19 % in the room of four (peaks of 67 to 81 %
  of the core in the first seconds, while it loads), the lobby 3.4 to 5.3 MB and 1 to 1.5 %. **Two load transients are larger than the
  steady figure: the race child peaked at 542 MB resident (`VmHWM`; 462 MB at a `top` sample 0.7 s after it started) while
  it loaded the circuit, and the lobby's `VmHWM` was 380 MB** (its start, reading the extraction). The host showed about 640 MB available
  with 2 GB of swap and was never short, but a second load on top of a busy host would be. **Both peaks were the
  extraction's sparse archives read whole, fixed the same day: 18.5 MB race load and 9.7 MB lobby start**
  (part 6, "Server memory while loading").
- **A name stays taken for a while after a race.** A pair that reused the previous pair's `--online-name` within about a
  minute was refused `BadName: that name is in use` (twice). Measured since on localhost
  ([a name after its game is gone](#a-name-after-its-game-is-gone-2026-12-17)): a game that exited sent no goodbye, so the
  idle timeout and then the seat's grace held the name. Not a limit firing on a pair; the runs that followed used one
  name per run.
- Everything was removed from the host afterwards (the one lobby killed by pid, its directory deleted, the home listing
  and the free ports checked).

### Tests

- `wire::online` and `online::rooms` unit tests (round trips, every rule above).
- `tests/online.rs`, no disc, over real WebTransport on localhost: two rooms race one after the
  other through one slot (the second is told it is queued, then hands off only after the first
  race is over), reconnecting in the wrong order still seats by token, 0 hash mismatches, the room
  returns open with the reason; a child that crashes after coming up (the fake child waits at a gate file the test opens once it has
  seen the hand-off, not a `sleep`: a child that exits before the lobby's poll reads it is `Over`, never `Up`, so
  a pump stalled past the sleep lost the hand-off - it failed once under load on 2026-10-19; and the test waits for both members' view of the returned room, not only the owner's, before reading the guest's note; with the gate
  removed the test now fails every time, which is what proves it is wired); a child that never comes up
  is killed; a title with no image refuses; a game client on the lobby port is refused by name.
- `online::rooms` `pool` tests (no I/O): two rooms racing at once, queue positions, a slot freed
  by a finished race, a crashed one and everybody leaving, a rematch while another room races, a
  player-hosted room taking no slot.
- `tests/race_slots.rs`, no disc: two ports handed out (a fake race that says it listens where it
  was told), a crashed and a hung race in the second slot handed on, a session takeover getting its
  own race's hand-off again, two synthetic races side by side with 0 bad hashes, the refused ranges.
- `net_ground_truth::the_lobby_forks_real_races_...` (`#[ignore]`, `just test-data`): the real
  `oag-server lobby --race-slots 2` forks two real `oag-server race` children that run a real
  circuit at the same time on two ports, one lap to the finish line, while a third room is told it
  is number 1 and races once a slot frees (that third race is flown a few hundred ticks, not to the
  end).
- `discovery` and `race_mods` unit tests: `compat` and the overall hash; `online::rooms`: a PS2 pressing or
  other mods is hidden from the list and refused.

### Open

- **Menu screens: landed** (part 8), walked live on Pure, HD, 2048 and Omega (Pulse by the earlier
  lane, plus its certificate keyboard and room stills on this build), with the owner's room settings
  and size. Kick landed in part 11; open there: the other
  sub-pages Omega has beyond the list (part 9 lists which of them are settings and are done).
- **Two pressings of one platform's title are not told apart before the race** (the same rule as
  LAN). A seat whose circuit differs follows the host ("Two pressings of a disc race together");
  one whose tick-0 rules differ is still refused, and at the join timeout the race starts without
  it, or fails when nobody else loaded.
- **A seat whose link goes while the others load** holds them for 10 s (`LEFT_WHILE_LOADING`),
  counted from when it is all that holds the start; a returning game takes the seat back in that
  time. A seat nobody came to, or still loading, keeps the join timeout. A killed game's link is
  only known gone at the transport's idle timeout (about 35 s measured), so the 10 s follow that.
  A race everybody left before loading is given up after the same 10 s, not the join timeout.
  A LAN host does not share the wait: it ends the start as soon as a seat leaves.
- ~~A session takeover does not re-send a pending hand-off~~ (fixed, V1 of the server roadmap: the
  lobby keeps where the race listens and sends the hand-off again to a session taken over after it
  went out; `online::a_client_that_drops_while_its_race_loads_and_takes_its_session_over_receives_the_handoff`).
- ~~A SIGKILLed lobby orphans its running race child~~ (fixed, part 7).
- **No spectators, no chat, no quick match, no invite-only**; Omega has some of them (kick is part 11).
- **The slots are per server, not per title**, and every race child runs on the lobby's own
  machine; race hosts elsewhere are the server roadmap's later step.
- **AI fill** (`RaceParams.opponents`) only matters in modes without opponents: the grid is
  full when the flag is set or the mode has opponents (`oag-raceplay` `load.rs`, `full_grid`), so
  a `single_race` room always has AI whatever the room says. `--online-create` hardcodes `false`.
- Omega and 2048: not a format finding. The lobby carries a title's name, so those titles are
  hostable as soon as a race on them loads through `oag_net::race::load`; Omega's race is
  incomplete (`omega-status.md`), so that stays **checked, applies, not wired**.

## 6. The server extraction and the build string (2026-10-16)

### The extractor

`oag-server extract --image <image or folder> [--image ...] --out data/server` keeps only what the
races a server can offer read of a source, one folder per image (named after it). The folder opens
in place of the source wherever the server takes `--image` (`oag-server lobby`, `oag-server race`,
`oag-server`), so a host needs the extraction and never the disc. **Server only**: a client
(`oag-game`) neither opens nor recognises one (`oag_source::title::open_server_source`, reached
through `Options::server_source`, which only `oag_net::race` sets). **Never commit one**: it is the
source's own content, sliced (`docs/overview/legal.md`); it lives under `data/`, which is ignored.

**How it records.** Every archive reader sits on one lazy `(offset, len)` source
(`oag_assets::blob_source`), so noting the ranges there sees every read a load makes, by every
path: entry reads, hash reads, table-of-contents parses, the presence probes (a probe reads the
table). `oag_assets::record` does that, off by default (one relaxed atomic load per read), and
`oag_assets::sparse` is the stand-in file: the archive's full length and the bytes of just the
recorded ranges, under the archive's own relative path. A reader opened on it behaves as on the
whole archive for every recorded read and fails **by name** (`NotExtracted`) for any other; it
never answers with zeros. The same reasoning is why the format is not a pruned WAD or PSARC: a
pruned archive would change the answers to "is X here" and "list the entries", and would need
writers for both formats.

The identity files that tell a folder's console apart (`UMD_DATA.BIN`, `SYSTEM.CNF`, `PARAM.SFO`)
and any loose file a load reads are copied whole. `oag-extract.txt` (tab separated) names the
title, platform, serial, source file name, the source's SHA-256, the extractor's build string, what
was swept and every file with its length, kept bytes and SHA-256. `oag_source::title::open_source`
reads the title out of it: a Pure extraction would otherwise open as Pulse, the two ship archives of
identical names and a folder has no serial.

**What it loads.** The lobby fixes difficulty (`elite`) and scheme (`veteran`) of every race, with weapons on by
default where the mode has them, so the axes are a room's circuit, class and mode, the number of people and each seat's
team. `oag_net::extract::plan` walks each once with the rest at defaults (every circuit, every Zone
circuit, every team alone and as a full grid of eight in rotation, no opponents), then crosses every
class with every mode on two circuits. The offer is read from the title's own definitions
(`catalogue::documents`, `catalogue::raceable_teams`, the one team filter the menu also uses). After
writing, `extract` loads the **whole plan again from the extraction** and requires the same tick-0
state hash for every race that loaded from the source; a mismatch is a `GAP` and a non-zero exit.

**Not offered, so not extracted:** downloadable content (the server's race options carry no pack
folder) and the player override layer; a team or race the source itself refuses is listed as such
(Omega's guest roster of 2048-era craft needs a hull variant `RaceParams` cannot carry yet, and
the Zone variant of a circuit that has none).

**A server's mods are not part of an extraction**: they are read from the `--mods` folder, which
travels beside it. A data mod answers only names no disc holds and patches tables a race already
reads, so it asks an extraction for nothing more: a Pulse PSP extraction raced a Single Race and
an Eliminator with the official mods and logged no missing read (2026-12-16,
`server_mods_ground_truth`, pointed at the extraction). A later mod whose entries make a race
read something new would show up as the child's "the extraction lacks a read" warning.

**Sizes** (the 6 EU sources on this machine, 2026-10-16; what is kept of what the source holds):

| Source | Kept | Of | Races loaded from the extraction | Time |
| --- | --- | --- | --- | --- |
| Pulse PSP (`pulse-psp-eu.chd`) | 182 MiB | 307 MiB | 109, 0 gaps | 69 s |
| Pulse PS2 (`pulse-ps2-eu.chd`) | 109 MiB | 361 MiB | 183, 0 gaps | 81 s |
| Pure PSP (`pure-psp-eu.chd`) | 56 MiB | 235 MiB | 102, 0 gaps | 53 s |
| HD (`hdfury-ps3-eu.iso`) | 41 MiB | 1,879 MiB | 189, 0 gaps | 30 s |
| 2048 (`data/extracted/vita`) | 5 MiB | 2,303 MiB | 109, 0 gaps | 19 s |
| Omega (`data/extracted/ps4`) | 40 MiB | 47,091 MiB | 237, 0 gaps (40 more are races the source refuses too) | 45 s |

The AI's teams are drawn from the title's whole declared pool by the race's seed, and the
lobby's seed is arbitrary, so the plan includes seeds that put every pool team on a grid slot
(`covering_seeds`); without them a race with another seed read an AI team's handling and engine
sound the extraction lacked (found by the ground truth, which loud-fails on any such read:
`record::take_misses`).

**Build it lean, or the extraction is not** (`oag-server extract` refuses to run in a build with `view` on, naming the right command). These numbers are from `cargo build -p oag-net --bin
oag-server` alone. Built in one cargo invocation with the crate's tests or the game, the
workspace's unified features turn `oag-raceplay`'s `view` on in the same binary, the load then
reads textures, meshes, animation clips and sound banks, and the extraction grows: HD to 1,072 MiB
(540 MiB `.gtf` lightmaps and crowd textures, 392 MiB `.rcsmodel` track meshes, 105 MiB `.vex`,
28 MiB sound banks) and 2048 to 288 MiB (100 MiB `.gxt`, 79 MiB `.rcsanimclip`, 48 MiB sound
banks, 30 MiB materials, 20 MiB `.pvs`); an Omega race load then decodes `.gnf` textures (1.3 to
2.6 s and 1.7 GB a race). `scripts/build-server-portable.sh` builds the binary alone. The
ground-truth tests run with `view` on, so their extractions are supersets of a lean server's.

A race reads whole entries (a circuit's `.vex` carries its geometry, collision and textures in one
compressed blob that the lean load reads whole), so the two PSP titles and the PS2 keep most of
their circuits and ships. Reading only the collision, spline and pad sections of a `.vex` is a
change to the load path, a follow-up, not to the extractor.

### Server memory while loading (2026-11-17)

**A race child or lobby opened on an extraction held each sparse archive whole in memory.**
`BlobSource::open_file` read the whole `Data.wad` stand-in (192.7 MB for Pulse PSP EU) with
`std::fs::read`, and `Sparse::parse` copied its data section out of that buffer, so opening it
cost twice the file at once and kept one copy for the life of the process. The lobby opens a
title's archives once at start (to name the title), the race load opened `Data.wad` twice:
**383 MB lobby, 572 MB race child**, against 13 MB and 24 MB opened on the `.chd` itself. That
is the 380 MB and 542 MB measured on the remote host (part 5, "Measured over the internet, with
the limits"). It also broke `oag_assets::blob_source`'s own rule that no container is slurped.

**Now `Sparse` keeps only the header and range table** and reads each range from the file when
asked, like the plain-file source; a read outside the recorded ranges still fails by name
(`NotExtracted`). Nothing a reader is answered changes: the tick-0 state hash of the default
Pulse race is `0xc4430b77e8e80ed0` before and after, and the same from the `.chd`.

Measured with a lean release `oag-server` (`cargo build --release -p oag-net --bin oag-server`
alone, glibc), on a lean Pulse PSP EU extraction (184 MiB), `VmHWM` from `/proc/<pid>/status`
read once the process printed its ready line, three runs each (load average about 30, which does
not move a memory figure: runs agree within 0.4 MB):

| Process | Before | After |
| --- | --- | --- |
| Race load (`oag-server --image <extraction>`, default circuit, 8 craft) | 571.8 to 572.1 MB | **18.4 to 18.8 MB** |
| Lobby at start (`oag-server lobby --image <extraction>`) | 382.5 to 383.0 MB | **9.7 to 9.8 MB** |
| Race load from the `.chd`, for reference | 23.8 MB | 24.1 MB |

The standalone `oag-server --image` and the lobby's race child (`oag-server race`) load through
the same `oag_net::race::load`. heaptrack before: 385.5 MB peak from `sparse.rs` (the data copy,
two archives) and 192.7 MB from the `std::fs::read` in `blob_source.rs`, 578 MB peak heap in all;
after: 11.4 MB peak heap for the race load and 0.2 MB for the lobby. Most of what is left is
the circuit's `.vex` entry (5.1 MB, read whole, see "The extractor" above), held twice at once:
`oag_raceplay`'s track load reads it once for the AI line and again for the collision
(`load/track_inputs.rs`), a further 5 MB a later change could save. The musl build
the host runs allocates the same buffers; its figures were not re-measured remotely.

Held by `oag_assets::sparse`'s `an_archive_on_a_sparse_file_reads_the_file_at_each_read`: it
rewrites an entry's bytes on disk under an open archive and requires the next read to see them,
which a copy taken at open cannot.

### The build string

`oag_net::BUILD_VERSION` (`0.5.0 (abc1234)`) is the one build string, from `crates/net/build.rs`
(`OAG_GIT_HASH`, else `git`, else `unknown`; `OAG_VERSION_SUFFIX`), moved there from `oag-game`'s build
script so the server and the client read one definition; `oag-game` takes `oag_net::BUILD_VERSION`
and `oag_net::GIT_HASH`. `just test-data` sets `OAG_GIT_HASH=test-data`, so a commit does not rebuild
every binary. The lobby's `Edition` carries it (`oag-server lobby` states its own, `oag-game --online`
its own), and `Rooms::connect` refuses a hello whose build differs on a title the server hosts, by name
and with both builds: *"this server is build X, yours is Y: races only match between the same build"*
(`Refusal::Version`), where it was a 60 s join timeout at the race child's tick-0 hash. `discovery::differs`
(which also decides LAN `compat`) compares it, so rooms and joins use the same rule. `oag-server
--version` prints it, and the extraction manifest records the extractor's.

## 7. Racing to the finish line, on every title (2026-10-16)

Everything here is **chosen, not measured** unless it says otherwise: the original has no network race.

### What was already true, and what was missing

The race child already ended a race when every person had finished (`serve::run`, `Host::finished`)
and every client already derived the results board from its own confirmed state, but every test
raced to a tick limit, so nothing had ever run a finish line. Running one found three things, all
fixed.

1. **No lap count.** A room had no laps, so the shortest race was the mode's own (3 to 5 laps).
   `RoomSettings.laps` and `RaceParams.laps` (v1 edited in place; `0` is the mode's own) reach
   `Options::laps_override` through `oag_net::race::options`, the one function both ends use, and
   **only in a mode that ends on laps** (`race::mode_has_laps`: single race, tournament, head to head,
   time trial; Speed Lap, Zone and Eliminator never end on laps and `laps_override` must not be set
   for them). A room's value is capped at 20 (Omega's slider) and zeroed in the other modes. `oag-server
   --laps`, `oag-game --online-laps`.
2. **A leaver held the finish open.** A seat whose person left kept repeating its last input and
   `RaceSim::finished` still counted it as a person, so the race ran to the tick limit (30 minutes). Now
   `TickRecord.retired` (a cumulative seat mask, one byte a record) carries the departure: from the
   record it first appears in, **both ends** set that slot's controller to `Away`, the opponent
   driver below racing pace with the pickup kept (`race::retire`; a returning person is handed the
   craft back, `docs/networking/server-roadmap.md`, "V1") before the tick runs, so the controllers (which are hashed) agree and the end rule
   counts the remaining people only. The owner (seat 0) and a joiner both tested. A seat that sends
   nothing for 8 s while racing is dropped the same way (`Host::drop_silent`): a vanished player sends
   no close frame, and QUIC's idle timeout alone is 30 s; the dropped seat is sent an `End` with the
   reason where it has no lobby token (part 18). The retired craft **is flown by
   the AI driver** (`net_ground_truth::a_retired_person_s_craft_is_flown_by_the_ai`: an unretired
   person who sends nothing sits at speed 0, the same craft retired at tick 300 is at 137 u/s 600
   ticks later). The client applies the newest mask to its present simulation too, because the game
   asks the present whether the race is finished (`loopback::a_person_who_leaves_...`).
3. **A server running from an extraction raced differently from the clients after the finish.** Pulse
   PSP's track stats were opened with `"<source>:<archive>"`, the image form, which a folder (an
   extraction) cannot answer: the read failed with an i/o error, the AI skill scale fell back from 3.10
   to 2.00, and the **finished** craft's thrust cap (the post-finish law, `finished_thrust`) came out at
   62.3 instead of 68.9, so the server's state hash disagreed with both clients' from about 4 s before the
   end, and for ever after. No tick-0 hash could see it, and the extractor's miss list is silent about
   it (an i/o error is not a `NotExtracted`). `track_stats::read` (and the campaign's skill lookup) now
   build the spec with `oag_assets::source::archive_spec`, which joins a folder with a separator. The
   extraction ground truth (`extract_ground_truth.rs`) flies a third race on every title, one person
   for one lap with the autopilot standing in for the clients, **to the finish line**, from the source
   and from the extraction, and compares every tick; it failed on Pulse PSP before the fix and passes
   on all six after it. The race child now also names any extraction read it lacks as it happens
   (`warning: the extraction lacks a read the race made`, on its log and standard error).

### The standings

The results the clients show are the **confirmed board**: each client builds it from its own
confirmed state, which the tick hash proves equal to the server's, and `Client::advance_confirmed`
recaptures it from the confirmed state the first time it is finished. Nothing is sent: the server's
`End` carries only the reason. Both clients' boards were identical in every run below. What a client
shows, **seen** in a windowed `--online --net-bot` client (Xvfb, software Vulkan, Pulse PSP, one
lap): the in-race view to the line, then the built-in results table ("race complete", eight
rows with the two people marked P1 and P2, laps, best lap, time, "x or escape leaves the race"),
the one a `--race`-style launch shows (no EndRace screens are built on this path, which has no
front end); `--net-bot` headless prints the board. The 1280x720 window clips the table's last
column, which is the results table's own layout. Returning to the room is the
menus lane's (the `--online` flag path prints `back in the room: REASON`). The room note carries
the reason; the places travel too since part 11 (`End` carries the board, the room screen shows it).

### The orphaned race child

The lobby now keeps the child's standard input open for the whole race (it was closed right after
the job line), and the child treats that pipe's end of file as "the lobby is gone" and stops
(`oag-server race`: `lobby_watch`; it prints `error: the lobby stopped the race` and exits 2). The
kernel closes the pipe when the lobby dies for any reason, SIGKILL included, so no `libc` call is
needed. Measured: a lobby SIGKILLed 200 ticks into a race, its child gone within 3 s (without it the
child ran on to the end of the race or the join timeout), so the race port is free for a restarted
lobby. `net_ground_truth::a_race_child_stops_when_its_lobby_is_gone`.

### Every title, localhost

Per title: the real `oag-server lobby` on a **lean extraction** of the server's image (build `oag-server`
alone, `oag-server extract`), two `oag-game --online --net-bot` clients on the **full image** making
and joining a room (one lap, the title's default circuit, class VENOM), the lobby forking the real race
child. Debug builds; 6 titles. "ok/bad" is the sum of the clients' per-second hash counters.

| Title (client image, server extraction) | Tick-0 hash, both clients | ok / bad (client A, B) | Humans crossed at | Race ended at tick | Extraction |
| --- | --- | --- | --- | --- | --- |
| Pulse PSP EU | equal | 2853 / 0, 2853 / 0 | 2540, 2601 | ~2857 | 182 MiB |
| Pulse PS2 EU | equal | 2801 / 0, 2800 / 0 | 2559, 2582 | ~2805 | 109 MiB |
| Pure PSP EU | equal | 2817 / 0, 2818 / 0 | 2566, 2590 | ~2820 | 56 MiB |
| HD (PS3 EU) | equal | 2876 / 0, 2874 / 0 | 2638, 2647 | ~2881 | 41 MiB |
| 2048 (Vita folder) | equal | 4866 / 0, 4869 / 0 | 4058, 4651 | ~4871 | 5.6 MiB |
| Omega (PS4 folder) | equal | 2822 / 0, 2823 / 0 | 2568, 2579 | ~2826 | 41 MiB |

All six ended with `every person has finished`, both clients printed an identical board and `back in
the room: every person has finished`, and the lobby freed the slot. Pulse PSP's first attempt in this
table had 49 bad hashes (item 3 above); the row is the rerun after the fix from a fresh extraction.
The AI field fills the grid whatever the room says (the `opponents` note in part 5): the boards list
eight craft. 2048's circuit is slow (a lap is about 4,000 ticks).

Leavers, Pulse PSP, same setup (the leaver's seat is dropped by the server after the 8 s silence): the joiner killed (SIGKILL, no close frame) at tick 600 and, in
another run, the owner killed: the race ended `every person has finished` when the remaining person
crossed the line (tick ~2800), 0 bad hashes on the survivor, the leaver's craft on the board unfinished.

### Tests

- `loopback::a_person_who_leaves_is_retired_on_both_ends_and_the_hashes_agree` (no disc): the record
  carries the seat, both controllers flip, the survivor's hashes agree on every confirmed tick.
- `loopback::a_silent_seat_is_dropped_and_told` (no disc): `drop_silent` drops, tells and retires.
- `race::laps_are_set_only_for_a_mode_that_ends_on_laps`, `rooms::laps_are_kept_only_for_a_mode_that_ends_on_laps`.
- `net_ground_truth::the_lobby_forks_real_races_...` now races **one lap to the finish line**:
  both clients' state is finished with a one-lap board, the phase is `Over("every person has
  finished")`, the room returns open with that note (43 s). Before, every lobby test ended at a limit.
- `extract_ground_truth` (above) and `net_ground_truth::a_race_child_stops_when_its_lobby_is_gone`.
- A finish line needs a real circuit, so there is no disc-free end-to-end test of one; the disc-free
  layers are the retirement and the lap gating above.

### Open

- ~~Session takeover does not re-send a pending hand-off~~ (fixed, part 5).
- ~~The room note carries the reason only~~ (part 11: the board travels in `End` and the room).
- The windowed client's return from the results table to the room is the menus lane's: the table
  says "x or escape leaves the race" and the `--online` flag path has no room screen to go back to.
- Omega's laps slider is 3 to 20; a room here may ask for 1 (chosen, for a short race).
- 2048 and Omega: this is not a format finding. The finish and retirement code is title-blind and
  ran on both (**ported**, with the table above as the ground truth); the track-stats fix concerns
  Pulse PSP's `FEData.wad` only (`track_stats::read` reads nothing on any other title,
  **checked, differs**).

## 8. The online menus (2026-10-16)

**Ours, chosen, not measured** except where it says Omega's. Omega's order, with our login:
MULTIPLAYER, ONLINE, a connect step, CREATE GAME or JOIN GAME, the settings (CREATE) or the room
list (JOIN), the room, where each person picks a ship (decided 2026-12-24: online and LAN pick after
joining; Omega's team selection before the room is not followed). Code: `crates/game/src/app/session/online.rs` (the state
machine, native only; `online_web.rs` is the browser's no-op), the rows in
`crates/game/src/online_screen.rs` (shared with the stills), the screens
`oag_ui_screens::join` in its list and lobby forms (the slot LAN uses, `stage.lan`, only one of
the two is ever live), the pages in `assets/ui/menu.toml` (`online`).

| Step | What the player sees | Notes |
| --- | --- | --- |
| ONLINE (MULTIPLAYER page) | the first time: YOUR NAME. Then CONNECTING... and the ONLINE page | "The menus' connect step", below |
| connecting | CONNECTING... on the list screen with only BACK | the dial runs off the frame thread (`oag_thread::Task`) |
| refused or unreachable | a screen with the reason: TRY AGAIN, CHANGE LOBBY, BACK | "The menus' connect step", below |
| ONLINE page | CREATE GAME, HOST GAME, JOIN GAME, LOBBY, BACK, and `LOBBY: <address>` under them | pushed on the welcome; BACK drops the connection |
| CREATE GAME | the RACE page (its START reads CONTINUE, and it opens on Single Race the first time), Track Select, then the room | Head to Head is dimmed (two people in a room of up to eight), as is Detonator (one person), and a stored one becomes a Single Race; Eliminator is open since weapons are online (2026-10-19) and carries the page's RULES, TARGET and KILLS (Pulse's FURY, `docs/gameplay/race-modes.md`, "FURY over the network"). A new room seats 8; its owner changes that in the room. AI fill follows the RACE page. A title with no Ship Select (2048) has the pick on the RACE page, its room has no TEAM row, and a joiner who never saw one sends the title's own default team (`oag_title::RaceDefaults::team`). Its room names the ship on the line under the settings, `TEAM FEISAR 2048` (`a_2048_room_names_the_players_ship`, 2026-12-24); Omega differs: its front end has Ship Select |
| JOIN GAME | the list, then the room chosen. In the list: owner left, title and head count right, the circuit, class and mode (the title's own circuit name) under the title while the cursor is on it; an empty list says NO GAMES YET: CREATE ONE | rows the server marks not joinable are dimmed with the reason (a room whose mod you lack says `YOU LACK THE MOD: <NAME> (<ID>)`; one you have another version of, `YOU HAVE ANOTHER VERSION OF: <NAME> (<ID>) <VERSION>`, first when both); the empty row makes a room instead; the list is asked for again every second |
| the room | one seat per person up to the room's size, `NAME (HOST)  READY`, `PICKING`, or `RESULTS` for somebody still on the end screens of the race before; TEAM, the person's ship (where the title has a Ship Select and the mode a team step): the last one flown, or none with `PICK A SHIP FIRST` when somebody in the room cannot fly that; START RACE for the host alone, whose cursor opens on it once it can be pressed; BACK leaves; the room's circuit, class and mode stand under the rows. **The owner also has ROOM SETTINGS** (the RACE page and Track Select again, seeded with the room's own mode, class and circuit; START sends `Edit` and the room is back; BACK leaves it as it was) **and MAX PLAYERS** (confirm or a click one more, left and right one either way, wrapping between the people already seated and 8; the server holds the number and asks the latest to join to go if it ever shrinks below the head count). An edit clears every ready and the pick is sent again by itself | the pick is the ready (sent once in the room, and again if an edit clears it); the line under the title is the room's note, then where the room is: the host's prompt, "number N in line" while another game races (`Phase::Queued`), the countdown |
| the race | the ordinary network race (`Pending`, tick-0 check, `launch_race`) with the seat token | the lobby link is polled in every stage and kept open for the whole race |
| after the race | the room again, with the room's note ("--max-ticks reached", a crashed child, ...) | `Session::online_menus_opened`, called as the menus reopen |

**Notices** (all on screen, none only in the log): lobby unreachable or build refused (the
screen with TRY AGAIN, with the reason), a join refused (room full, started, no such room: the line under
the room list for five seconds), a refused START (not enough people, someone has not picked), the
host kicked or the room gone (`Left { reason }`: a screen of its own with BACK), the lobby closing
mid-flow (the same), the race child failing to come up (the room's note after the return).

### The menus' connect step

**Ours, chosen (2026-12-17).** `session/online/flow.rs` decides it, with no socket behind it;
`connect.rs` shows it.

- **The default lobby** is `oag_game::online_screen::DEFAULT_LOBBY`, port 47600. An empty
  `[online] address` means it, so a later build can move it; a saved address stays. Its
  certificate is checked by name against the authorities
  ([server-certificate.md](server-certificate.md)). Nothing contacts it before ONLINE is opened.
- **The name** is the player's one name (`[player] name`, the OPTIONS page's PLAYER NAME), on a
  LAN too. ONLINE asks for it only when none is stored; a name typed there is the new player name.
  A letter with a mark is written plainly (`ë` as `e`, `ü` as `ue`).
- **A lobby typed in** is saved only when it welcomes. DEFAULT LOBBY is saved at once.
- **A lobby not reached** shows the reason over TRY AGAIN, CHANGE LOBBY and BACK. CHANGE LOBBY
  asks the address and then the certificate; away from the default lobby it first offers
  ENTER ADDRESS or DEFAULT LOBBY.
- **The ONLINE page's LOBBY row** offers ENTER ADDRESS, DEFAULT LOBBY (hidden on the default) and
  NAME. It is one row because HD draws the page as a strip that holds five tabs.
- **A refused name** asks for another, with the lobby's words under it. A lobby holds a name
  until it has seen the earlier connection go, so a game relaunched at once can meet this.
- **A version refusal** says DIFFERENT VERSION and to use the lobby's. The refusal
  carries both build hashes, which do not order; saying which side is older needs a comparable
  number in `Rejected` (a build date or release ordinal).
- **Developer flags**: `--default-lobby HOST:PORT` stands in for the default lobby and
  `--lobby-ca PEM` adds an authority. Every test and capture uses the first.
- **The web build** has no transport: the ONLINE row does nothing there.

`crates/game/tests/online_connect_ground_truth.rs` walks it headless against a real
`oag-server lobby` with an authority's certificate: a fresh profile, a second visit, an
unreachable default, another lobby joined and the default restored, and a room joined from the
menus and raced. On 2026-12-17 the keyboard and mouse were also walked in a window on X11
(lavapipe); touch and a physical pad were not.

**The address keyboard has a colon and brackets** (`ADDRESS_KEYS` gained `:[]`, a fifth row, shared
with LAN's address keyboard), so `host:60500`, `[::1]:60500` and a bare `::1` (bracketed for the
dial) are typed on the pad; no port means 60000. **Chosen, not measured:** the room's size is
2 to 8 for every title (`oag_net::wire::online::MAX_PLAYERS`, Omega's eight rows); no title
crate carries a measured grid size, so none is capped lower. Weapons, laps, barrel rolls, Pilot Assist and the zone
target are rows on the room screen (part 9).
A 64-digit certificate is drawn on two lines, readable on every face, where it ran off the panel
on every title. `--online` stays the headless command-line flow of part 5 (it does not open the
screens).

**Walked live, 2026-10-16** (`online-menus-titles`): Pure, HD, 2048 and Omega
each from a fresh profile's front end through the three keyboards, CREATE, JOIN, ready, START, the
hand-off, the race to `--max-ticks 600` and both clients back in the room (Omega's clients crawl
on software Vulkan and took minutes to reach the end; they did). Found and fixed on the way: the
certificate ran off the keyboard panel on every title; 2048's joiner never became ready (its
stored team is not in the roster and there is no Ship Select to pick one); HD and Omega's room
said "PLAYER 2 PRESS START TO JOIN" for a seat somebody arrives at over the network (the disc's
local-split line, `FE_GUEST_JOIN`; **LAN's host lobby had the same line and loses it too**). Checked, not
changed: a fresh profile's MODE is Time Trial, which with two people is Pulse's measured multiplayer
Time Trial (`oag_race::Mode::is_multiplayer_time_trial`), so it is a legitimate room; circuit names
on 2048 (`square`) and Omega (`16_Track`) are the raw ids because the RACE and Track Select pages
of those titles show the same ids (the room line and the race loaded the same circuit); 2048's
TEAM row shows a clipped raw craft id, a general front-end matter. The pointer was walked on Pure and
HD: the list, the room, MAX PLAYERS, ROOM SETTINGS and BACK. **A full room is twelve rows for its
owner** (eight seats, ROOM SETTINGS, MAX PLAYERS, START, BACK), which ran START and BACK off the
picture on both PSP titles: the join screen now closes its rows up to fit above the footer
(`Join::layout`, shared by the drawing and the pointer's hit-test, down to 0.4 of the usual
size), checked in stills of an eight-person room on Pulse, Pure, HD and 2048 and in a test
that clicks BACK. The room's note wins over the START line when the two do not fit one line,
because the note is where a failed race says why.

**Earlier, 2026-10-16** (Pulse PSP EU, a debug build, `oag-server lobby` on localhost, two
windowed `oag-game` clients each in its own Xvfb on lavapipe, driven by xdotool, mouse for the
first screens and held keys after): connect (including the refused build, with both builds named),
the hub, CREATE (RACE page, Track Select, Ship Select), JOIN (Ship Select, the list with the room
and its circuit line, the room), the host's START, the hand-off, the race to `--max-ticks 300`,
and both clients back in the room with "--max-ticks reached". Stills of the room and the list on
Pulse and HD (`--menu-page online-room:3`, `online-list:3:0`): HD draws its own strip look.

## 9. Omega's room settings, on every title (2026-10-19)

Omega's `MP Select` (the create page, and `Edit Settings` in the lobby) is HD's, carried forward
(part 1, "Checked against HD"). Each row below was read from `data09.psarc`'s
`network_definition.xml` and `languages/english/entries.xml`; HD's rows from `DATA00`, `DATA05`
and `DATA06`. **What is carried is Omega's (the rows, ranges and labels); that the settings behave
as the engine implements them online is ours, chosen, not measured**: the original has no network
race to measure.

| Omega row | Values and default | Verdict |
| --- | --- | --- |
| Laps | 3 to 20 (HD default 3) | **Carried** (part 7); a room may ask for 1 (chosen) and `0` is the mode's own |
| Barrel rolls (`MAN_2_BR`, "BARREL ROLL") | On, Off; no default authored | **Carried** as `RoomSettings.no_barrel_rolls`; a new room has rolls on |
| Pilot assist allowed (`FE_PILOT_ASSIST_ALLOWED`) | On, Off; no default authored | **Carried** as `RoomSettings.pilot_assist`; a new room allows it (chosen: the list names On first) |
| Zone target (`FE_ZONE_TARGET`, `NumberOfNitroLevels`) | 15 to 55 step 5, default 30 | **Carried** as `RoomSettings.zone_target`, Zone rooms only |
| Eliminations (`IG_HUD_TARGET`, `NumberOfEliminations`) | 50 to 600 step 25, default 200 | **Omega's own value is not carried (checked, differs)**: its unit is not a kill count (Pulse's kill target is 5 to 10, `Options::eliminator_kill_target`); a PULSE Eliminator room carries the page's `KILLS` pick (`eliminator_kill_target`). A score Eliminator (HD, Omega, Pulse's FURY) carries `RoomSettings.eliminator_score_target`, a step of its own row, untouched where the row opens (Omega's `default` of 200) |
| Weapons (`RB_WEAP`) | On/Off, default On | **Carried** as `RoomSettings.weapons` (2026-10-19, ADR-0071); only a Single Race shows the row; every other mode keeps its own rule (ADR-0109). Label read from the title's own `RB_WEAP` where its disc has it (Omega, HD), else `OAG_ONLINE_WEAPONS` |
| Weapon hints, Pure racing | On/Off | Not rows |
| Availability (PUBLIC, INVITE ONLY) | 0, 1 | Not built (no invite-only, item 6) |
| Respawns | `aList`, disabled in the XML | Not a setting in Omega either |
| Max players | `aList`, disabled, 8 | Ours is the room's `max_players` (part 8) |

**How each reaches the race.** `RoomSettings` (the owner's) grew `no_barrel_rolls`, `pilot_assist`
and `zone_target`; `RaceParams` (what both ends load) grew `no_barrel_rolls`, `assists` (one Pilot
Assist level per seat, an index into `oag_physics::pilot_assist::Level::ALL`) and `zone_target`.
Wire v1 was edited in place. The lobby validates (`Rooms::validate`: a zone target only in Zone,
raised or lowered into 15 to 55) and builds the params at launch (`launch_for`). Both ends then
call `oag_net::race::prepare`, the one function that already forced Pilot Assist off, which now:

- sets each seat's level from `assists` (`RaceSim::set_pilot_assist_seat`; the level is per slot in the
  sim now, `Sim::pilot_assist_levels`), which is the lobby's gate: with the room's assist off,
  every entry is `0`;
- turns barrel rolls off for every craft, the AI included (`RaceSim::set_barrel_rolls`, read as
  `Environment::barrel_rolls` in `oag_physics::forces`; the gesture is never read, so no roll arms
  and no shield is spent);
- gives a Zone race its ending (`RaceSim::set_zone_target`, `RaceState::zone_target`: the race ends
  on the step that reaches the target zone; a zone is 600 ticks). **Chosen, not measured**:
  Omega's slider is the only zone target a race ever has, and the original's own Zone ends only on
  destruction. `RaceState::zone_target` is hashed only while set, so every race without one keeps
  its committed hash and two ends that disagree about it differ at tick 0.

A person's own level (`controls.pilot_assist` in their settings, or `--online-assist`) travels in
their `Ready` (a pick is the ready, so it is sent with the pick and again after every edit).
`oag-server` (`--no-barrel-rolls`, `--zone-target`, `--assists off,normal`) and `oag-game`
(`--online-no-barrel-rolls`, `--online-no-pilot-assist`, `--online-zone-target`, `--online-assist`)
set them from the command line.

**The room screen.** The owner's LAPS row became a generic `Setting` row
(`oag_ui_screens::join::Setting`: Laps, BarrelRolls, PilotAssist, ZoneTarget), so one mechanism
holds all four: a click or the pad's left and right steps it, it is a pointer row like MAX PLAYERS,
and the rows that do not apply (laps outside a lap mode, the zone target outside Zone) are not
there. An edit clears every ready as before. Labels read the title's own string first
(`MAN_2_BR` on HD, 2048 and Omega; `FE_PILOT_ASSIST_ALLOWED` and `FE_ZONE_TARGET` on 2048 and Omega;
`FE_ON`, `FE_OFF`), else this project's own (`OAG_ONLINE_BARREL_ROLLS`, `OAG_ONLINE_PILOT_ASSIST`,
`OAG_ONLINE_ZONE_TARGET`, `OAG_ONLINE_ON`, `OAG_ONLINE_OFF`, `OAG_ONLINE_ZONE_NONE`, in all four
language files, machine translations `human = false`), which is what Pulse and Pure show. The zone
row says NONE for `0`, the original's Zone, which is a choice Omega's slider does not offer. The
mirror rule needed nothing of its own: the screen is shared, Pure shows Pulse's strings and 2048
shows HD's via Omega (`MAN_2_BR`) or its own.

**Walked, 2026-10-19.** Stills (`--menu-page online-room:8`) of the fullest room (eight seats, the
five owner rows, START, BACK: fifteen rows, all on the picture) on Pulse, Pure, HD, 2048 and Omega
(each draws its own face; HD, 2048 and Omega say their own "BARREL ROLL", Pulse and Pure this
project's "BARREL ROLLS"; Pure's START RACE and BACK sit tight against each other at fifteen rows
but do not overlap). Localhost two-client races, the real `oag-server lobby` forking the race
child, `--net-bot` clients, debug builds. Every client log was searched whole for `bad [1-9]`:
none, in any run below. What each run **exercised**:

| Run | Setting reached the race | Exercised |
| --- | --- | --- |
| Pulse PSP EU, Zone, target 15, 12000-tick cap | zone target | both clients and the server ended the race on tick 9271 (15 zones of 600 ticks plus the countdown), `every person has finished`, 0 bad hashes |
| Pulse PSP EU, single race, 900 ticks, rolls off, assists `[extreme, normal]` | rolls, assists | the lobby's `RaceParams` carried both; Pulse's `Laws` may hold none for a level (not checked), so this run shows agreement, not the assist acting |
| HD (PS3 EU) and 2048 (Vita folder), single race, 900 ticks, same settings | rolls, assists | the same, on the titles that author the laws; 0 bad hashes |
| Pure PSP EU (600 ticks), HD, 2048, Omega (PS4 folder) (400 ticks), Zone, rolls off, assists, zone target 20 | carried (the server's `RaceParams` line) | **the target was never reached** (20 zones is 12000 ticks), and `pilot_assist_input` turns the assist off in Zone, so these four prove the fields travel and the ends agree, nothing more |

The disc-backed `room_settings_ground_truth` test is what proves each reaches the race: it loads Pulse
with the settings, reads each seat's level, the roll switch and the target back off the `Race`, and
runs a one-zone Zone race to its end next to one with no target. `ship_dynamics`'s
`a_room_with_barrel_rolls_off_never_arms_one` proves the roll gate itself (a craft that arms and
pays with rolls on, and neither with them off).

**Who wins a zone-target race.** No craft has a standing finish in Zone (`Standing::update` ends on laps
only), so the board ranks by `oag_race::places`'s racers rule: distance covered at the end, ties by
slot. Every person reaches the target zone on the same tick; the first place is whoever got
furthest round, not the owner.

**Replays and ghosts.** An online race records neither: a ghost is a one-person Time Trial
(`race_stage/ghost.rs`), and no replay recording was found on the online path (searched, not
proven absent). A replay of a networked race would need the room's settings in its header.

**Open.** The room screen's new rows are walked as stills, not clicked live on every title (the
pointer is covered by the row tests); Omega's remaining sub-pages (kick, friends, invite-only) and
the Eliminations target is the page's `TARGET`, with no row on the room screen (the `KILLS` pick under PULSE rules); LAN keeps the originals' race (rolls on, no assist,
Zone's own ending); a Zone room cannot be given a target above 55 or between the fives (the slider's
own steps).

## Sources

- Omega `data09.psarc` front-end XML and `english/entries.xml`, via `scripts/psarc.py`;
  HD's same files from `hdfury-ps3-eu-dec.iso` (`DATA00`/`DATA02`).
- shadPS4 0.20.0 (`/usr/bin/shadps4`), its [quickstart](https://shadps4.net/quickstart/),
  `src/core/libraries/np/np_matching2/np_matching2.cpp` in the repository, and
  compatibility issue 487 (linked above).
- Omega `eboot.bin` v1.00 in Ghidra (`/omega/eboot-ps4-omega-eu.bin`), string searches only:
  no function was read, no name was recovered, `names.tsv` is unchanged.
## 10. Weapons (2026-10-19)

Weapons are predicted simulation, not server events: the client already simulates the whole
`RaceSim`, a fire is a button edge in the wire's input, and the one thing missing was a correction
trigger for discrete state. Decision, tables and the 2 and 4 client numbers are in
[ADR-0071](../architecture/adr/0071-weapons-are-predicted-simulation-with-a-discrete-state-correction-trigger.md);
the code is `oag_net::weapon_sync`, the test `crates/net/tests/weapons_ground_truth.rs`.

- The room's `weapons` byte reaches `RaceParams::weapons` at launch (`launch_for`); outside a Single Race
  the mode's own rule replaces it (`Rooms::validate`, ADR-0109). `oag-server` takes `--no-weapons`; `oag-game --online-create` takes
  `--online-no-weapons`. A bot (`--net-bot`) fires what it holds.
- The room screen has a `Setting::Weapons` row (in a Single Race room alone). Eliminator is no longer
  dimmed on the ONLINE RACE page; Head to Head still is (`OAG_ONLINE_MODE_TWO_ONLY`).
- How late another person's shot first shows (at most 15 ticks at 5 percent loss and 30 ms
  jitter, capped at 33) and what a fire seen late looks like are in
  [the networking page](README.md#a-shots-first-appearance-2026-11-11); the two-person
  weapons race there also ran against a remote host over IPv4 alone, which the runs above
  (IPv6 only) had not covered.
- **Checked against the other titles' rows:** the label id `RB_WEAP` is Omega's and HD's `MP Select`
  (read from `network_definition.xml`); 2048 and Pure/Pulse show this project's own words. The
  weapon rules themselves are each title's (Pulse's law where unmeasured, per the project's rule).

## 11. The end screen, a rematch and kick (2026-10-19)

**Ours, chosen, not measured**, except where Omega's own strings are named. Code: `crates/net/src/wire/board.rs`,
`online/rooms.rs` (`rematch`, `kick`, `race_over`), `crates/game/src/net_play.rs`,
`crates/game/src/app/session/online.rs`, `crates/game/src/online_screen.rs`; tests in `rooms/tests/after_race.rs`,
`tests/online.rs` and `tests/net_ground_truth.rs`.

### The board

The server's own final board (`wire::board::Board`: per craft the place, slot, the person's name or empty for an AI
craft, laps, finish ticks, best lap and the Eliminator's eliminations) travels three ways:

1. **Race child to lobby.** `oag-server race` prints `race-board <hex>` (the same hex-line shape as the job) before
   `race-over`. `ChildHandle` reads it from the tail of the child's output with the reason; `Status::Over` carries an
   `Ended { reason, board }`. A child that crashed, timed out or never came up has no board line and the board is empty.
2. **Race child to every client.** `Control::End { reason, board }`. The board is `Host::board()`, built by
   `oag_net::race::final_board` from `race.results()`. It is empty when the race ended with nobody placed (everyone left,
   a limit before a finish, a dropped seat's `End`).
3. **Lobby to every member, through the room.** `Rooms::race_over(room, reason, board)` stores it on the room and
   `Snapshot.board` carries it on every later push, so a member who joins after the race also sees it.

The clients still derive their own board from their confirmed state (the tick hash proves it equal), and **both agree**:
`NetPlay::check_server_board` compares the two (`Board::same_race_as`, ignoring names, which only the server knows)
once the race is over and logs `net: the server's board matches this client's`, or an error naming both.
`net_ground_truth::the_lobby_forks_real_races_...` asserts on a real Pulse race that each client's `End` board is the
client's own board, names both people (slot 0 Ada, slot 1 Bob), is the same on both, and is what the room holds
afterwards.

**What a client's end screen shows.** The title's own EndRace screens (`session/endrace.rs`): on Pulse and Pure the
multiplayer table (`PRO_POS`, `PRO_NAME`, `PRO_TOT_TIME`, the same `PeopleResults` a local split screen on a PSP pressing
gets), on HD and Omega the field grid, in Eliminator and Zone the mode's own tables. **A network race is not a split screen
for anything else**: the loyalty, the medal and the menu rows are what they were before, and the PS2's two stacked
`EndRace Results Split` tables stay a local split screen's (they say only a place, not who). **The name column is a
person's name** where the race knows one (`SimRace::set_person_names`, set from the room's members in seat order at the hand-off;
`scoreboard::Row.name`), else `PLAYER n`. That the original's multiplayer table prints the person's name in `PRO_NAME` is
what `endrace/people.rs` already records for Pulse's network-play branch; HD's `PI001` fills its name cell the same way, so the
name is the authored behaviour, the seat fallback is ours. Opponents are not named by the HD grid (its authored column).
The built-in results table (no `EndRace_Definition.xml`) prints the name upper-cased in the craft column. **Which route each title takes** (read from the code, `oag_game::endrace::dialect` and `endrace_entry`): Pulse (its own
`EndRace_Definition.xml`, the `PeopleResults` table) and HD (the field grid) were walked; **Omega names no
`EndRace_Definition.xml` (`endrace_entry: None`)**, so a network race there draws the built-in results table, which now
names each person (`scoreboard::craft_label`, tested); **Pure's own pages** (`EndRaceDialect::Pure`) summarise one person, so a network race several
people flew keeps the built-in table there too; **2048 is the touch dialect**, whose pages summarise one racer, so a
network race of several people keeps the built-in table over them, as a split screen already did (`build_endrace_touch`,
**checked, differs**: 2048 and Omega do not use HD's grid). None of Pure, Omega or 2048 was walked live. The mode/team fix
below is in `build_endrace` only: the touch route reads neither. Walked live on Pulse
PSP: the first two screens a person sees after the line were the two stacked split tables before this choice (4TH PLACE and
8TH PLACE, nobody named), which is why the table is the named one.

**The room screen after a race** says where each person came in, on their seat: `ADA (HOST)  READY  #2 3.03.00` (the place,
and the time for a craft that finished), `online_screen::seat_line`. Stills: `--menu-page online-room-raced:4:2`.

### Rematch

`Message::Rematch` (client to lobby, `LobbyClient::rematch`). RACE AGAIN on an online end screen sends it and then leaves
the finished race for the room, which is where the menus always come back to (`MenuOption::RaceAgain` on a network race).
Server rule (`Rooms::rematch`, `try_rematch`):

- The sender is ready with the team they last picked, **now** if the room is open, or **when the race ends** if it is
  still running (`Occupant.again`; a person who finishes first presses RACE AGAIN while the others are still racing).
  Picks are otherwise cleared at the end of a race as before.
- From the **owner** it also arms the room's start (`Room.armed`): the start fires by itself, as the owner's `Start`, the
  moment the room is open, has enough people and everybody is ready. Until then the room's note keeps the last race's
  reason and appends the wait (`every person has finished - rematch, waiting for: bob`), and `Snapshot.rematch` is set. A guest's
  ask puts "NAME wants to race again" in the note.
- **The same settings**: a rematch never touches `RoomSettings`; the launch is the room's own (a new seed, `launches` is
  mixed in on purpose). Changing the track is the owner's ROOM SETTINGS row, which the room already has and which clears
  every ready and disarms the rematch; there is no second change-track path.
- **Someone leaves meanwhile**: through `leave()`. If the owner leaves, the request dies with them (the new owner presses
  RACE AGAIN themselves); if the room drops below `MIN_PLAYERS` the request is disarmed with the room's note saying who
  left; a leaver who was ready simply is not seated. A person who is back in the room is ready again by the existing rule
  (the pick is the ready, sent by itself once the room is open), so **returning to the room by any route means ready**; BACK
  leaves it.
- A pick sent while the room is still racing was refused and never resent; the client now sends the pick only when the
  room is open.

**Omega's own words** (`endrace_definition.xml` in `data09.psarc`, and HD's `DATA02.PSARC` copy): the multiplayer end menu
is two blocks, `return_to_lobby` (label `IG_PAUSE_QUIT`, goes to `Kill Game Multiplayer`) and `view_MP_again`
(`ER_VIEW_AGAIN`); the single-player block `race_again` is not in it. The string tables of HD and Omega also hold
`ER_HOST_RACE_AGAIN` ("THE HOST HAS DECIDED TO RACE AGAIN."), `ER_GOTO_NEW_LOBBY` ("GO TO NEW LOBBY"),
`ER_RETURN_L` ("RETURN TO LOBBY") and `FE_RETURNING_TO_LOBBY`, `ONL_IGM_RTL_COUNTDOWN` ("You will be returned to the lobby in
%d second(s)"). So **Omega's rematch is the host's decision**, announced to the others; ours keeps the owner as the one who
starts it and a guest asking is a ready-up, and the room tells a guest the owner has asked (`Snapshot.rematch`) with
`ER_HOST_RACE_AGAIN` (the disc's own text where its table has it, which HD's and Omega's do; ours, `OAG_ONLINE_HOST_RACE_AGAIN`,
elsewhere). **Not wired from the disc:** the menu rows (our RACE AGAIN
row is the title's own `ER_RACE_AGAIN`, which the MP block does not author), the 'GO TO NEW LOBBY' flow (a host who
changes the settings) and the countdown to the return.

### Kick

**Chosen.** A confirm on another person's row asks first (`Purpose::KickPlayer`, opened on CANCEL). So does leaving a
network race that still runs: the first Escape, BACK or START says PRESS AGAIN TO LEAVE THE RACE (TAP PAUSE AGAIN TO LEAVE by touch) for 3 seconds, a second
one inside that time leaves (`session/leave_race.rs`). START is there because it cannot pause a network race and is a pad's
only other button. A race this player has finished is left at once.

**A race that ends before its finish says why (chosen).** `oag_net::ended::Early` reads the server's reason: THE RACE
ENDED EARLY, THE RACE COULD NOT BE LOADED, THE RACE STARTED WITHOUT YOU (this game was still loading), THE HOST LEFT THE
GAME. The room's status line says it for five seconds; a LAN game, with no room to be back in, says it over the menus.

`Message::Kick { name }`, owner only (`Rooms::kick` goes through `owned()`), in an open or queued room (not once the
countdown or the race is running: refused `Started`). The kicked person is sent `Left` with the reason ("the host removed
you from this game", shown as a screen of its own with BACK, the existing `Left` handling), the others see the room without
them and the note "NAME was removed by the host".

**Rejoin rule (chosen):** the room remembers the name (case-blind) for as long as the room exists. A join into that room is
refused `Refusal::Kicked` ("the host removed you from this game"), the room list shows the room as not joinable to that
person, and a new session under the same name is refused the same way (the name is the identity here: names are unique per
session, ADR trust model). Any other room is open to them. When the room closes the ban goes with it; the owner leaving
does not lift it. Not a ban of the person's address (online is server-authoritative with a trust model that has no client
anti-cheat; a determined person rejoins under another name).

On the screen the owner's cursor on another person's seat says `CONFIRM TO REMOVE THIS PERSON FROM THE GAME` (`TAP AGAIN TO REMOVE` by touch)
(`OAG_ONLINE_KICK_HINT`, with its German, French and Brazilian Portuguese text) and a confirm or a click on that seat
(`Event::Leave(seat)` in the room form, the same event the room list reads as "chosen") sends the kick; the owner's own seat
does nothing. **Pointer: the click is the confirm, the same hit-test as every row.** Omega authors no host kick: its
`KickFromGame` screen is reached from code (`LobbyCommand mode="kick"`, ranked game end and server errors, one dialog with
`TRC_ONL_SERVER`) and the `ONL_KICK_*` strings are the compatibility kicks (content, started, blocked list, no ship picked in
time). **Not in Omega, so ours, chosen.**

### Tests

- Disc-free: `wire` round trips (the board in `End` and the room snapshot, `Rematch`, `Kick`, `Refusal::Kicked`);
  `rooms/tests/after_race.rs` (the board reaches every member; a rematch from the owner fires once everyone is ready under
  the same settings, taking its picks from the last race; a member who asks while racing is ready at the end; a rematch dies
  with its owner or below the minimum; only the owner kicks, by case-blind name, never themselves, never during a start,
  and the kicked person is refused back by the join and in the list, also under a new session); `tests/online.rs` over real
  sockets with a fake race child that prints `race-board` (the board arrives at both members, a second hand-off arrives
  after both rematch and the settings are equal, a guest cannot kick, the owner can, the kicked person is told and refused
  on rejoin). The fake child waits at a gate file (the `online-crash-flake` pattern), with a marker file so a second run waits
  at its own gate.
- Disc-backed: `net_ground_truth::the_lobby_forks_real_races_...` (Pulse PSP, a real child, one lap): both clients'
  `End` board equals their own, names both people and equals the room's, then both ask for a rematch and a second hand-off
  arrives under the same settings.
- `online_screen/tests.rs`: the seat line, the kick hint for the owner only. `results_tables` and the HD draw list: the
  name in place of `PLAYER n`.

### Walked live (2026-10-19)

Two windowed `oag-game --net-bot` clients (Ada owns the room, Bob joins) on Xvfb `:97` with software Vulkan, a real
`oag-server lobby` on loopback (lobby 60510, race 60511), one lap each, over the menus as a player sees them: connect (the
remembered address, certificate and name), CREATE GAME, Track Select, Ship Select, the room (LAPS stepped to 1 with a click),
JOIN GAME and the room list, START RACE, the race, the end screens, the room again. **Pulse PSP EU** and **HD (PS3 EU)**.

- **The board.** Both clients logged `net: the server's board matches this client's (8 rows)` after every race (Pulse 3 races,
  HD 3 races), 0 bad hashes. Pulse's end screen after the line is the named table (`RESULTS`, `POS`, `NAME`, `TOTAL RACE TIME`,
  ADA and BOB on the two highlighted rows, the AI craft by team); HD's is the field grid with `Ada` and `Bob` on the two
  highlighted rows and the headline `7TH PLACE`. The first Pulse walk showed the PS2's stacked split tables (`4TH PLACE`,
  `8TH PLACE`, nobody named), which is why a network race no longer takes that route.
- **A bug the walk found, fixed:** a person who **joined** a room read the end screen's mode (and the team their loyalty is
  banked for) from their own RACE page instead of the server's race, so on HD the joiner's end screen was
  `TIME TRIAL COMPLETE!` over a broken table while the owner's was `7TH PLACE`; the room's owner never saw it because their page
  is the room's. `build_endrace` now reads a network race's mode from the world and its team from the race's roster. The
  same joiner on the rebuilt binary: `7TH PLACE`, `Ada`, `Bob`.
- **The room afterwards**: the seats say `#3`, `#6 0.42.73`; the owner's
  note is `EVERY PERSON HAS FINISHED`, then `... - REMATCH, WAITING FOR: BOB` once the owner asked. The first Pulse still put
  the time into the `PLAYER n` label on a guest's room screen (the widest face); the line now drops the time first
  (`SEAT_GLYPHS`).
- **Rematch**: Ada's RACE AGAIN took her to the room with the rematch armed; Bob's return to the room (RETURN TO MENUS, which
  is a ready by the rule above) started the second race by itself under the same settings, on Pulse and on HD (a third race
  after a second joiner). Both clients matched the server's board each time.
- **Kick**: the cursor on Bob's seat read `CONFIRM TO REMOVE THIS PERSON FROM THE GAME`, a click on it sent the kick, Bob's
  client showed `THE HOST REMOVED YOU FROM THIS GAME` with BACK, and in JOIN GAME the room was listed dimmed (not joinable)
  and could not be chosen.
- **Not walked:** a pad-only kick (the confirm path is the same `Event::Leave` as the click and is read by the pad's
  `confirm()`, covered by the room form's own tests), and Pure, Omega, 2048 and the PS2 pressing: their routes are above
  (**checked, differs** from HD's grid: Omega the built-in table, Pure the built-in table for several people over its own pages, 2048 the built-in table over its touch pages);
  the board, the names and all the lobby code are title-blind.

## 12. Player-hosted races (2026-11-17)

Design and reasons: [ADR-0092](../architecture/adr/0092-a-player-hosted-race-is-a-room-whose-owner-runs-the-race-host.md). This part is what is built and how to
run it. **Chosen, not measured**, like the rest of the lobby.

### What a player does

HOST GAME on the ONLINE page first says who learns this machine's address (below), then walks
CREATE GAME's pages and offers this machine as the room's race host (`--online-create
--online-host` offers it without the notice: it is a command line). The game opens its hosting port (UDP 4435,
`[online] host_port` in `settings.toml` or `--online-host-port`), the lobby dials that port from
its side, and only then lists the room, marked **PLAYER-HOSTED** beside the host's name. The
port has to be reachable from the lobby: open, or forwarded to this machine by the router. The
game asks the router for that itself where the router allows it (part 19). A
refusal names the port. Everybody else joins the room as they join any other; at START the race
runs on the host's machine and the lobby hands each member the host's address.

The mark's one line is "PLAYER-HOSTED: RUN BY A PLAYER, NOT THE SERVER - UNOFFICIAL" (under the
list, while a room on it carries the mark). Not on the line, and true: latency favours the host, no
record is kept, and the host and its guests see each other's addresses.

### The menus' host path (2026-12-17)

**Ours, chosen.** `session/online/host.rs`.

- **The address notice** is asked every time, before anything reaches the lobby: the
  existing yes/no prompt (`Confirm`), opened on CANCEL. It says that players connect
  directly to the host and can find out its IP address: no screen shows it, but their game dials it,
  so any network tool does. Our own log names it at `debug` only. CANCEL, BACK and escape leave the ONLINE page with nothing sent.
- **Coming back from a race.** A client predicts its own finish about a second ahead of the
  host's confirmed state. Pressing through the end screens inside that second used to close
  the seat and, for a host, end the race: the finish was missing from the result and a guest
  still racing was cut off. A finished race's link is now held for 3 s (`PARTING`) and only a
  race left unfinished ends the hosted race (ADR-0092 decision 5). Both ends do it, so it
  also covers races the lobby runs.
- **Backing out while the port is checked** closes the port and sends no `Leave` (there is no
  room yet). A hosted room that appears afterwards, owned by this person and hosted by nobody,
  is left at once, and the check's refusal is not said.
- **HOST GAME again before the answer.** A lobby answer names no offer, so the new offer is
  held until the old one is answered (its room is left, its refusal not said) and until the
  lobby's 5 s between two offers have passed (2026-12-24). A refusal no offer can get (a join,
  a pick, a START: `answers_an_offer`) is not that answer, and one read in the same poll as an
  offer's does not replace it.
- **Nothing to start before the room.** The room screen has no START until the lobby has sent
  the room.
- **A dial nothing answers** (5 s, race or LAN host) says `CAN'T REACH THE RACE: TRY AGAIN`;
  the address stays in the log. Other dial errors are still shown as the transport words them.
- **What the player is told.** The port held on this machine: `UDP PORT n IS IN USE ON THIS
  MACHINE`. The lobby's probe failing: `THE LOBBY CANNOT REACH UDP PORT n: OPEN OR FORWARD
  IT`. A ban, a full lobby and the other refusals say the lobby's own words (English). A lost
  lobby says `LOBBY CONNECTION LOST` once, as the menus come back if a race was running (the
  transport's error goes to the log); BACK then leaves online play and the ONLINE page.

Walked on localhost on Pulse, Pure, Pulse PS2, HD and 2048 at 960x544 and 1920x1080 in English
and German (notice, the room as host, a held port). Tested by
`online_connect_ground_truth` (a hosted race joined from a second game's menus to the line, and
the failures) and `session::online::tests::hosting`. Touch was not walked (it is the pointer's
path), nor a physical pad, nor a real router.

### The messages

- Client to lobby: `HostRoom { settings, offer }` with `offer = { port, cert_hash, key,
  signature }`; `HostUp { room }` once the race is loaded and again once a second while it runs;
  `HostOver { room, reason, board }`.
- Lobby to the host: `Launch { room, job }`, the `RaceJob` a race child reads from its standard
  input.
- `RoomInfo` and `Snapshot` carry `player_hosted`; `RoomInfo` also carries `missing`, the host's
  race mods the person listing has not installed.

The signature is Ed25519 (`ring`) over `"OAG-HOST-1" | lobby certificate hash | session token |
port | cert_hash` (`HostOffer::statement`). The key pair is made on first use and kept in
`identity.toml` in the configuration directory (`oag_game::identity`, mode 0600).

### A name after its game is gone (2026-12-17)

**Measured** on localhost with a real client process against a real lobby socket, before
this change: a game that quit, one that was killed (`SIGKILL`) and one whose network went
(`SIGSTOP`) each held its name for **30.0 s**, QUIC's idle timeout. A quit sent nothing: the
transport's threads stop with `main`. A seated player was held `SEAT_GRACE` (30 s) longer.

- **A quit says goodbye.** `oag-game` calls `oag_net::wt::shutdown` on the way out, which
  closes every link with its own close code and waits at most 1.5 s. The lobby drops a
  person who quit at once, seated or not; `SEAT_GRACE` is kept for links lost or closed
  otherwise. A player-hosted race's guests and a LAN host's joiners hear of a quit the same
  way.
- **A killed or cut-off game takes its name back.** The hello carries `proof`, the player
  key's Ed25519 signature over `"oag lobby hello\0" | the connection's TLS exporter value |
  name` (`online::hostkey::hello_statement`). The exporter value is different on every
  connection and known to its two ends alone, so a proof cannot be moved or replayed. A
  hello whose key and name (case-blind) match a connected session, with a proof that
  verifies, **ends that session** and then joins like any other: no room, seat or token is
  inherited. The public key alone, which a race job holds, does nothing. A hello the lobby
  would refuse anyway (closing, another build) ends nobody. Every statement the key signs
  opens with its own tag, so no other signature reads as this one.
- **Not covered:** a game with no key file (the browser build has no exporter either) keeps
  the 30 s wait; a player with a different profile is a different player and is refused; a
  full lobby refuses the relaunch as `Full` before reading its hello; a second game started
  with the same profile and name ends the first one's lobby session.

Reproduce the old wait: join, kill the client and join again with no key. Real `oag-game` and
`oag-server` processes on localhost (Pulse): relaunched after
`SIGKILL`, `SIGSTOP` or Ctrl-C, welcomed in under 0.6 s; after two players quit mid-race,
two new profiles took their names at once. Tests: `name_held` (client processes, the
hostile hello).

### Where it lives

| Piece | Where |
| --- | --- |
| The key pair and the offer | `oag_net::online::hostkey`, `oag_game::identity` |
| The lobby's side: signature, bans, limits, probe, launch, hand-off | `crates/net/src/online/server/hosting.rs` |
| The ban file | `oag_net::online::moderation` |
| A hosted room's rules (no queue, the owner's edition, closes with its owner) | `oag_net::online::rooms` |
| The host thread on the player's machine | `oag_net::online::player_host` |
| The game's side, menus and `--online` | `oag_game::online::Hosting`, `session::online` |

### Limits on what a host controls

| Limit | Value |
| --- | --- |
| Player-hosted rooms in all, probes included | 32 (`MAX_HOSTED_ROOMS`) |
| Player-hosted rooms per address | 2 (`MAX_HOSTED_PER_ADDRESS`) |
| Probes under way | 4 (`MAX_PROBES`), each one WebTransport handshake of at most 5 s |
| Hosting requests per connection | one every 5 s (`HOST_ASK_INTERVAL`), one probe at a time |
| The address probed and handed out | the one the request came from, never one it names |
| A host that is up and silent | 30 s (`HOSTED_QUIET_TIMEOUT`), then its room is closed. Its sign of life comes from the game's own loop: a 5.8 s first frame of a 2048 rematch once closed the room under 5 s (2026-12-23) |
| A host that does not load the race | 120 s |
| A hosted race the lobby hears no end of | 35 minutes |

### Moderation

`oag-server lobby --ban-file PATH` (`oag_net::online::moderation`): one entry a line, `#` for a
comment, every date a UTC stamp as the log writes one (`2026-11-18T12:34:56.000Z`):

| Line | Meaning | Written by |
| --- | --- | --- |
| `key <64 hex> <since> [reason]` | the key may not host, permanently | the operator |
| `key <64 hex> <since> until <stamp> [reason]` | the key may not host until then | the lobby, or the operator |
| `addr <ip> <since> [until <stamp>] [reason]` | the address (an IPv6 one: its whole /64) may not use the lobby at all | the operator |
| `strike <host key> <when> race <16 hex> by <reporter key> [reason]` | one case the lobby proved; `race` is the first 8 bytes of the race's params hash | the lobby |

A proven case (anti-cheat below) appends a `strike` line and bans nobody. When a key's strikes
reach `STRIKES_TO_BAN` (2), counted within `STRIKE_WINDOW` (7 days), after its last timed ban,
on no race a ban was already made on (another guest's late report on that race is recorded but
counts for nothing), and only over distinct races each reported by a different player (a maximum matching, so the
order they came in does not matter; reporters with no key count as one), the lobby appends a
timed `key` line. Its n-th timed ban lasts `FIRST_BAN` (1 h) doubled n - 1 times, at most
`LONGEST_BAN` (30 days): 1 h, 2 h, 4 h ... A key's timed bans are all kept until the last of
them ended `BAN_HISTORY` (90 days) ago, so an expired ban still makes the next one longer and
the count survives a restart; then the lobby drops them. An `addr` line is dropped once its ban
ends, and a strike line once it is older than `STRIKE_WINDOW`
([ADR-0124](../architecture/adr/0124-an-address-ban-refuses-everything-and-ban-history-is-kept-for-90-days.md)). A refused host is
told the reason and the time left (`you may not host on this lobby: caught cheating in 2 races,
... (59 min left)`). Constants and the reasoning behind each: the module's doc comments. Address
An
`addr` ban is checked at the connection, before the hello: the client is refused with
`Refusal::Banned` (`you may not use this lobby: ...`), and someone already connected is put out
when the file changes. A race already running in its own process is not cut.

A line that does not parse (no date, a bad key, `until` with no stamp after it, a strike missing
`race` or `by`) is reported by line number in the log and skipped, never a ban. To lift a ban,
delete its `key` line; to forgive a strike, delete its `strike` line. The file is read again
within 2 s of a change; a listed room whose host is now banned is closed with the reason. Every registration, refusal, launch and end is a
`host-log:` line in the lobby's log with the first 16 digits of the key, the address, the name,
the room and its settings.

### Anti-cheat (built 2026-11-18)

ADR-0092 decision 7, items 1 to 4. A player host is the authority, so the lobby, which issued
the race, is the referee. Every value here is **chosen, not measured**; the costs are measured in
[the server roadmap](server-roadmap.md#anti-cheat-what-it-costs).

1. **The race the lobby issued.** The lobby draws a hosted race's seed at random. The hand-off
   carries `params`, SHA-256 of the job's `RaceParams` wire bytes (`oag_net::fair::params_hash`),
   and `host_key`, the host's public key (all zero for a server race). A client whose host
   welcomes it to another race (another seed, circuit or setting) refuses it at the welcome:
   `the host offered a race the lobby did not issue (circuit ..., seed ...): refused`.
2. **Signed checkpoints.** Host and client fold every confirmed record (state hash, away mask,
   inputs) into a running SHA-256 (`fair::Chain`, seeded with the params hash and the tick-0
   hash). Once a second, and at the end, the host sends `Control::Checkpoint { ticks, chain,
   signature }`, signed with its player key over `"OAG-CHECK-1" | params | ticks | chain`. A
   client checks the signature and its own chain; a checkpoint signed over records other than
   the ones it was sent is logged, as evidence only.
3. **Fraud proof.** A client keeps every confirmed record of a player-hosted race. Once a
   verified checkpoint covers the first tick whose state hash it could not reproduce, it sends
   the lobby `Report { room, part, parts, bytes }`: the records from tick 0 to the checkpoint and
   the checkpoint (`fair::Proof`), in 128 KiB parts, one a lobby poll so the sender's send
   queue never fills. The lobby checks the length against the ticks the race can have run before
   it reads a record, checks the signature and folds the chain again, then re-simulates the
   records from the job on a thread of its own (`fair::judge`, the client's confirmed path:
   away mask, held-stream edges, one simulation tick, the hash). A hash the host's own inputs do
   not give is proven: the host's key gets a dated `strike` line in the moderation file (above;
   two from distinct races and reporters ban it), its room is closed with `the lobby closed this
   game: its host was caught cheating (...)`, and a `host-log:` line names the reporter, the key,
   the address and the strike count (`gets a strike (1 of 2 counted)`, plus `, banned for 1 h`
   when it bans). A start state the lobby cannot
   reproduce (content it lacks, or a mod of the host's that its `--mods` folder does not hold) or
   a re-simulation out of time is "not checkable", kept as
   evidence, never a ban. A report that reproduces is dismissed.

   **The build guard.** A desync report on a host whose build (the `Edition::build` of its
   hello, `crate::BUILD_VERSION`) differs from the lobby's own is not checkable, decided before
   any re-simulation is spent: `the host runs another build (<host> vs <lobby>)`, a `host-log:`
   line, evidence only, no strike. The lobby's build is its editions' (`Rooms::own_build`); the
   host's is recorded when the race launches (`RaceCase::host_build`). No second identity: it is
   the string `Rooms::connect` already compares. That hello check refuses another build of a
   title and pressing the lobby races, so the guard decides only what it lets through: a host of
   a pressing the lobby does not race (another platform of one title) whose build differs. A
   same-build host is judged as before. A forged-input challenge (item 4) is not guarded: a
   missing signed datagram is proof on its own, needs no re-simulation, and a build difference
   cannot explain it, so it still strikes. Tests: `crates/net/tests/anticheat.rs`
   (`a_host_of_another_build_than_the_lobby_is_not_judged_by_a_re_simulation_and_not_struck`,
   `a_host_of_another_build_that_hides_a_signed_input_is_still_struck`; the same-build strike is
   `a_host_that_alters_its_simulation_is_proven_...`).
4. **Signed inputs.** A hosted race's job names each seat's player key (from the lobby hello's
   `key`). Each client signs every input datagram (`Datagram::Inputs` with a signature, tag
   `0x12`, over `"OAG-INPUT-1" | params | seat | first | inputs`); the host drops one not signed
   by the seat's key, and keeps the signed datagram behind each input it applied for two
   minutes (`fair::Ledger`). A client signs whenever it has a key, server races included (the
   server ignores it), so a game that came back to a player-hosted race from its record, which
   keeps no host key, is still heard; it signs for the race its welcome names. From the first tick it sent, a client that sees an input confirmed for its
   seat that is neither what it sent nor a repeat of the tick before (a host repeats a seat's
   last input when none arrived) reports it once a checkpoint covers it. The lobby checks it is
   not a repeat in the signed records, and asks the host `ShowInput { room, seat, tick }`; the
   host answers `InputShown { room, seat, tick, datagram }`. A datagram signed by the seat's key
   with that input at that tick dismisses the report; none, a wrong one, or no answer in 10 s is
   proven, with the same strike. What would convict an honest host is ruled out: a claim on a tick
   older than half the ledger, counted from when the host said its race was up
   (`fair::too_old_to_challenge`), is not checkable, and so is a host that left the lobby or
   its room before the answer was due (an honest `--online` host exits after its race, and
   leaving the room in the menus closes the listener and drops the ledger).

Bounds on what a reporter controls: one report a seat a race (the host's own seat reports
nothing), two assembling and four waiting at once, at most 64 MiB of proofs held in all
(`MAX_HELD_BYTES`, a decoded one counted at twice its bytes), one re-simulation at a time with
60 s to finish, a report taken up to 60 s after its race ended. A client sends a report's next
part only once its link has written all but one part of the last (`Link::unsent`). A
re-simulation over an extraction that missed a read the race made is not checkable, never
proven (`oag_assets::record::take_misses`, as the race child warns of). Item 5 (withheld inputs) is not built:
the client already measures how long its inputs take to come back confirmed
(`Stats::confirm_sum_ms`), but nothing reports it.

The test cheats are `oag_net::host::Cheat`, compiled only with `oag-net`'s `test-cheats`
feature, which only dev-dependencies turn on (`cargo tree -p oag-game -e normal,features -i
oag-net` shows `client` alone), and armed by `OAG_TEST_CHEAT=speed|forge|seed`. The same
feature carries one staged scenario that is not a cheat: `OAG_TEST_WRECK=<slot>` wrecks that
seat's craft at the same tick on every peer (`oag_net::race::presence`).

### Run it locally

```sh
target/debug/oag-server lobby --image data/images/pulse-psp-eu.chd \
  --listen 127.0.0.1:60020 --race-listen 127.0.0.1:60021 --hash-out /tmp/lobby.hash \
  --ban-file /tmp/bans.txt
# Ada hosts; port 0 lets the system pick one, which is only any use on one machine.
target/debug/oag-game data/images/pulse-psp-eu.chd --no-audio --net-bot \
  --online 127.0.0.1:60020 --lobby-hash @/tmp/lobby.hash --online-name ada --online-team Feisar \
  --online-create --online-host --online-host-port 0 --online-laps 1 \
  --online-track 'Data\Environments\01_Track\track.vex' --screenshot /tmp/a.png --ticks 20000
# Bob joins the first joinable room and is handed Ada's address.
target/debug/oag-game data/images/pulse-psp-eu.chd --no-audio --net-bot \
  --online 127.0.0.1:60020 --lobby-hash @/tmp/lobby.hash --online-name bob --online-team Feisar \
  --screenshot /tmp/b.png --ticks 20000
```

Measured on 2026-11-17 by `net_hosted_ground_truth` (debug builds, localhost, Pulse EU circuit
01, one lap, two bots): the lobby logged the registration and sent the launch to the host; the
guest printed `online: room 1 (player-hosted): 2 in it` and `the race is on 127.0.0.1:<the
host's port>`; both finished with 0 bad hashes over more than 1,500 checked ticks and a board
equal to the host's; the lobby logged `room 1's hosted race is over: every person has finished`
and ran no race child. A host killed mid-race: the lobby logged `host went quiet` and the guest
printed `the lobby closed the room: the host left: a player-hosted race ends with its host` and
exited. A host whose profile key was in the ban file exited with `the lobby refused: Banned: you
may not host on this lobby: altered a race`.

**A `--screenshot` race ends on the server's `End`, never on this client's own predicted
finish** (2026-11-26). With seat 1 wrecked, seat 0's prediction finishes the race at its own
line with nothing left to run on; the capture loop used to stop stepping the client there, so
the `End` and its board never arrived and the finisher printed no board line. This was the
likely cause of the occasional `board is the host's` failure in the gate: forcing the wreck
reproduces that message every time, and CPU load alone never did in 27 runs. The two failing
gate runs kept no game logs, so that it was a wreck in them is inferred (65). The windowed
game steps its client every frame and was not affected.

### Tests

- `oag-net` `player_host::` (no disc, real sockets): the signed offer whose port answers is
  listed with the mark and the host's name; a guest races the host to the end through the
  hand-off with no bad hash; the host leaving the race ends it for the guest with the reason; a
  host that vanishes, and one that goes quiet, close the room with the reason; a wrong signature,
  a second request too soon and a closed port are refused by name; an address hosts only its
  cap; a banned key is refused and a ban added later delists the room.
- `oag-net` `hostkey`, `moderation` (every line form and each malformed one refused by name; a
  timed ban's time left and its end; strikes counted over distinct races and reporters in any
  order; one reporter or one race is one strike's worth; the window; bans of 1 h, 2 h, 4 h across
  restarts with injected time, the 30-day cap, a ban using up its strikes), `oag-log` `stamp`
  (parse round trip), the wire round trip; `oag-game` `identity` (made on first
  use, the same key after, owner-only, a broken file left alone) and `online_screen` (the mark
  and its line).
- `oag-game` `net_hosted_ground_truth` (`#[ignore]`d, real processes): the three runs above,
  and a host whose game cheats (`OAG_TEST_CHEAT=speed`) reported by the guest, proven by the
  lobby's re-simulation ("after tick 300 the host claimed state ..."), its key given a dated
  `strike` line and no `key` line (one case bans nobody), and the guest told why, in about 16 s;
  and a race whose guest is wrecked (`OAG_TEST_WRECK=1`), where both games still print a board
  equal to the host's, in about 48 s.
- `oag-net` `anticheat::` (no disc, real sockets): an altered simulation proven and struck, the
  host free to host again at once; a forged input the host cannot show signed, proven without a
  re-simulation; two proven cases in two lobby runs over one file (a restart between), reported
  by two players, ban the host with the reason and `59 min left`, the reporter not banned; the
  same two by one reporter are one strike's worth; a host racing
  another seed refused at the welcome; an honest race with no report, every checkpoint verified
  and every input signed; a malformed and an oversized report refused without judging, the race
  going on; a lying guest that claims a forgery of an input it sent is dismissed when the host
  shows the signed datagram, banning nobody. `fair::tests`: the chain, the proof codec and its
  refusals, the judge (honest, altered, another start, out of time), the forgery rule and its
  age limit, the client's watch, a rejoined game's signatures.

### Open

- On Pure, the line under a room's title is crossed by the page's heading rule (every join
  screen with a line there, LAN's too); a full room's BACK sits on the footer's dashed rule.
- A person who leaves before the **last** person has finished is retired the moment their link
  closes (`Host::retired_mask`), so the host's board keeps their finish tick without their name
  and the room shows no place for them. The 3 s hold covers only the prediction window at the
  end of a race everyone has finished. Read in the code, not run; lobby and LAN races have the
  same rule.
- A host whose router neither opens the port on request (part 19) nor keeps one mapping per
  socket (part 20) is refused as before; the relay is ADR-0092's last step and is not built.
- A host whose lobby link drops loses its room; the host's own record of the race is not kept
  apart from a server race's (no records are shared yet either way).
- Anti-cheat: a game that came back to its race in a new process (REJOIN RACE) signs its inputs
  but keeps no watch on the host (the record holds no params hash or host key); decision 8's
  resync is not built; a
  report has no row on the room screen; item 5 (withheld inputs) is not reported.

## 13. Titles whose official servers run (2026-12-15)

[ADR-0115](../architecture/adr/0115-online-lobbies-do-not-offer-a-title-whose-official-servers-run.md):
`oag-server lobby` refuses a room in a title whose `Title::online_by_default` is false
(Omega), however it would be made: a room the server runs, or a player-hosted one
(`Rooms::validate`, `Config::not_offered`). The names come from `oag_source::title::ALL`,
not from the images given, so a lobby with no Omega image refuses it too. An Omega image
passed to the lobby is skipped with an `info` line. `--offer-titles-with-official-servers`
opts in for a self-hosted lobby. LAN discovery and `oag-server --image` are untouched.
A client may connect; its room request is refused with `Refusal::NotOffered` and the ONLINE screen shows `OAG_ONLINE_NOT_OFFERED`. Tests: `online::rooms::tests::not_offered`, `net_rejoin_ground_truth::an_omega_client_of_a_lobby_that_denies_omega_is_told_it_is_not_offered` (an Omega client against a Pulse-only lobby) and `an_omega_room_made_with_target_untouched_says_its_authored_default` (the opt-in lobby serves Omega).

## 14. What a stranger's client can send (2026-12-17)

A public lobby is held to this whatever build talks to it. Every value is **chosen, not
measured**. Tests: `online::rooms::tests::strangers`, `online::moderation::tests`,
`oag-net`'s `strangers` (a real lobby on localhost).

### The rules

- **Names** (`rooms/names.rs`): 1 to 24 of ASCII letters, digits, space, `-`, `_`, `.`, with at
  least one letter or digit; the blanks around it are cut. Two names that differ only in case
  or runs of blanks are one. The set is what the lobby's keyboard types and every title's
  front-end faces draw
  (`portuguese_br_ground_truth::every_title_draws_the_brazilian_letters_except_c_cedilla_in_two_hud_faces`),
  plus the space and dot of a login name. No word filter.
- **A server room's mode, circuit, speed class and ships** must be in what the lobby's image of that
  title offers (`extract::offer_of`, the extractor's list; downloadable content is not in it,
  and the race child could not load it). A player-hosted room's are the host's content, so
  only their shape is checked: printable ASCII, 96 bytes for a circuit, 32 for a class or
  ship. A change of the room's title clears every pick.
- **A race's seed** is drawn from the system's randomness at each launch, server and hosted
  alike. `lobby --seed N` fixes both for tests and says so at start. A LAN host's race takes its
  seed as any race started from the menus does (`oag_game::race_seed`).
- **A failed race** tells its players `the server could not run this race`, or the race
  child's own line about who did not arrive. Paths, exit statuses and loader errors go to the
  server's log only.
- **A player host's words** reach the guests cut to 120 characters with control and
  direction characters removed; a reason holding `/` or `\` is replaced by `the host's race
  ended`; its board is cut to 12 rows and names the lobby would take.

### Every client message and what bounds it

A reliable message is at most 256 KiB and a link holds four unread (`MAX_RELIABLE`,
`IN_RELIABLE`); datagrams 120 a second, 256 held. Lobby messages are read at 60 a second per
person with a burst of 120 (`MESSAGE_RATE`); over that they wait on the link and QUIC's flow
control stops the sender, so nothing is dropped.

| Message and field | Bound |
| --- | --- |
| `Hello.protocol`, `.key` | equal to `PROTOCOL`; 32 bytes, fixed |
| `Hello.proof` | 64 bytes, fixed; ends another session only when it verifies under that session's key, for its name, on this connection ([part 12](#a-name-after-its-game-is-gone-2026-12-17)) |
| `Hello.name` | the name rule |
| `Hello.titles` | 16 editions; title, platform, build 64 printable bytes; 32 mods (`MAX_MODS`) with every text 128 bytes and nothing hidden; 255 installed mods with such ids; 32 code hashes; 256 craft ids of 48 bytes (`FLIES_MAX`, `CRAFT_MAX`) |
| `Hello.token` | only compared with issued tokens |
| `ListRooms` | the rate; the reply is cut to 192 KiB |
| `CreateRoom`, `Edit`, `HostRoom.settings` | title among the served; circuit, class as above; mode and rule set by name; `max_players`, `laps`, `zone_target`, kill target clamped; bools |
| `HostRoom.offer` | fixed size; signature, ban list, one a 5 s, the limits of part 12 |
| `HostRoom.punch` | a bool; the host's path counts against the checks under way (`MAX_PROBES`) and the lobby dials it at most 4 times (`MAX_REHEARSALS`), part 20 |
| `JoinRoom.room` | must exist; a room reached through its host's router: 4 joins at once then 1 a second an address or /64 (`JOIN_BURST`), 16 then 1 a second a room (`ROOM_JOIN_BURST`) |
| `PathTried.ticket`, `.reached` | only the asker's own trial, while they are in its room; `reached` counts only if the ticket was asked for (part 20) |
| `Ready.team`, `.assist` | the ship rule; assist clamped to the levels there are |
| `Start`, `Rematch`, `Leave` | no fields; the room's own rules |
| `Kick.name` | only compared with the room's members; a room remembers the last 64 removed names (`MAX_REMOVED`), past that the oldest may join again |
| `HostUp.room` | only the room's host |
| `HostOver` | only the room's host; reason and board as above |
| `Report` | one a seat a race, two assembling at once, a length the race can have run, 64 MiB held (`server/referee.rs`) |
| `InputShown` | only while that host is challenged |
| a path link's `Open.ticket` (part 20) | a connection's first message; a ticket the lobby issued and that is still good: a host's, a trial's (answered 3 times, `MAX_TRIES`) or a racing seat's (6 at once then 1 a second, `SEAT_BURST`, and never once its person left the room); else `No` and the link is dropped. 16 connections over the lobby's limits, 4 of them from one address or /64, are held for it alone (`PATH_RESERVE`, `PATH_RESERVE_PER_ADDRESS`); a seat's way closes on its person's LEAVE |
| any lobby-to-client message | refused with a fixed sentence that does not echo it |
| bytes that are no message | one warning a second a person |

### What bounds a lobby left alone

For a server nobody looks at for weeks (measured and bounded 2026-12-24).

| What grows or is held | Bound |
| --- | --- |
| Log files | 8 MiB a file, 3 moved files, so 32 MiB for the lobby and 32 MiB for its race processes ([logging](../architecture/logging.md#a-servers-files-are-bounded)) |
| A server race slot | the join timeout to load; 5 minutes with no input changing; `--max-ticks` (30 minutes) at most |
| Connections and handshakes | 256 each, 16 an address |
| Rooms, the queue, race slots, people, path trials | at most one a connection, gone with it (a room with its last member, or when its race is reported over) |
| Removed names of a room | 64 (`MAX_REMOVED`), gone with the room |
| Fair-turn memory | one entry an address that raced in the last 5 minutes |
| Join budgets, punched ports | dropped once refilled or old |
| Reports and rulings | 2 assembling, 64 MiB held, queue and rulings capped (`server/referee.rs`) |
| The bans file | appended only on a proven cheat in a hosted race; not capped |

A soak on localhost (2026-12-24, debug build, 4 minutes: 14321 junk connects from 4 addresses
beside 448 honest connect, create, join, leave rounds) held the lobby at 27.0 to 30.0 MB
resident (27.0 before, 28.0 after), 17 file descriptors and 5 threads throughout, and wrote
175 KB of log.

On the race port:

| Message | Bound |
| --- | --- |
| a connection | 48 waiting, 16 from one address or /64, 10 s to say hello |
| `Hello` | seated only by a token the lobby issued; the name is the lobby's; the team is not read |
| `Ready` | logged once; 8 reliable messages read from a seat a pass |
| `Resend` | answered once a second (`RESEND_INTERVAL`) |
| `End` | ends the sender's seat |
| `Inputs` | the sender's own seat; at most 119 ticks ahead (`MAX_INPUT_AHEAD`); axes clamped |
| a peer that does not read | closed at 16 MiB queued (`LinkLimits::RACE`), 512 KiB for the lobby |

### Not covered

- A flood of handshakes from 16 addresses or more: 256 are under way at once, 16 from one, and
  the rest are refused ([what a stranger costs before the session](server-roadmap.md)).
- A lobby's 256 connections can be taken by sixteen addresses that say hello and sit.
- Someone who joins a room and never dials its race makes that race time out after 60 s for
  everyone in it. The owner can remove them beforehand.


### Two pressings of a disc race together

A lobby compares title, platform and build, not the pressing, so a player with the USA disc
joins a lobby serving the EU one. **The measured EU and USA discs race alike**: on Pulse PSP and
Pure PSP both offer the same circuits, ships and classes, and every race of every offered circuit
in every class (eight people on the autopilot, weapons on, 1,800 ticks: 96 races on Pulse, 60 on
Pure) gave the same state hash at every tick from either disc. Re-run with `OAG_SWEEP=1` on
`extract_ground_truth::pulse_psp_eu_and_usa_race_alike_on_the_first_circuit` and
`pure_psp_eu_and_usa_race_alike_with_a_full_grid_of_people` (`just test-data` runs three races
of Pulse's and one of Pure's). Not measured: a pressing this project has one of (Pulse PS2, HD,
2048, Omega).

#### A disc whose circuit differs follows the host (2026-12-28)

Pure's USA 1.04 disc does not race like the 2.00 one everywhere. Of the loaded data the
simulation reads, 2.00 differs from 1.04 on four of the twelve circuits and from the EU disc on
none:

| Circuit | What differs from 1.04 |
| --- | --- |
| Modesto Heights | racing line, speed pads (two swap places) |
| Blue Ridge | racing line |
| Sinucit | speed pads, weapon pads (the last float bit) |
| Sebenco Climb | collision (vertices up to about 3 units) |

The four Zone circuits read alike, so a Zone race never follows. Before this, a 1.04 client on
Sebenco ended about 1,000 units from the server's race with another finishing board.

The server's welcome carries `circuit` (`RaceSim::circuit_hash` of its own loaded copy) and
`rules`. A seat whose own `circuit` differs says `follows` when it is ready, is checked against
`rules` at tick 0 instead of the state hash, and is sent the server's state each tick, which it
adopts as a seat of a room of two titles does (ADR-0138, ADR-0130). Seats with equal data get no
extra traffic. A follower costs about 1,300 to 1,540 bytes a tick. It is refused, with the
"another pressing" sentence, when the room races mods, because the sent state carries no module
state. `circuit_hash` is computed once at load and not during a race: in a release build 19 ms on
Pure's largest circuit, 26 ms on Pulse PSP's, 34 ms on HD's, 52 ms on 2048's and 53 ms on
Omega's.

Measured over loopback, one 2.00 and one 1.04 client on a 2.00 server, one-way latency half of
the figure (`pressings_ground_truth`): Modesto, Blue Ridge and Sebenco finish with the confirmed
craft positions and the finish board equal to the server's. A one-off sweep of the same day ran
all four differing circuits in Single Race and Eliminator (four classes, two seeds) and in Time
Trial and Speed Lap (VENOM, two seeds) without a refused state or a confirmed difference. What a
follower sees jump, a frame,
against a 2.00 client in the same run:

| Latency | Own craft, largest jump | Others, largest jump | Others: frames over 2 units, a craft and minute |
| --- | --- | --- | --- |
| 60 ms, same copy | 1.95 | 1.21 | 0.00 |
| 60 ms, follower, glide on people's craft only | 0.74 | 4.20 | 1.11 |
| 60 ms, follower | 0.74 | 1.12 | 0.00 |
| 150 ms, same copy | 0.60 | 4.16 | 0.05 |
| 150 ms, follower, glide on people's craft only | 0.62 | 7.78 | 1.41 |
| 150 ms, follower | 0.62 | 0.96 | 0.00 |

A copy that simulates the AI as the server does never needs to glide its craft, so the correction
glide covered only people's (`Race::reconcile`). A follower's AI craft are moved by the state it
takes, so there the glide covers them too, drawing only, with the same cut-off
(`correction::SNAP_DISTANCE`) for a put-back or a wreck. Seats of a room of two titles follow in
the same way and glide the same ([cross-play](../gameplay/cross-play.md)).

**Two real processes** (2026-12-28, one machine, `--net-bot`, weapons on, Sebenco Climb): LAN
with 2.00 hosting and with 1.04 hosting (three laps), and a lobby of our own holding the 2.00 image
with either pressing creating the room (one lap). All four races finished with both games printing
the same eight-row board, no refusal and no hash mismatch.

**Who follows.** A LAN host and a race on the project's own server are followed whenever the
circuit differs. A race an online lobby gave to a player host is followed only when the host's
value is in the title's table of copies that releases have (`oag_title::Title::pressing_circuits`:
Pure's four circuits above, both values; `pressings_ground_truth` recomputes it from the discs).
Any other value takes the ordinary path: the mismatch is counted and reported. A game that came
back to its race from its record keeps no host key and follows as for a server.

A follower adopts whatever the host sends, and never counts a mismatch. Its recording carries the
states (ADR-0131), so it plays back on the machine that made it.

With the original AI driver (offline only; network races never fly it) Blue Ridge does drift
between the two discs: the hash parts after 1,100 to 1,500 ticks, craft end up 600 to 700 units
apart and the finishing boards differ.

#### What the referee cannot police

A re-simulation on another copy of the circuit is another race, so a report whose proof names a
value of the table that the lobby's own copy does not have is not checkable: no strike, and that
verdict costs a host nothing. Any other value is judged as before.

The limit that stays: on those four circuits a player host can claim the other release's value.
A seat then follows what it sends and reports nothing, and a report made otherwise is not judged.

**Plain HD and HD Fury race alike too** (measured 2026-12-17): the PSN install `NPEA00057` without
Fury against the Fury disc. Every circuit (16 of the disc's 28), team (12) and speed class the
install offers, the disc offers, and all 64 races (each circuit in each class, eight people on the
autopilot, weapons on, 1,800 ticks) gave the same state hash at every tick. Re-run with
`OAG_SWEEP=1` on `extract_ground_truth::plain_hd_and_fury_race_alike_on_the_circuits_they_share`.
So a lobby serving Fury can seat both. A circuit only Fury has, and a Fury team variant, are held
back by the client (part 17).

## 15. Stopping a lobby (2026-12-17)

SIGTERM or SIGINT (Ctrl-C or Ctrl-Break on Windows) closes `oag-server lobby` in order; a
second one, or the drain limit, ends it at once. SIGHUP is not handled.

After the first ask:

- **No race starts.** A queued or counting-down room, a player-hosted one included, goes back
  to open. START, making a room, hosting one and rematch are refused.
- **Everyone is told** one sentence, `this server is closing: no new race can start`
  (`online::rooms::closing::CLOSING`): it is every room's note, over a race's own ending
  reason, and the text of each refusal (`Refusal::Closing`, a new code on an unchanged
  `PROTOCOL`, since only identical builds play together).
- **A new arrival is refused** at the hello with that sentence: there is nothing it could do.
  A person who takes their session over with its token is let in, so a racer whose lobby link
  dropped still gets the hand-off again and reads the board. REJOIN RACE dials the race port
  and never needed the lobby.
- **Every server race runs to its end.** The lobby exits when the last slot is free, with
  status 0, after its last messages have left.

`--drain-timeout SECONDS` bounds the wait. The default is the longest a started race can
still take: `--load-timeout` plus `--join-timeout` plus `--max-ticks` at 60 a second plus
30 s, which is 2,010 s (33.5 minutes) with the defaults. Every mode, lap count and Zone target
ends at `--max-ticks` at the latest. A second ask or the limit kills the race children, and the
lobby exits with status 1.

A race child is started in a process group of its own, so a terminal's Ctrl-C does not reach
it, and it swallows SIGTERM and SIGINT, so a signal sent to every process of a service
(`systemd`'s default) does not either. The lobby ends a child with a kill. A lobby killed
outright takes its children with it: their standard input closes, and their next progress
line meets a closed pipe.

**Player-hosted races** run on the host's machine and the lobby does not wait for them. One
hosted from the menus goes on after the lobby exits (read from the client's code, not run):
the client ends a race on the lobby's word only when the lobby says the room closed, and a
lost link is not that. One hosted by the `--online` developer flag ends with the lobby link:
its thread drops the host when the link closes (`oag_game::online`, `keep_lobby_open`). What
is lost with the lobby: the result on the room screen and the way back into the room (the client
shows that the lobby closed), a report against the host and its judging, and the challenge for
a host's missing input.

Tests: `online::rooms::tests::closing` (the rules), `drain_ground_truth` (the real process and
race child: a drain to the finish, a second Ctrl-C to the process group, the limit, SIGKILL).

## 16. Four titles on a remote host (measured 2026-12-17)

`oag-server lobby` (glibc 2.35 build) on a remote host with 1 shared vCPU and 957 MB, `--race-slots 2`, the official
mods, and the lean extractions of Pulse (PSP), Pure, HD/Fury and 2048. Players: desktop release clients driven through
the menus (`--drive`, `--net-bot`) and a Galaxy S21 (`--net-bot`, keys over `adb`). Server, desktop and phone were built
from one commit at a time (`c613e392c4` first, then each fix below, last `837b71f9ab`). The certificate is self-signed
and pinned by the hash the lobby prints.

**Every title carried a race to its result and back to its room** between two desktops, and a desktop with the phone
reached the result in all four (the phone's way back to the room was not captured on Pure, the desktop's result not
on 2048), with
0 bad hashes on every client that reached the end (Pulse phone 2,907 ticks, Pure 7,836, HD 7,656, 2048 11,796). HD ran
with weapons and three laps, and an Eliminator ran on Pulse between two desktops. Each title and pairing was run once
or twice.

Two defects stopped HD and 2048 and are fixed:

- **A Ship Select team variant was refused** (`Assegai_c1`: `the lobby refused: unknown team`), and a lean extraction
  did not hold the variant's handling file. The lobby now offers every variant of its teams and `oag-server extract`
  keeps them. An extraction made before this must be made again.
- **Every 2048 race was stopped before its first tick.** The first tick learned the AI's speed plans (2.2 s on one
  workstation core), longer on this host than the 5 s a race process may stay silent. `Host::new` learns them now,
  inside the load's own limit.

### Figures

Desktop client figures are medians of the once-a-second `net:` lines from tick 300. "Confirm" is the time to a
confirmed tick.

| Title (pairing) | rtt ms | confirm ms | loss % | corrections / replayed ticks | largest pop | rx / tx KB/s | load s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Pulse (desktop + phone, desktop side) | 10.1 | 70 | 0 | 52 / 175 | 1.52 | 50 / 11.9 | 2.1 |
| Pure (two desktops) | 10.4 | 67 | 0 | 47 / 152 | 1.69 | 50 / 11.5 | 3.2 |
| HD (two desktops) | 9.8 | 67 | 0 | 35 / 105 | 2.12 | 50 / 11.5 | 6.3, on a loaded machine |
| 2048 (two desktops) | 10.4 | 62 | 0 | 63 / 166 | 1.88 | 50 / 11.2 | 3.0 |

Clients started with the `--online` flag instead of the menus read a confirm time of about 100 ms (lead 3 ticks against
1). The phone's overlay during its races read rtt 18 to 46 ms, loss 0.0 %, rx about 50 to 55 KB/s and tx 15 to
16 KB/s. Snapshot size was not measured apart: rx over datagrams a second gives about 550 bytes a datagram. The S21
drew 2048 at 12 to 14 FPS and the race stayed in step.

Server, sampled once a second from `/proc` (CPU as a share of the one vCPU):

- Lobby: 23 to 28 MB resident, 2 % CPU.
- One race: 7 to 11 % steady, peaks of up to 88 % for a second during the load; peak memory 28 to 36 MB on Pulse and
  Pure, 38 MB on HD, 48 MB on 2048.
- Two at once (HD and 2048): 9 % and 14 % average, no client stall, 388 MB of memory still available. The lobby's log
  holds no tick lateness for a race process, so lateness was read from the clients.

`--drive` runs a network race faster than real time inside an `until` step: the client then leads by about 28 ticks and
reads a confirm time of 500 ms. Such figures are the harness's, not the network's; a `wait` step keeps real time.

### Losing the link, stopping the server, hosting

- **Client killed, started again** (Pulse, two desktops): ONLINE offered REJOIN RACE, the craft came back and finished
  (3 s after the kill, twice, and 33 s after it, once, the race still running). After the race had ended it read
  `YOUR RACE IS OVER` and went to the lobby. The other client did not stall.
- **Phone Wi-Fi off for 14 s** (HD): the picture froze with no RECONNECTING overlay; 18 s after Wi-Fi returned the
  client redialled by itself, took its craft back and finished 8th. Seen once. The overlay then waited for the link to
  be declared lost, which the QUIC idle timeout does at about 30 s (part 17 shows it on silence).
- **SIGTERM during a race** (Eliminator): `oag-server status` read `closing: no new race starts`, a new client read
  `this server is closing: no new race can start`, the race ran to its finish with both boards matching the server's,
  the players read `THE LOBBY CLOSED` (now `LOBBY CONNECTION LOST`) and the lobby exited. `status` then read `stopped`.
- **HOST GAME** from a desktop and from the phone, neither reachable from outside: both read `THE LOBBY CANNOT REACH
  UDP PORT 4435: OPEN OR FORWARD IT` and no room was listed. A player-hosted race over the internet is still not run.
- **IPv4 and IPv6** both reached the lobby (two of two each); one race was run over the IPv4 address. The measurement
  of 2026-11 had found IPv6 only.
- **A player's machine hosted a race for a lobby elsewhere** (2026-12-17, `502d96aa5c`, Pulse, one lap, two bots on one
  home network, host port forwarded over IPv4 on the home router). Offered over an IPv4 link, the lobby's check arrived,
  the guest was handed the home's public address and port, both reached the result and the room, every second checked
  60 or 61 hashes with 0 bad, and the boards matched. The guest's packets turned round at the home router, so a guest on
  another home network is still untested.
- **The same host is refused over IPv6**: `the lobby could not reach you on UDP port`. The lobby checks only the address
  the offer came from, a dual-stack client reaches the lobby by its IPv6 address, and an ordinary port rule opens IPv4.

### A race hosted by the phone, inside one network

The lobby ran on a workstation on the same network as the phone, on a port its firewall admits; the router stayed
closed. The phone chose HOST GAME and the workstation's client joined as guest (Pulse, weapons on). Run once.

- A guest without one of the host's mods was refused at the room list (`YOU LACK THE MOD: REBALANCE`). With the mod
  installed it joined and read ready.
- The race ran 9,033 ticks to the finish, 0 bad hashes on the phone (host) and 8,958 matched, 0 bad, on the guest.
  Both names are on the results grid (guest 5th, host 8th), the lobby logged `every person has finished`, and the
  phone returned to its room with its place beside its name. The guest returned to the room too.
- The guest's screenshot of the room after the race reads `THE RACE IS STARTING`, the line for a room in its racing
  phase. A guest of a lobby room on the remote host read the same once. Whether the line changed when the last
  finisher crossed was not captured.
- The guest's network figures of this run are not reported: it was driven by `until` steps (see above).

The other direction, the workstation hosting and the phone as guest, was not run: it needs a second open port on the
workstation, and a UDP probe from the phone to that port did not arrive while the same probe to the first did.

## 17. What a player lacks, and short losses of the link (2026-12-17)

### What a player lacks

A lobby compares title, platform and build, not the pressing or the add-on packs, so a person can
share a room whose race their machine cannot load. The client answers this alone
(`oag_game::online_screen::Held`); no lobby message changed.

- **Circuit.** A room on a circuit this install does not have is dimmed in the list and cannot be
  joined; inside it the line under the title reads `YOU DON'T HAVE THIS CIRCUIT`. The client does not
  ready, takes back a ready it sent before the owner changed the circuit, and does not send RACE
  AGAIN. The lobby starts no race with a member who is not ready, so START is refused with
  `waiting for: NAME`.
- **Ship variant.** Plain HD loads a seat flying a Fury variant without complaint and races it
  differently. With `Feisar_c1` the state matches the disc's until tick 272
  (`extract_ground_truth::plain_hd_and_fury_race_alike_on_the_circuits_they_share`, two seats on the
  install's last circuit; the same test asserts that a `_c1` seat of the first team diverges on the
  first circuit), so a check of the first tick is not enough. The boot records
  the variants a source does not ship (`catalogue::Team::absent_variants`, all 24 on plain HD, none on
  the Fury disc, 2048, Omega, Pulse or Pure), and the same hold applies when somebody else in the room
  flies one. The line is `SOMEONE PICKED A SHIP YOU DON'T HAVE`; it clears, and the client readies
  again, once they pick another.
- **The ship a room starts on.** A Fury player who has picked no model starts online and on LAN on the
  team's `HD` ship (`settings::Race::in_a_room`); offline still opens on `_c1`. Ship Select opens on it
  and confirming it saves no pick. A stored pick stands, unless this install does not ship it: that
  player flies the `HD` ship too. Proven by
  `online_connect_ground_truth::a_fresh_fury_player_and_a_plain_hd_player_race_without_picking_a_ship`.
  On HD, confirming Ship Select on the model it opened on sets no pick (`race.variant_chosen`); stepping
  the model does. So a player who has only ever
  confirmed still starts on `HD` in a room and on `_c1` offline.
- A plain HD player has no Ship Select anywhere, JOIN GAME included: `oag_hd::psn`'s `FRONT_END` names
  no `team_select` ([hd-psn.md](../formats/hd-psn.md)), so a joiner flies the stored team. Fury's JOIN
  GAME shows it (seen).
- **LAN.** The discovery reply also names the circuit's entry, and a host row on a circuit this install does
  not have is dimmed with the reason. A reply without the field reads as not known, and the row stays
  joinable. The pick is made in the room, as here ([README](README.md#lan-play-2026-10-14)): `Control::Hello.flies`
  lists what the install can fly, the lobby holds START while a pick is one somebody cannot fly, and the
  room screen says `SOMEONE PICKED A SHIP YOU DON'T HAVE` to them.
- **A whole team** (decided 2026-12-24). A team an add-on pack brings is one an install without the pack has never
  heard of, so each install says the craft it can fly (`Edition.flies` online, `Hello.flies` on LAN: at most 256
  ids of 48 bytes, `FLIES_MAX` and `CRAFT_MAX`), the snapshot names those every member can fly
  (`Snapshot.flies`), Ship Select offers only those, and START is refused while a member's pick is outside
  somebody's list, whether the lobby is a server or a player's (`Rooms::lacks_a_pick`, `Lobby::waiting_for`).
- **The room's TEAM row** (decided 2026-12-24) changes the ship from inside the room, LAN and online alike:
  confirm opens Ship Select (the person is not ready until it closes), left and right step the teams.
  It acts only while the room is open: the server refuses a pick made while a race is being started.
  Nobody is ready with a ship they were not shown: the default pick is the last ship flown on the title,
  and it is dropped on the way in where somebody in the room cannot fly it
  (`online_screen::pick_stands`).
  A Tournament under way keeps the first race's teams, so its room offers no TEAM row.
- A circuit a mod adds cannot be picked for a room: CREATE GAME's RACE page has no track title row,
  and with the official mods on and a custom track directory set, Track Select offered no custom
  circuit (run once on Pulse PS2).
- A client whose install holds everything is not held back: a two-client room readied and raced on
  Pulse (PSP and PS2), Pure, 2048, HD Fury against plain HD.
- A dimmed list row answers neither a confirm nor a click (`Join`'s blocked rows).

Run live on one machine (2026-12-17): a Fury owner and a plain HD guest through a lobby serving the
Fury disc, the guest refused on a Fury circuit, then the shared circuit raced to the finish, 2,752
ticks, 0 bad hashes on both, the two results tables alike.

### A short loss of the link

The server sends every tick, so a running race that hears nothing for 3 s (chosen,
`oag_net::client::SILENT_AFTER`) draws RECONNECTING over the frozen picture, with no countdown and no
BACK hint: nothing is being dialled and no timeout of the protocol moved. The overlay goes when data
returns. A link declared gone takes over with its countdown as before. The server drops a player it
has heard no input from for 8 s. Since part 18 a lobby race's player can take the seat back.

A room whose race a player has come back from reads `THE RACE IS RUNNING`; `THE RACE IS STARTING`
stays for a race still loading. The room was not stale: it stays `Racing` until everybody has
finished, and `rooms::tests::after_race::the_board_reaches_every_member_with_the_room_afterwards`
pins it `Open` once the race is reported over.

### A race whose server dies

A race process that dies sends nothing and closes no link, so its players would sit in RECONNECTING
until the redial gives up (30 s) though the lobby has already reaped it. The lobby's room snapshot is
the word: once a room seen `Racing` for this race is no longer so under a race the game still flies, and the race link is
silent or gone 3 s after that (chosen), the race ends with THE RACE ENDED EARLY
(`net_play::NetPlay::hear_lobby_room`, `client::RoomWord`, `Client::give_up_if_deaf`). A link still delivering is left to
hear the server's own `End`. A player-hosted room whose host stalls stays `Racing`, so its guests
keep the 30 s: the lobby only calls such a race over once the host has been quiet that long
(`HOSTED_QUIET_TIMEOUT`).

### A link that reorders

QUIC calls a packet lost when three later ones arrive first, or one does and it is 9/8 of a round
trip old. A link that overtakes packets without dropping any then reads as a lossy one: the
congestion window falls below the race's own rate and the confirmed ticks queued in quinn's
datagram buffer, then 1 MiB ([A link that loses](#a-link-that-loses) bounds it). Both ends now wait for 32 packets or two round trips (`net::wt::admit::tolerant`,
chosen). No wire change; a browser client keeps its browser's thresholds, so only what it receives
is helped.

Measured on localhost through a UDP relay, 60 ms each way plus 0-30 ms of delay per packet,
a full Pulse race with a guest behind the relay (2026-12-24, one run per cell, load average 30-75):

| relay | QUIC's defaults | 32 packets, 2 round trips |
| --- | --- | --- |
| reorders, no loss | 216 of 1933 server packets called lost, window down to 3 KB, guest inputs 666 ticks late, 1295 stalled steps | 2 of 4155, window 12 KB, inputs on time, 0 stalls |
| order kept, 2 % loss | 176 stalls, inputs at worst 52 ticks late | 10 and 44 stalls (two runs), at worst 7 and 34 late |

A link that loses much more than that still shrinks the window: the controller is loss-based. The
price of the wider margin is that a reliable message that really is lost is sent again after about
two round trips instead of 9/8. At 10 % loss that shows: over six localhost runs, 60 ms each way, a
reliable message's 95th percentile was about 0.54 s against 0.43 s with QUIC's thresholds
(2026-12-24).

### A link that loses

A loss-based controller on a link that loses 5 % or more carries less than a race sends (the
window of a 150 ms link at 15 % loss is a few packets). quinn keeps up to 1 MiB of datagrams
waiting for that window and sends them in order, so every tick waited behind the ones before it:
the guest ran seconds late and the delay grew for the whole race. The queue is now bounded
(`net::wt::admit`, chosen): 16 KiB at a listener, 4 KiB at the dialling end, and past it quinn
drops the oldest datagram. A dropped tick is in the next datagrams' repeats (`REDUNDANCY` 16,
`INPUT_REDUNDANCY` 8), and a longer hole is asked for again on the reliable stream
(`Control::Resend`), so nothing is lost for good. An input the server never gets is not asked for:
it repeats the seat's last one, as for any loss. No wire change. A browser client keeps its
browser's send queue, so only what it receives is helped.

Measured on localhost through a UDP relay that keeps order, 60 ms each way plus 0-30 ms per packet,
a full one-lap Pulse race with two games, three races per cell (2026-12-24, load average 28-50).
"Worst" is how late the guest's input reached the server, at its worst, in ticks (60 a second):

| loss | 1 MiB queue: worst | bounded: worst | 1 MiB: finished for the guest | bounded |
| --- | --- | --- | --- | --- |
| 0 % | 0, 0, 0 | 0, 0, 0 | 3 of 3 | 3 of 3 |
| 2 % | 5, 83, 1 | 7, 0, 4 | 3 of 3 | 3 of 3 |
| 5 % | 239, 449, 438 | 10, 19, 13 | 1 of 3 | 3 of 3 |
| 10 % | 724, 670, 765 | 31, 40, 160 | 0 of 3 | 3 of 3 |
| 15 % | 1032, 697, 1351 | 84, 68, 174 | 0 of 3 | 3 of 3 |

"Finished" is the guest's own board matching the server's; no run had a hash mismatch. One of the
1 MiB runs at 15 % also dropped the guest for silence; no bounded run did.

That bound still left four people at 10 % unplayable: up to 11 drops a race, and 4 of 18
guest boards that matched. Four causes, each measured before it was changed:

- **The congestion window.** Logged a second at a time, the server's window for a guest at 10 % loss
  sat at 4.5 to 10 KB over a 155 ms round trip: about 30 packets a second for a race that sends 60.
  Half the ticks were never sent, on an idle machine too. `net::wt::steady` puts a floor under
  quinn's CUBIC window: what the race sends (180 KB/s from a race server, 32 KB/s from a guest,
  chosen: a mixed room of eight, and eight signed inputs a datagram) over one and a half round trips
  and 50 ms. The floor grows by a quarter a round trip and is dropped at once when the round trip
  rises 100 ms over the shortest one seen (the link queues, so it really is full) or when nothing gets
  through at all. A lobby's links have no floor. The floor lets through no more than the race sends:
  the limits on requests, inputs and queued bytes are unchanged.
- **The size of a datagram was read once.** QUIC raises the packet size as it probes the path and
  goes back to 1,200 bytes when large packets are lost, which plain loss can look like. The host went
  on cutting its datagrams to the size the link opened with, and quinn refuses one that is too large
  without a word: from then on a mixed room's guest got no state, and a race of four no record, until
  it was dropped after 8 s. `WtLink::max_datagram` now asks each time.
- **A client that fell behind won back one tick every 200 ms**, its inputs dropped as late all the
  while. `client::steering` learns how far ahead of the newest record the present usually is, and runs
  at double speed for exactly the ticks it is short. An input lost on the way up also reads as a late
  one, but the present is then no nearer the server, and nothing is hurried. After half a second in
  which nothing arrives, the ticks without the player's input fall from 116 to 26, and for a client
  that starts half a second late from 110 to 32 (over a 150 ms round trip, on a virtual clock). A lead
  measured before the last catching up arrived is not acted on, or it would be made good twice.
- **The host left one second after the end**, so an end lost twice was never heard and the guest sat in
  RECONNECTING with no board. A client now says the end back (`Control::End`, the message a leaving
  client already sends; no new one), and the host stays until everybody has, 3 s at most.

Measured with the same relay, a full one-lap race per run (2026-12-24, load average 5-97 before, 4-35
after; the rows before at 10 % ran between 5 and 48). "Worst" is the latest guest's
worst in each run, in ticks:

| people | loss | before: worst | dropped | boards that match | after: worst | dropped | match |
| --- | --- | --- | --- | --- | --- | --- | --- |
| two | 0 % | 0, 0, 0 | 0 | 3 of 3 | 0, 0, 0 | 0 | 3 of 3 |
| two | 5 % | 9, 6, 6 | 0 | 3 of 3 | 0, 0, 0 | 0 | 3 of 3 |
| two | 10 % | 42, 24, 183, 79 | 0 | 3 of 4 | 0, 0, 0 | 0 | 3 of 3 |
| two | 15 % | 144, 183, 82 | 0 | 3 of 3 | 0, 0, 0 | 0 | 3 of 3 |
| four | 0 % | 6, 6, 9, 12, 11, 7 | 0 | 18 of 18 | 0, 12, 16, 1, 0, 0 | 0 | 18 of 18 |
| four | 5 % | 64, 133, 152, 185, 653, 72 | 2 | 16 of 18 | 0, 0, 17 | 0 | 9 of 9 |
| four | 10 % | 1837, 5510, 1809, 1645, 461, 5609 | 29 | 4 of 18 | 0, 0, 16 | 0 | 9 of 9 |
| 2048 and HD/Fury, two | 0 % | 6, 6, 8, 7, 8, 10 | 0 | 6 of 6 | 1, 0, 0 | 0 | 3 of 3 |
| 2048 and HD/Fury, two | 5 % | 164, 17, 507, 30 | 1 | 4 of 4 | 0, 1, 0 | 0 | 3 of 3 |
| 2048 and HD/Fury, two | 10 % | 225, 476, 503, 227 | 2 | 4 of 4 | 1, 0, 1 | 0 | 3 of 3 |

No run had a hash mismatch.

The prediction at its cap of 30 ticks, once suspected here, was the test script's doing: a drive that
waits on `endrace` steps faster than 60 a second. A client on the real clock has a round trip and the
server's buffer in hand (about 210 ms) and never waits at 0 %.

A resend still travels on the reliable stream, a round trip or more after the hole. With the relay
carrying nothing at all for 0.4 s in every 5 s, longer than the repeats cover, a guest of two was at
worst 19, 20 and 11 ticks late (before: 37, 42, 41) and the latest of four 7, 37 and 23 (before: 34,
253 with five drops, 61), so asked-for ticks are not sent as datagrams as well.

Tests: `wt::steady::tests` (a lossy relay, a path that comes to carry less, the floor's own law),
`rejoin_catch_up::a_client_left_behind_by_a_silence_has_its_input_back_in_time_soon` and its two
neighbours, `serve::tests::a_host_stays_until_a_late_end_is_heard`. Not measured: a real network, a
browser guest (its uploads keep the browser's own congestion control), more than four people.

## 18. Either address family, and a silent seat that comes back (2026-12-17)

### Which family a link uses

A server name may have an A and an AAAA record. `web_transport_quinn` dials only the first address a
lookup lists (`::1` for `localhost` on this machine), so `oag_net::wt` now resolves the name itself:
IPv4 first, the other family 400 ms later (chosen) or at once when IPv4 fails, the first handshake
wins, and the certificate is judged against the name whichever address answered. An address with no
route from this machine is not dialled; when none is left the error is `wt::NoRoute`, found at once
with a UDP `connect`, which sends nothing. A lookup of one address behaves as before. Lobby, race
hand-off, redial and rejoin dials all go through it.

### Hosting over whichever family works

A home router usually forwards IPv4 only, and the lobby checks the hosting port at the address the
offer came from (part 12). That rule is unchanged: the lobby dials no address a client names.

- The hosting port is `[::]` with `IPV6_V6ONLY` off (every `[::]` listener, the lobby's included), so
  one port answers both families. A machine with no IPv6 binds `0.0.0.0`.
- The host's lobby link is IPv4 where the name has both. When the port check answers `Unreachable`,
  the client dials the lobby's other address, says hello on it under the same name and key (the
  lobby drops the first session, which was in no room), and offers again. Only a second refusal
  is shown, with the same words as before. Once per offer. The menus and `--online-host` do the same.
- A guest with no route to the host's family is told `CAN'T CONNECT TO THIS HOST: TRY ANOTHER ROOM`
  at the hand-off.

Measured with the menus inside a private network namespace (`unshare -rn`, its own `nft` rules), a
lobby on `[::]` reached as `localhost`, the host's port 47800 dropped by family:

| Dropped | Lobby log | Player sees |
| --- | --- | --- |
| IPv6 | hosts room at `127.0.0.1:47800` | the room |
| IPv4 | refused at `127.0.0.1:47800`, then hosts room at `[::1]:47800` | the room, after about 5 s more |
| both | refused at `127.0.0.1:47800`, then at `[::1]:47800` | the port message, once |

Tests: `oag-net` `dial::` (either family alone, IPv4 preferred, the certificate by name on both),
`wt::dial::tests` (order and no route), and `app::session::online::tests::hosting::
a_port_that_answers_one_family_is_hosted_whichever_it_is` and
`a_port_that_answers_neither_way_is_said_once` against a real lobby. They need Linux's
`net.ipv6.bindv6only=0` only where they listen on `[::]`. Not run: two real networks, Windows.

### A seat silent for 8 s can be taken back

The host still retires a silent seat at 8 s (`serve::SILENCE`), so it holds up and steers nothing.
It used to end the race for that person. A seat with a lobby token is now retired without a word;
the client that has heard nothing for 9 s (`redial::REDIAL_AFTER`, chosen) takes the link for lost
and redials with its token on the schedule of a lost link, giving up 30 s later. A seat with no
token (LAN, a plain `oag-server`) cannot be taken back and is told it was dropped, as before. The
server's own race, a player-hosted race and a lobby race child share this; LAN does not.

With **every** seat away no craft is person-flown, so the race reads as finished and took a results
board, which survived the return and was sent at the real end with no laps for anyone.
`race::presence` now drops a board held over an unfinished race, and a client retakes its confirmed
board.

Measured with two Pulse clients through a UDP relay that drops the race port's datagrams both ways
(QUIC's backoff keeps a link quiet past the dark itself, so even 5 s retired a seat in one run):

| Dark | Outcome |
| --- | --- |
| 5 s | the race goes on, every person finishes, 0 bad hashes |
| 10 s | both seats retired and taken back, 0 bad hashes |
| 20 s | the same, server and client boards alike |
| 40 s | ends with `the connection could not be restored in 30 s` |

With the lobby link cut as well (the same relay dropping both ports), 10 s and 20 s come back the
same way, the lobby link surviving under its 30 s idle timeout. At 40 s the race ends with the same
reason and the lobby link is lost too.

### Two small ones

A room everyone left while its race runs is no longer listed; it keeps its slot until the race is
reported over. A Join screen opens with its first row that a confirm answers highlighted, never
BACK: a screen offering only the way out (CONNECTING..., a refusal) highlights nothing, so a second
confirm cancels nothing. The local split-screen join screen has no cursor.

## 19. The router port (2026-12-17)

ADR-0092 decision 2, second row. **Ours, chosen.** Crate `oag-portmap`; the hook is
`Hosting::ask_router` and the offer sequence in `oag-game`'s `online::offers`.

### What a player does

Nothing, where the router allows it. HOST GAME asks the home router to forward the hosting port
(UDP 4435, or `[online] host_port`), and takes it back when the room is left or the game quits.

- **Router setting:** "UPnP" (often "UPnP IGD"), or "NAT-PMP" / "PCP", switched on for this
  network. With it off, forward the UDP port to this machine by hand, as before.
- **Hole punching** (part 20) follows when the router does not do it, and needs no setting.
- **Does not help:** a provider that shares one public address between customers
  (carrier-grade NAT, common on mobile and some cable and fibre plans), or two routers in a row.
  The router opens its own port and the next one still blocks it: the refusal is shown.
- **IPv6:** no firewall opening is asked for. A host reached only over IPv6 opens it by hand.
- Only for a lobby on the internet: a lobby on this machine or this network, a LAN race, a
  guest and `oag-server` never ask a router anything.

### What is asked, and of whom

- PCP (RFC 6887) first, NAT-PMP (RFC 6886) when the gateway answers that it speaks only that,
  then UPnP IGD (`WANIPConnection` or `WANPPPConnection`). One after another, so there is never
  a second grant. The default IPv4 gateway alone is spoken to; the UPnP search goes to it and
  to the SSDP group, and only its answers are read. A UPnP address that names another host is
  refused. Answers are capped (128 KiB) and timed.
- One UDP port, this machine. The router's external address is never asked for.
- **Lease:** 120 s, renewed at half of what is granted, so a crashed game leaves the port open
  for at most that. A router that only takes permanent UPnP leases (error 725) gets one, removed
  on leaving; after a crash it stays until the next host start takes it over (same machine,
  port and name, "OpenAntiGrav race host").
- **Somebody else's entry** is never written over or deleted: UPnP looks up who holds the port
  first, takes another port if it is held (up to 3), and writes nothing on a router that will
  not say. PCP and NAT-PMP can only make this machine's own.
- **Log:** `router: opened UDP port N (PCP)` at `info`, no address; the rest at `debug`.

### The offers

The offer waits for the router's answer, at most 2 s. PCP routers answer in about 10 ms; a
gateway that answers nothing costs 1.75 s once per HOST GAME.

The router's port may differ from the one listened on. It is offered over an IPv4 link; over
IPv6 the listened port is (part 18). This machine's own seat dials the listened port. One
sequence, with at most three offers; where the router's port is the listened one it is part
18's two:

| Lobby link first | Offers when each is refused |
| --- | --- |
| IPv4, the lobby has IPv6 too | router's port on IPv4, listened port on IPv6, listened port on IPv4 |
| IPv6, the lobby has IPv4 too | listened port on IPv6, router's port on IPv4, listened port on IPv4 |
| IPv4 only | router's port, listened port |

The last offer of each row is for a rule made by hand, or a second router. A second offer on
one link waits out the lobby's one request every 5 s, which the 5 s port check has all but
done already.

**Longest wait before the refusal, the router's 2 s included, with every dial answered at
once:** about 17 s (three port checks of 5 s). With a dial that hangs, 5 s each and at most
two, about 27 s. With the router's port the same as the listened one: about 10 s plus the
router's 2 s. Computed from the limits, not measured.

### Measured (2026-12-17)

One home router that answers all three protocols, port 47611, from a desktop:

| Path | Opened | Renewed | Removed |
| --- | --- | --- | --- |
| PCP | 9 to 11 ms | seen in the router's table at 70 s | gone from the table |
| UPnP (PCP pointed at a dead port) | 79 ms | seen at 70 s | gone |

**Again on 2026-12-23** (release client, the same kind of router, lobby on a remote host): PCP
granted the port, the router's table listed the mapping, its lease had been renewed 62 s later,
and leaving the room removed it. The desktop's own firewall opened no UDP port, and the lobby's
dial of the granted port got no answer in 5 s, so the room was listed through the router (part
20). The firewall is the likely cause, not a proven one. Falling back to hole punching is the designed
answer: the room was listed 10.2 and 10.3 s after the first offer (two runs; 5.1 s for each of the
two unanswered checks). With the firewall's port opened, the lobby's dial was answered, the room was listed on its open
port and a phone on mobile data raced it (part 22).

**Not measured:** NAT-PMP against a real router; what this router does with a request for a
port a hand-made rule already forwards (its UPnP table does not list such rules); two routers;
a host behind carrier-grade NAT; Windows, macOS; Android (it builds; whether the default gateway
is found there is unverified, and a failure means no mapping).

### Tests

- `oag-portmap` `tests/fake_gateway.rs`: a fake PCP, NAT-PMP, SSDP and UPnP router on localhost
  (granted, another port, refused, silent, garbage, oversized, another host, permanent only).
- `oag-game` `online::offers` (the sequence), `net_hosted_ground_truth` (asked, renewed, removed
  at quit) and `online_connect_ground_truth` (a refused router port falls back; removed on
  leaving the room). `OAG_TEST_ROUTER` points a test build at a fake router.
- No test fails without the game's `oag_portmap::shutdown` call at exit: the dying lobby thread
  and menus drop the mapping, and on localhost its removal wins the race with the exit. The call
  itself is tested in the crate.

## 20. Hole punching (2026-12-17)

ADR-0092 decision 2, third row; the decisions and their reasons are
[ADR-0125](../architecture/adr/0125-a-host-behind-a-router-is-reached-by-udp-hole-punching.md).
**Ours, chosen.** Transport `oag_net::wt::path`, lobby `online/server/paths.rs`, the member's
state `online/rooms/reach.rs`, the game's offer sequence `online::offers`.

### What a player does

Nothing. A host whose port the lobby cannot reach, after the router port (part 19) and the other
address family (part 18), is reached through its router where the router keeps one outside port
per socket, which most home routers do. Its room is listed as any other. A guest whose own
router does not allow it is out of the room at once with `CAN'T CONNECT TO THIS HOST: TRY
ANOTHER ROOM`, and can join another. Both behind one router: it works where the router sends a packet
for its own address back in, else the guest is told the same and LAN play is the way.

### How

1. The host's last offer says `punch`. When the port does not answer, the lobby sends
   `OpenPath { ticket }`, and the host connects to the lobby **from its hosting socket**, once
   per address family the two share, and says the ticket (`PathMessage::Open`). The link stays
   open as long as the host hosts: its 5 s keep-alives hold the router's port.
2. The lobby opens a new socket, has the host send to it (`Rehearse { port }`) and dials the
   host's outside address from it, pinning the host's certificate. Only then is the room listed.
   A router that gives each destination its own port fails here, and the host reads part 12's
   refusal.
3. A guest who joins is a member, shown not ready, and told `TryPath { ticket }`. Their game
   opens a new socket, dials the lobby from it and says the ticket; the lobby has the host send
   10 packets of 4 bytes to the address it sees (`Punch { to }`) and answers with the host's
   (`To`). The guest dials the host from the same socket, hangs up, and says `PathTried`. Failure
   or 22 s of silence is `Refusal::NoPath`.
   **Waits**, computed from the limits: the host's way is given 12 s after its port check fails
   (`OPEN_TIME`; a router that keeps no port per socket fails the lobby's dial after about 5 s),
   so part 19's worst wait before a host's refusal, about 17 s, becomes about 29 s. A guest's
   trial is given 22 s (`TRY_TIME`); measured, it took milliseconds where it worked.
4. The hand-off says `punched`. The race, a redial after a lost link and REJOIN RACE from a new
   process meet the same way with the seat token, so a guest whose router moved them is found at
   the new address. The REJOIN record keeps the lobby's address and certificate field
   (`rejoin.toml`'s `lobby`, `lobby_cert`).

A browser chooses no socket, so a browser guest is told the same as a strict router's.

### What the lobby needs

Its public address on its own machine. Behind a translation of its own (a container with
published ports) the socket of step 2 is seen at another port and every host is refused, so
hosts are listed only on an open port. Its inbound rules stay the two ports: what comes back to
step 2's socket is an answer to a packet it sent.

### Measured (2026-12-17), two routers in network namespaces

`scripts/net-nat-lab.sh HOST_ROUTER GUEST_ROUTER COMMAND` builds a lobby, a host behind one
router and a guest behind another in user namespaces (no root, the machine's firewall untouched).
`cone` is Linux `masquerade` to ports 30000 to 30999, so the outside port is never the inside
one; `strict` is `masquerade fully-random`; `open` also forwards UDP 4435; a router lets in only
whom its machine sent to; the lobby's own firewall drops what it did not ask for. Two `oag-game`
processes (debug build, `--net-bot`) raced Pulse PSP's circuit 01, one lap, through
`oag-server lobby`:

| Host router | Guest router | Result | Hashes ok / bad (host, guest) |
| --- | --- | --- | --- |
| cone | cone | listed through the router, raced, boards equal | 2,519 / 0, 2,517 / 0 |
| strict | cone | host refused: `the lobby could not reach you on UDP port 4435` | - |
| cone | strict | listed; the guest refused at the join with `NoPath`, no countdown ran | - |
| strict | strict | host refused | - |
| open | strict | listed on its open port, raced directly | 2,463 / 0, 2,460 / 0 |
| cone, routers forget after 10 s | cone, joined 40 s later | raced, boards equal | 2,340 / 0, 2,338 / 0 |
| cone | cone, its outside address changed 8 s into the race | `nothing heard from the race in 9s, redialling`, the lobby asked the way a third time (join, race, redial), finished, boards equal | 3,005 / 0, 2,997 / 0 |
| cone | the same router (no hairpin) | listed; the guest refused at the join with `NoPath` | - |
| strict (IPv6, no translation) | strict (IPv6) | listed through both firewalls, raced | 2,464 / 0, 2,463 / 0 |

**Against a real router** (2026-12-23, release client, lobby on a remote host): a host with the
router left unasked (`OAG_TEST_ROUTER` at a dead port, in a build with `oag-portmap`'s
`test-router` feature) was listed `through its router at` its port. A guest behind the same
router was refused at the join with `NoPath` (no hairpin), in this run and in the one where the
router had granted the port (part 19). A race over the way between two networks ran the same
day (part 22).

Not measured: a second home router, a confirmed carrier-grade NAT, a router that
keeps one port per socket but filters by port, Windows, macOS, Android.

**Over the internet** (an `oag-server lobby` on a public machine with its own address, two home
networks without a port rule, no UPnP): start each game with `--online <lobby>:60000
--lobby-hash <hash> --online-name a --online-team Feisar --net-bot`, the host adding
`--online-create --online-track 'Data\Environments\01_Track\track.vex' --online-laps 1
--online-start-at 2 --online-host`, then read the lobby's `host-log: ... hosts room ... through
its router at` line and each game's `the server's board matches this client's`.

### Tests

- `oag-net`: `wt::path::tests` (each side meets the lobby and the other from one socket; 10
  punches of 4 bytes from the hosting port; nothing answers one; where one may go; at most 16
  under way; the lobby's rehearsal), `punch` (raced through the lobby's introduction and back
  from a new socket; a host that shows no way, or did not ask; a guest who cannot reach the host;
  START waiting; no address out of turn, after leaving or being removed; joins, seats and the
  reserve counted; the port freed), `strangers` (the new messages in the hostile set),
  `wire::online::path::tests`.
- `oag-game`: `online::offers` (only the last offer asks, and asks once more after a failed dial
  of the other family), `session::online::tests::hosting` (a closed port hosted through the
  router by the game's own offer and pump, a guest let in), `rejoin_record::tests`.
- `oag-game` `net_hosted_ground_truth::a_host_the_lobby_cannot_reach_is_listed_through_its_way_and_raced`:
  two games and `oag-server lobby` on localhost, the host listening on `127.0.0.2` alone
  (`OAG_TEST_HOST_LISTEN`, test builds only), so the lobby's dial of `127.0.0.1` finds nothing
  and the race runs through the way; red without the host's `open_path`.
- `session::online::tests::hosting::a_guest_out_of_reach_of_the_host_is_back_on_the_list_with_the_line`:
  the refused guest lands on the room list with the game's line, whichever of the lobby's two
  messages is read first.
- The lobby's `Server::close_offered_ports` (feature `test-cheats`) makes every port read as
  closed, so `oag-net`'s tests need no second address.

## 21. Rooms of two titles of one family (2026-12-22)

An HD/Fury player and a 2048 player with both packs share one room:
[cross-play.md](../gameplay/cross-play.md), "Online rooms". The wire carries `Edition::family`,
`RoomInfo::family`/`circuit`, `Snapshot::family`/`circuit`, and the refusals `LacksContent` and
`FamilyOnly`. Nothing is released, so it changed in place with no version bump.

## 22. Server races before 0.5.0 (measured 2026-12-23)

`oag-server lobby` (static musl build) on a remote host with 1 shared vCPU and 957 MB, the lean
extractions and the official mods; players were release desktop clients (`--online --net-bot`,
no window) on one home line, all of one commit (`6095c01f99`). Every run below ended with 0 bad
hashes on every client, the server's board equal to each client's, and everybody back in the
room. Each was run once.

| Race | Clients | Confirmed ticks |
| --- | --- | --- |
| Pulse, a full room, two laps | 8 (one of them windowed, software Vulkan) | about 4,500 |
| Pulse, two races at once (`--race-slots 2`), two laps | 2 + 2 | about 4,300 and 4,500 |
| Pure, one lap | 2 | about 3,000 |
| HD Fury, one lap | 2 | about 2,900 |
| plain HD, one lap | 2 | about 2,600 |
| 2048, one lap | 2 | about 5,100 |

- **Server load with eight seats:** the race process peaked at 17 MB resident and used 12 % of
  the vCPU while busy (48 % in the load second), the lobby 18 MB; at least 459 MB stayed
  available.
- **Network figures:** rtt 9 to 11 ms, no stall. With eight seats each client took 164 to 186
  corrections (585 to 1,032 replayed ticks), largest pop 3.5.
- **A full room shows eight names** in the GAME ROOM page of a player who joined through the
  menus.
- **One client of eight that died while loading** ended the race for all after 60 s:
  `everyone connected but not everyone loaded within 60s`, and the seven were back in the room.

### What a server refuses, fixed the same day

The first runs found the lobby offering what its image cannot load:

- **Zone Battle on plain HD** (and on Pulse and Pure): the room was made, counted down, and every
  member read `the server could not run this race`. The offer withheld a mode only for an add-on
  the title declares it for. It now reads `oag_raceplay::catalogue::modes`, the functions the
  menus' MODE row reads, so a mode whose own data the image lacks is refused at CREATE GAME
  (`unknown race mode`). HD Fury and 2048 keep Zone Battle, from the full image and from its
  extraction. 2048 without its add-on packs still withholds Eliminator and Tournament.
- **The Fury ship variants on plain HD:** offered, and accepted again by the family-ship rule of
  part 21. The offer leaves out what the image does not ship, and no server race that image
  runs takes one (`unknown team`).
- **Most of 2048's ships:** the offer kept one craft slot per 2048 team and dropped the twelve HD
  ships, so a lobby refused (`unknown team`) every HD team the TEAM row offers and every craft but
  slot 3, the ones the campaign's Team screen saves included. Both roster tables are now offered in
  every variant on 2048 (`a_2048_lobby_takes_every_craft_its_menus_send`). The slots are fighter, agility,
  speed and prototype, 1 to 4.
  **Omega: checked, differs, not wired.** Its 2048 teams are subdirectory-joined and have no
  files under a bare id, and a server offers none of them, as before. LAN was not checked.

Seen with a local `oag-server lobby` of the fixed build: plain HD refused `zone_battle` and
`Feisar_c1`, Pulse refused `zone_battle`, and an Eliminator on plain HD ran about 20,000 ticks with
0 bad hashes (stopped before a result). Tests:
`extract_ground_truth::plain_hd_and_fury_race_alike_on_the_circuits_they_share` and
`online::rooms::tests::family::a_family_ship_the_servers_image_lacks_is_refused`.

`--online-team Feisar2048` is refused as `unknown team`; the id is `Feisar2048\3`, and with it
the race runs. The title's default team is written that way.

2048 through the menus against a local server of the fixed build, one-lap Single Race, one run
each, equal boards and 0 bad hashes: the HD `Feisar` picked on the TEAM row, `Qirex2048\3` (the
speed craft) picked there, and a stored prototype `Qirex2048\4`, written to the settings as the
campaign saves it. 2048 has no Ship Select, so JOIN GAME flies the stored team, and the room
screen names no ship. A fresh profile that had chosen none raced as `Feisar2048\3`.

A two-race Tournament on a plain HD server, both people driven through the menus (CREATE GAME and
JOIN GAME): both races ran, the standings showed after each, 0 bad hashes, equal boards.

### A phone on mobile data (same day)

A Galaxy S24 on mobile data only, its Wi-Fi off, the same build `6095c01f99`, Pulse, 3 laps
unless said. Each run once; every one ended with 0 bad hashes and every board equal to the
authority's.

| Run | Result |
| --- | --- |
| A desktop at home hosts, its router left unasked, the phone joins | listed through its router, raced; rtt 25 ms |
| The phone hosts, the desktop joins | listed through its router, raced; rtt 28 ms |
| A desktop hosts with the router's port mapped and the firewall port open | listed on its open port, raced; rtt 30 ms |
| Server race, 6 laps, phone's data off 5 s and later 15 s | each time out about 21 s, then back in the same race by itself; the desktop never stalled |
| Server race, 2 laps, the phone and seven desktops | raced; rtt 38 ms; the server kept at least 469 MB available |

- A room a phone or desktop hosts requires the host's enabled mods, and the official mods are on
  by default: a guest without one is refused by name (`you do not have the host's mods`). Seen
  with a test client run from a folder holding no official mods.
- Largest position correction on the phone: 11.0 (eight players), 8.75 in the first hosted race.
- Whether the mobile network is a carrier-grade NAT was not checked.

## 23. After a race, and before one (2026-12-23)

Four faults found by playing the release candidate between a desktop and a phone, with the rule
each one left behind.

- **The answer to one's own leave is not a reason.** The lobby answers `Leave` with
  `Left { "you left the room" }`. The client kept that text, and the next room hosted or created
  read it as the reason *that* room was closed: back on the ONLINE page with the hosting port
  still open, so the next try said the port was in use. `LobbyClient` now keeps only the reasons
  of a room it did not leave itself, also where the lobby's own close crosses the leave.
- **Back on the ONLINE page means out of the room.** A race that could not be joined left the
  person a member of its room, and the lobby refuses another room to somebody in one.
  `Online::race_unjoined` leaves the room and closes the hosting port.
- **The loading screen stays up until every person has loaded.** It faded out once this machine
  was ready and the wait for the others was black. It now says `WAITING FOR PLAYERS` after
  0.7 s, BACK leaves for the menus, and a room that closes meanwhile ends the wait
  (`NetPlay::waiting_for_start`). A phone building its shaders for the first time kept the other
  person waiting 20 s.
- **The world runs on after the server's end.** The server ends the race as its last person
  finishes. The client then stopped stepping while the picture went on blending between its last
  two ticks, which froze and flickered behind the end screens. It now steps the world alone from
  the confirmed end state, with the board and the recording left as the server's
  (`NetPlay::step_finished`), first catching up to the tick its prediction had shown, so nothing
  jumps back; where a race does stand still (a redial, a race ended before the
  finish), nothing is blended.

After a race every person's ready is taken back, and a machine readies again once its player has
left the end screens: until then the others read PICKING. The room passes to the next person when
its owner quits, and only the owner starts it.

Tests: `online_connect_ground_truth::a_player_waits_for_a_slow_one_then_leaves_and_hosts_their_own_room`
and `::a_race_finished_alone_runs_on_and_its_room_is_joined_again`.

## 24. A person who is away when it matters (2026-12-23)

Rules of this project, not measured: the original has no network race.

- **A finish waits for a person whose link dropped.** While a person whose craft has not finished
  has been gone less than `SEAT_GRACE` (30 s), `Host::finished` says no, whoever else has
  finished. The race ends when they return and finish, or when the grace runs out, with the
  reason `every person has finished`. A person who quits (the goodbye message, or a close that
  says the game was ending) is not waited for, nor is one in a room without seat tokens (a LAN
  race), who cannot come back. With nobody left at all the race ends as before (`deserted`).
- **The board is the one taken when everybody still flown had finished.** A person who never
  returned is on it as a craft with no name and no finish time, as a person who quit is.
  In a Tournament leg a person who is gone with their craft unfinished scores nothing
  (`host::tests::a_person_who_is_gone_and_unfinished_scores_nothing_in_the_leg`); one who
  finished and then dropped keeps the points.
- **The finisher's game keeps its end screens** when the other returns and the race is
  unfinished again (`endrace::on_end_screens`).

Tests: `oag-net` `host::tests`, `oag-game` `end_screens_outlast_a_person_coming_back` (the rule
alone; a two-game run of it has not been made).

A link lost while the race loads is taken back by the seat token as during the race
(`host::tests::a_link_lost_while_the_race_loads_is_taken_back`).

A lobby race whose room empties before any hand-off has gone out gives its race slot back at
once (`leaving::a_race_everybody_left_while_it_loaded_frees_its_slot`).

A game the start leaves behind is told before its link goes: one still loading when the race
starts without it reads `the race has started`, and where the start fails every game that had
connected is sent the room note's own reason (`leaving::a_game_still_loading_when_the_race_starts_without_it_is_told`).

## 25. The screens under a finger (2026-12-23)

Walked with touch events (`oag-game --drive`, `touch tap`) on a 2340x1080 window for Pulse PSP,
HD and 2048; no phone. What a finger could not press was fixed
(`docs/ui/back-and-help.md`, "Footers"). Sizes below are on a 6.2 inch screen, against Pulse's main
menu rows at about 6.8 mm.

Open:

- Room rows are about 4.5 mm on Pulse, 3.5 mm on HD and 3.8 mm on 2048 with two seated, smaller
  with eight. Pulse's end screen rows (about 4 mm) and HD's tabs (about 3.5 mm) are the discs' layout.
- The on-screen keyboard draws no cancel. Android's back gesture cancels it; iOS has none.
- iOS has no way to leave a network race while it loads, before the waiting line shows.
- A finished craft waiting for the others in a tournament's last race: no finger control leaves
  early (read from `leaves_final_wait`, not walked). The wait ends with the leg.
- The join and room lists shrink to fit and cannot be dragged; not tried with many rooms.
- Not walked: tournament screens, Pulse PS2, Omega.
