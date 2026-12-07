# larp-amd 4.5 plus1

This is [iceboerg00/larp-amd v2026.12.06-amd-4.5](https://github.com/iceboerg00/larp-amd/releases/tag/v2026.12.06-amd-4.5) with a new launcher, mouse and keyboard, an ultrawide fix and NVIDIA additions. Every AMD and Intel fix of 4.5 is kept.

**Download** `larp-amd-fix-4.5-plus1.zip`. Unpack it into a new folder, open `launcher.cmd`, choose the game folder on the Setup tab, then press Start.

## New
- **Launcher (`launcher.cmd`).** It replaces the old configure step and shows every option in `options.ini` on six tabs: Setup, Game, Display, Performance, Troubleshooting and Controls. `series-x.cmd` and `series-s.cmd` still start the game with whatever the launcher saved.
- **Setup tab.** Pick the game folder. On NVIDIA cards you can also download the Streamline SDK from NVIDIA's GitHub (the signature is checked), raise the shader heap to 2 GiB (1 GiB on 8 GB cards) so the game stops crashing with Device Removed, set Windows' high-performance GPU preference and check HAGS.
- **Mouse and keyboard.** Uses Gimzzy's larp 2.0.0 input: 1:1 mouse look and aim, a mouse pointer in the menus and on the map, and F2 to free the pointer. The keys change when you get in a car or plane. Presets cover GTA VI's **Default** scheme (Shift runs, a second press sprints) and the **Classic** scheme. The Controls tab shows your keys next to a drawing of the controller that labels each button's on-foot and in-vehicle action.
- **Ultrawide.** 2560x1080, 3440x1440, 3840x1600 and 5120x2160 (21:9), 3840x1080, 5120x1440 and 7680x2160 (32:9), and 16:10 sizes all fill the screen. Menus and the HUD stay 16:9 in the middle. This needs the Xbox Series X profile.
- **Frame cap.** The default is `auto`: the primary monitor's refresh minus refresh × refresh / 3600 (224 fps at 240 Hz), which keeps G-Sync/FreeSync on. It uses Reflex's own limiter while Reflex is on.
- **NVIDIA.** Adds DLSS frame generation through Streamline, a separate Ray Reconstruction quality setting and preset, DLAA, and a frame counter that counts Streamline-generated frames.
- **Display options.** Button prompts (Xbox, PlayStation or keyboard keys) and a driving camera that re-centres itself are now launcher options.
- **Performance.** Pipelines build in the background, with the ones a frame is waiting on built first. Pipelines from earlier runs are compiled before the game starts. Thread pools follow the CPU's cores. Pipeline-cache reliability is better, and CPU reads of memory only the GPU owns are clipped. Each of these can be turned off on the Performance tab.

## Fixes found in testing
- **Black materials on NVIDIA:** three of the game's material classification compute shaders (`CS_CalcRasterClassificationListCounts` and its two variants) were refused by NVIDIA drivers and never ran. They are now translated for 32-lane waves (ported from larp-dilih). Shaders are translated again once on the first start. A *When a shader is late* value other than *Wait for it* can also show black materials while shaders build, and the launcher now says so.
- **Streamline frame generation:** Streamline now turns Reflex on while it runs, since DLSS-G generates nothing without it. Streamline is now **off by default**, because the NGX path already does 2× to 4× on RTX 50 (larp-dilih 1.2 made the same choice).
- **Video memory that never goes down:** this is larp's kept-texture cache, which fills up to the card's budget. New launcher options cap it (*Kept texture levels*) or lower larp's budget (*Video memory larp may use*). A line in the log once a minute now shows where the card's memory goes.
- **Launcher:** a *Card fixes* tab where hardware fixes for other makers' cards are greyed out. Features such as FSR and XeSS stay available on every card. Every option now has a full explanation. The last two logs are kept (`play-1.log`, `play-2.log`).

## Notes
- The first start translates all shaders again (a few minutes; much longer on AMD).
- Ultrawide needs the Series X profile. Gimzzy's blurred menu sides are not included.
- Mouse and keyboard now uses Gimzzy's code, so the old `[` / `]` sensitivity keys and F6 are gone. Set the sensitivity on the Controls tab instead.
- Streamline and XeSS are not shipped in the zip: their licences don't allow it, so they download on first use.

## Files
- `larp-amd-fix-4.5-plus1.zip`: the package you play with.
- `larp-amd-fix-4.5-plus1-source.zip`: the complete source (GPL-3.0). Build it with `build-larp.cmd`.
- `larp-amd-4.5-plus1.patch`: the changes against larp-amd 4.5 (commit d4dbf22).
- `SHA256SUMS.txt`

## Credits
larp, and [iceboerg00/larp-amd](https://github.com/iceboerg00/larp-amd) with its AMD and Intel fixes and those of its contributors (gamingwithhomie, MrEikka/jaxe). Gimzzy larp 2.0.0 (mouse and keyboard, vehicle camera, ultrawide). Darner (the bindings format). larp-dilih (background pipeline building and Ray Reconstruction work).
