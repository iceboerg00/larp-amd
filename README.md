# larp-frontier

**larp frontier** is a build of [larp](https://github.com/gamingwithhomie/larp), the layer that runs the Xbox Series files of **GTA VI** on a Windows PC, for **NVIDIA, AMD and Intel** cards alike. It starts from iceboerg00's fork (4.5.1) and keeps every AMD and Intel fix it has. On top of it, it adds:

- a **launcher** that replaces the old configure step and explains every option;
- **mouse and keyboard** controls (Gimzzy's), with a key editor shown beside the controller layout;
- an **ultrawide fix** for 21:9, 32:9 and 16:10 screens;
- **NVIDIA** additions: Streamline frame generation, DLAA, and a separate quality setting for Ray Reconstruction;
- a **frame cap** that keeps G-Sync and FreeSync working, frame rates **above 60**, and sync interval 1 by default with variable refresh;
- **one set of settings in two places**: every F10 setting is on the launcher's *In-game* tab, and every launcher option is on F10's *Launcher* page (marked when it needs a restart);
- a **Ray tracing** page that keeps the ray-tracing settings together, with one row to set them all;
- quality presets, **visual presets** you save by name, and an in-game **settings profiler**;
- a **video memory limit** (50–90% of the card) that applies while you play;
- **DLSS 5** neural rendering (experimental), DLSS model presets and **HDR10** with larp-dilih's fixes;
- fixes for **NVIDIA**: black materials, blocky shadows, DLSS frame generation over Streamline;
- **shader-building and CPU work** that cuts stutter;
- a **GitHub Actions** build that makes the release package.

> You need your own copy of the game's Xbox Series files. This project does not contain or download the game.

---

## Contents
- [Install](#install)
- [What this build changes](#what-this-build-changes)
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
4. **NVIDIA cards only:** on the same tab, press **Set shader heap**. It needs one administrator prompt and stops "Device Removed" crashes. *Download Streamline* is optional (see the NVIDIA Streamline option).
5. Press **Start (Series X)**, or **Start (Series S)** on a card with 8 GB of video memory.

The first start translates every shader. That takes a few minutes on NVIDIA and longer on AMD, and later starts are quick.

After that you can start from the launcher, or straight from `series-x.cmd` / `series-s.cmd`, which use whatever the launcher last saved.

**Requirements:** Windows 10 or 11 (x64) and an NVIDIA, AMD or Intel graphics card with a current driver. DLSS needs NVIDIA; FSR and XeSS run on any card.

**Updating from another larp package:** unpack into a new folder and copy your `data\` folder across (it holds your saves and the game's settings). Copy `cache\dstorage\` too if you have it: it holds textures already unpacked (see [Loading](#loading-and-the-texture-store)). The rest of `cache\` is rebuilt for each build anyway.

---

## What this build changes

The base is iceboerg00's fork, 4.5.1. Everything below is added to it.

### One set of settings, in the launcher and in F10
- **The launcher's *In-game (F10)* tab** shows every setting of the F10 menu, read from the game's own settings file (`data\7952987A\settings.ini`): the upscaler and its modes, Ray Reconstruction, sharpening, frame generation and its multiplier (DLSS or FSR, 2×–4×), Reflex, Anti-Lag 2, the frame rate, and every quality option. Every upscaler and frame generator gets the same choices. Point at a row to see what it does and whether a change in F10 needs a restart.
- **F10's *Launcher* page** shows the launcher's options (`options.ini`). A change there is saved to `options.ini` and marked *restart the game to apply it*.
- Options the game's settings file owns (frame rate, borderless, the driving camera, Anti-Lag 2, the video memory limit, a listed output size) are no longer fixed from the launcher with environment variables, so F10 can always change them. Values an older `options.ini` held are moved into the game's settings once.
- New settings of a newer build are added to an existing `settings.ini` with their comments, so they show up in the launcher too.

### Presets and profiling
- **All quality options** (F10 and the In-game tab) sets every quality option to Low, Medium, High or Ultra at once; *Default* puts them all back to the game's own (the console's) values.
- **Visual presets:** *Save as preset...* on the In-game tab saves every row under a name (`bin\presets\visual\<name>.ini`), and choosing a name puts those values back.
- **Settings profiler** (F10 → Untested → *Profile quality options*): each quality option at each level, Low to Ultra and back, measured for a few seconds each and written to `logs\settings-profile.csv` (frames a second, frame time, GPU load, the change against Low, and the noise between the two passes). Stand still, after the shaders are built. About 25 minutes.

### Ray tracing
- A **Ray tracing** page in F10 (and section on the In-game tab) keeps together the ray-tracing structure quality (BVH), ray-traced sun, local, distant-light and moving shadows, and the global illumination, reflections, mirrors and shadows they may drive.
- **All ray tracing** sets every row to one level (switches on above Low); *Default* puts them back to the console's values, a clean start for comparisons.
- The game reads these settings, but their higher levels were never run on the console (it ships reflections at Low and ray-traced shadows at Low): **Ultra can show corruption**. Raise one at a time.

### Frame rate and sync
- **Frame rate above 60:** 72, 90, 100, 120, 144, 165, 180, 240 and 300. The game takes its frame interval from a table with only a 60 Hz and a 120 Hz mode; larp's frame clock now follows the chosen rate past it. The frame cap still keeps what is shown under the monitor's refresh.
- **Sync interval 1 with variable refresh:** where the screen has G-SYNC or FreeSync, a sync interval left at default runs at 1 instead of the console's 2 (which halved the frame rate). A value you choose is kept.

### Shadows
- **Blocky shadow tiles on NVIDIA:** the game's tiled cascade-shadow programs are translated whole on 32-lane hosts (gamingwithhomie/larp PR #432 by Bruno Magalhães, via larp-dilih 1.2.2). All shaders are translated again once.
- Ray-traced sun shadows run at Medium at least (Low gives blocky tiles), and soft shadows left at default run at Low (larp-dilih 1.2.2).
- The shadow passes are waited for, never skipped, while their shaders build.

### Launcher
- **One window for everything.** It replaces `configure.cmd`, and every option in `options.ini` appears as a choice with an explanation.
- **Setup steps:**
  - choose the game folder;
  - download NVIDIA Streamline (its signature is checked);
  - raise NVIDIA's shader heap;
  - set Windows' high-performance GPU preference (PCs with two GPUs);
  - check hardware-accelerated GPU scheduling.
- **Card fixes are grouped by maker.** Hardware fixes made for another maker's cards are greyed out, so nobody turns on an AMD crash fix on an NVIDIA card by mistake. Features (FSR, XeSS, frame generation) are never greyed out: they work on any card.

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
- **Streamline (optional, off by default):** DLSS frame generation can run through NVIDIA's Streamline instead of NGX. Reflex is turned on automatically while it runs, because it needs Reflex. AMD's FSR swap chain is no longer wrapped over Streamline's (that left DLSS frame generation showing nothing), and Streamline is off while Intel XeSS frame generation runs. The default NGX path already does 2× to 4× on RTX 50.
- **Ray Reconstruction:** it has its own quality and preset settings in F10.
- **DLAA** is available in F10.
- **Frame counter:** the F9 counter includes frames generated through Streamline.
- **Refused compute shaders:** some 64-lane compute shaders (the game's material classification) were refused on NVIDIA and never ran, which could leave materials black. They are now translated for 32-lane waves (from larp-dilih).

### DLSS 5 and HDR (Picture tab)
- **DLSS 5 3D-Guided Neural Rendering** (experimental). NVIDIA's DLSS-NR model runs on the upscaled picture after DLSS and re-lights and re-shades it, the way RTX Remix 1.6 uses it. You supply the model (`nvngx_dlssnr.dll` from RTX Remix 1.6, or the FP16 build for older RTX cards) with *Add DLSS 5 model* on the Setup tab. Its strength, look and network size are set on the Picture tab. It needs DLSS or DLAA as the upscaler.
- **DLSS model preset:** J, K, L or M.
- **HDR10 output:** a launcher option (it was only an environment switch before), with larp-dilih 1.2.2's HDR fixes: HDR now comes on with the ultrawide sizes, the HUD's edges are no longer too bright, frame generation treats the HDR picture as HDR, larp's panels sit at paper white, and an HDR monitor is found even when it is not the first. With it on, and Windows' HDR on, the game offers its own HDR mode and HDR menu. Menu/HUD brightness and the peak brightness are set in the launcher.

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

## The launcher, tab by tab

Every choice is saved to `options.ini` (and `bindings.ini` for keys) when you press **Save** or **Start**.

### Setup
| Item | What it does |
|---|---|
| Game folder | The folder with `game_scarlett_master.exe`. Saved in `game-dir.txt`. |
| NVIDIA Streamline | Shipped in `bin\streamline`. The button downloads it from NVIDIA's GitHub (signature checked) only where it is missing. Needed for the *NVIDIA Streamline* option. |
| DLSS 5 model | The standard model ships in `bin\dlssnr\standard`. *Add DLSS 5 model...* copies `nvngx_dlssnr.dll` (or the FP16 build's `.rar`, unpacked with Windows' own tar) into `bin\dlssnr\standard` or `bin\dlssnr\fp16`. |
| NVIDIA shader heap | Raises the driver's shader memory for `larp.exe` from 512 MiB to 2 GiB (1 GiB on 8 GB cards). Without it, NVIDIA cards can crash with *Device Removed* once the ray-tracing shaders load. Needs one administrator prompt, and stays set. |
| Graphics preference | On PCs with two GPUs, tells Windows to run `larp.exe` on the dedicated card. |
| Hardware-accelerated GPU scheduling | Shows whether it's on. DLSS frame generation needs it. The button opens Windows' graphics settings. |

### Game
| Option | Choices | What it does |
|---|---|---|
| Console | Series X / Series S | Which Xbox the game thinks it is on. Series X gives full detail (12 GB+ of video memory); Series S gives lower detail for 8 GB cards. Ultrawide needs the Series X. |
| Frame cap | Auto / Off / a number | The most frames shown per second, generated ones included. Auto sits just under the monitor's refresh, so VRR stays on. |
| Frame pacing | Smooth / The cap alone | Smooth (default): the game's frames are held to the time they have lately taken, a little under its best, so they come at one even rate and frame generation's pictures with them. The cap alone: as fast as the frame cap lets them, which judders when the frame rate swings (camera turns, busy streets). |
| Mouse and keyboard | Off / On | Gimzzy's mouse and keyboard. Keys are set on the Controls tab. |
| Precompile before start | On / Off | Builds known shaders before the game starts, so they aren't built while you play. |
| Intel XeSS frame generation | Off / 2× / 3× / 4× | Intel's frame generation, on any card. It replaces the frame generation chosen in F10. Intel's files ship in `bin\xess`. |
| NVIDIA Streamline | Off / On | Off (default): DLSS frame generation through NGX, 2×–4× on RTX 50. On: through NVIDIA's Streamline (shipped in `bin\streamline`); Reflex is turned on while it runs. NVIDIA cards only; ignored on others. |
| FSR frame generation pacing | AMD swap chain / larp | How FSR frame generation is paced. AMD's swap chain is smooth with no ghosting; larp gives a few more frames with some ghosting. |
| FSR frame generation version | Auto / 3.1 / 4.0 | Auto uses the newest version. If an RX 9000 card goes black with frame generation on, try 3.1. |

The game's frame rate, Anti-Lag 2 and everything else of F10 are on the In-game tab.

### In-game (F10)
The settings of the F10 menu, read from and written to the game's `data\7952987A\settings.ini` (only the rows you change, so a value F10 wrote meanwhile is kept). The game writes the file at its first start; until then the tab says so. Its sections:

- **Picture:** frame rate (30–300), upscaler (DLSS, DLAA/DLSS-RR, FSR, off) with its mode, Ray Reconstruction's mode and preset, sharpening, frame generation (2×, 3×, 4×) and its generator (DLSS or FSR), Reflex, Anti-Lag 2, sync interval, borderless, first person, gamma, motion blur, texture detail and the rest the game's code was read for.
- **Ray tracing:** *All ray tracing*, then each ray-tracing setting (see [Ray tracing](#ray-tracing)).
- **Quality** (F10's *Untested* page): *All quality options*, then every quality setting the game reads.

*Visual preset* and *Save as preset...* at the top save and load the whole tab by name.

### Display
| Option | Choices | What it does |
|---|---|---|
| Monitor | Primary / each of Windows' monitors | The monitor the game opens on: the window starts in its middle, borderless covers it, and the frame cap's Auto takes its refresh. |
| Output resolution from | The game's setting / This monitor | *The game's setting* uses the size below (the same as F10's). *This monitor* uses the monitor's own size at every start. |
| Output resolution | The game's own / 16:9, 21:9, 32:9, 16:10 sizes | The ultrawide fix: 21:9 and 32:9 fill the screen, and the menus and HUD stay 16:9 in the centre. Non-16:9 sizes need the Series X. Shared with F10. |
| Borderless fullscreen | The game's setting / On / Off | A window covering the whole screen: switching away is instant and VRR still works. Shared with F10. |
| Button prompts | Auto / Xbox / PlayStation / Keyboard | Which buttons the game's hints show. *Keyboard* shows the keys you bound on the Controls tab (Interact shows **F** when F is bound to it). Auto: your keys while mouse and keyboard is on, PlayStation buttons when a DualSense or DualShock 4 is connected, otherwise Xbox. |
| Driving camera | The game's own / Auto / Never re-centre | Auto leaves the camera where the mouse put it for 1.5 s, then re-centres it. Shared with F10. |

### Picture
| Option | Choices | What it does |
|---|---|---|
| DLSS model preset | Default (M) / K / J / L / M | Which DLSS Super Resolution model runs. K is NVIDIA's quality default, L costs more and looks sharper, M is faster. |
| Neural rendering (DLSS 5) | Off / On | DLSS 5 3D-Guided Neural Rendering after DLSS. Needs the model added on the Setup tab and DLSS or DLAA in F10. It is expensive on the GPU and untested in larp. |
| Model build | Standard / FP16 | Standard for RTX 50; the FP16 build for older RTX cards. |
| Intensity / Structure / Tone / Characters | 0–1 | How much of the model's picture shows, how much surface detail it adds, how much it changes lighting, and how much it changes faces (RTX Remix's defaults: 1.0, 0.7, 0.3, 0.5). |
| Auto mask / Look / Network | On / A, B, C / B, A | The model finds characters itself; NVIDIA's three looks; the lighter (B) or full (A) network. |
| HDR10 output | Off / On | HDR when Windows' HDR is on. Only then does the game show its HDR mode and HDR menu. |
| Menu and HUD brightness | 100–300 nits | Paper white for the menus, HUD and larp's panels over HDR. |
| Peak brightness | Monitor's own / 400–4000 nits | The peak the game tone-maps to. |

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
| Kept texture levels | As much as the card allows | larp keeps texture detail the game let go, in case it's needed again, so **video memory fills to just under the card's budget and stays there**. That is a cache, not a leak. Cap it (2–16 GB) to leave room for other programs or recording. |
| Video memory limit | Off | Holds larp to a share of the card's own memory: 90, 85, 80, 75, 70, 65, 60, 55 or 50%. Its caches and pools stay under it, leaving room for other programs or recording. The game's own streaming is set by its streaming budget. Shared with F10, where a change applies at once. |
| Video memory larp may use | What Windows allows | A lower budget for larp to keep to (for a card shared with other programs, or to test a smaller card). |
| Game's streaming budget | The game's own | The game's own budget for streamed textures (6236 MB on the Series X). Lower it only if the card's memory fills up. |
| Fast paths | On | Six internal speed-ups. Turn one off only to test a problem. |

### Card fixes
These are fixes made for one maker's cards. The launcher detects your card and greys out the rest; tick **Change the fixes for other cards too** to change them anyway. *Default* already turns on what your card needs.

**AMD Radeon**

| Option | What it fixes | Cost |
|---|---|---|
| RX 6000 world crash (`heap_first_lane`) | RX 6000 (RDNA 2) crashing with *device removed* soon after entering the world. | Water and some lights can turn green; on RX 7000/9000 you get only that side effect. All shaders are rebuilt. |
| RX 6000 cutscene crash (`heap_nonuniform`) | RX 6000 crashing at the first cutscene or on damage effects. Add the indirect-light shader if it still crashes. | All shaders are rebuilt. |
| World-entry crash (`no_live_quads`) | Crash 0x887A0006 on entering the world: the shaders named in crash reports are translated in a safer form. | *All* makes the driver build for hours at the first start. |
| RX 9000 mission crashes (`amd_leave_out`) | RX 9000 crashing in the gun shop, the boat mission and mission cutscenes: the effect shader that crashes the driver is left out. | One small effect goes missing. |
| Shader wave width (`wave_lanes`) | An RX 9000 whose picture stays black: try 32. | All shaders are rebuilt (20–30 min). |
| Deferred discards (`defer_discards`) | Another world-entry fix (test only). | Over an hour of building. |

**NVIDIA GeForce:** Streamline is on the Game tab; the shader heap and GPU preference are on the Setup tab. DLSS, DLAA, Ray Reconstruction (with its own quality and preset), frame generation and Reflex are set in the game (F10).

**Intel Arc:** XeSS frame generation is on the Game tab. On Intel CPUs with E-cores that stutter, set *CPU cores* to *Free*.

**Any card (for crash reports)**

| Option | What it does |
|---|---|
| GPU crash data | Records how far the card got, so a *device removed* crash names the shader in the log. It costs speed, so turn it on only to send a crash log. |
| Frame generation without HUD | Builds generated frames from the picture without the HUD, so the HUD doesn't smear. |
| Shaders left out | Shader hashes from a crash log to skip (`leave_out = hash,hash`), to test a crash. |
| Mesh counts / Byte views / Shader replacements | Test switches. Leave them on their defaults. |
| Audio reverb / Audio gain | The game's convolution reverb (off saves some CPU), and the overall volume. |

### Controls
This tab edits `bindings.ini` next to a drawing of the controller. Each button shows its **on-foot** action, its **in-vehicle** action and **your keys** in blue. Choose the same control scheme the game uses (*Settings → Controls → Control scheme*) and press **Load the scheme's keys**. You can also set look speed, aim speed, invert Y, 1:1 aim, the mouse in menus, the vehicle keys and the sprint style here.

The bottom buttons are **Open logs folder**, **Zip logs for a report** (your Windows user name is removed from the logs), **Save**, and **Start (Series X)** / **Start (Series S)**.

---

## The F10 menu

F10 opens larp's settings menu over the game. ↑/↓ (d-pad) move, ←/→ or Tab / the shoulder buttons change page, Enter (A) edits a row and ←/→ then choose, Escape (B) goes back. Each row says when a change takes effect: *at once*, *at the game's frame reset*, or *at the next start* (restart needed). Changes are saved straight away.

| Page | What is on it |
|---|---|
| **Picture** | Settings whose effect was read in the game's code: frame rate, upscaler and its modes, Ray Reconstruction, sharpening, frame generation and generator, Reflex, Anti-Lag 2, sync interval, borderless, resolution, texture detail, video memory limit, and more. |
| **Ray tracing** | *All ray tracing*, then the ray-tracing structure, ray-traced shadows, global illumination, reflections, mirrors and shadow quality. Untested: the game reads them, their effect on a PC is not known. |
| **Untested** (quality) | *All quality options*, *Profile quality options*, then every other quality setting the game reads (untested). |
| **Launcher** | The launcher's options (`options.ini`): frame cap, Streamline, XeSS, FSR pacing and version, DLSS preset, DLSS 5, HDR, shader building, memory, the AMD fixes, audio. Saved to `options.ini`; **restart the game** to apply. |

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

**The right stick is the mouse.** It turns the camera 1:1 through the game's own look input, on foot, aiming and in vehicles, so there is no stick emulation and the right-stick rows need no keys. You can still bind keys to them (Controls tab, *Right stick … (extra keys)*): with vehicle keys on, those keys pitch and roll an aircraft. How the camera re-centres behind a car is set by *Driving camera* (Display tab).

**Stick gestures.** Hot-wiring and hijacking ask you to turn the sticks in circles, which the 1:1 camera can't do. Hold **V** (*Mouse as sticks* on the Controls tab): circle the mouse for the right stick and roll W→D→S→A round for the left, so the two can turn differently. (`StickMouseBoth = on` in `bindings.ini` makes the mouse turn both the same way.)

**Prompts:** with mouse and keyboard on (and *Button prompts* on Auto), the game's button hints follow the input you used last: the keys of `bindings.ini` after a key, a mouse button or mouse movement (the first key bound to each button; for running, the sprint key), and the pad's pictures (Xbox, or PlayStation with a DualSense/DS4) after a pad. The switch shows in each menu or HUD part the game loads after it. A button bound only to the mouse wheel, or not bound, keeps its pad picture.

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
| `frame_pacing` | smooth, cap | Game → Frame pacing |
| `darner_mouse` | off, on | Game → Mouse and keyboard |
| `precompile` | on, off | Game → Precompile |
| `xess_fg` | off, 2, 3, 4 | Game → Intel XeSS |
| `streamline` | on, off | Game → NVIDIA Streamline |
| `antilag2` | menu, on, off | In-game tab / F10 (on or off here is moved there) |
| `fg_proxy` | on, off | Game → FSR pacing |
| `fsr_fg_version` | default, 3.1, 4.0 | Game → FSR version |
| `monitor` | primary, 1–9, `\\.\DISPLAYn` | Display → Monitor |
| `resolution` | default, monitor, WxH | Display → Output resolution from (a listed size is moved to the game's settings) |
| `borderless` | menu, on, off | Display → Borderless (moved to the game's settings) |
| `prompts` | auto, xbox, playstation, keys | Display → Button prompts |
| `vehicle_camera` | menu, auto, off, on | Display → Driving camera (moved to the game's settings) |
| `compile_async`, `cull_first`, `threads_auto` | on, off | Performance |
| `compile_threads` | default, max, 1–32 | Performance |
| `pipeline_hold` | all, drawn | Performance |
| `pipeline_wait` | full, milliseconds | Performance |
| `cpu_cores` | fast, free, title | Performance |
| `kept_textures` | default, MB | Performance → Kept texture levels |
| `card_budget` | default, MB | Performance → Video memory larp may use |
| `vram_limit` | menu, off, 50–90 | Performance → Video memory limit (moved to the game's settings) |
| `dlss_preset`, `dlss_nr*`, `hdr*` | see the file | Picture tab |
| `stream_budget` | default, MB | Performance → Streaming budget |
| `opt_*` | on, off | Performance → Fast paths |
| `heap_first_lane`, `heap_nonuniform`, `no_live_quads`, `amd_leave_out`, `wave_lanes`, `defer_discards` | see the file | Card fixes → AMD |
| `gpu_debug`, `fg_hudless`, `leave_out`, `mesh_counts`, `byte_views`, `shader_replace`, `audio_reverb`, `audio_gain` | see the file | Card fixes → Any card |

---

## Troubleshooting

- **Black or missing materials.**
  - Set *When a shader is late* to **Wait for it** (Performance tab).
  - Shortly after an update, give the shaders a few minutes to finish building.
  - On NVIDIA this build also fixes three shaders that were refused and could leave materials black.
- **DLSS frame generation shows no extra frames with Streamline on.** Streamline is now off by default (the NGX path does 2×–4×), and with it on, Reflex is turned on automatically. If it still fails, send `logs\play.log`; the previous two runs are kept as `play-1.log` and `play-2.log`.
- **Video memory "never goes down".** This is the kept-texture cache, sized to the card's budget. Cap it with *Kept texture levels*.
- **Blocky shadows.** Compare the upscaler on *DLSS-RR* and plain *DLSS*: Ray Reconstruction replaces the game's shadow denoiser. Keep ray-traced sun shadows at Medium or above and soft shadows at Low.
- **Corruption in reflections with everything on Ultra.** Those levels are above anything the console runs. Set *All ray tracing* to *Default* and raise one row at a time (reflections, mirrors, BVH, global illumination).
- **Stuck at 30 fps.** Check *Sync interval* (In-game tab or F10): 2 halves the frame rate.
- **Device Removed on NVIDIA.** Run *Set shader heap* on the Setup tab.
- **AMD crashes.** See the Card fixes tab, and change one option at a time.
- **Reporting a problem.** Use *Zip logs for a report* and attach the zip to an issue.

---

## Building from source

### What you need
- Windows 10 or 11, x64.
- [Rust](https://rustup.rs): `rustup` installs the version pinned in `rust-toolchain.toml` (with the `x86_64-pc-windows-msvc` target) on the first build.
- Visual Studio 2022 Build Tools with *Desktop development with C++* (the MSVC linker and the Windows SDK).
- The DirectX Shader Compiler `dxc.exe` for `shaders/replace`: the newest one in the Windows SDK is found by itself (or set `DXC=path\to\dxc.exe`).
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

They are not kept in the repository. All but XeSS come from `larp-runtime.zip` (each file's SHA-256 is pinned in `package/runtime.sha256`; `tools\make-runtime-zip.ps1 -From <an install>` makes it); XeSS is downloaded from Intel's GitHub release, its SHA-256 pinned. The FP16 DLSS 5 build for older cards is not shipped (it is a modified build, not NVIDIA's): add it with *Add DLSS 5 model...*.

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

larp-frontier stands on **larp**, the community repository **gamingwithhomie/larp**, and **[iceboerg00/larp-amd](https://github.com/iceboerg00/larp-amd)** 4.5 (its AMD and Intel fixes; gamingwithhomie, MrEikka/jaxe). Ported here: **Gimzzy**'s larp 2.0.0 (mouse and keyboard, the vehicle camera, ultrawide), **Darner** (the bindings format, HDR display handling), **larp-dilih** 1.1–1.2.2 (background shader building, precompile, the NVIDIA classification and stall-guard fixes, Ray Reconstruction work, the shadow floors and HDR fixes), **Bruno Magalhães** (the tiled shadow translation, PR #432), **Mathi5** and **ZerefDragnee1l** (HDR fixes). Every source, commit and the third-party software are listed in [`CREDITS.md`](CREDITS.md).

Licensed under the **GNU GPL v3 or later** (see `LICENSE`). NVIDIA DLSS, DLSS 5 and Streamline, AMD FidelityFX, Intel XeSS, Microsoft's Agility SDK and runtime, and SDL belong to their owners and are under their own licences; the package ships them unmodified as those licences allow (`THIRD-PARTY.txt`). You need your own copy of the game.
