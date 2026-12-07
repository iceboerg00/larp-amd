larp-amd 4.5 plus1 for GTA VI (Xbox Series files): iceboerg00's larp-amd 4.5 with a new launcher,
mouse and keyboard, the ultrawide fix, NVIDIA Streamline and the performance work listed below.

1. launcher.cmd    the launcher. On its Setup tab choose the game's folder (the one with
                   game_scarlett_master.exe) once. NVIDIA cards: also set the shader heap there (one
                   administrator prompt). Then Start (Series X) or (Series S).
                   Tabs:
                     Setup            game folder, Streamline, NVIDIA shader heap, GPU preference, HAGS
                     Game             console, frame rate, frame cap, mouse and keyboard, frame
                                      generation (XeSS, FSR, Streamline), AMD Anti-Lag 2
                     Display          resolution incl. 21:9 / 32:9 / 16:10 (ultrawide fix), borderless,
                                      button prompts, driving camera
                     Performance      shader building, CPU cores, video memory (kept textures,
                                      budget), fast paths
                     Card fixes       the AMD crash fixes of larp-amd (greyed out on other cards),
                                      GPU crash data, audio
                     Controls         keys for mouse and keyboard beside the controller layout of
                                      GTA VI's Default or Classic control scheme
   series-x.cmd    starts the game without the window, as an Xbox Series X (what the launcher saved).
   series-s.cmd    the same, as an Xbox Series S. Either keeps the intro video with -Intro.
   configure.cmd   the Setup tab without the window (game folder, Streamline, NVIDIA settings).

options.ini        every option, explained line by line; the launcher writes it. Read at each launch.
bindings.ini       the mouse and keyboard keys; the launcher's Controls tab writes it.
                   bin\presets has the Default and Classic schemes as shipped.

In the game: F10 larp's settings menu (upscaler: DLSS, DLAA, DLSS Ray Reconstruction with its own
quality and preset, FSR; frame generation; Reflex; Anti-Lag 2). F9 performance panel. F7 first person.
F2 frees the mouse pointer (mouse and keyboard on). Alt+Enter borderless.

Mouse and keyboard: set the same control scheme in the game (Settings > Controls) as on the launcher's
Controls tab. Default scheme: W A S D move, Shift run (sprints on the second press), Space jump, Ctrl
crouch, R melee, F interact / exit vehicle, Q cover, Tab holster (hold: weapon wheel), left mouse shoot,
right mouse aim, middle mouse or C look behind, E horn, M map, Esc pause, arrows the d-pad (Up phone).
In a vehicle W and S are throttle and brake, Space the handbrake, H the headlights.

Every option is explained in the launcher, and in README.md of
https://github.com/cuddlyblanket/larp-frontier

Black materials: Performance > When a shader is late = Wait for it. Video memory that stays full is
the kept-texture cache (Performance > Kept texture levels caps it).

Ultrawide (Series X only): the picture fills 21:9 and 32:9 screens; menus and HUD stay 16:9 centred.

What runs write stays here: cache\ (translated shaders; the first start translates them, a few minutes
to much longer on AMD), data\ (saves and settings), logs\play.log. To report a problem: the launcher's
"Zip logs for a report".

To update from another larp package: unpack this into a new folder and move data\ over (cache\ is
rebuilt for this build anyway).

Needs Windows 10/11 x64 and an NVIDIA, AMD or Intel card with a current driver. DLSS needs NVIDIA; FSR
and XeSS run on any card. Use the whole package: bin\larp.exe goes with this package's bin\shader-replace.
