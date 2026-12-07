# Credits

larp frontier is a fork of a fork, for every maker's cards. Everything here is GPL-3.0-or-later (see `LICENSE`) unless named
otherwise below; each port keeps its source in the commit message or in a comment at the code.

## The line this build stands on

| Project | What it is here |
|---|---|
| **larp** (stock `1c2a608`) | The original Xbox Series runner: loader, HLE modules, D3D12 translation, shader translator. |
| [**gamingwithhomie/larp**](https://github.com/gamingwithhomie/larp) | The community repository of larp and its merged pull requests (crash, translator, audio, storage, pipeline-cache, readback and input fixes), each cherry-picked with its author. |
| [**iceboerg00/larp-amd**](https://github.com/iceboerg00/larp-amd) v2026.12.06-amd-4.5 and 4.5.1 | The base of this build (4.5.1's translator fixes merged in): the AMD (RX 6000/7000/9000) and Intel fixes, FSR 3.1/4 frame generation through AMD's swap chain, Anti-Lag 2, the shader-cache keys, and its contributors' work (gamingwithhomie; MrEikka / jaxe for Intel XeSS frame generation and the F9 performance panel). Its own changelog is `CHANGELOG.md`, its README `docs/README-upstream.md`. |

## Ported into larp-frontier

| Source | What came from it |
|---|---|
| **Gimzzy** larp 2.0.0 | Mouse and keyboard (1:1 look and aim, the menu pointer, map drag, F2), the vehicle camera's auto-centre, the ultrawide output sizes; `v_interp_p2_f16` obeying omod, clamp and the high-half write (blocky smoke, fire and blood). |
| **Darner** ([tyr0nsur/Darner](https://github.com/tyr0nsur/Darner), GPL-3.0) | The `bindings.ini` format; through larp-dilih 1.2.2 the HDR display pick and `pq_encode` / `pq_word` (after Darner's `host/hdr.rs`, d416116ad; Broadside-RT 0c5888c9d; trustno1-coder 45faf75ff, #129). |
| **larp-dilih** (DropItLikeItsHot, 1.1, 1.2 and 1.2.2) | Background pipeline building with the visible ones first, `larp precompile`, the culling chain waited for (`DILIH_CULL_FIRST`), thread pools by the CPU's cores, the Ray Reconstruction / DLAA work; the stall guard of the empty-wave loops and the 32-lane translation of the material classification programs (the black materials on NVIDIA); the ray-traced sun shadow floor (Medium) and soft shadows at Low by default; the HDR fixes listed below. |
| **Bruno Magalhães** (brunofgmag), gamingwithhomie/larp PR #432 (4f98d8ec0, from 077f9da), via larp-dilih 1.2.2 | The tiled cascade shadow programs translated whole on 32-lane hosts (`STRIPPED_GONE`, `LOOPS_OPEN`, the far-jump early-out, `unspill`): blocky shadow tiles on NVIDIA. |
| **Mathi5**, gamingwithhomie/larp 0271a2a76 (#1146), via larp-dilih 1.2.2 | The HDR10 scene plane as the present's base. |
| **ZerefDragnee1l**, gamingwithhomie/larp 2e9e9fd87 and PR #452 (3df749625), via larp-dilih 1.2.2 | Premultiplied HUD over PQ, PQ-aware frame generation; the NVIDIA driver version check of the shadow replacement shader. |
| **affluentlizard** (larp community, 2026-12-07) | The ray-traced local shadow fix above Low: the shadow atlas the light draws read kept as plain visibility (filter b1eb5db361c10621 / c07823591d4c66c0, the trace passes' history reads and +608 writes), frozen tiles through the history path, the tile word taken from its writing lane (002e, dbdb, 559d) or behind group barriers (0e64, 96cc), and `Rule::WaveWide` for the deferred lighting pass f0c91b4d2578f5bf and the trace pass eb9a057a81d18c42. |
| **CNF's larp** (2026-12-06e source) | Ported from it: the Weather fix Classic (`apps/larp/src/weather.rs`, CNF's port of ZiZc3's VI-Patch, github.com/ZiZc3/VI-Patch; VI-Patch's weather fix by ZiZc3, TaPiOn- and idarius), the aim/speed vignette and lens flare toggles (`effects.rs`, VI-Patch via Darner), the cursor hidden while a pad plays (`padcursor.rs`), short key taps kept until read (`taps.rs`, from gamingwithhomie's larp 1.1.8), and DelusionFix's wave32 tile-list allocation patch (`larp-shader/src/tile_alloc.rs`). |
| Public larp smoothness patch (GPL-3.0-or-later; carried in Gimzzy-Larp 3.0.0) | The buffer copies made ahead of the draw (`crates/larp-gpu/src/bufahead.rs`, `LARP_BUFFER_AHEAD`), written for this tree after its `bufahead.rs`. |
| **DelusionFix 1.5.2** (DelusionalWizard, GPL-3.0-or-later), via CNF's larp 2026-12-07 | NVIDIA's static samplers made first in a fixed order, their places in each pipeline blob's name (`crates/larp-gpu/src/pipeline/samplers.rs`, taken whole; the idea Darner's and larpcity/larp #1008, #1858); larpcity/larp #1691's wave32 lighting and reflection rules (`by_hash/whole.rs`, `idle_lds_reads.rs`) and the title's TAA kept under external upscalers. |
| **CNF's larp 2026-12-07** (GPL-3.0-or-later) and what it carries | Merged from it: the hang and crash guards and the copy group of the public larp smoothness patch (cnf-extras / Gimzzy-Larp 3.0.0, as CNF and larp-dan port them: `defaults.rs`, `view_guard.rs`, `recguard.rs`, `host/cardwait.rs`, `hookguard.rs`, `stallfeed.rs`, `copyslab.rs`, `bufahead.rs`, `heaps.rs`, `host/sendprep.rs`, `recordside.rs`, `descriptor/setnames.rs`); DelusionFix 1.4.0-1.5.2's denormal flush, snapshot pool cap, upload trim and coalescing, dynamic depth bias, barrier dedup, stale frame generation inputs dropped, the swap chain remade for a destroyed window; larp 1.2.0's PS5 controller work (`playstation.rs`, `ps5_trigger.rs`, `haptics.rs`, `vehicle_notch.rs`, `ps5_rumble.rs`; from lobomfz/VIctory-xmem#273) and split-join fix; larpcity #1769's faster shader structuring; larp-dilih 1.2's BCPack AVX2 (after readmet3xt-lab/foxhound); CNF's RTX 40 multi frame generation unlock (`mfg_unlock.rs`, after dashdogy/MFG-Unlocker, MIT). |
| **larp-dilih 1.2.3** (RicerBoy/DropItLikeItsHot, GPL-3.0-or-later) | Skodar frame generator (`skodar.rs`, `skodar/abi.rs`; by Skodar, after Darner's Streamline driver), input copies in turn, DLSS NaN guard (ZerefDragnee1l), XMA overlap carry and atomic context words (larpcity 29ba7abf8), Opus scratch and decoder reuse (larpcity 99dfaf281, GIMZZY), memory saver, write-combined keep and first draw (GIMZZY v3.0.0). |
| **sov87/hdr-larp** (GPL-3.0-or-later) and **RenoDX** by clshortfuse (MIT) | The HDR tone mapping before the HUD: its PS_Composite tone mapper and grading (`shaders/replace/7c649c422f6208e4.pixel.hdr.hlsl`) and PQ highlight-shoulder bypass (`6c948c6e56430fb7.pixel.hdr.hlsl`), its settings and presets; here driven by the layer's own constants (`tonemap.rs`) instead of a ReShade add-on. RenoDRT and the grading's conventions after RenoDX. |
| **DelusionFix 1.6.0** (DelusionalWizard/DelusionFix, GPL-3.0-or-later) | XMA frames joined across input buffers, the audio decoder's Pro Audio priority and refill hold, per-stream DSP ordering (fuzeofficial), the pipeline drop grace, the held-stick rule, the luma sharpening and vibrance pass (`postfx.rs`), the one-draw present of picture and HUD, the budget cap on kept mip levels and its lock fixes; and its list of the twelve PS_Composite programs. |
| **ShyVortex/dlss-unlocked**, **NVIDIA RTX Remix** | Reference for DLSS 5 (3D-Guided Neural Rendering) parameters; no code. |

## Written for larp-frontier

The launcher (`package/bin/launcher.ps1`, `setup.ps1`, `gamesettings.ps1`) and `launch.ps1`; the In-game
tab and visual presets; the F10 menu's Ray tracing and Launcher pages, quality and ray-tracing presets, the
settings profiler and the live video memory limit; frame rates above 60 (the layer's clock past the title's
two-mode interval table); sync interval 1 with variable refresh; DLSS 5 neural rendering through NGX; DLSS
presets; the hold-V stick gestures; Streamline fixes (Reflex while DLSS-G runs, AMD's swap chain not wrapped
over Streamline's); `build-larp.cmd`, `tools/package.ps1` and the GitHub Actions build.

## Third-party software

Built from source (see `Cargo.lock` for every crate and version):

| Crate | Licence | Use |
|---|---|---|
| `windows`, `windows-sys`, `windows-core` | MIT / Apache-2.0 | Win32, D3D12, DXGI bindings |
| `iced-x86` | MIT | x86-64 decoding for the loader's search of title code |
| `zlib-rs` | Zlib | DirectStorage zlib streams |
| `opus-pure` | BSD-3-Clause | The console audio decoder's Opus |
| `blake3` | CC0 / Apache-2.0 | Cache keys |
| `object` | MIT / Apache-2.0 | PE reading |
| `tracing`, `tracing-subscriber`, `clap`, `anyhow`, `thiserror`, `memchr`, `walkdir` | MIT / Apache-2.0 | Logging, command line, errors |
| Tracy client (`larp-tracy`, optional) | BSD-3-Clause | Profiling builds only |

Shipped in every package as binaries (`larp-runtime.zip`, pinned in `package/runtime.sha256`; XeSS from
Intel's release, pinned by SHA-256), each under its maker's licence and redistributable with an application:

| Files | From | Version |
|---|---|---|
| `bin/D3D12/D3D12Core.dll`, `d3d12SDKLayers.dll` | Microsoft DirectX 12 Agility SDK | 1.620.2 |
| `bin/dlss/nvngx_dlss.dll`, `nvngx_dlssd.dll`, `nvngx_dlssg.dll` | NVIDIA DLSS (Super Resolution, Ray Reconstruction, Frame Generation) | 310.9.16 |
| `bin/fsr/amd_fidelityfx_*_dx12.dll` | AMD FidelityFX SDK (loader 2.3, upscaler 4.1.2, frame generation 4.0.2) | build 4555 |
| `bin/dlssnr/standard/nvngx_dlssnr.dll` | NVIDIA DLSS 5 neural rendering model (as in RTX Remix) | 310.x |
| `bin/streamline/sl.*.dll`, `nvngx_dlssg.dll` | NVIDIA Streamline SDK | 2.14.16 |
| `bin/xess/libxess_fg.dll`, `libxell.dll` | Intel XeSS SDK (frame generation, XeLL), downloaded by the build from Intel's release | 3.0.2 |
| `bin/SDL3.dll` | SDL 3 (zlib licence) | 3.4.20 |
| `bin/msvcp140.dll`, `vcruntime140.dll`, `vcruntime140_1.dll` | Microsoft Visual C++ runtime | 14.50.35719 |

All are the makers' unmodified files, listed with their licences in the package's `THIRD-PARTY.txt`. Not
shipped: the community FP16 build of the DLSS 5 model for older cards (a modified build); users add it
with the launcher's *Add DLSS 5 model...*.

Built with: Rust (version pinned in `rust-toolchain.toml`), the MSVC toolchain, and Microsoft's DirectX
Shader Compiler (`dxc`, from the Windows SDK) for `shaders/replace`.

The game itself is not part of this project: you need your own copy.
