# larp-frontier

**larp frontier** is a build of [larp](https://github.com/gamingwithhomie/larp), the layer that runs the Xbox Series files of **GTA VI** on a Windows PC, for **NVIDIA, AMD and Intel** cards alike. It starts from iceboerg00's fork (4.5.1) and keeps every AMD and Intel fix it has. On top of it, it adds:

- a **launcher** that replaces the old configure step, with a tab for each card maker, and explains every option;
- **HDR tone mapping built in**: hdr-larp's RenoDX tone mapper and grading run inside larp before the HUD, so **no ReShade** is needed;
- the **Skodar** frame generator from larp-dilih 1.2.3, plus fixes for frame-generation smearing and torn HUD at 3× and 4×;
- **DLSS multi frame generation on RTX 40** (3× and 4×) through Streamline;
- **stability and smoothness work** from CNF's larp, DelusionFix and larp-dilih: hang and crash guards, steadier frame times, less stutter, and audio fixed for crackling and for slowing down over long sessions;
- **picture fixes**: NVIDIA's static samplers, wave32 reflection and lighting rules, ray-traced local shadows above Low, and blocky smoke, fire and blood;
- **mouse and keyboard** controls (Gimzzy's), with a key editor shown beside the controller layout, and **PS5 controller** adaptive triggers, haptics and light bar;
- an **ultrawide fix** for 21:9, 32:9 and 16:10 screens;
- **NVIDIA** additions: DLSS, DLSS-G through NGX, Streamline or Skodar, DLAA, a separate Ray Reconstruction quality, DLSS model presets and DLSS 5 neural rendering (experimental);
- **luma sharpening and vibrance** on the finished picture, a **weather fix**, and vignette and lens flare toggles;
- a **frame cap** that keeps G-Sync and FreeSync working, frame rates **above 60**, and sync interval 1 by default with variable refresh;
- **one set of settings in two places**: every F10 setting is on the launcher's *In-game* tab, and every launcher option is on F10's *Launcher* page (marked when it needs a restart);
- a **Ray tracing** page, quality presets, **visual presets** you save by name, an in-game **settings profiler** and a live **video memory limit**;
- **shader building and CPU work** that cuts stutter, and a **GitHub Actions** build that makes the release package.

> You need your own copy of the game's Xbox Series files. This project does not contain or download the game.

---

## Contents
- [Install](#install)
- [What's new in this release](#whats-new-in-this-release)
- [What this build changes](#what-this-build-changes)
- [HDR and the built-in tone mapper (RenoDX)](#hdr-and-the-built-in-tone-mapper-renodx)
- [Frame generation: DLSS, Skodar, FSR, XeSS](#frame-generation-dlss-skodar-fsr-xess)
- [The launcher, tab by tab](#the-launcher-tab-by-tab)
- [The F10 menu](#the-f10-menu)
- [Mouse and keyboard](#mouse-and-keyboard)
- [In the game](#in-the-game)
- [options.ini reference](#optionsini-reference)
- [Troubleshooting](#troubleshooting)
- [Building from source](#building-from-source)
- [Credits and licence](#credits-and-licence)

Also: [`CREDITS.md`](CREDITS.md) (where every fix came from, and the third-party software), [`CHANGELOG.md`](CHANGELOG.md).

---

## Install

1. Download `larp-frontier-<version>.zip` from [Releases](../../releases) and unpack it into a new folder. Any folder works; it doesn't need to be inside the game's folder.
2. Open **`launcher.cmd`**.
3. On the **Setup** tab, choose the game's folder: the one that contains `game_scarlett_master.exe`.
4. **NVIDIA cards only:** on the same tab, press **Set shader heap**. It needs one administrator prompt and stops "Device Removed" crashes.
5. Press **Start (Series X)**, or **Start (Series S)** on a card with 8 GB of video memory.

The first start translates every shader. That takes a few minutes on NVIDIA and longer on AMD, and later starts are quick. This release translates all shaders again once, because the translator changed.

After that you can start from the launcher, or straight from `series-x.cmd` / `series-s.cmd`, which use whatever the launcher last saved.

**Requirements:** Windows 10 or 11 (x64) and an NVIDIA, AMD or Intel graphics card with a current driver. DLSS and Skodar need NVIDIA RTX; FSR and XeSS run on any card. HDR needs an HDR monitor with Windows' HDR turned on.

**Updating from another larp package:** unpack into a new folder and copy your `data\` folder across (it holds your saves and the game's settings). Copy `cache\dstorage\` too if you have it: it holds textures already unpacked (see [Loading](#loading-and-the-texture-store)). The rest of `cache\` is rebuilt for each build anyway. An `options.ini` from an earlier larp frontier keeps its values; options it doesn't have yet take their defaults.

---

## What's new in this release

Each item names where it came from; [Credits](#credits-and-licence) and [`CREDITS.md`](CREDITS.md) list every source.

### HDR tone mapping, native (hdr-larp / RenoDX, no ReShade)
- The game's final composite pass, all **twelve variants** of it, is replaced with **hdr-larp's** tone mapper and grading, after **RenoDX**. It runs inside larp before the HUD, set by larp's own constants, so it needs **no ReShade or add-on**.
- Tone mappers: **RenoDRT** (default), **ACES**, **DICE**, **Reinhard**, or the game's own curve with the grading. The game's second highlight curve (its ~760-nit ceiling) is bypassed, so highlights reach your display's peak.
- Peak brightness, scene paper white, vignette, black floor, exposure, highlights, shadows, contrast, saturation, highlight saturation, blowout, hue correction and the colour grade are all in **F10 → Picture** and change **live**.
- See [HDR and the built-in tone mapper](#hdr-and-the-built-in-tone-mapper-renodx).

### Frame generation
- **Skodar** (larp-dilih 1.2.3): DLSS frame generation driven through Streamline's own swap chain, with the game's camera and its picture before the HUD. It gives fewer torn edges and less HUD smear. To use it: **NVIDIA tab → Frame generator → Skodar** (or F10 → Picture → Frame generator); it applies at the next start.
- **Fewer smears at 3× and 4×** (larp-dilih 1.2.3): the depth and motion-vector copies are taken in turn, so a late read by Streamline no longer races the next frame. The HUD-less picture is now the true one, before the HUD composite.
- **RTX 40 multi frame generation** (CNF's larp, after dashdogy's MFG-Unlocker): DLSS frame generation at 3× and 4× on RTX 40. It needs Streamline on. **NVIDIA tab → DLSS multi frame generation on RTX 40.**
- **Stale inputs dropped**: generated frames are no longer built from a previous frame's inputs (DelusionFix, via CNF's larp).

### Smoothness and stability
- **Hang and crash guards** (public larp smoothness patch, via CNF's larp):
  - a stuck job worker's lookup is bounded;
  - a record set is kept under its limit;
  - waits on the card are timed;
  - a panic inside a hook is caught;
  - the watchdog is fed while one of larp's waits is open.

  All of these are on by default; **Diagnostics → Stability guards** turns them off to test a problem.
- **Steadier frame times** (CNF's larp, smoothness patch):
  - small copies are cut from standing heaps and made ahead of the draw;
  - command lists are sent as each one is ready;
  - recording threads run on their own fast cores.
- **Less upload and memory churn** (DelusionFix 1.4–1.5.2, via CNF's larp):
  - idle upload memory is given back and uploads are coalesced;
  - the snapshot pool is capped;
  - duplicate barriers are dropped.
- **Shared shadow pipelines** (dynamic depth bias, DelusionFix): fewer shadow pipelines to build. A bug in the merge that skipped the bias on some draws is fixed here.
- **Narrow ray-tracing barriers** (CNF's larp): structure copies wait only on what they wrote.
- **Pipeline cache writer capped** (CNF's larp) at 128 MB and 1,024 jobs, so a burst of new shaders can't swamp memory.
- **Pipeline drop grace** (DelusionFix 1.6.0): with a shader wait budget, an object whose shader is late is no longer dropped for good.
- **Memory saver and write-combined keep** (GIMZZY 3.0.0, via larp-dilih 1.2.3): idle PC-memory copies are released sooner, and freed write-combined pages are kept for reuse. On by default.
- **Picture and HUD in one draw** at each present (DelusionFix 1.6.0).
- **Kept texture levels capped on cards of 12 GB or less** (DelusionFix 1.6.0), so streaming has room. Cards with more memory are left as before.
- **White screen after the game destroys its window**: the swap chain is made again (DelusionFix 1.5.0, via CNF's larp).
- **Intel CPUs**: the busiest AMD-only console instructions are patched once at first fault, instead of being emulated 25,000+ times a second (CNF's larp, after larp-dilih).
- **Faster shader translation** (larpcity #1769, via CNF's larp) and BCPack texture unpacking with AVX2 (larp-dilih 1.2, after readmet3xt-lab/foxhound).

### Picture fixes
- **Blocky shadows and dark skin after a restart on NVIDIA**: static samplers are made in one fixed order, and that order is part of each cached pipeline's name (DelusionFix 1.5.2).
- **Square reflections on NVIDIA**: larpcity #1691's wave32 lighting and reflection rules (DelusionFix 1.5.2). The game's TAA is kept under DLSS and FSR for their camera jitter.
- **Ray-traced local shadows above Low** were drawn as hard 8×8 blocks under indoor and night lights. The shadow atlas is now read as plain visibility (affluentlizard).
- **Blocky smoke, fire and blood**: `v_interp_p2_f16` obeys omod, clamp and the high-half write (Gimzzy). **Diagnostics → 16-bit interpolation fix** turns it off for an A/B.
- **Pink and white blobs** from a bad value reaching DLSS: NaN guard (ZerefDragnee1l, via larp-dilih 1.2.3).
- **DelusionFix's wave32 tile-list allocation** patch (via CNF's larp 12-06e).

### Audio
- **Crackle at low frame rates** (DelusionFix 1.6.0):
  - the audio decoder runs in Windows' Pro Audio class;
  - XMA frames split across the game's buffers are joined;
  - a voice waits briefly for a refill before cutting off;
  - DSP work stays in order per stream (fuzeofficial).
- **Crackle with gunfire, crowds and after slow motion**: the XMA decoder no longer writes past the game's overlap buffers, and context words are set atomically (larpcity, via larp-dilih 1.2.3). The Opus decoder reuses its scratch and decoders (larpcity, GIMZZY).
- **Audio slowing down over long sessions**: denormals are flushed, as on the console (DelusionFix, via CNF's larp).

### Extras
- **Luma sharpening and vibrance** on the finished picture before the HUD, off by default (DelusionFix 1.6.0). **Game tab**.
- **Weather fix (Classic)**: this game version gets stuck on the same sunny days, and Classic brings rain, storms and fog back. From ZiZc3's VI-Patch, via CNF's larp. **Game tab**.
- **Aim/speed vignette and lens flare** toggles (VI-Patch, via Darner and CNF's larp). **Game tab**.
- **PS5 controller**: adaptive triggers, the R2 throttle notch, the PS5 build's haptics and the light bar (larp 1.2.0, via CNF's larp). **Game tab**.
- **Cursor hidden** in fullscreen while you play on a pad (CNF's larp), and **short key taps** no longer missed (gamingwithhomie's larp 1.1.8, via CNF's larp).
- **A held or drifting stick** no longer takes the input from the keyboard (DelusionFix 1.6.0).

---

## What this build changes

The base is iceboerg00's fork, 4.5.1. Everything below is added to it.

### One set of settings, in the launcher and in F10
- **The launcher's *In-game (F10)* tab** shows every setting of the F10 menu, read from the game's own settings file (`data\7952987A\settings.ini`):
  - the upscaler and its modes, Ray Reconstruction and sharpening;
  - frame generation, its generator and its multiplier (2×–4×);
  - Reflex, Anti-Lag 2 and the frame rate;
  - every quality option and the HDR grading.

  Point at a row to see what it does and whether a change in F10 needs a restart.
- **F10's *Launcher* page** shows the launcher's options (`options.ini`). A change there is saved to `options.ini` and marked *restart the game to apply it*.
- Options the game's settings file owns are no longer fixed from the launcher with environment variables, so F10 can always change them. These are the frame rate, borderless, the driving camera, Anti-Lag 2, the video memory limit and a listed output size. Values an older `options.ini` held are moved into the game's settings once.
- New settings of a newer build are added to an existing `settings.ini` with their comments, so they show up in the launcher too.

### Presets and profiling
- **All quality options** (F10 and the In-game tab) sets every quality option to Low, Medium, High or Ultra at once; *Default* puts them all back to the game's own (the console's) values.
- **Visual presets:** *Save as preset...* on the In-game tab saves every row under a name (`bin\presets\visual\<name>.ini`), and choosing a name puts those values back.
- **Settings profiler** (F10 → Untested → *Profile quality options*): it measures each quality option at each level, Low to Ultra and back, for a few seconds each. Results go to `logs\settings-profile.csv`: frames a second, frame time, GPU load, the change against Low, and the noise between the two passes. Stand still, after the shaders are built. It takes about 25 minutes.

### Ray tracing
- A **Ray tracing** page in F10 (and a section on the In-game tab) keeps these together:
  - the ray-tracing structure quality (BVH);
  - ray-traced sun, local, distant-light and moving shadows;
  - the global illumination, reflections, mirrors and shadows they may drive.
- **All ray tracing** sets every row to one level (switches on above Low); *Default* puts them back to the console's values, a clean start for comparisons.
- The game reads these settings, but their higher levels were never run on the console (it ships reflections at Low and ray-traced shadows at Low): **Ultra can show corruption**. Raise one at a time.

### Frame rate and sync
- **Frame rate above 60:** 72, 90, 100, 120, 144, 165, 180, 240 and 300. The game takes its frame interval from a table with only a 60 Hz and a 120 Hz mode; larp's frame clock now follows the chosen rate past it. The frame cap still keeps what is shown under the monitor's refresh.
- **Sync interval 1 with variable refresh:** where the screen has G-SYNC or FreeSync, a sync interval left at default runs at 1 instead of the console's 2 (which halved the frame rate). A value you choose is kept.
- **Frame cap with frame generation:** the cap counts shown frames, generated ones included. At 224 fps and 4×, the game itself runs at up to 56.

### Shadows
- **Blocky shadow tiles on NVIDIA:** the game's tiled cascade-shadow programs are translated whole on 32-lane hosts (gamingwithhomie/larp PR #432 by Bruno Magalhães, via larp-dilih 1.2.2).
- Ray-traced sun shadows run at Medium at least (Low gives blocky tiles), and soft shadows left at default run at Low (larp-dilih 1.2.2).
- Ray-traced local shadows above Low no longer draw as blocks (affluentlizard).
- The shadow passes are waited for, never skipped, while their shaders build.

### Launcher
- **One window for everything.** It replaces `configure.cmd`, and every option in `options.ini` appears as a choice with an explanation.
- **Setup steps:**
  - choose the game folder;
  - check NVIDIA Streamline (shipped in the package);
  - raise NVIDIA's shader heap;
  - set Windows' high-performance GPU preference (PCs with two GPUs);
  - check hardware-accelerated GPU scheduling.
- **A tab per card maker** (NVIDIA, AMD, Intel). Hardware fixes made for another maker's cards are greyed out, so nobody turns on an AMD crash fix on an NVIDIA card by mistake. Features (FSR, XeSS, frame generation) are never greyed out: they work on any card.

### Mouse and keyboard
- Uses Gimzzy's larp 2.0.0 input code.
- **Camera and aim:** the mouse turns the camera and aims 1:1, with no stick emulation.
- **Menus and map:** a mouse pointer works in the game's menus, and you can drag the map.
- **Vehicles:** the keys change when you get into a car or plane.
- **Driving camera:** an optional auto-centring camera.
- **Presets** match GTA VI's **Default** and **Classic** control schemes.

### Display
- **Ultrawide:**
  - 21:9: 2560×1080, 3440×1440, 3840×1600, 5120×2160;
  - 32:9: 3840×1080, 5120×1440, 7680×2160;
  - 16:10 sizes.

  Each fills the screen, and the menus and HUD stay 16:9 in the centre. This needs the Series X.
- **Frame cap:** `auto` is the primary monitor's refresh minus refresh × refresh / 3600 (224 fps at 240 Hz, 138 at 144 Hz). That stays under the refresh rate so G-Sync and FreeSync remain active. While Reflex is on, Reflex's own limiter holds the cap.
- **Button prompts:** Xbox, PlayStation or keyboard keys.

### NVIDIA
- **Frame generation:** DLSS frame generation through NGX (default, 2×–4× on RTX 50), through Streamline (optional), or through **Skodar** (see [Frame generation](#frame-generation-dlss-skodar-fsr-xess)). Reflex is turned on automatically while Streamline runs, because it needs Reflex.
- **RTX 40 multi frame generation:** 3× and 4× through Streamline.
- **Ray Reconstruction:** it has its own quality and preset settings in F10.
- **DLAA** is available in F10, and the **DLSS model preset** (J, K, L or M) on the NVIDIA tab.
- **Frame counter:** the F9 counter includes frames generated through Streamline.
- **Refused compute shaders:** some 64-lane compute shaders (the game's material classification) were refused on NVIDIA and never ran, which could leave materials black. They are now translated for 32-lane waves (from larp-dilih).
- **DLSS 5 3D-Guided Neural Rendering** (experimental): NVIDIA's DLSS-NR model runs on the upscaled picture after DLSS, and re-lights and re-shades it the way RTX Remix 1.6 uses it.
  - You supply the model with *Add DLSS 5 model* on the Setup tab: `nvngx_dlssnr.dll` from RTX Remix 1.6, or the FP16 build for older RTX cards.
  - Its strength, look and network size are set on the NVIDIA tab.
  - It needs DLSS or DLAA as the upscaler.

### Performance
- **Precompile:** shaders from earlier runs are built before the game starts, only when something has changed.
- **Background shader building:** shaders are built on worker threads, and the ones that decide what is visible are built first.
- **CPU-sized thread pools:** worker counts follow the CPU's cores.
- **Reliability fixes:**
  - the pipeline cache is more reliable;
  - refused compute shaders are retried;
  - CPU reads of memory that only the GPU owns are cut short instead of copied.
- **Memory log:** once a minute the log records the card's memory use by pool, including the kept textures.
- **Video memory limit:** larp's caches and pools held to 90, 85, 80, 75, 70, 65, 60, 55 or 50% of the card's own memory. In F10 (Picture) it applies at once; the launcher has it on the Performance tab.

### Loading and the texture store
The game streams through the Xbox's DirectStorage, which larp runs on the CPU: it reads each request, inflates it and unpacks Xbox BCPack textures. What it unpacks is kept in `cache\dstorage\` (up to 256 GB, `LARP_DSTORAGE_CACHE_GB`), so a texture met once is a plain read the next time. All of the game's pipelines (about 100,000) are built before you get control, whatever the settings, so a first-time hitch in the world is loading, not shaders.

---

## HDR and the built-in tone mapper (RenoDX)

larp frontier carries **sov87's hdr-larp** tone mapping, which is built on **clshortfuse's RenoDX**, inside the layer itself. hdr-larp ships its shaders as a ReShade add-on. Here the same shaders replace the game's own final composite programs (all twelve variants, found through DelusionFix's list), and larp feeds them its settings directly. ReShade is not needed and should not be added on top.

**To turn it on:**
1. Turn on Windows' HDR for the monitor (*Settings → System → Display → Use HDR*).
2. Launcher → **Display** tab → **HDR10 output: On**. *HDR tone mapping* is **RenoDRT** by default.
3. Start the game. In the game's own Display settings, choose its HDR mode.

**Launcher (Display tab):**

| Option | What it does |
|---|---|
| HDR10 output | Presents in HDR10 when Windows' HDR is on. Only then does the game offer its HDR mode and HDR menu. |
| Menu and HUD brightness | Paper white for the menus, HUD and larp's panels (100–300 nits). |
| HDR tone mapping | RenoDRT (reference), ACES filmic, DICE neutral, Reinhard, the game's curve with the grading, or Off (the game's own picture). |
| Peak brightness | The peak the tone mapper aims for. The monitor's own is what Windows reports; set it lower if highlights clip. |

**F10 → Picture (live, no restart):** HDR tone mapper, peak brightness, scene paper white (default 203 nits), vignette, black floor, exposure, highlights, shadows, contrast, saturation, highlight saturation, blowout, hue correction and colour grade. 1.0 is neutral for the grading rows. The defaults are hdr-larp's *Reference* preset.

**Environment variables** (for testing; the launcher and F10 normally set these): `LARP_HDR_TONEMAP`, `LARP_HDR_PEAK_NITS`, `LARP_HDR_GAME_NITS`, `LARP_HDR_VIGNETTE`, `LARP_HDR_EXPOSURE`, `LARP_HDR_HIGHLIGHTS`, `LARP_HDR_SHADOWS` and the other grading values.

The tone mapping only runs with HDR on. In SDR the game's own composite is used as before. HDR also keeps larp-dilih 1.2.2's HDR10 fixes:
- HDR now comes on with the ultrawide sizes;
- the HUD's edges are no longer too bright;
- frame generation treats the HDR picture as HDR;
- larp's panels sit at paper white;
- an HDR monitor is found even when it is not the first.

---

## Frame generation: DLSS, Skodar, FSR, XeSS

| Generator | Cards | Where to choose it | Notes |
|---|---|---|---|
| **DLSS frame generation** (NGX) | RTX 40, RTX 50 | NVIDIA tab → Frame generator → DLSS; multiplier in F10 / In-game tab | Default on NVIDIA. 2×–4× on RTX 50; 2× on RTX 40. |
| DLSS through **Streamline** | RTX 40, RTX 50 | NVIDIA tab → NVIDIA Streamline: On | Reflex is turned on with it. Needed for the RTX 40 3×/4× unlock. |
| **RTX 40 multi frame generation** | RTX 40 | NVIDIA tab → DLSS multi frame generation on RTX 40 | Needs Streamline on. NVIDIA's model and Streamline are changed in memory only when their versions match; otherwise nothing changes. RTX 40 has no hardware pacing past 2×. |
| **Skodar** | RTX 40, RTX 50 | NVIDIA tab → Frame generator → Skodar, or F10 → Picture → Frame generator | DLSS-G through Streamline's own swap chain, with the game's camera and its HUD-less picture (larp-dilih 1.2.3). Applies at the next start; the Streamline row doesn't matter for it. |
| **FSR frame generation** | Any | AMD tab → Frame generator → FSR | 2×, through AMD's swap chain (or larp's pacing). Version 3.1 or 4.0. |
| **XeSS frame generation** | Any | Intel tab → XeSS frame generation | 2×–4×. Replaces the generator chosen in F10. |

---

## The launcher, tab by tab

Every choice is saved to `options.ini` (and `bindings.ini` for keys) when you press **Save** or **Start**. The tabs are Setup, Game, Display, NVIDIA, AMD, Intel, In-game (F10), Performance, Diagnostics and Controls.

### Setup
| Item | What it does |
|---|---|
| Game folder | The folder with `game_scarlett_master.exe`. Saved in `game-dir.txt`. |
| NVIDIA Streamline | Shipped in `bin\streamline`. The button downloads it from NVIDIA's GitHub (signature checked) only where it is missing. |
| DLSS 5 model | The standard model ships in `bin\dlssnr\standard`. *Add DLSS 5 model...* copies `nvngx_dlssnr.dll` (or the FP16 build's `.rar`, unpacked with Windows' own tar) into `bin\dlssnr\standard` or `bin\dlssnr\fp16`. |
| NVIDIA shader heap | Raises the driver's shader memory for `larp.exe` from 512 MiB to 2 GiB (1 GiB on 8 GB cards). Without it, NVIDIA cards can crash with *Device Removed* once the ray-tracing shaders load. Needs one administrator prompt, and stays set. |
| Graphics preference | On PCs with two GPUs, tells Windows to run `larp.exe` on the dedicated card. |
| Hardware-accelerated GPU scheduling | Shows whether it's on. DLSS frame generation needs it. The button opens Windows' graphics settings. |

### Game
| Option | Choices | What it does |
|---|---|---|
| Console | Series X / Series S | Which Xbox the game thinks it is on. Series X gives full detail (12 GB+ of video memory); Series S gives lower detail for 8 GB cards. Ultrawide needs the Series X. |
| Frame cap | Auto / Off / a number | The most frames shown per second, generated ones included. Auto sits just under the monitor's refresh, so VRR stays on. |
| Frame pacing | The cap alone / Smooth | *The cap alone* (default): as fast as the frame cap allows. *Smooth*: the game's frames are held to the time they have lately taken, so they come at one even rate, and so do frame generation's. There are fewer of them. |
| Weather fix | Off / Classic | Classic walks the stuck weather through every type again (rain, storms, fog). VI-Patch, via CNF's larp. |
| Aim and speed vignette / Lens flare | On / Off | The game's black vignette when aiming or moving fast, and its lens flares. |
| Luma sharpening | Off / Light / Medium / Strong | Sharpens the finished picture before the HUD, on brightness only, with a clamp against halos (DelusionFix). |
| Vibrance | Off / Mild / Medium / Strong / Muted | Saturates dull colours more than already saturated ones (DelusionFix). |
| PS5 adaptive triggers / haptics | Auto / Off | The DualSense's triggers, R2 throttle notch and the PS5 build's haptics, while a PlayStation pad is connected. |
| PS5 light bar | As the game sets it / Off / a colour | The DualSense's light bar. |
| Hide cursor on controller | On / Off | The mouse cursor hides in fullscreen while you play on a pad. |
| Mouse and keyboard | Off / On | Gimzzy's mouse and keyboard. Keys are set on the Controls tab. |
| Precompile before start | On / Off | Builds known shaders before the game starts, so they aren't built while you play. |

The right half of the tab has the upscaler and frame-generation rows that are no single maker's.

### Display
| Option | Choices | What it does |
|---|---|---|
| Monitor | Primary / each of Windows' monitors | The monitor the game opens on: the window starts in its middle, borderless covers it, and the frame cap's Auto takes its refresh. |
| Output resolution from | The game's setting / This monitor | *The game's setting* uses the size below (the same as F10's). *This monitor* uses the monitor's own size at every start. |
| Output resolution | The game's own / 16:9, 21:9, 32:9, 16:10 sizes | The ultrawide fix: 21:9 and 32:9 fill the screen, and the menus and HUD stay 16:9 in the centre. Non-16:9 sizes need the Series X. Shared with F10. |
| Borderless fullscreen | The game's setting / On / Off | A window covering the whole screen: switching away is instant and VRR still works. Shared with F10. |
| Button prompts | Auto / Xbox / PlayStation / Keyboard | Which buttons the game's hints show. *Keyboard* shows the keys you bound on the Controls tab. Auto: your keys while mouse and keyboard is on, PlayStation buttons when a DualSense or DualShock 4 is connected, otherwise Xbox. |
| Driving camera | The game's own / Auto / Never re-centre | Auto leaves the camera where the mouse put it for 1.5 s, then re-centres it. Shared with F10. |
| HDR10 output, Menu and HUD brightness, HDR tone mapping, Peak brightness | | See [HDR](#hdr-and-the-built-in-tone-mapper-renodx). |

### NVIDIA
| Option | What it does |
|---|---|
| Upscaler | DLSS, DLAA or DLSS-RR (Ray Reconstruction), with its mode, Ray Reconstruction's mode and preset. Shared with F10. |
| DLSS model preset | Default (M), K, J, L or M. K is NVIDIA's quality default, L costs more and looks sharper, M is faster. |
| Frame generator | DLSS frame generation or **Skodar**. |
| NVIDIA Streamline | Off (default): DLSS-G through NGX. On: through Streamline, with Reflex. |
| Reflex | Shared with F10. |
| DLSS multi frame generation on RTX 40 | 3× and 4× on RTX 40 (needs Streamline on). |
| Neural rendering (DLSS 5) | DLSS 5 after DLSS: model build (Standard for RTX 50, FP16 for older RTX), intensity, structure, tone, characters (RTX Remix's defaults: 1.0, 0.7, 0.3, 0.5), auto mask, look (A, B, C) and network (B lighter, A full). Expensive and untested. |

### AMD
| Option | What it does / cost |
|---|---|
| Upscaler / Frame generator | FSR upscaling and FSR frame generation (any card). |
| FSR frame generation pacing | AMD's swap chain (smooth, no ghosting) or larp (a few more frames, some ghosting). |
| FSR frame generation version | Auto, 3.1 or 4.0. If an RX 9000 goes black with frame generation on, try 3.1. |
| Anti-Lag 2 | Shared with F10. |
| RX 6000 world crash (`heap_first_lane`) | RX 6000 crashing with *device removed* soon after entering the world. Water and some lights can turn green. All shaders are rebuilt. |
| RX 6000 cutscene crash (`heap_nonuniform`) | RX 6000 crashing at the first cutscene or on damage effects. All shaders are rebuilt. |
| World-entry crash (`no_live_quads`) | Crash 0x887A0006 on entering the world. *All* makes the driver build for hours at the first start. |
| RX 9000 mission crashes (`amd_leave_out`) | The effect shader that crashes the driver in the gun shop, the boat mission and mission cutscenes is left out. One small effect goes missing. |
| Shader wave width (`wave_lanes`) | An RX 9000 whose picture stays black: try 32. All shaders are rebuilt (20–30 min). |
| Deferred discards (`defer_discards`) | Another world-entry fix (test only). Over an hour of building. |

### Intel
**XeSS frame generation** (Off / 2× / 3× / 4×), on any card; Intel's files ship in `bin\xess`. XeSS upscaling is not in larp yet; on Intel Arc, FSR upscales well. On Intel CPUs with E-cores that stutter, set *CPU cores* to *Free* (Performance tab).

### In-game (F10)
The settings of the F10 menu, read from and written to the game's `data\7952987A\settings.ini`. Only the rows you change are written, so a value F10 wrote in the meantime is kept. The game writes the file at its first start; until then the tab says so. Its sections:

- **Picture:**
  - frame rate (30–300);
  - upscaler (DLSS, DLAA/DLSS-RR, FSR, off) with its mode, Ray Reconstruction's mode and preset, and sharpening;
  - frame generation (2×, 3×, 4×) and its generator (DLSS, Skodar or FSR);
  - Reflex, Anti-Lag 2 and sync interval;
  - borderless, first person, gamma, motion blur and texture detail;
  - the HDR tone mapping and grading.
- **Ray tracing:** *All ray tracing*, then each ray-tracing setting (see [Ray tracing](#ray-tracing)).
- **Quality** (F10's *Untested* page): *All quality options*, then every quality setting the game reads.

*Visual preset* and *Save as preset...* at the top save and load the whole tab by name.

### Performance
| Option | Default | What it does |
|---|---|---|
| Build shaders in the background | On | A draw whose shader isn't built yet is skipped for the moment it takes to build, instead of the game stopping (a hitch). Things the game keeps from frame to frame always wait. |
| Visible shaders first | On | The shaders that decide what is visible are built first and always waited for, so nothing pops in or out. |
| Thread pools by CPU | On | Worker threads sized by the CPU's fast cores and cache. |
| Shader build threads | Default (¾ of the CPU) | Max builds fastest but keeps the PC busy meanwhile. |
| First screen waits for | All shaders | *Drawn*: only shaders drawn in earlier sessions, which gets to the menu faster. |
| When a shader is late | Wait for it | A number (4 or 8 ms) skips the draw after that long. Driving is smoother, but **a new material can show black until its shader is built**. Keep *Wait* if you see that. |
| CPU cores | Fast cores | *Free* lets Windows place the threads; try it on Intel CPUs with E-cores that stutter. |
| Shaders made in play | Off | On: shaders the game creates while you play are built at once instead of at first draw (costs memory). From GIMZZY 3.0.0, via larp-dilih 1.2.3. |
| Memory saver | On | Idle PC-memory copies let go sooner; freed write-combined pages kept for reuse. |
| Kept textures on small cards | On | Caps kept texture levels on cards of 12 GB or less (DelusionFix). |
| Kept texture levels | As much as the card allows | larp keeps texture detail the game let go, in case it's needed again, so **video memory fills to just under the card's budget and stays there**. That is a cache, not a leak. Cap it (2–16 GB) to leave room for other programs or recording. |
| Video memory limit | Off | Holds larp to a share of the card's own memory (50–90%). Shared with F10, where a change applies at once. |
| Video memory larp may use | What Windows allows | A lower budget for larp to keep to (for a card shared with other programs, or to test a smaller card). |
| Game's streaming budget | The game's own | The game's own budget for streamed textures (6236 MB on the Series X). Lower it only if the card's memory fills up. |
| Fast paths | On | Six internal speed-ups. Turn one off only to test a problem. |

### Diagnostics
For crash reports and A/B tests. Leave everything on its default unless you're chasing a problem.

| Option | What it does |
|---|---|
| Ray-tracing barriers | Narrow (default, CNF's larp) or Wide (as before); try Wide if ray-traced shadows or reflections flicker. |
| 16-bit interpolation fix | Gimzzy's fix for blocky smoke, fire and blood; off only to test a lighting or hair problem. |
| Shared shadow pipelines | Dynamic depth bias (DelusionFix); off if shadows look misplaced. |
| Audio decoder priority | Pro Audio class (default) or as before. |
| Picture and HUD in one draw | On (DelusionFix); off only to test a HUD problem. |
| Stability guards | The hang and crash guards and the copy group (on); off to test a problem. |
| GPU crash data | Records how far the card got, so a *device removed* crash names the shader in the log. It costs speed, so turn it on only to send a crash log. |
| Frame generation without HUD | Builds generated frames from the picture without the HUD, so the HUD doesn't smear. |
| Shaders left out | Shader hashes from a crash log to skip (`leave_out = hash,hash`), to test a crash. |
| Mesh counts / Byte views / Shader replacements | Test switches. Leave them on their defaults. |
| Audio reverb / Audio gain | The game's convolution reverb (off saves some CPU), and the overall volume. |

### Controls
This tab edits `bindings.ini` next to a drawing of the controller. Each button shows its **on-foot** action, its **in-vehicle** action and **your keys** in blue.
- Choose the same control scheme the game uses (*Settings → Controls → Control scheme*) and press **Load the scheme's keys**.
- You can also set look speed, aim speed, invert Y, 1:1 aim, the mouse in menus, the vehicle keys and the sprint style here.

The bottom buttons are:
- **Open logs folder**;
- **Zip logs for a report** (your Windows user name is removed from the logs);
- **Save**;
- **Start (Series X)** / **Start (Series S)**.

---

## The F10 menu

F10 opens larp's settings menu over the game.
- **Moving:** ↑/↓ (d-pad) move between rows; ←/→, Tab or the shoulder buttons change page.
- **Editing:** Enter (A) edits a row, ←/→ then choose, and Escape (B) goes back.
- **When it applies:** each row says *at once*, *at the game's frame reset*, or *at the next start* (restart needed).

Changes are saved straight away.

| Page | What is on it |
|---|---|
| **Picture** | Settings whose effect was read in the game's code: frame rate, upscaler and its modes, Ray Reconstruction, sharpening, frame generation and generator (DLSS, Skodar, FSR), Reflex, Anti-Lag 2, sync interval, borderless, resolution, texture detail, video memory limit, the HDR tone mapper and its grading, and more. |
| **Ray tracing** | *All ray tracing*, then the ray-tracing structure, ray-traced shadows, global illumination, reflections, mirrors and shadow quality. Untested: the game reads them, their effect on a PC is not known. |
| **Untested** (quality) | *All quality options*, *Profile quality options*, then every other quality setting the game reads (untested). |
| **Launcher** | The launcher's options (`options.ini`), from the frame cap to the Diagnostics switches. Saved to `options.ini`; **restart the game** to apply. |

---

## Mouse and keyboard

Turn it on with *Mouse and keyboard → On* (Game tab). Set the game's control scheme to the same one you chose on the Controls tab.

**Default scheme** (GTA VI's own)

| Key | Action on foot | In a vehicle |
|---|---|---|
| W A S D | Move | W/S: throttle and brake, A/D: steer |
| Mouse | Camera / aim | Camera |
| Left mouse / Right mouse | Shoot / Aim | Shoot / Aim from the vehicle |
| Shift | Run (press again to sprint) | — |
| Space | Jump / climb | Handbrake |
| Ctrl | Crouch (hold: rest) | — |
| R | Melee | — |
| F | Interact / enter | Exit vehicle |
| Q | Cover | — |
| Tab | Holster (hold: weapon wheel) | — |
| E | — | Horn / nitrous |
| H | — | Headlights |
| Middle mouse, C | Look behind | Look behind |
| M | Map | Map |
| Esc, P | Pause | Pause |
| ↑ / Z or ↓ / ← / → or G | Phone / Objective / Radio / Detonate (hold: partner) | Phone / Objective / Indicators |
| Enter / Backspace | Accept / Back in menus | |
| V (hold) | Stick gestures (hot-wiring, hijacking): the mouse is the right stick, W/A/S/D the left | Same |

**Classic scheme** (GTA V-like): Shift runs and sprints, Space jumps, Ctrl crouches, R is melee; the other keys are the same as Default.

**Flying:** A/D yaw, and the look keys (if you bind them) pitch and roll.

**The right stick is the mouse.** It turns the camera 1:1 through the game's own look input, on foot, aiming and in vehicles, so there is no stick emulation and the right-stick rows need no keys. You can still bind keys to them (Controls tab, *Right stick … (extra keys)*): with vehicle keys on, those keys pitch and roll an aircraft.

**Stick gestures.** Hot-wiring and hijacking ask you to turn the sticks in circles, which the 1:1 camera can't do. Hold **V** (*Mouse as sticks* on the Controls tab):
- circle the mouse for the right stick;
- roll W→D→S→A round for the left stick.

The two sticks can turn different ways. (`StickMouseBoth = on` in `bindings.ini` makes the mouse turn both the same way.)

**Prompts:** with mouse and keyboard on (and *Button prompts* on Auto), the game's button hints follow the input you used last:
- after a key, a mouse button or mouse movement: the keys of `bindings.ini` (the first key bound to each button; for running, the sprint key);
- after a pad: the pad's pictures (Xbox, or PlayStation with a DualSense/DS4).

The switch shows in each menu or HUD part the game loads after it. A held or drifting stick no longer takes the prompts and the input away from the keyboard.

**F2** frees the mouse pointer (to use other windows) and takes it back.

---

## In the game

| Key | What it does |
|---|---|
| **F10** | larp's settings menu (see [The F10 menu](#the-f10-menu)). Changes are kept in `data\` and `options.ini`. |
| **F9** | Performance panel: frame rate and time, presented frames, CPU and GPU, video memory. |
| **F7** | First-person camera. |
| **F2** | Frees the mouse pointer (with mouse and keyboard on). |
| **Alt+Enter** | Borderless fullscreen on or off. |

---

## options.ini reference

`options.ini` is read every time the game starts; the launcher writes it, and each line in the file is commented. The table below maps each option to the launcher.

| Key | Values | Launcher |
|---|---|---|
| `frame_rate` | menu, 30–300 | In-game tab / F10 (a number here is moved there at the next start) |
| `frame_cap` | auto, off, number | Game → Frame cap |
| `frame_pacing` | cap, smooth | Game → Frame pacing |
| `weather` | off, classic | Game → Weather fix |
| `aim_vignette`, `lens_flare` | on, off | Game |
| `lumasharpen` | off, 0–3 | Game → Luma sharpening |
| `vibrance` | off, -1–1 | Game → Vibrance |
| `ds_triggers`, `ds_haptics` | auto, off | Game → PS5 |
| `ds_lightbar` | game, off, red, amber, magenta, white, RRGGBB | Game → PS5 light bar |
| `pad_hides_cursor` | on, off | Game → Hide cursor on controller |
| `darner_mouse` | off, on | Game → Mouse and keyboard |
| `precompile` | on, off | Game → Precompile |
| `monitor` | primary, 1–9, `\\.\DISPLAYn` | Display → Monitor |
| `resolution` | default, monitor, WxH | Display → Output resolution from (a listed size is moved to the game's settings) |
| `borderless` | menu, on, off | Display → Borderless (moved to the game's settings) |
| `prompts` | auto, xbox, playstation, keys | Display → Button prompts |
| `vehicle_camera` | menu, auto, off, on | Display → Driving camera (moved to the game's settings) |
| `hdr` | off, on | Display → HDR10 output |
| `hdr_paper_white` | 80–500 | Display → Menu and HUD brightness |
| `hdr_tonemap` | renodrt, aces, dice, reinhard, game, off | Display → HDR tone mapping |
| `hdr_max_nits` | display, nits | Display → Peak brightness |
| `streamline` | off, on | NVIDIA → NVIDIA Streamline |
| `dlss_mfg_unlock` | off, on | NVIDIA → DLSS multi frame generation on RTX 40 |
| `dlss_preset`, `dlss_nr*` | see the file | NVIDIA |
| `antilag2` | menu, on, off | In-game tab / F10 (on or off here is moved there) |
| `fg_proxy` | on, off | AMD → FSR pacing |
| `fsr_fg_version` | default, 3.1, 4.0 | AMD → FSR version |
| `heap_first_lane`, `heap_nonuniform`, `no_live_quads`, `amd_leave_out`, `wave_lanes`, `defer_discards` | see the file | AMD |
| `xess_fg` | off, 2, 3, 4 | Intel → XeSS frame generation |
| `compile_async`, `cull_first`, `threads_auto` | on, off | Performance |
| `compile_threads` | default, max, 1–32 | Performance |
| `pipeline_hold` | all, drawn | Performance |
| `pipeline_wait` | full, milliseconds | Performance |
| `cpu_cores` | fast, free, title | Performance |
| `first_draw`, `memory_saver`, `kept_auto_cap` | on, off | Performance |
| `kept_textures` | default, MB | Performance → Kept texture levels |
| `card_budget` | default, MB | Performance → Video memory larp may use |
| `vram_limit` | menu, off, 50–90 | Performance → Video memory limit (moved to the game's settings) |
| `stream_budget` | default, MB | Performance → Streaming budget |
| `opt_*` | on, off | Performance → Fast paths |
| `rt_narrow_barriers`, `interp_f16_fix`, `dynamic_depth_bias`, `audio_priority`, `plane_composite`, `guards` | on, off | Diagnostics |
| `gpu_debug`, `fg_hudless`, `leave_out`, `mesh_counts`, `byte_views`, `shader_replace`, `audio_reverb`, `audio_gain` | see the file | Diagnostics |

The frame generator itself (`frame_generator`: DLSS, Skodar or FSR) lives in the game's `settings.ini`, like the upscaler; the launcher's maker tabs and F10 both set it.

---

## Troubleshooting

- **Black or missing materials.**
  - Set *When a shader is late* to **Wait for it** (Performance tab).
  - Shortly after an update, give the shaders a few minutes to finish building.
- **Smears or torn HUD with frame generation at 3× or 4×.** Try **Skodar** (NVIDIA tab), which uses the HUD-less picture and the game's camera. The input copies are now taken in turn on every generator.
- **DLSS frame generation shows no extra frames with Streamline on.** Reflex is turned on with Streamline automatically. If it still fails, send `logs\play.log`; the previous two runs are kept as `play-1.log` and `play-2.log`.
- **HDR looks washed out or clips.** Check Windows' HDR is on and the game's own HDR mode is chosen. Set *Peak brightness* to your monitor's real peak, and try another tone mapper. Don't add RenoDX through ReShade on top: it's already built in.
- **Audio crackles.** Keep *Audio decoder priority* on Pro Audio (Diagnostics). *Audio reverb: off* saves some CPU.
- **Video memory "never goes down".** This is the kept-texture cache, sized to the card's budget. Cap it with *Kept texture levels*.
- **Blocky shadows.** Compare the upscaler on *DLSS-RR* and plain *DLSS*: Ray Reconstruction replaces the game's shadow denoiser. Keep ray-traced sun shadows at Medium or above and soft shadows at Low.
- **Corruption in reflections with everything on Ultra.** Those levels are above anything the console runs. Set *All ray tracing* to *Default* and raise one row at a time (reflections, mirrors, BVH, global illumination).
- **A picture problem that appeared with this release.** The Diagnostics tab has an off switch for each of the new rendering changes. Turn one off at a time and compare.
- **Stuck at 30 fps.** Check *Sync interval* (In-game tab or F10): 2 halves the frame rate.
- **Device Removed on NVIDIA.** Run *Set shader heap* on the Setup tab.
- **AMD crashes.** See the AMD tab, and change one option at a time.
- **Reporting a problem.** Use *Zip logs for a report* and attach the zip to an issue.

---

## Building from source

### What you need
- Windows 10 or 11, x64.
- [Rust](https://rustup.rs): `rustup` installs the version pinned in `rust-toolchain.toml` (with the `x86_64-pc-windows-msvc` target) on the first build.
- Visual Studio 2022 Build Tools with *Desktop development with C++* (the MSVC linker and the Windows SDK).
- The DirectX Shader Compiler `dxc.exe` for `shaders/replace` (including the HDR composites, `*.pixel.hdr.hlsl`): the newest one in the Windows SDK is found by itself (or set `DXC=path\to\dxc.exe`).
- Git, for the version name of a package.

### Build locally
```
build-larp.cmd             builds, then deploys a clean package (scripts, fresh options.ini and
                           bindings.ini, larp.exe, shader-replace) to the install folder set at its top
build-larp.cmd "D:\folder" builds and deploys there;  build-larp.cmd -NoDeploy builds only
```
or by hand: `cargo build --release --locked -p larp` makes `target\release\larp.exe` and `target\shader-replace\`. Use `bin\shader-replace` from the same build as `larp.exe`.

To make a release zip: `powershell -File tools\package.ps1 -Runtime larp-runtime.zip`. It writes `dist\larp-frontier-<version>.zip`, `dist\larp-frontier-<version>-source.zip` and `dist\SHA256SUMS.txt`.

### Runtime DLLs
Every release package ships every DLL it uses, unmodified from its maker, listed in the package's `THIRD-PARTY.txt`:

| Folder | What | From |
|---|---|---|
| `bin\D3D12` | DirectX 12 Agility SDK 1.620.2 | Microsoft |
| `bin\` (`msvcp140`, `vcruntime140`, `vcruntime140_1`) | Visual C++ runtime 14.50 | Microsoft |
| `bin\dlss` | DLSS 310.9.16: Super Resolution, Ray Reconstruction, Frame Generation | NVIDIA |
| `bin\dlssnr\standard` | DLSS 5 neural rendering model (RTX Remix's) | NVIDIA |
| `bin\streamline` | Streamline SDK 2.14.16 (interposer, DLSS-G, Reflex, PCL) | NVIDIA |
| `bin\fsr` | FidelityFX SDK: upscaler 4.1.2, frame generation 4.0.2, loader | AMD |
| `bin\xess` | XeSS SDK 3.0.2: frame generation, XeLL | Intel |
| `bin\SDL3.dll` | SDL 3.4.20 | libsdl.org |

They are not kept in the repository.
- All but XeSS come from `larp-runtime.zip`. Each file's SHA-256 is pinned in `package/runtime.sha256`, and `tools\make-runtime-zip.ps1 -From <an install>` makes the zip.
- XeSS is downloaded from Intel's GitHub release, its SHA-256 pinned.
- The FP16 DLSS 5 build for older cards is not shipped, because it is a modified build, not NVIDIA's. Add it with *Add DLSS 5 model...*.

### Releasing from your PC (no GitHub Actions)
In the git clone (`push-to-github.cmd` makes one), run **`release.cmd`**: it asks for a version (default `vYYYY.MM.DD`) and a commit message, then

1. commits what changed in the clone (`git add -A`);
2. builds `larp.exe` and the shader replacements (`cargo build --release --locked -p larp`);
3. makes the package with `tools\package.ps1`: the runtime DLLs from `larp-runtime.zip` beside the clone (or `-Runtime <path>`), Intel XeSS from Intel's release;
4. pushes `main` and the tag as cuddlyblanket;
5. makes the GitHub release with the zips and `SHA256SUMS.txt` (GitHub CLI `gh`; without it, it opens the new-release page and the `dist` folder to upload by hand).

`release.cmd -Version v2026.12.07 -Message "What changed"` asks nothing; `-NoPush` stops after the package, to try it first. A release made this way says "Built locally", and the tag's GitHub Actions run (if Actions is on) leaves it alone.

### GitHub Actions
`.github/workflows/build.yml` builds on every push to `main`, on pull requests and by hand (*Actions → build → Run workflow*):

1. installs the pinned Rust toolchain and finds `dxc` in the runner's Windows SDK;
2. `cargo build --release --locked -p larp`, then the tests (informational);
3. downloads `larp-runtime.zip` from this repository's release named **`runtime`** and checks every DLL against `package/runtime.sha256`;
4. downloads Intel XeSS from Intel's release (SHA-256 pinned), runs `tools/package.ps1` and keeps the zips as the run's artifact.

A pushed tag `v*` (for example `v2026.12.06-amd-4.5-plus1`) also makes a GitHub release with the package, the source zip and `SHA256SUMS.txt`, its text from `package/RELEASE-NOTES.md`.

One-time set-up: make a release named `runtime` (tag `runtime`) and attach `larp-runtime.zip`. Without it the build still runs and makes `...-no-runtime.zip`. To move to newer DLLs, update `package/runtime.sha256` and replace the zip on that release.

---

## Credits and licence

larp frontier is built from the work of many people. Thank you to all of them. Each port names its source in its commit message or in a comment at the code, and [`CREDITS.md`](CREDITS.md) lists every one with its commits.

### The line this build stands on

| Project | What it gives this build |
|---|---|
| **larp** | The original Xbox Series runner: loader, HLE modules, D3D12 translation, shader translator. |
| [**gamingwithhomie/larp**](https://github.com/gamingwithhomie/larp) | The community repository and its merged pull requests, each cherry-picked with its author. |
| [**iceboerg00/larp-amd**](https://github.com/iceboerg00/larp-amd) 4.5 / 4.5.1 | The base: the AMD and Intel fixes, FSR 3.1/4 frame generation, Anti-Lag 2 and the shader-cache keys. Its contributors: gamingwithhomie; MrEikka / jaxe (Intel XeSS frame generation, the F9 panel). |

### Ported into larp frontier

| Source | What came from it |
|---|---|
| **sov87/hdr-larp** (GPL-3.0-or-later) | The HDR tone mapper and grading before the HUD, its PQ highlight-shoulder bypass, its settings and presets. Here it is driven by larp's own constants instead of a ReShade add-on. |
| **RenoDX** by **clshortfuse** (MIT) | RenoDRT and the grading model that hdr-larp is built on. |
| **DelusionFix** 1.4–1.6.0 by **DelusionalWizard** (GPL-3.0-or-later) | **1.6.0:** joined XMA frames, the Pro Audio decoder priority and refill hold, per-stream DSP ordering (with **fuzeofficial**), pipeline drop grace, the held-stick rule, luma sharpening and vibrance, picture and HUD in one draw, kept mip levels capped on small cards, and the list of the twelve PS_Composite programs. **1.4–1.5.2, via CNF's larp:** the static sampler order, denormal flush, snapshot pool cap, upload trim and coalescing, dynamic depth bias, barrier dedup, stale frame-generation inputs dropped, the swap chain remade for a destroyed window, and the wave32 tile-list allocation patch. |
| **larp-dilih** (**RicerBoy**/DropItLikeItsHot) 1.1–1.2.3 (GPL-3.0-or-later) | **1.2.3:** the **Skodar** frame generator, input copies in turn and the true HUD-less picture, plus fixes from others. **1.1–1.2.2:** background shader building, precompile, CPU thread pools, the NVIDIA classification and stall-guard fixes, Ray Reconstruction and DLAA work, the shadow floors, the HDR10 fixes and BCPack AVX2. |
| **Skodar** | The Skodar frame generator (`skodar.rs`), after Darner's Streamline driver, via larp-dilih 1.2.3. |
| **CNF's larp** 2026-12-06e and 2026-12-07 (GPL-3.0-or-later) | The narrowed ray-tracing barriers, the pipeline cache writer cap, the RTX 40 multi frame generation unlock and the Intel instruction patching. It also carried the smoothness patch, DelusionFix, larp 1.2.0, VI-Patch and larpcity ports listed in this table. |
| **dashdogy/MFG-Unlocker** (MIT) | The RTX 40 multi frame generation unlock that CNF's `mfg_unlock.rs` is after. |
| Public larp smoothness patch (GPL-3.0-or-later; carried in **GIMZZY**'s Gimzzy-Larp 3.0.0) | The hang and crash guards, the copy group, buffers made ahead, lists sent as ready and recording threads on fast cores (via CNF's larp). |
| **GIMZZY** / **Gimzzy** | **larp 2.0.0:** mouse and keyboard, the vehicle camera, the ultrawide sizes, and the `v_interp_p2_f16` fix. **3.0.0, via larp-dilih 1.2.3:** memory saver, write-combined keep, first draw. Opus decoder reuse. |
| **larp 1.2.0** (from lobomfz/VIctory-xmem#273), via CNF's larp | The PS5 controller: adaptive triggers, haptics, R2 notch, rumble, light bar; and the split-join fix. |
| **ZiZc3's VI-Patch** (ZiZc3, TaPiOn-, idarius), via Darner and CNF's larp | The weather fix (Classic), and the vignette and lens flare toggles. |
| **Darner** ([tyr0nsur/Darner](https://github.com/tyr0nsur/Darner), GPL-3.0) | The `bindings.ini` format, the HDR display pick and PQ encoding, and the Streamline driver Skodar builds on. |
| **larpcity/larp** | #1691's wave32 lighting and reflection rules, #1769's faster shader structuring, and the XMA overlap carry and Opus scratch fixes (via larp-dilih 1.2.3). |
| **ZerefDragnee1l** | The DLSS NaN guard, the premultiplied HUD over PQ and PQ-aware frame generation, and the NVIDIA driver check of the shadow replacement. |
| **Mathi5** | The HDR10 scene plane as the present's base (gamingwithhomie/larp #1146). |
| **Bruno Magalhães** (brunofgmag) | The tiled cascade shadow programs translated whole on 32-lane hosts (gamingwithhomie/larp PR #432). |
| **affluentlizard** | The ray-traced local shadow fix above Low. |
| **readmet3xt-lab/foxhound** | The BCPack AVX2 unpacking that larp-dilih's is after. |
| **ShyVortex/dlss-unlocked**, **NVIDIA RTX Remix** | Reference for the DLSS 5 neural rendering parameters (no code). |

Written for larp frontier itself:
- the launcher and its maker tabs;
- the In-game tab and visual presets;
- F10's Ray tracing and Launcher pages, the presets, the settings profiler and the live video memory limit;
- frame rates above 60 and sync interval 1 with variable refresh;
- DLSS 5 through NGX and the DLSS presets;
- the stick gestures and the Streamline fixes;
- the native hosting of the HDR tone mapper (its constants, settings and twelve-variant mapping);
- the build and release tooling.

### Licence
Licensed under the **GNU GPL v3 or later** (see `LICENSE`). RenoDX's code is under the MIT licence, and so is MFG-Unlocker's, both of which allow it here. The package ships the following unmodified, as their makers' licences allow (`THIRD-PARTY.txt`), and each belongs to its owner under its own licence:
- NVIDIA DLSS, DLSS 5 and Streamline;
- AMD FidelityFX;
- Intel XeSS;
- Microsoft's Agility SDK and runtime;
- SDL.

You need your own copy of the game.
