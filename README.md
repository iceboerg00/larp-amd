# larp-frontier

**larp-frontier** is a build of [larp](https://github.com/iceboerg00/larp-amd), the layer that runs the Xbox Series files of **GTA VI** on a Windows PC. It starts from **larp-amd 4.5** (iceboerg00) and keeps every AMD and Intel fix that build has. On top of it, it adds:

- a **launcher** that replaces the old configure step and explains every option;
- **mouse and keyboard** controls (Gimzzy's), with a key editor shown beside the controller layout;
- an **ultrawide fix** for 21:9, 32:9 and 16:10 screens;
- **NVIDIA** additions: Streamline frame generation, DLAA, and a separate quality setting for Ray Reconstruction;
- a **frame cap** that keeps G-Sync and FreeSync working;
- **shader-building and CPU work** that cuts stutter.

> You need your own copy of the game's Xbox Series files. This project does not contain or download the game.

---

## Contents
- [Install](#install)
- [What this build changes](#what-this-build-changes)
- [The launcher, tab by tab](#the-launcher-tab-by-tab)
- [Mouse and keyboard](#mouse-and-keyboard)
- [In the game](#in-the-game)
- [options.ini reference](#optionsini-reference)
- [Troubleshooting](#troubleshooting)
- [Building from source](#building-from-source)
- [Credits and licence](#credits-and-licence)

---

## Install

1. Download `larp-amd-fix-4.5-plus1.zip` from [Releases](../../releases) and unpack it into a new folder. Any folder works; it doesn't need to be inside the game's folder.
2. Open **`launcher.cmd`**.
3. On the **Setup** tab, choose the game's folder: the one that contains `game_scarlett_master.exe`.
4. **NVIDIA cards only:** on the same tab, press **Set shader heap**. It needs one administrator prompt and stops "Device Removed" crashes. *Download Streamline* is optional (see the NVIDIA Streamline option).
5. Press **Start (Series X)**, or **Start (Series S)** on a card with 8 GB of video memory.

The first start translates every shader. That takes a few minutes on NVIDIA and longer on AMD, and later starts are quick.

After that you can start from the launcher, or straight from `series-x.cmd` / `series-s.cmd`, which use whatever the launcher last saved.

**Requirements:** Windows 10 or 11 (x64) and an NVIDIA, AMD or Intel graphics card with a current driver. DLSS needs NVIDIA; FSR and XeSS run on any card.

**Updating from another larp package:** unpack into a new folder and copy your `data\` folder across (it holds your saves and the game's settings). `cache\` is rebuilt for each build anyway.

---

## What this build changes

The base is larp-amd 4.5. Everything below is added to it.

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
- **Streamline (optional, off by default):** DLSS frame generation can run through NVIDIA's Streamline instead of NGX. Reflex is turned on automatically while it runs, because it needs Reflex. The default NGX path already does 2× to 4× on RTX 50.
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

---

## The launcher, tab by tab

Every choice is saved to `options.ini` (and `bindings.ini` for keys) when you press **Save** or **Start**.

### Setup
| Item | What it does |
|---|---|
| Game folder | The folder with `game_scarlett_master.exe`. Saved in `game-dir.txt`. |
| NVIDIA Streamline | Downloads NVIDIA's Streamline SDK into `bin\streamline` (NVIDIA's licence doesn't allow shipping it). Needed for the *NVIDIA Streamline* option. |
| DLSS 5 model | *Add DLSS 5 model...* copies `nvngx_dlssnr.dll` (or the FP16 build's `.rar`, unpacked with Windows' own tar) into `bin\dlssnr\standard` or `bin\dlssnr\fp16`. |
| NVIDIA shader heap | Raises the driver's shader memory for `larp.exe` from 512 MiB to 2 GiB (1 GiB on 8 GB cards). Without it, NVIDIA cards can crash with *Device Removed* once the ray-tracing shaders load. Needs one administrator prompt, and stays set. |
| Graphics preference | On PCs with two GPUs, tells Windows to run `larp.exe` on the dedicated card. |
| Hardware-accelerated GPU scheduling | Shows whether it's on. DLSS frame generation needs it. The button opens Windows' graphics settings. |

### Game
| Option | Choices | What it does |
|---|---|---|
| Console | Series X / Series S | Which Xbox the game thinks it is on. Series X gives full detail (12 GB+ of video memory); Series S gives lower detail for 8 GB cards. Ultrawide needs the Series X. |
| Game frame rate | 30 / 40 / 60 | The rate the game itself runs at (the console cap is 30). Frame generation multiplies what is shown on top of this. |
| Frame cap | Auto / Off / a number | The most frames shown per second, generated ones included. Auto sits just under the monitor's refresh, so VRR stays on. |
| Mouse and keyboard | Off / On | Gimzzy's mouse and keyboard. Keys are set on the Controls tab. |
| Precompile before start | On / Off | Builds known shaders before the game starts, so they aren't built while you play. |
| Intel XeSS frame generation | Off / 2× / 3× / 4× | Intel's frame generation, on any card. It replaces the frame generation chosen in F10. The first start downloads Intel's files (77 MB). |
| NVIDIA Streamline | Off / On | Off (default): DLSS frame generation through NGX, 2×–4× on RTX 50. On: through NVIDIA's Streamline (download it on the Setup tab first); Reflex is turned on while it runs. NVIDIA cards only; ignored on others. |
| AMD Anti-Lag 2 | Menu / On / Off | Lowers input lag on AMD cards. It pauses while frame generation runs. AMD cards only; ignored on others. |
| FSR frame generation pacing | AMD swap chain / larp | How FSR frame generation is paced. AMD's swap chain is smooth with no ghosting; larp gives a few more frames with some ghosting. |
| FSR frame generation version | Auto / 3.1 / 4.0 | Auto uses the newest version. If an RX 9000 card goes black with frame generation on, try 3.1. |

### Display
| Option | Choices | What it does |
|---|---|---|
| Output resolution | The game's setting / This monitor / 16:9, 21:9, 32:9, 16:10 sizes | The ultrawide fix: 21:9 and 32:9 fill the screen, and the menus and HUD stay 16:9 in the centre. Non-16:9 sizes need the Series X. |
| Borderless fullscreen | The game's setting / On / Off | A window covering the whole screen: switching away is instant and VRR still works. |
| Button prompts | Auto / Xbox / PlayStation / Keyboard | Which buttons the game's hints show. Auto shows PlayStation buttons when a DualSense or DualShock 4 is connected. |
| Driving camera | The game's setting / Auto / Never re-centre / The game's own | Auto leaves the camera where the mouse put it for 1.5 s, then re-centres it. |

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
| Video memory limit | Off | Holds larp to a share of the card's own memory: 90, 85, 80, 75, 70, 65, 60, 55 or 50%. Its caches and pools stay under it, leaving room for other programs or recording. The game's own streaming is set by its streaming budget. |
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

**F2** frees the mouse pointer (to use other windows) and takes it back.

---

## In the game

| Key | What it does |
|---|---|
| **F10** | larp's settings menu: upscaler (DLSS, DLAA, DLSS Ray Reconstruction with its own quality and preset, FSR), sharpening, frame generation (DLSS or FSR, 2×–4×), Reflex, Anti-Lag 2, ray-tracing quality and more. Changes are kept in `data\`. |
| **F9** | Performance panel: frame rate and time, presented frames, CPU and GPU, video memory. |
| **F7** | First-person camera. |
| **F2** | Frees the mouse pointer (with mouse and keyboard on). |
| **Alt+Enter** | Borderless fullscreen on or off. |

---

## options.ini reference

`options.ini` is read every time the game starts; the launcher writes it, and each line in the file is commented. The table below maps each option to the launcher.

| Key | Values | Launcher |
|---|---|---|
| `frame_rate` | 30, 40, 60 | Game → Game frame rate |
| `frame_cap` | auto, off, number | Game → Frame cap |
| `darner_mouse` | off, on | Game → Mouse and keyboard |
| `precompile` | on, off | Game → Precompile |
| `xess_fg` | off, 2, 3, 4 | Game → Intel XeSS |
| `streamline` | on, off | Game → NVIDIA Streamline |
| `antilag2` | menu, on, off | Game → AMD Anti-Lag 2 |
| `fg_proxy` | on, off | Game → FSR pacing |
| `fsr_fg_version` | default, 3.1, 4.0 | Game → FSR version |
| `resolution` | default, monitor, WxH | Display → Output resolution |
| `borderless` | menu, on, off | Display → Borderless |
| `prompts` | auto, xbox, playstation, keys | Display → Button prompts |
| `vehicle_camera` | menu, auto, off, on | Display → Driving camera |
| `compile_async`, `cull_first`, `threads_auto` | on, off | Performance |
| `compile_threads` | default, max, 1–32 | Performance |
| `pipeline_hold` | all, drawn | Performance |
| `pipeline_wait` | full, milliseconds | Performance |
| `cpu_cores` | fast, free, title | Performance |
| `kept_textures` | default, MB | Performance → Kept texture levels |
| `card_budget` | default, MB | Performance → Video memory larp may use |
| `vram_limit` | off, 50–90 | Performance → Video memory limit |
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
- **Device Removed on NVIDIA.** Run *Set shader heap* on the Setup tab.
- **AMD crashes.** See the Card fixes tab, and change one option at a time.
- **Reporting a problem.** Use *Zip logs for a report* and attach the zip to an issue.

---

## Building from source

You need Windows, the [Rust toolchain](https://rustup.rs) (the version is pinned by `rust-toolchain.toml`) and the Visual Studio C++ build tools.

```
build-larp.cmd             builds, then deploys a clean package (scripts, fresh options.ini and
                          bindings.ini, larp.exe, shader-replace) to the install folder set at its top
build-larp.cmd "D:\folder" builds and deploys there;  build-larp.cmd -NoDeploy builds only
```

The launcher and scripts are in `package/`; `package/PACKAGING.txt` lists what goes into a release zip. Use `bin\shader-replace` from the same build as `larp.exe` (`target\shader-replace`).

---

## Credits and licence

- **larp**, and **[iceboerg00/larp-amd](https://github.com/iceboerg00/larp-amd)** with its AMD and Intel fixes and its contributors (gamingwithhomie, MrEikka/jaxe for XeSS and the performance panel).
- **Gimzzy** (larp 2.0.0): mouse and keyboard, the vehicle camera, the ultrawide display mode.
- **Darner**: the `bindings.ini` format.
- **larp-dilih**: background shader building, the Ray Reconstruction work, the 32-lane classification shader fix.

Licensed under the **GNU GPL v3 or later** (see `LICENSE`). NVIDIA DLSS, Streamline, AMD FidelityFX and Intel XeSS belong to their owners and are under their own licences; Streamline and XeSS are downloaded from their makers rather than shipped here.
