# Changelog

Changes of **larp frontier** (github.com/cuddlyblanket/larp-frontier), the cross-vendor build of larp
(NVIDIA, AMD, Intel). Below the first entry are the changes of the fork it was started from
(iceboerg00's, on top of [gamingwithhomie/larp](https://github.com/gamingwithhomie/larp)), kept for their history.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [2026.12.07] – 2026-12-07

The first larp frontier release, on iceboerg00's 4.5.1. Shader recompile: yes.
Sources of every port: `CREDITS.md`.

### Added
- Luma sharpening and vibrance on the finished picture (launcher: Game tab; off by default). HDR tone mapping now covers all twelve of the game's final composite variants. From DelusionFix 1.6.0 (`CREDITS.md`).
- HDR tone mapping before the HUD, built in (hdr-larp's, after RenoDX; no ReShade): RenoDRT, ACES, DICE, Reinhard or the game's curve to your display's peak, without the game's second highlight curve (its ~760-nit ceiling). Launcher: Display > HDR tone mapping; F10 > Picture: peak, paper white, vignette, black floor, exposure, contrast, saturation and more, live. Only with HDR on.
- Skodar frame generator (larp-dilih 1.2.3): DLSS frame generation through Streamline's own swap chain with the game's camera and its picture without the HUD; NVIDIA tab > Frame generator > Skodar, taken at the next start. Memory saver and write-combined keep on by default, shaders made at once in play as an option (GIMZZY via larp-dilih). Pipeline cache writer capped (CNF's larp).
- Stability guards and smoothness work, on by default (launcher: Diagnostics > Stability guards): hang and crash guards, small copies from standing heaps and made ahead, lists sent as each is ready, recording threads on their own fast cores, idle upload memory given back, fewer shadow pipelines (dynamic depth bias), faster shader translation. PS5 controller: adaptive triggers, haptics, R2 notch, light bar. RTX 40: DLSS multi frame generation through Streamline (NVIDIA tab). From CNF's larp 2026-12-07 (`CREDITS.md`). Shaders translate again once.
- Weather fix (Classic), aim/speed vignette and lens flare toggles, cursor hidden on controller in fullscreen (launcher Game tab, F10 Launcher page, `options.ini`); short key taps no longer missed; DelusionFix's wave32 tile-list allocation patch. Ported from CNF's larp 2026-12-06e (`CREDITS.md`).
- Launcher (`launcher.cmd`, `package/bin/launcher.ps1`) in place of `configure.cmd`, with an In-game (F10) tab
  that reads and writes the game's `settings.ini`, visual presets, Card fixes grouped by maker.
- F10: Ray tracing page, Launcher page (`options.ini`, marked restart needed), *All quality options* and
  *All ray tracing* presets (Default: the console's values), the settings profiler (there and back, with noise),
  the video memory limit (`vram_limit`, 50–90% of the card, live).
- Frame rate 72–300: the layer's frame clock follows the cap past the title's 60/120 Hz interval table.
- Sync interval 1 by default where the screen has variable refresh.
- Gimzzy's mouse and keyboard, hold-V stick gestures, ultrawide sizes, frame cap `auto`.
- DLSS 5 neural rendering through NGX (experimental), DLSS presets, HDR10 in the launcher with larp-dilih
  1.2.2's HDR fixes, Streamline DLSS frame generation (optional).
- Background pipeline building, precompile, thread pools by CPU (larp-dilih).
- `tools/package.ps1`, `tools/make-runtime-zip.ps1`, `package/runtime.sha256` and the GitHub Actions build.

### Fixed
- Audio crackle when the frame rate drops: the decoder runs in Windows' Pro Audio class, frames split across the game's buffers are joined, a voice waits briefly for a refill before cutting off, DSP work stays in order per stream. A held or drifting stick no longer takes the input from the keyboard. With a shader wait budget, objects whose shader is late no longer vanish for good. Cards of 12 GB or less keep fewer old texture levels so streaming has room. From DelusionFix 1.6.0.
- Frame generation smears and torn HUD at 3x/4x: the depth and motion-vector copies are taken in turn so Streamline's late reads do not race the next frame's, and the HUD-less picture is the one before the HUD composite. Shadow depth bias set on every draw. Audio crackle with gunfire, crowds and after slow motion: the XMA decoder no longer writes past the game's overlap buffers (larpcity, via larp-dilih). Pink and white blobs from a bad value reaching DLSS (ZerefDragnee1l, via larp-dilih).
- White screen after the game destroys its window: the swap chain is made again (DelusionFix 1.5.0). Audio slowing down and crackling over long sessions: denormals flushed as on the console (DelusionFix).
- Blocky shadows and dark skin after a restart on NVIDIA: static samplers made in one fixed order and part of each cached pipeline's name (DelusionFix 1.5.2; one pipeline rebuild). Square reflections on NVIDIA: larpcity #1691's wave32 lighting and reflection rules; the game's TAA kept under DLSS/FSR for their camera jitter (`LARP_BYPASS_GAME_TAA=1` turns it off).
- Long frames from buffer copies made at the draw: made ahead by a worker when the title writes the view (`LARP_BUFFER_AHEAD`, on; after a public larp smoothness patch). On processors without the console's AMD-only instructions (Intel), the busiest ones are replaced on first fault instead of emulated 25,000+ times a second (CNF's larp, after larp-dilih).
- Blocky smoke, fire and blood: `v_interp_p2_f16` obeys omod, clamp and the high-half write (Gimzzy). Shaders translate again once.
- Ray-traced local shadows above Low drawn as hard 8 x 8 blocks (indoor and night lights): the title's shadow atlas
  was written packed (history count + sqrt visibility) and read by the light draws as plain brightness. Fix by
  affluentlizard (`CREDITS.md`); moving shadows may leave a slight trail.
- NVIDIA black materials (classification programs at 32 lanes, stall guard; larp-dilih).
- NVIDIA blocky shadow tiles (tiled shadow programs translated whole; gamingwithhomie/larp PR #432 by Bruno
  Magalhães via larp-dilih 1.2.2); ray-traced sun shadows at Medium at least, soft shadows Low by default.
- DLSS frame generation over Streamline (AMD's swap chain no longer wrapped over Streamline's; Reflex on).
- F10 scroll stutter over HDR; settings fixed by the launcher's environment variables are editable in F10.
- Key-cap prompts name the keys of `bindings.ini` (they named the stand-in pad's, Y for Interact); with mouse
  and keyboard on, `prompts = auto` shows key caps.

### Changed
- Every package ships every DLL it uses: Streamline, Intel XeSS and DLSS 5's model too (`THIRD-PARTY.txt`).

## [2026.12.06-amd-4.3-test1] – 2026-12-06 (pre-release)

Test build for AMD Radeon RX 6000 (RDNA 2), on top of 2026.12.05-amd-4.2. Shader recompile: yes.

### Fixed
- RX 6000: the AMD crash fix (`heap_first_lane`) only in pixel shaders; in compute shaders the first
  thread's texture index went to every thread (crashes with damage effects and in cutscenes, #13;
  probably the green water and lights) (5d7f95f).
- RX 6000: compute 3e28ebd6128bd351 (first-cutscene crash) has its heap indices marked non-uniform,
  on by default on RX 6000; `LARP_HEAP_NONUNIFORM` / `heap_nonuniform` to change the list (39da78c).
- A second descriptor heap keeps its table until the GPU has run the list (22dd01b, from
  gamingwithhomie/larp a3eef66).
- Unfilled indirect draw and mesh records run empty; direct mesh dispatches are capped (e670613,
  from gamingwithhomie/larp 037e2b7).
- Boat mission: no hang after the binoculars scene (a128ae1, from gamingwithhomie/larp PR #103).
- Pipeline wait no longer drops one-time colour-table and skin draws (fea84bb, from
  gamingwithhomie/larp c048b3a, #335).
- The device-removed data is logged before a crash stops the game (464871e).

### Added
- First-person view: F7 or the F10 menu (1337ebc, from gamingwithhomie/larp PR #86).
- F10 menu: mouse and keyboard (Darner) on and off (464871e).
- Frame generation without the HUD in the generated frames (d2a20de, from gamingwithhomie/larp
  PR #84); off by default in the package (`fg_hudless`) after a crash report (#56).
- `LARP_DSP_GAIN` and `LARP_DSP_CONVOLVE=0` against crackling sound (e49298a).
- Package: launcher options Pipeline wait, CPU cores, Shader compile threads; `options.ini` keys
  `pipeline_wait`, `cpu_cores`, `compile_threads`, `heap_nonuniform`, `fg_hudless`, `leave_out`.

## [2026.12.05-amd-4.2] – 2026-12-05

Back to the base that worked: **2026.12.05-amd-3 with the RX 6000 fix of test build 3**. amd-4 and
amd-4.1 (upstream v1.1.0 merged) left characters drawn as their hair alone for some players and are
withdrawn; their changes come back one at a time once that is found. Built on gamingwithhomie/larp
v1.0.10.

### Fixed
- **AMD Radeon RX 6000 (RDNA 2) crash** ("device removed", exit -2005270523) a few seconds after
  entering the world: descriptor heap indices are read as one value for the wave before their handle
  is made (`heap_first_lane`, `LARP_HEAP_FIRST_LANE`). On by default on RX 6000 (AMD cards without
  byte offset views); `on` in `options.ini` (or the launcher) also on other AMD cards, which helped an
  RX 9000 that crashed at the gun shop. Found and measured on an RX 6750 XT by a tester.

### Added
- **Launcher** (`launcher.cmd`): a window to pick the console, frame rate, the AMD crash fix, mouse and
  keyboard, shader wave width, FSR frame generation version and GPU crash data, then start the game;
  it can also zip the logs for a bug report. Everything is kept in `options.ini`.
- `logs\system.log` at each start: graphics card and driver, CPU, RAM, Windows (no user names).
- `mesh_counts = exact` (`LARP_MESH_COUNTS`), a test switch ported from Darner; off, it did not fix
  the RX 6000 crash.

## [2026.12.05-amd-3] – 2026-12-05

Same `larp.exe` as 2026.12.05-amd-2; the package changes.

### Added
- **`gpu_debug = on`** in `options.ini` (`LARP_D3D12_DRED=1`): for each list of commands the runtime
  keeps how far the card came and the shader programs it ran, so a crash ("device removed",
  "device hung") names them in `logs\play.log` instead of "no breadcrumbs". Costs some speed;
  turn it on only to send a log of a crash. Off by default.

## [2026.12.05-amd-2] – 2026-12-05

Based on gamingwithhomie/larp up to **v1.0.10**.

### Added
- **Darner mouse and keyboard** as an option (`darner_mouse = on` in `options.ini`, or `LARP_MNK=1`):
  the mouse turns the camera 1:1 instead of emulating the right stick; mouse buttons follow the seat
  (on foot, driving, flying). Click into the window to capture the mouse, **F6** lets it go and takes it
  back, **[** and **]** change the sensitivity. Off by default; when on, the built-in mouse and keyboard
  is not used. Port by IndianStalker of Darner's code (GPL-3.0).
- **`bindings.ini`** beside `series-x.cmd` is read for the Darner keys without a switch
  (`LARP_MNK_BINDINGS` still wins). The package ships one with Darner's defaults.
- **Borderless fullscreen** in the F10 menu (on/off, takes effect at once, `LARP_BORDERLESS`).
  Alt+Enter still switches.
- **FSR frame generation version** can be pinned: `fsr_fg_version = 3.1 | 4.0` in `options.ini`
  (`LARP_FSR_FG_VERSION`). A pin the runtime refuses falls back to its own pick.
- **`LARP_FSR_VERSION=3`** pins the FSR upscaler to 3.1.6 (from gamingwithhomie's `amd-test`).
- `options.ini`: `wave_lanes`, `darner_mouse`, `fsr_fg_version`.
- The pipeline progress panel says that you can continue once the pipelines are compiled.

### Changed
- **English is the default language.** The OS language only when asked for (`LARP_LANGUAGE=auto`);
  any language can still be picked in F10.
- Merged gamingwithhomie/larp v1.0.7 to v1.0.10: water surface mosaic fix, letterbox/pillarbox on
  16:10, 21:9 and 32:9 monitors, faster pipeline prewarm, indexed DirectStorage checks, phone call
  audio, custom resolution fix, 7 UI languages, smoother built-in mouse look, stable shader cache keys
  across line endings.

### Fixed (AMD Radeon)
- **Faces and water:** compute programs that a card with 64-lane waves refused to translate (they were
  dropped, 14 dispatches per frame) are now tried without their early-outs and skips, and, if still
  refused, translated with the forms for 32-lane waves that are tested on NVIDIA. Every program that
  translated before stays as it was.
- Four replacement shaders made for 32-lane waves declare `WaveSize(32)`, so an AMD card runs them as
  NVIDIA does.
- **BVH builder atomic UAV fences** on AMD (`LARP_BVH_FENCES=0|1` overrides; from gamingwithhomie's
  `amd-test`, a port of VIctory-Belobug-AMD / Darner).

### Notes
- Use the **complete ZIP**: `bin\larp.exe` belongs to the `bin\shader-replace` of the same package.
- The first start translates every shader once (20 to 30 minutes).
- Known: with frame generation on as a Series X, the HUD wobbles (it goes through the interpolation);
  as a Series S it does not.
- Tested on an AMD Radeon RX 7800 XT (RDNA 3) with ray tracing on.

## [2026.12.05-amd-fix] – 2026-12-05

Based on gamingwithhomie/larp `1c2a608` with its changes up to `d5656ef3`.

### Fixed (AMD Radeon)
- **Black picture:** the descriptor heap is 1,000,000 views on every card, as on NVIDIA. On AMD it was
  2,097,152, while the replacement shaders have the slots of a 1,000,000-view heap built in (the null
  slots 606,782 and 999,999 and the heap view at 606,783): lighting and ray-traced shadows read other
  views and the picture came out black. `LARP_VIEW_HEAP=uncapped` keeps the larger heap.

### Added
- `LARP_HOST_MAX_WAVE` (32 or 64): the wave width the shader translator assumes; the card's widest by
  default.

### Notes
- The first start translates every shader once.
- Tested on an AMD Radeon RX 7800 XT (RDNA 3) with ray tracing on.
