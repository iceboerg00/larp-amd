# larp frontier 2026.12.07

larp frontier is larp for NVIDIA, AMD and Intel cards. It starts from iceboerg00's fork (4.5.1, every AMD and Intel fix kept) and adds a new launcher, mouse and keyboard, an ultrawide fix, NVIDIA fixes and one set of settings shared by the launcher and the F10 menu. The README explains every option.

**Download** `larp-frontier-<version>.zip`. Unpack it into a new folder, open `launcher.cmd`, choose the game folder on the Setup tab, then press Start. Coming from another larp package: copy your `data\` folder across (saves and settings), and `cache\dstorage\` if you have it.

## New
- **Launcher (`launcher.cmd`)** in place of the configure step: Setup, Game, In-game (F10), Display, Picture, Performance, Card fixes and Controls tabs, every option explained. Hardware fixes for other makers' cards are greyed out; features (FSR, XeSS, frame generation) never are.
- **One set of settings in two places.** The In-game tab shows every F10 setting (upscalers, their modes, frame generation and multipliers for DLSS and FSR, Reflex, frame rate, quality); F10's Launcher page shows the launcher's options and says when a change needs a restart.
- **Presets:** *All quality options* and *All ray tracing* (Low to Ultra, or Default for the console's values); visual presets saved by name on the In-game tab.
- **Ray tracing page** in F10 and the launcher, the ray-tracing settings together.
- **Settings profiler** (F10): every quality option at every level, there and back, into `logs\settings-profile.csv`.
- **Frame rate above 60** (72 to 300) and **sync interval 1 with G-SYNC/FreeSync**.
- **Video memory limit** (50–90% of the card), live in F10 and on the Performance tab.
- **Mouse and keyboard** (Gimzzy's larp 2.0.0): 1:1 look and aim, menu pointer, Default and Classic schemes, keys beside a drawing of the controller; hold V to use the mouse as the sticks (hot-wiring, hijacking).
- **Ultrawide** 21:9, 32:9 and 16:10 (Series X).
- **Frame cap** `auto` under the monitor's refresh, keeping VRR on.
- **NVIDIA:** DLSS frame generation through Streamline (optional), DLAA, Ray Reconstruction quality and preset, DLSS model presets, DLSS 5 neural rendering (experimental; you add the model).
- **HDR10** as a launcher option, with larp-dilih 1.2.2's HDR fixes.
- **Performance:** background shader building (visible ones first), precompile before start, thread pools by CPU, a memory line in the log once a minute.

## Fixed
- Black materials on NVIDIA (three classification compute shaders refused at 64 lanes; from larp-dilih).
- Blocky shadow tiles on NVIDIA (tiled shadow programs translated whole; PR #432 by Bruno Magalhães via larp-dilih 1.2.2); sun shadow floor and soft shadows at Low by default.
- DLSS frame generation showing nothing with Streamline on (AMD's swap chain was wrapped over Streamline's; Reflex now on while DLSS-G runs).
- F10 menu stutter while scrolling over HDR.
- DLSS frame generation paced unevenly with *FSR frame generation pacing* on: AMD's swap chain is left out while DLSS generates.
- Hitches at the game's frame resets: the DLSS upscaler is reused instead of remade (1.5–2 s each).
- From iceboerg00's 4.5.1: integer texture reads typed as integers (local-light shadow masks and light grids read wrong), typed atomics, per-lane descriptors after per-lane branches, ray-tracing slots marked so replacement shaders trace only real structures (AMD RDNA 2 hangs), local-light shadow blocks on NVIDIA (CS_ShadowRenderTiledMiscCB), FSR 3.1 under AMD's swap chain (RX 9070 XT crash), the borderless window 1 px taller (no taskbar row), a bindings.ini saved with a byte-order mark read again.
- Keyboard prompts name the keys of `bindings.ini` (Interact shows F, not Y); with mouse and keyboard on, *auto* prompts show your keys.
- Settings the launcher used to fix with environment variables can be changed in F10 again.

## Notes
- The first start translates all shaders again (a few minutes; longer on AMD).
- The game's ray-tracing and quality levels above the console's are untested; Ultra reflections can show corruption.
- Every DLL the build uses ships in the package: DirectX 12 Agility SDK and the MSVC runtime (Microsoft), DLSS, DLSS 5's model and Streamline (NVIDIA), FidelityFX (AMD), XeSS (Intel), SDL3. See `THIRD-PARTY.txt`.

## Files
- `larp-frontier-<version>.zip`: the package you play with.
- `larp-frontier-<version>-source.zip`: the complete source (GPL-3.0).
- `SHA256SUMS.txt`

## Credits
larp, gamingwithhomie/larp, iceboerg00/larp-amd (gamingwithhomie, MrEikka/jaxe), Gimzzy larp 2.0.0, Darner, larp-dilih, Bruno Magalhães, Mathi5, ZerefDragnee1l. See `CREDITS.md`.
