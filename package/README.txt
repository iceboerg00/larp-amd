larp frontier for GTA VI (Xbox Series files): larp for NVIDIA, AMD and Intel cards, with a launcher,
mouse and keyboard, the ultrawide fix, DLSS / FSR / XeSS frame generation and the performance work listed
in README.md (https://github.com/cuddlyblanket/larp-frontier).

1. launcher.cmd    the launcher. On its Setup tab choose the game's folder (the one with
                   game_scarlett_master.exe) once. NVIDIA cards: also set the shader heap there (one
                   administrator prompt). Then Start (Series X) or (Series S).
                   Tabs:
                     Setup            game folder, Streamline, DLSS 5 model, NVIDIA shader heap, GPU
                                      preference, HAGS
                     Game             console, frame cap, mouse and keyboard, XeSS frame generation,
                                      Streamline, FSR frame generation pacing
                     In-game (F10)    every setting of the F10 menu: upscaler, frame generation, frame
                                      rate, ray tracing, quality; visual presets
                     Display          output resolution incl. 21:9 / 32:9 / 16:10, borderless, button
                                      prompts, driving camera
                     Picture          DLSS preset, DLSS 5, HDR10
                     Performance      shader building, CPU cores, video memory limit, fast paths
                     Card fixes       fixes for one maker's cards (greyed out on the others), GPU crash
                                      data, audio
                     Controls         keys for mouse and keyboard beside the controller layout of
                                      GTA VI's Default or Classic control scheme
   series-x.cmd    starts the game without the window, as an Xbox Series X (what the launcher saved).
   series-s.cmd    the same, as an Xbox Series S. Either keeps the intro video with -Intro.
   configure.cmd   the Setup tab without the window (game folder, Streamline, NVIDIA settings).

options.ini        the launcher's options, explained line by line. Read at each launch.
bindings.ini       the mouse and keyboard keys; the launcher's Controls tab writes it.
                   bin\presets has the Default and Classic schemes, bin\presets\visual the visual presets.
THIRD-PARTY.txt    the DLLs in bin\ that are not larp's (Microsoft, NVIDIA, AMD, Intel, SDL) and their
                   licences.

In the game: F10 larp's settings menu (pages Picture, Ray tracing, Untested, Launcher). F9 performance
panel. F7 first person. F2 frees the mouse pointer (mouse and keyboard on). Alt+Enter borderless.

Mouse and keyboard: set the same control scheme in the game (Settings > Controls) as on the launcher's
Controls tab. Default scheme: W A S D move, Shift run (sprints on the second press), Space jump, Ctrl
crouch, R melee, F interact / exit vehicle, Q cover, Tab holster (hold: weapon wheel), left mouse shoot,
right mouse aim, middle mouse or C look behind, E horn, M map, Esc pause, arrows the d-pad (Up phone).
In a vehicle W and S are throttle and brake, Space the handbrake, H the headlights. Hold V for the stick
gestures (hot-wiring, hijacking). Button prompts follow the input used last.

Black materials: Performance > When a shader is late = Wait for it. Video memory that fills up is the
kept-texture cache, held to the Video memory limit.

What runs write stays here: cache\ (translated shaders and unpacked textures; the first start translates
the shaders, a few minutes to much longer on AMD), data\ (saves and settings), logs\play.log. To report a
problem: the launcher's "Zip logs for a report".

To update from another larp package: unpack this into a new folder and move data\ (and cache\dstorage\)
over.

Needs Windows 10/11 x64 and an NVIDIA, AMD or Intel card with a current driver. DLSS needs NVIDIA; FSR
and XeSS run on any card. Use the whole package: bin\larp.exe goes with this package's bin\shader-replace.
