OpenAntiGrav

A clean-room reimplementation of the engine behind the Wipeout anti-gravity
racing games. It includes no game content: you need your own copy of a game.

Start
  Windows: run oag-game.exe
  Linux:   run ./oag-game
  Linux needs a Vulkan graphics driver and the PipeWire and ALSA libraries.
  Keep the mods folder next to the program.

Add your game
  With no game found, the first screen offers ADD GAME, DLC OR MOD: choose
  your game file there, or drop it on the window (dropping does nothing on a
  Linux Wayland desktop: use the button). For Omega pick both .pkg files at
  once (Ctrl and click).
  Once one game is installed the program starts it directly. To get the button
  again, run oag-game --launcher.
  Or make a folder called images next to the program and put the file in it.
  Per-user images folders:
    Windows: %APPDATA%\oag\images
    Linux:   ~/.local/share/oag/images
  Which files work, per game, is in the install guide.

Settings and saved progress
  Windows: %APPDATA%\oag
  Linux:   ~/.config/oag

Full install guide
  https://github.com/topaxi/OpenAntiGrav/blob/main/docs/overview/installing.md

Licences
  LICENSE-MIT, LICENSE-APACHE and the licences folder, next to this file.
