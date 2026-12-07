//! The title's graphics settings the layer offers the player (the
//! settings file and the menu over the game, `larp_hle::settings`):
//! where each lies in the title's settings block, its type, the values
//! offered, and when a change reaches the picture.
//!
//! The block (0x6F8 bytes) is the one `frame_settings_mgr_apply` takes
//! and makes current: a profile part at +0x10 and the system part at
//! +0x450, whose graphics part is at +0x460, its advanced graphics part
//! at +0x4E0 and its video part at +0x628. Offsets here are of the
//! block, as read in the title's code.

/// The size of a settings block.
pub const BLOCK_SIZE: usize = 0x6F8;

/// How a field is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One byte, 0 or 1.
    Bool,
    U32,
    I32,
    F32,
}

/// What an option sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A field of the title's settings block, at this offset.
    Field { at: usize, kind: Kind },
    /// The render size while an upscaler of ours answers the title's, as
    /// a part of the output size (`apps/larp` `fsr_render_size`).
    UpscalerScale,
    /// The render size while DLSS Ray Reconstruction upscales, as a part of
    /// the output size; at default it follows [`Target::UpscalerScale`]
    /// (`larp_gpu::dlss::ask_rr_scale`).
    RrScale,
    /// DLSS Ray Reconstruction's model preset (`larp_gpu::dlss::ask_rr_preset`):
    /// 0 NVIDIA's choice, 4 D, 5 E; at default the launch's
    /// (`LARP_DLSS_RR_PRESET`).
    RrPreset,
    /// The driver's low latency mode (`larp_gpu::reflex`): 0 off, 1 on,
    /// 2 on with boost.
    Reflex,
    /// AMD Radeon Anti-Lag 2 (`larp_gpu::antilag`): 0 off, 1 on.
    AntiLag2,
    /// What answers the title's upscaler (`larp_gpu::dlss`): 0 the
    /// title's own, 1 DLSS, 2 FSR.
    Upscaler,
    /// The upscaled picture's sharpening (`larp_gpu::sharpen`): 0 off
    /// to 1.
    Sharpening,
    /// Live exposure brightness offset in EV (`larp_gpu::planes`): -2.0 to +2.0.
    Exposure,
    /// The window as a borderless one over its monitor (`larp_gpu::host::ask_borderless`):
    /// 0 off, 1 on.
    Borderless,
    /// The pictures frame generation makes to each of the title's frames
    /// (`larp_gpu::dlssfg`): 0 none, 1 to 3.
    FrameGeneration,
    /// What generates them (`larp_gpu::dlssfg`): 1 DLSS, 2 FSR.
    FrameGenerator,
    /// DLSS multi frame generation past 2x on RTX 40 cards (`larp_gpu::mfg_unlock`): 0 off, 1 on.
    MfgUnlock,
    /// The levels below the title's choice every streamed texture is asked
    /// for (`larp_gpu::cardmem` `ask_texture_drop`): 0 to 2.
    TextureDetail,
    /// The title's first-person view (`larp_hle::firstperson`): 0 off,
    /// 1 on.
    FirstPerson,
    /// Mouse and keyboard as in Darner (`larp_hle` `gameinput::mnk`): 0 off, 1 on.
    DarnerMouse,
    /// The vehicle camera's auto-centre (`larp_hle::vehicle`, Gimzzy larp 2.0.0's): 0 on (the
    /// title's own), 1 auto, 2 off.
    VehicleCamera,
    /// Display language for the layer's menu, overlay and advisor
    /// (`larp_core::i18n`): index into `LANGUAGE_TAGS`, or `None` for auto.
    Language,
    /// Every quality option of the title's (those of Low, Medium, High and
    /// Ultra) set to one level at once (`larp_hle` settings menu); itself
    /// nothing of the title's.
    QualityPreset,
    /// Every option of the ray-tracing page to one level (switches on above
    /// Low): a menu action like [`Target::QualityPreset`], for that page.
    RtPreset,
    /// A profile of the quality options (`larp_hle` settings `profile`):
    /// each at each level for some seconds, the frame rate and the card's
    /// busy share written to `logs\\settings-profile.csv`. 0 stop, 1 run.
    Profile,
    /// The layer's video memory limit as a share of the card's own memory
    /// (`larp_gpu::cardmem::ask_percent`): 0 off, else 50 to 90.
    VramLimit,
    /// One setting of the HDR tone mapping before the interface
    /// (`larp_gpu::tonemap`, hdr-larp's): `field` its dword (`Field`), the
    /// tone mapper's with -1 for off.
    HdrTonemap { field: u8 },
    /// One of the launcher's options (`options.ini`, its key the setting's),
    /// `default` the value it has there when it is not set.
    Launcher { default: &'static str },
    /// A size, two u32 fields of the title's settings block: the width at
    /// `width_at`, the height at `height_at`. Its choices' values are
    /// [`size`]'s.
    OutputSize { width_at: usize, height_at: usize },
}

impl Target {
    /// The text of what the layer does with one of its own options left
    /// at default; `None` for a field of the title's, whose default is the
    /// title's value.
    pub const fn layer_default(self) -> Option<&'static str> {
        match self {
            Target::Field { .. } | Target::OutputSize { .. } => None,
            Target::Upscaler => Some("DLSS where the card has it, else FSR"),
            Target::UpscalerScale => Some("performance"),
            Target::RrScale => Some("as Upscaler mode"),
            Target::RrPreset => Some("the launch's, else NVIDIA's"),
            Target::Sharpening => Some("off"),
            Target::Exposure => Some("0.0 EV"),
            Target::Borderless => Some("as the window is (Alt+Enter switches)"),
            Target::Reflex => Some("on"),
            Target::AntiLag2 => Some("off"),
            Target::FrameGeneration => Some("off"),
            Target::FrameGenerator => Some("DLSS where the card has it, else FSR"),
            Target::MfgUnlock => Some("off"),
            Target::TextureDetail => Some("full"),
            Target::Language => Some("English"),
            Target::FirstPerson => Some("off"),
            Target::DarnerMouse => Some("off"),
            Target::VehicleCamera => Some("auto"),
            Target::QualityPreset => Some("each option as set"),
            Target::RtPreset => Some("each option as set"),
            Target::Profile => Some("off"),
            Target::VramLimit => Some("off"),
            Target::HdrTonemap { field: 0 } => Some("RenoDRT, where HDR is on"),
            Target::HdrTonemap { field: 1 } => Some("the display's peak"),
            Target::HdrTonemap { .. } => Some("neutral (hdr-larp's Reference preset)"),
            Target::Launcher { default } => Some(default),
        }
    }

    /// Whether it sets fields of the title's settings block (else it is one
    /// of the layer's own options).
    pub const fn in_block(self) -> bool {
        match self {
            Target::Field { .. } | Target::OutputSize { .. } => true,
            Target::UpscalerScale
            | Target::RrScale
            | Target::RrPreset
            | Target::Reflex
            | Target::AntiLag2
            | Target::Upscaler
            | Target::Sharpening
            | Target::Exposure
            | Target::Borderless
            | Target::FrameGeneration
            | Target::FrameGenerator
            | Target::MfgUnlock
            | Target::TextureDetail
            | Target::FirstPerson
            | Target::DarnerMouse
            | Target::VehicleCamera
            | Target::QualityPreset
            | Target::RtPreset
            | Target::Profile
            | Target::VramLimit
            | Target::HdrTonemap { .. }
            | Target::Launcher { .. }
            | Target::Language => false,
        }
    }
}

/// A size as one number, a [`Choice`]'s value for [`Target::OutputSize`]:
/// width x 65536 + height. Both sides are below 65536, so the number is
/// below 2^32 and an f64 holds it exactly; [`size_of`] gives the two back.
pub const fn size(width: u32, height: u32) -> f64 {
    (width as u64 * 65536 + height as u64) as f64
}

/// The width and the height of a number made by [`size`].
pub fn size_of(v: f64) -> (u32, u32) {
    let n = v as u64;
    ((n >> 16) as u32, (n & 0xFFFF) as u32)
}

/// When a changed value reaches the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// While it runs: the title does not list the field among those
    /// whose change needs a restart (`frame_settings_needs_restart_cmp`),
    /// and the change goes the way the title's own changes go (its
    /// settings manager's set, then its commit at the manager's update).
    Now,
    /// While it runs, by the title's frame reset: the title lists the
    /// field among those whose change it keeps apart
    /// (`frame_settings_needs_restart_cmp`). Its settings manager's set
    /// puts such a change into its restart-pending block and asks for a
    /// frame reset; at the next frame boundary the render thread commits
    /// the block, gives the alias pool back, runs the 48 callbacks that
    /// make the targets, pools and passes again from the current
    /// settings, and builds the pool anew (the frame reset).
    /// The change goes to the same set as one that takes
    /// effect at once.
    Reset,
    /// At the next start, for the reason given: the field's only reader
    /// runs once.
    Start(&'static str),
}

/// The page of the menu and the section of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Fields whose effect was read in the title's code, and the layer's
    /// own option.
    Picture,
    /// Fields the title reads whose effect on this host is not known.
    Untested,
    /// The ray-traced effects and the shadows, reflections and lighting
    /// they may drive (untested, like [`Page::Untested`]), together.
    RayTracing,
    /// The launcher's options (`options.ini`): read at the start, so a
    /// change in the menu is written there and taken at the next start.
    Launcher,
}

/// One value offered: its text in the file and the menu, and the number
/// stored (as the field's kind; for one of the layer's own options, as its
/// [`Target`] says).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    pub text: &'static str,
    pub value: f64,
}

/// One option of the file and the menu.
#[derive(Debug, Clone, Copy)]
pub struct Setting {
    /// The file's key (ours, not the title's).
    pub key: &'static str,
    pub page: Page,
    pub label: &'static str,
    /// What it does, in one line.
    pub about: &'static str,
    pub target: Target,
    pub choices: &'static [Choice],
    pub when: When,
    /// An environment variable that sets the same thing and wins over
    /// the file.
    pub env: Option<&'static str>,
}

const fn c(text: &'static str, value: f64) -> Choice {
    Choice { text, value }
}

const SWITCH: &[Choice] = &[c("off", 0.0), c("on", 1.0)];
/// The title's quality levels (its enum table 0x146D70D18 also has
/// Custom 4 and Special 5, which are not offered).
const QUALITY: &[Choice] = &[c("low", 0.0), c("medium", 1.0), c("high", 2.0), c("ultra", 3.0)];

const fn field(at: usize, kind: Kind) -> Target {
    Target::Field { at, kind }
}

/// One of the launcher's options ([`Page::Launcher`]).
const fn launcher(
    key: &'static str,
    label: &'static str,
    about: &'static str,
    default: &'static str,
    choices: &'static [Choice],
) -> Setting {
    Setting {
        key,
        page: Page::Launcher,
        label,
        about,
        target: Target::Launcher { default },
        choices,
        when: When::Start("set in options.ini; the game reads it at its start"),
        env: None,
    }
}

/// One of the untested settings on the ray-tracing page ([`Page::RayTracing`]).
const fn rt(mut s: Setting) -> Setting {
    s.page = Page::RayTracing;
    s
}

/// The frame rates offered (30, 40 and 60 are the console's; above 60 the layer's clock follows).
const FRAME_RATES: &[Choice] = &[
    c("30", 30.0),
    c("40", 40.0),
    c("60", 60.0),
    c("72", 72.0),
    c("90", 90.0),
    c("100", 100.0),
    c("120", 120.0),
    c("144", 144.0),
    c("165", 165.0),
    c("180", 180.0),
    c("240", 240.0),
    c("300", 300.0),
];

const fn untested(
    key: &'static str,
    label: &'static str,
    about: &'static str,
    at: usize,
    kind: Kind,
    choices: &'static [Choice],
    when: When,
) -> Setting {
    Setting { key, page: Page::Untested, label, about, target: field(at, kind), choices, when, env: None }
}

/// Every option, in the order of the file and the menu. Left out of the
/// title's graphics, advanced graphics and video parts: what the layer's
/// presentation decides on this host (adapter and output, the other
/// resolutions, refresh rate, the window, triple buffering) and the HDR
/// fields (the layer's swap chain is not an HDR one).
pub const SETTINGS: &[Setting] = &[
    Setting {
        key: "language",
        page: Page::Picture,
        label: "Language",
        about: "Display language for the menu, performance overlay and advisor. Takes effect immediately.",
        target: Target::Language,
        choices: &[
            c("en", 0.0),
            c("de", 1.0),
            c("fr", 2.0),
            c("pl", 3.0),
            c("tr", 4.0),
            c("zh-CN", 5.0),
            c("zh-TW", 6.0),
        ],
        when: When::Now,
        env: Some("LARP_LANGUAGE"),
    },
    Setting {
        key: "resolution",
        page: Page::Picture,
        label: "Resolution",
        about: "Output size the title renders at: its window, its back buffers and the targets sized from the output (the render size is a part of it).",
        // video.resolutionFullscreen: frame_settings_fill_device_cfg copies
        // it into the device config and takes the mode of that size from
        // the title's own fixed list (these five sizes; one not in it
        // becomes a listed one there, while the frame resets take the
        // setting as it is). rdev_init makes the window and the back
        // buffers at the config's size, once; nothing makes the back
        // buffers again for a changed size.
        target: Target::OutputSize { width_at: 0x654, height_at: 0x658 },
        choices: &[
            c("3840x2160", size(3840, 2160)),
            c("2560x1440", size(2560, 1440)),
            c("1920x1080", size(1920, 1080)),
            c("1664x936", size(1664, 936)),
            c("1280x720", size(1280, 720)),
            // Not in the title's list: listed in place of its SDR mode for the
            // run (`apps/larp` `display_mode`, Series X), the interface kept
            // at 16:9 and centred (`larp_gpu::planes`). Gimzzy larp 2.0.0's.
            // 21:9
            c("2560x1080", size(2560, 1080)),
            c("3440x1440", size(3440, 1440)),
            c("3840x1600", size(3840, 1600)),
            c("5120x2160", size(5120, 2160)),
            // 32:9
            c("3840x1080", size(3840, 1080)),
            c("5120x1440", size(5120, 1440)),
            c("7680x2160", size(7680, 2160)),
            // 16:10
            c("1920x1200", size(1920, 1200)),
            c("2560x1600", size(2560, 1600)),
            c("2880x1800", size(2880, 1800)),
            c("3840x2400", size(3840, 2400)),
        ],
        when: When::Start("the title makes its window and back buffers at this size once, at start"),
        env: Some("LARP_RESOLUTION"),
    },
    Setting {
        key: "frame_rate",
        page: Page::Picture,
        label: "Frame-rate cap",
        about: "Frames a second the title aims for: the frame interval it asks for and the least step of its game clock. The console's are 30, 40 and 60; above 60 the title is asked for a shorter interval (the log's \"frame interval: asked by the title\" shows what it took), and the layer's frame cap still holds the shown frames under the refresh.",
        // video.frameRateLimit: frame_settings_apply_display_q makes the
        // target interval and the game timer's least step from it at
        // every apply. The layer's clock (larp_gpu::frame) ticks at that
        // interval and has no ceiling of its own.
        target: field(0x660, Kind::U32),
        choices: FRAME_RATES,
        when: When::Now,
        env: Some("LARP_FRAME_RATE"),
    },
    Setting {
        key: "upscaler",
        page: Page::Picture,
        label: "Upscaler",
        about: "What upscales the picture: NVIDIA DLSS, or AMD FSR (FSR 4 on the AMD cards that have it, else FSR 3.1), in place of the title's own, which renders at two thirds of the output size (off). dlss-rr: DLSS Ray Reconstruction (denoises and upscales from the G-buffer's guides; Super Resolution stands in where they or the camera are missing; needs nvngx_dlssd.dll beside nvngx_dlss.dll).",
        target: Target::Upscaler,
        choices: &[c("off", 0.0), c("dlss", 1.0), c("fsr", 2.0), c("dlss-rr", 3.0)],
        when: When::Reset,
        env: Some("LARP_UPSCALER"),
    },
    Setting {
        key: "upscaler_mode",
        page: Page::Picture,
        label: "Upscaler mode",
        about: "Render size while DLSS or FSR upscales, each side as a part of the output's: quality 0.667, balanced 0.58, performance 0.5, ultra performance 0.333, to the nearest multiple of 16 pixels.",
        target: Target::UpscalerScale,
        choices: &[
            c("quality", 2.0 / 3.0),
            c("balanced", 0.58),
            c("performance", 0.5),
            c("ultra performance", 1.0 / 3.0),
        ],
        when: When::Reset,
        env: Some("LARP_UPSCALER_SCALE"),
    },
    Setting {
        key: "rr_mode",
        page: Page::Picture,
        label: "Ray Reconstruction mode",
        about: "Render size while DLSS Ray Reconstruction upscales (upscaler dlss-rr), apart from Upscaler mode, which then sets plain DLSS's and FSR's alone: quality 0.667, balanced 0.58, performance 0.5, ultra performance 0.333; dlaa renders at the full output size (untested: the title's write-combined heap may have no room for its targets at that size). Default follows Upscaler mode.",
        target: Target::RrScale,
        choices: &[
            c("dlaa", 1.0),
            c("quality", 2.0 / 3.0),
            c("balanced", 0.58),
            c("performance", 0.5),
            c("ultra performance", 1.0 / 3.0),
        ],
        when: When::Reset,
        env: Some("LARP_DLSS_RR_SCALE"),
    },
    Setting {
        key: "rr_preset",
        page: Page::Picture,
        label: "Ray Reconstruction preset",
        about: "DLSS Ray Reconstruction's model: auto lets NVIDIA's driver pick, D and E are its transformer models (E the newer). Default is LARP_DLSS_RR_PRESET's at launch, else auto. Remakes the feature at the title's frame reset.",
        target: Target::RrPreset,
        choices: &[c("auto", 0.0), c("d", 4.0), c("e", 5.0)],
        when: When::Reset,
        env: Some("LARP_DLSS_RR_PRESET"),
    },
    Setting {
        key: "upscaler_sharpening",
        page: Page::Picture,
        label: "Upscaler sharpening",
        about: "Sharpening of the upscaled picture: FSR's own under FSR, NVIDIA Image Scaling's under DLSS, none with the title's own upscaler. The title's own sharpening never runs with an upscaler.",
        target: Target::Sharpening,
        choices: &[
            c("off", 0.0),
            c("0.1", 0.1),
            c("0.2", 0.2),
            c("0.3", 0.3),
            c("0.4", 0.4),
            c("0.5", 0.5),
            c("0.6", 0.6),
            c("0.7", 0.7),
            c("0.8", 0.8),
            c("0.9", 0.9),
            c("1", 1.0),
        ],
        when: When::Now,
        env: Some("LARP_SHARPENING"),
    },
    Setting {
        key: "exposure",
        page: Page::Picture,
        label: "Exposure (EV)",
        about: "Live brightness offset in EV for the finished picture (-2.0 to +2.0 EV). Works immediately without restarting.",
        target: Target::Exposure,
        choices: &[
            c("-2.0", -2.0),
            c("-1.5", -1.5),
            c("-1.0", -1.0),
            c("-0.75", -0.75),
            c("-0.5", -0.5),
            c("-0.25", -0.25),
            c("0.0", 0.0),
            c("+0.25", 0.25),
            c("+0.5", 0.5),
            c("+0.75", 0.75),
            c("+1.0", 1.0),
            c("+1.5", 1.5),
            c("+2.0", 2.0),
        ],
        when: When::Now,
        env: Some("LARP_EXPOSURE"),
    },
    Setting {
        key: "borderless",
        page: Page::Picture,
        label: "Borderless fullscreen",
        about: "The window as a borderless one over its whole monitor (on), or a window with its frame (off). Alt+Enter switches too.",
        target: Target::Borderless,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Now,
        env: Some("LARP_BORDERLESS"),
    },
    Setting {
        key: "frame_generation",
        page: Page::Picture,
        label: "Frame generation",
        about: "Pictures generated between the title's frames: one, two or three to each (2x to 4x; FSR makes one). Needs DLSS or FSR upscaling.",
        target: Target::FrameGeneration,
        choices: &[c("off", 0.0), c("2x", 1.0), c("3x", 2.0), c("4x", 3.0)],
        when: When::Now,
        env: Some("LARP_FRAME_GENERATION"),
    },
    Setting {
        key: "frame_generator",
        page: Page::Picture,
        label: "Frame generator",
        about: "What generates the pictures between the title's frames: NVIDIA DLSS frame generation (through NVIDIA Streamline, which shows and paces them; RTX 40 and 50 cards) or AMD FSR's (any card; shown by the layer), or Skodar: DLSS frame generation through Streamline as larp-dilih drives it, with the title's camera and its picture without the interface (RTX 40 and 50; taken at the next start). Each works with either upscaler; DLSS on an AMD or Intel card gives FSR's.",
        target: Target::FrameGenerator,
        choices: &[c("dlss", 1.0), c("fsr", 2.0), c("skodar", 3.0)],
        when: When::Now,
        env: Some("LARP_FRAME_GENERATOR"),
    },
    Setting {
        key: "dlss_mfg_unlock",
        page: Page::Picture,
        label: "DLSS multi frame generation on RTX 40",
        about: "On an RTX 40 card: lets DLSS frame generation make 3x and more, as the MFG Unlocker does (Streamline's maximum and one check of NVIDIA's model changed in memory; nothing changes if their versions do not match). Takes effect at the next start. RTX 40 has no hardware pacing for more than 2x: pacing and latency may be worse. RTX 50 cards have it already. From CNF's larp.",
        target: Target::MfgUnlock,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Now,
        env: Some("LARP_DLSSG_UNLOCK"),
    },
    Setting {
        key: "reflex",
        page: Page::Picture,
        label: "NVIDIA Reflex",
        about: "The driver starts each frame's game tick as late as the card can take the frame, so what the pad does shows sooner. Boost also holds the card at its highest clock. NVIDIA cards.",
        target: Target::Reflex,
        choices: &[c("off", 0.0), c("on", 1.0), c("boost", 2.0)],
        when: When::Now,
        env: Some("LARP_REFLEX"),
    },
    Setting {
        key: "antilag2",
        page: Page::Picture,
        label: "AMD Anti-Lag 2",
        about: "The driver starts each frame's game tick as late as the card can take the frame, so what the pad does shows sooner. AMD cards. Off by itself while frame generation runs.",
        target: Target::AntiLag2,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Now,
        env: Some("LARP_ANTILAG2"),
    },
    Setting {
        key: "texture_detail",
        page: Page::Picture,
        label: "Texture detail",
        about: "Streamed textures one or two levels coarser than the title asks for, at every distance: each level down takes about three quarters off the nearest textures' memory on the card. For a card whose memory fills (the VRAM row of the panel, F9).",
        target: Target::TextureDetail,
        choices: &[c("full", 0.0), c("1 level down", 1.0), c("2 levels down", 2.0)],
        when: When::Now,
        env: Some("LARP_TEXTURE_DETAIL"),
    },
    Setting {
        key: "vram_limit",
        page: Page::Picture,
        label: "Video memory limit",
        about: "Holds the layer to a share of the card's own memory (90% at most): its kept textures and pools stay under it, leaving room for other programs or recording. The game's own streaming has its budget in the launcher.",
        target: Target::VramLimit,
        choices: &[c("off", 0.0), c("90%", 90.0), c("85%", 85.0), c("80%", 80.0), c("75%", 75.0), c("70%", 70.0), c("65%", 65.0), c("60%", 60.0), c("55%", 55.0), c("50%", 50.0)],
        when: When::Now,
        env: Some("LARP_CARD_BUDGET_PERCENT"),
    },
    Setting {
        key: "hdr_tonemap",
        page: Page::Picture,
        label: "HDR tone mapper",
        about: "Tone mapping and grading before the HUD in HDR (hdr-larp's, after RenoDX; native). RenoDRT is the reference; Game keeps the game's own curve with the grading below; Off leaves the game's picture untouched. Taken now; whether it runs at all is decided at the start (HDR on).",
        target: Target::HdrTonemap { field: 0 },
        choices: &[c("off", -1.0), c("game", 0.0), c("renodrt", 1.0), c("aces", 2.0), c("dice", 3.0), c("reinhard", 4.0)],
        when: When::Now,
        env: Some("LARP_HDR_TONEMAP"),
    },
    Setting {
        key: "hdr_peak_nits",
        page: Page::Picture,
        label: "HDR peak brightness",
        about: "The brightest the tone mapper lets highlights go, in nits; display: what Windows reports for the monitor (run Windows HDR Calibration for it to be right), or the launcher's HDR peak.",
        target: Target::HdrTonemap { field: 1 },
        choices: &[c("display", 0.0), c("400", 400.0), c("600", 600.0), c("800", 800.0), c("1000", 1000.0), c("1500", 1500.0), c("2000", 2000.0), c("4000", 4000.0)],
        when: When::Now,
        env: Some("LARP_HDR_PEAK_NITS"),
    },
    Setting {
        key: "hdr_game_nits",
        page: Page::Picture,
        label: "HDR scene paper white",
        about: "How bright the scene's white is in HDR, in nits (203 the reference; 150 to 300 to taste). The HUD's own brightness is the launcher's.",
        target: Target::HdrTonemap { field: 2 },
        choices: &[c("150", 150.0), c("175", 175.0), c("203", 203.0), c("250", 250.0), c("300", 300.0)],
        when: When::Now,
        env: Some("LARP_HDR_GAME_NITS"),
    },
    Setting {
        key: "hdr_vignette",
        page: Page::Picture,
        label: "HDR vignette",
        about: "The game's HDR vignette: 0 removed (hdr-larp's reference), 1 as the game draws it.",
        target: Target::HdrTonemap { field: 14 },
        choices: &[c("0", 0.0), c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0)],
        when: When::Now,
        env: Some("LARP_HDR_VIGNETTE"),
    },
    Setting {
        key: "hdr_black_floor",
        page: Page::Picture,
        label: "HDR black floor",
        about: "Lowers raised blacks toward true black without crushing shadows (OLEDs: 0.05 to 0.2).",
        target: Target::HdrTonemap { field: 11 },
        choices: &[c("0", 0.0), c("0.05", 0.05), c("0.1", 0.1), c("0.15", 0.15), c("0.2", 0.2), c("0.3", 0.3)],
        when: When::Now,
        env: Some("LARP_HDR_FLARE"),
    },
    Setting {
        key: "hdr_exposure",
        page: Page::Picture,
        label: "HDR exposure",
        about: "A linear exposure multiplier before tone mapping (1 neutral).",
        target: Target::HdrTonemap { field: 4 },
        choices: &[c("0.5", 0.5), c("0.75", 0.75), c("0.9", 0.9), c("1", 1.0), c("1.1", 1.1), c("1.25", 1.25), c("1.5", 1.5), c("2", 2.0)],
        when: When::Now,
        env: Some("LARP_HDR_EXPOSURE"),
    },
    Setting {
        key: "hdr_highlights",
        page: Page::Picture,
        label: "HDR highlights",
        about: "Highlight gain (1 neutral).",
        target: Target::HdrTonemap { field: 5 },
        choices: &[c("0.5", 0.5), c("0.75", 0.75), c("0.9", 0.9), c("1", 1.0), c("1.1", 1.1), c("1.25", 1.25), c("1.5", 1.5)],
        when: When::Now,
        env: Some("LARP_HDR_HIGHLIGHTS"),
    },
    Setting {
        key: "hdr_shadows",
        page: Page::Picture,
        label: "HDR shadows",
        about: "Shadow lift or depth (1 neutral).",
        target: Target::HdrTonemap { field: 6 },
        choices: &[c("0.5", 0.5), c("0.75", 0.75), c("0.9", 0.9), c("1", 1.0), c("1.1", 1.1), c("1.25", 1.25), c("1.5", 1.5)],
        when: When::Now,
        env: Some("LARP_HDR_SHADOWS"),
    },
    Setting {
        key: "hdr_contrast",
        page: Page::Picture,
        label: "HDR contrast",
        about: "Contrast around mid grey (1 neutral).",
        target: Target::HdrTonemap { field: 7 },
        choices: &[c("0.75", 0.75), c("0.9", 0.9), c("1", 1.0), c("1.1", 1.1), c("1.25", 1.25)],
        when: When::Now,
        env: Some("LARP_HDR_CONTRAST"),
    },
    Setting {
        key: "hdr_saturation",
        page: Page::Picture,
        label: "HDR saturation",
        about: "Global saturation (1 neutral).",
        target: Target::HdrTonemap { field: 8 },
        choices: &[c("0.75", 0.75), c("0.9", 0.9), c("1", 1.0), c("1.1", 1.1), c("1.25", 1.25)],
        when: When::Now,
        env: Some("LARP_HDR_SATURATION"),
    },
    Setting {
        key: "hdr_highlight_saturation",
        page: Page::Picture,
        label: "HDR highlight saturation",
        about: "Chroma in highlights (1 neutral).",
        target: Target::HdrTonemap { field: 9 },
        choices: &[c("0.5", 0.5), c("0.75", 0.75), c("0.9", 0.9), c("1", 1.0), c("1.1", 1.1), c("1.25", 1.25)],
        when: When::Now,
        env: Some("LARP_HDR_HIGHLIGHT_SATURATION"),
    },
    Setting {
        key: "hdr_blowout",
        page: Page::Picture,
        label: "HDR blowout",
        about: "Desaturates the brightest highlights toward white (0 off).",
        target: Target::HdrTonemap { field: 10 },
        choices: &[c("0", 0.0), c("0.1", 0.1), c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0)],
        when: When::Now,
        env: Some("LARP_HDR_BLOWOUT"),
    },
    Setting {
        key: "hdr_hue_correction",
        page: Page::Picture,
        label: "HDR hue correction",
        about: "Keeps hues as the game graded them through the curve (0.5 hdr-larp's reference).",
        target: Target::HdrTonemap { field: 12 },
        choices: &[c("0", 0.0), c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0)],
        when: When::Now,
        env: Some("LARP_HDR_HUE_CORRECTION"),
    },
    Setting {
        key: "hdr_grade_strength",
        page: Page::Picture,
        label: "HDR colour grade",
        about: "How much of the game's own colour grade (LUT) is kept (1 all).",
        target: Target::HdrTonemap { field: 13 },
        choices: &[c("0", 0.0), c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0)],
        when: When::Now,
        env: Some("LARP_HDR_GRADE_STRENGTH"),
    },
    Setting {
        key: "first_person",
        page: Page::Picture,
        label: "First-person view",
        about: "The view from the character's eyes, on foot and driving (the title has it, no control of its reaches it). F7 switches it too. Game build 1.0.2.1 only.",
        target: Target::FirstPerson,
        choices: SWITCH,
        when: When::Now,
        env: Some("LARP_FIRST_PERSON"),
    },
    Setting {
        key: "darner_mouse",
        page: Page::Picture,
        label: "Mouse and keyboard",
        about: "On when the launcher names a bindings.ini (Gimzzy larp 2.0.0's mouse and keyboard, from Darner): the mouse turns the camera 1:1, points and clicks on the game's menus and drags the map; keys and sensitivity are bindings.ini's (the launcher's Controls tab). F2 frees the mouse pointer. Set in the launcher; this row only says whether it is on.",
        target: Target::DarnerMouse,
        choices: SWITCH,
        when: When::Now,
        env: Some("LARP_MNK"),
    },
    Setting {
        key: "vehicle_camera",
        page: Page::Picture,
        label: "Driving camera",
        about: "The camera in a vehicle: auto stays where you put it for 1.5 s after you move the mouse, then centres smoothly; off never re-centres; on is the title's own. Build 1.0.2.1 only (Gimzzy larp 2.0.0's).",
        target: Target::VehicleCamera,
        choices: &[c("on", 0.0), c("auto", 1.0), c("off", 2.0)],
        when: When::Now,
        env: Some("LARP_VEHICLE_AUTO_CENTER"),
    },
    Setting {
        key: "scaling_mode",
        page: Page::Picture,
        label: "Render scale (title's)",
        about: "The title's own render size as a part of the output size; while DLSS or FSR upscales its size is used instead.",
        // advancedGraphics.scalingMode: frame_render_ratio_by_mode_q.
        target: field(0x594, Kind::I32),
        choices: &[
            c("1/1", 0.0),
            c("1/2", 1.0),
            c("2/3", 2.0),
            c("3/4", 3.0),
            c("4/5", 4.0),
            c("5/6", 5.0),
            c("7/8", 6.0),
            c("9/10", 7.0),
            c("11/12", 8.0),
            c("14/15", 9.0),
            c("29/30", 10.0),
        ],
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "taa",
        page: Page::Picture,
        label: "Temporal anti-aliasing",
        about: "The title's temporal anti-aliasing: 0 turns it off, above 0 on (1 is the title's default; kept on under DLSS, FSR or DittoSR, whose camera jitter it gives (larpcity/larp#1691); 0 turns it off, as LARP_BYPASS_GAME_TAA=1 does for the default).",
        // graphics.taa: frame_settings_apply_sharpen_taa_fsr (> 0, == 1).
        target: field(0x4CC, Kind::I32),
        choices: &[c("0", 0.0), c("1", 1.0), c("2", 2.0)],
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "motion_blur",
        page: Page::Picture,
        label: "Motion blur",
        about: "The title's motion blur. Off (or the game menu's slider at 0) runs as the least blur, under a pixel: fully off gives a blocky, black or broken picture here (LARP_MOTION_BLUR_ZERO=1 keeps it fully off).",
        // advancedGraphics.motionBlur: frame_settings_apply_motion_blur.
        target: field(0x56C, Kind::Bool),
        choices: SWITCH,
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "motion_blur_limit",
        page: Page::Picture,
        label: "Motion blur limit",
        about: "Longest blur, the limit of the motion blur's length (the title's default is 16).",
        // advancedGraphics.motionBlurLimit: read every frame by
        // frame_settings_apply_motion_blur.
        target: field(0x570, Kind::F32),
        choices: &[c("4", 4.0), c("8", 8.0), c("12", 12.0), c("16", 16.0), c("24", 24.0), c("32", 32.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "motion_blur_scale",
        page: Page::Picture,
        label: "Motion blur scale",
        about: "Strength of the motion blur, a factor on its length (the title's default is 1).",
        target: field(0x574, Kind::F32),
        choices: &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "gamma",
        page: Page::Picture,
        label: "Gamma",
        about: "The picture's gamma, 2.4 at the title's default of 15 (gamma x 0.0533 + 1.6).",
        // graphics.gamma: frame_render_settings_init_q at the renderer's
        // start, and frame_settings_listener_gamma_q, a listener of the
        // settings manager's, at every apply that changes it.
        target: field(0x490, Kind::U32),
        choices: &[
            c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("5", 5.0), c("6", 6.0), c("7", 7.0),
            c("8", 8.0), c("9", 9.0), c("10", 10.0), c("11", 11.0), c("12", 12.0), c("13", 13.0), c("14", 14.0),
            c("15", 15.0), c("16", 16.0), c("17", 17.0), c("18", 18.0), c("19", 19.0), c("20", 20.0), c("21", 21.0),
            c("22", 22.0), c("23", 23.0), c("24", 24.0), c("25", 25.0), c("26", 26.0), c("27", 27.0), c("28", 28.0),
            c("29", 29.0), c("30", 30.0),
        ],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "sync_interval",
        page: Page::Picture,
        label: "Sync interval",
        about: "Display refreshes a frame; it sets the frame rate only while the frame-rate cap is 0. Default: 1 where the screen has variable refresh (G-SYNC/FreeSync), else the title's 2 (half the refresh).",
        // video.vSync: frame_settings_target_fps.
        target: field(0x664, Kind::U32),
        choices: &[c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0)],
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "profile_quality",
        page: Page::Untested,
        label: "Profile quality options",
        about: "Run: each quality option (this page and Ray tracing) is set to Low, Medium, High and Ultra and back (7 s each, about 25 minutes in all), and the frames a second, the card's busy share and the noise between the two passes are written to logs\\settings-profile.csv; the options are set back after. Close this menu and stand still in one place meanwhile. Stop ends it.",
        target: Target::Profile,
        choices: &[c("stop", 0.0), c("run", 1.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "quality_preset",
        page: Page::Untested,
        label: "All quality options",
        about: "Sets every quality option below (Low, Medium, High, Ultra) to one level at once, to try a level across the board; each can then be changed on its own. The console's own values are a mix; levels above them may do nothing on a PC (Tools: logs\\settings-profile.csv after a profile run).",
        target: Target::QualityPreset,
        choices: QUALITY,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "rt_preset",
        page: Page::RayTracing,
        label: "All ray tracing",
        about: "Sets every option of this page (Low to Ultra) to one level, the switches on above Low, to compare ray tracing across the board; each can then be changed on its own. Default puts every one back to the title's own (the console's). Ray-traced sun shadows stay at Medium at least. Ray Reconstruction (upscaler DLSS-RR, Picture page) is NVIDIA's denoiser for all of them.",
        target: Target::RtPreset,
        choices: QUALITY,
        when: When::Now,
        env: None,
    },
    rt(untested("bvh_quality", "Ray-tracing structure quality", "Quality of the ray-tracing structures.", 0x4f8, Kind::I32, QUALITY, When::Now)),
    rt(untested("rt_directional_shadows", "Ray-traced sun shadows", "Ray-traced shadows of the sun (Medium at least: Low gives blocky tiles).", 0x588, Kind::I32, QUALITY, When::Now)),
    rt(untested("rt_local_shadows", "Ray-traced local shadows", "Ray-traced shadows of local lights.", 0x58c, Kind::I32, QUALITY, When::Now)),
    rt(untested("rt_lod_light_shadows", "Ray-traced distant lights", "Ray-traced shadows of distant lights.", 0x590, Kind::Bool, SWITCH, When::Now)),
    rt(untested("rt_dynamic_shadows", "Ray-traced moving shadows", "Ray-traced shadows of moving objects.", 0x591, Kind::Bool, SWITCH, When::Now)),
    rt(untested("global_illumination_quality", "Global illumination quality", "Quality of the global illumination.", 0x4a8, Kind::I32, QUALITY, When::Reset)),
    rt(untested("reflection_quality", "Reflection quality", "Quality of reflections.", 0x4c4, Kind::I32, QUALITY, When::Reset)),
    rt(untested("mirror_quality", "Mirror quality", "Quality of mirror reflections.", 0x4bc, Kind::I32, QUALITY, When::Reset)),
    rt(untested("directional_shadow_quality", "Sun shadow quality", "Quality of the sun's shadows.", 0x4a0, Kind::I32, QUALITY, When::Reset)),
    rt(untested("local_shadow_quality", "Local shadow quality", "Quality of the shadows of local lights.", 0x4b8, Kind::I32, QUALITY, When::Reset)),
    rt(untested("shadow_soft_shadows", "Soft shadows", "Soft shadows (default: Low; above Low they can leave blocky tiles).", 0x5ac, Kind::I32, QUALITY, When::Reset)),
    rt(untested("directional_screen_space_shadow_quality", "Sun screen-space shadows", "Quality of the sun's screen-space shadows.", 0x50c, Kind::F32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Now)),
    untested("desired_fps", "Desired frame rate", "A frame rate the title keeps beside the cap; no reader of it was found. The cap that paces the game is Frame-rate cap (Picture).", 0x49c, Kind::U32, FRAME_RATES, When::Now),
    untested("graphics_quality_preset", "Graphics quality preset", "The title's graphics preset number; no reader of it was found.", 0x4ac, Kind::F32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Now),
    untested("lighting_quality", "Lighting quality", "Quality of the lighting.", 0x4b4, Kind::I32, QUALITY, When::Now),
    untested("particle_quality", "Particle quality", "Quality of particles.", 0x4c0, Kind::I32, QUALITY, When::Now),
    untested("subsurface_scatter_quality", "Subsurface scattering", "Quality of subsurface scattering (skin and the like).", 0x4c8, Kind::I32, QUALITY, When::Reset),
    untested("tessellation", "Tessellation", "Tessellation level.", 0x4d0, Kind::I32, QUALITY, When::Now),
    untested("texture_quality", "Texture quality", "Texture quality; no reader of it was found.", 0x4d4, Kind::I32, QUALITY, When::Now),
    untested("volumetrics_quality", "Volumetrics quality", "Quality of volumetric effects (fog, light shafts).", 0x4d8, Kind::I32, QUALITY, When::Now),
    untested("water_quality", "Water quality", "Quality of water.", 0x4dc, Kind::I32, QUALITY, When::Now),
    untested("async_compute_enabled", "Asynchronous compute", "Lets the title run work on its asynchronous compute queue.", 0x4f0, Kind::Bool, SWITCH, When::Now),
    untested("alpha_transmission", "Light through thin surfaces", "Quality of light through thin surfaces (leaves, cloth).", 0x4f4, Kind::I32, QUALITY, When::Now),
    untested("damage_models_enabled", "Damage models", "Damage models of vehicles and objects.", 0x4fc, Kind::Bool, SWITCH, When::Now),
    untested("decal_quality", "Decal quality", "Quality of decals.", 0x500, Kind::I32, QUALITY, When::Now),
    untested("decoration_resolution_shift", "Decoration texture shift", "Resolution of decoration textures, as a power-of-two shift down.", 0x504, Kind::I32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Reset),
    untested("deepsurface_quality", "Deep surface quality", "Quality of deep surfaces (snow, mud, sand that deforms).", 0x508, Kind::I32, QUALITY, When::Reset),
    untested("fur_display_quality", "Fur display quality", "Quality of fur.", 0x514, Kind::I32, QUALITY, When::Now),
    untested("grass_lod", "Grass detail distance", "Distance scale of grass detail.", 0x518, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("hair_gpu_memory_budget", "Hair memory budget", "Memory budget of hair on the card.", 0x51c, Kind::I32, QUALITY, When::Now),
    untested("hair_simulation_quality", "Hair simulation quality", "Quality of the hair simulation.", 0x520, Kind::I32, QUALITY, When::Now),
    untested("lod_scale", "Object detail distance", "Distance scale of object detail.", 0x524, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_global", "Texture distance, all", "Texture detail distance scale, all textures.", 0x528, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_mat_high", "Texture distance, high mat.", "Texture detail distance scale, high-detail materials.", 0x52c, Kind::F32, &[c("0.0625", 0.0625), c("0.125", 0.125), c("0.1875", 0.1875), c("0.25", 0.25), c("0.375", 0.375), c("0.5", 0.5), c("1", 1.0)], When::Now),
    untested("tex_lod_scale_mat_med", "Texture distance, medium mat.", "Texture detail distance scale, medium-detail materials.", 0x530, Kind::F32, &[c("0.125", 0.125), c("0.25", 0.25), c("0.375", 0.375), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("2", 2.0)], When::Now),
    untested("tex_lod_scale_mat_low", "Texture distance, low mat.", "Texture detail distance scale, low-detail materials.", 0x534, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_buildings", "Texture distance, buildings", "Texture detail distance scale, buildings.", 0x538, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_objects", "Texture distance, objects", "Texture detail distance scale, objects.", 0x53c, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_hd", "Texture distance, HD models", "Texture detail distance scale, high-detail models.", 0x540, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_orphan_hd", "Texture distance, lone HD", "Texture detail distance scale, high-detail models without a parent.", 0x544, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_lod", "Texture distance, distant", "Texture detail distance scale, distant models.", 0x548, Kind::F32, &[c("0.5", 0.5), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("8", 8.0)], When::Now),
    untested("tex_lod_scale_slod1", "Texture distance, far 1", "Texture detail distance scale, far models, level 1.", 0x54c, Kind::F32, &[c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("6", 6.0), c("8", 8.0), c("16", 16.0)], When::Now),
    untested("tex_lod_scale_slod2", "Texture distance, far 2", "Texture detail distance scale, far models, level 2.", 0x550, Kind::F32, &[c("2", 2.0), c("4", 4.0), c("6", 6.0), c("8", 8.0), c("12", 12.0), c("16", 16.0), c("32", 32.0)], When::Now),
    untested("tex_lod_scale_slod3", "Texture distance, far 3", "Texture detail distance scale, far models, level 3.", 0x554, Kind::F32, &[c("4", 4.0), c("8", 8.0), c("12", 12.0), c("16", 16.0), c("24", 24.0), c("32", 32.0), c("64", 64.0)], When::Now),
    untested("tex_lod_scale_slod4", "Texture distance, far 4", "Texture detail distance scale, far models, level 4.", 0x558, Kind::F32, &[c("8", 8.0), c("16", 16.0), c("24", 24.0), c("32", 32.0), c("48", 48.0), c("64", 64.0), c("128", 128.0)], When::Now),
    untested("small_cull_threshold", "Small object cull size", "Size under which small objects are not drawn.", 0x55c, Kind::F32, &[c("0", 0.0), c("0.5", 0.5), c("1", 1.0), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("max_tex_upgrades_per_frame", "Texture upgrades a frame", "Texture detail upgrades the streamer makes a frame at most.", 0x560, Kind::I32, &[c("1", 1.0), c("2", 2.0), c("5", 5.0), c("10", 10.0), c("20", 20.0), c("40", 40.0)], When::Now),
    untested("texture_streaming_quality", "Texture streaming quality", "Quality of texture streaming.", 0x564, Kind::I32, QUALITY, When::Now),
    untested("lens_flares_screen_res_div_exponent", "Lens flare resolution shift", "Resolution of lens flares, as a power-of-two division of the screen.", 0x568, Kind::I32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0)], When::Now),
    untested("ped_max_texture_quality", "People texture limit", "Highest texture quality of people.", 0x57c, Kind::I32, QUALITY, When::Now),
    untested("ped_prop_max_texture_quality", "People props texture limit", "Highest texture quality of people's props.", 0x580, Kind::I32, QUALITY, When::Now),
    untested("pom_quality", "Parallax occlusion quality", "Quality of parallax occlusion mapping.", 0x584, Kind::I32, QUALITY, When::Now),
    untested("shadow_alpha_shadow_quality", "See-through shadow quality", "Quality of shadows of see-through surfaces.", 0x59c, Kind::I32, QUALITY, When::Now),
    untested("shadow_alpha_tinted_shadows", "Tinted see-through shadows", "Tinted shadows of see-through surfaces.", 0x5a0, Kind::Bool, SWITCH, When::Now),
    untested("shadow_grass_shadows", "Grass shadows", "Quality of grass shadows.", 0x5a4, Kind::I32, QUALITY, When::Now),
    untested("shadow_long_shadows", "Long shadows", "Long shadows.", 0x5a8, Kind::Bool, SWITCH, When::Now),
    untested("shadow_particle_shadows", "Particle shadows", "Shadows of particles.", 0x5a9, Kind::Bool, SWITCH, When::Now),
    untested("sharpen_intensity", "Sharpening strength (adv.)", "A second sharpening strength, of the advanced part; no reader of it was found.", 0x5b4, Kind::F32, &[c("0", 0.0), c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.25", 1.25), c("1.5", 1.5), c("2", 2.0)], When::Now),
    untested("ssro_sample_count", "Screen-space samples", "Samples of the screen-space reflection and occlusion.", 0x5b8, Kind::I32, &[c("1", 1.0), c("2", 2.0), c("4", 4.0), c("8", 8.0)], When::Now),
    untested("transfer_queues_enabled", "Transfer queues", "Lets the title use its transfer queues.", 0x5c4, Kind::Bool, SWITCH, When::Now),
    untested("tree_quality", "Tree quality", "Quality of trees.", 0x5c8, Kind::I32, QUALITY, When::Now),
    untested("tree_tessellation_enabled", "Tree tessellation", "Tessellation of trees.", 0x5cc, Kind::Bool, SWITCH, When::Now),
    untested("imposter_quality", "Imposter quality", "Quality of imposters (flat stand-ins for distant objects).", 0x5d0, Kind::I32, QUALITY, When::Now),
    untested("vehicle_lod_bias", "Vehicle detail bias", "Detail bias of vehicles.", 0x5d4, Kind::F32, &[c("-1", -1.0), c("-0.5", -0.5), c("0", 0.0), c("0.5", 0.5), c("1", 1.0)], When::Now),
    untested("vehicle_max_texture_quality", "Vehicle texture limit", "Highest texture quality of vehicles.", 0x5d8, Kind::I32, QUALITY, When::Now),
    untested("vehicle_hd_count", "High-detail vehicles", "Vehicles in high detail at once.", 0x5dc, Kind::I32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("6", 6.0), c("8", 8.0)], When::Now),
    untested("volumetrics_lighting_quality", "Volumetric lighting quality", "Quality of the lighting of volumetric effects.", 0x5e0, Kind::I32, QUALITY, When::Reset),
    untested("volumetrics_raymarch_resolution_unclamped", "Volumetric full resolution", "Ray marching of volumetric effects at an unclamped resolution.", 0x5e8, Kind::Bool, SWITCH, When::Reset),
    untested("water_lighting_quality", "Water lighting quality", "Quality of the lighting of water.", 0x5ec, Kind::I32, QUALITY, When::Reset),
    untested("water_reflection_res_x", "Water reflection width", "Width of the water reflection.", 0x5f0, Kind::I32, &[c("256", 256.0), c("512", 512.0), c("1024", 1024.0), c("2048", 2048.0)], When::Now),
    untested("water_reflection_res_y", "Water reflection height", "Height of the water reflection.", 0x5f4, Kind::I32, &[c("128", 128.0), c("256", 256.0), c("512", 512.0), c("1024", 1024.0)], When::Now),
    untested("water_reflection_ssr", "Water screen-space reflection", "Screen-space reflections on water.", 0x5f8, Kind::Bool, SWITCH, When::Now),
    untested("water_simulation_quality", "Water simulation quality", "Quality of the water simulation.", 0x604, Kind::I32, QUALITY, When::Reset),
    untested("water_surface_wave_sim_quality", "Water wave simulation", "Quality of the water surface wave simulation.", 0x608, Kind::I32, QUALITY, When::Now),
    untested("water_tessellation_quality", "Water tessellation", "Tessellation of water.", 0x60c, Kind::I32, QUALITY, When::Now),
    untested("weapon_max_texture_quality", "Weapon texture limit", "Highest texture quality of weapons.", 0x610, Kind::I32, QUALITY, When::Now),
    untested("world_height_shadow_quality", "Height-map shadow quality", "Quality of the world height-map shadows.", 0x614, Kind::F32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Now),
    untested("map_msaa", "Map multisampling", "Multisampling of the map.", 0x618, Kind::Bool, SWITCH, When::Now),
    untested("vrs_enabled", "Variable-rate shading", "Variable-rate shading.", 0x619, Kind::Bool, SWITCH, When::Now),
    untested("timecycle_quality", "Time-of-day quality", "Quality of the time-of-day effects.", 0x61c, Kind::I32, QUALITY, When::Now),
    untested("manual_mip_bias", "Texture level bias", "Texture level bias added by hand (below 0 sharper, above 0 blurrier).", 0x620, Kind::F32, &[c("-2", -2.0), c("-1", -1.0), c("-0.5", -0.5), c("0", 0.0), c("0.5", 0.5), c("1", 1.0)], When::Now),
    // The launcher's options (options.ini), shown and changed in the menu; taken at the next start.
    launcher("frame_cap", "Frame cap", "Frames shown a second at most: auto keeps it under the monitor's refresh so G-Sync/FreeSync stays on.", "auto", &[c("auto", 0.0), c("off", 1.0), c("60", 2.0), c("72", 3.0), c("90", 4.0), c("116", 5.0), c("120", 6.0), c("138", 7.0), c("141", 8.0), c("144", 9.0), c("157", 10.0), c("165", 11.0), c("224", 12.0), c("240", 13.0)]),
    launcher("streamline", "NVIDIA Streamline", "DLSS frame generation through Streamline (off: through NGX). NVIDIA cards only.", "off", &[c("off", 0.0), c("on", 1.0)]),
    launcher("xess_fg", "Intel XeSS frame generation", "XeSS frame generation in place of F10's (any card); Streamline is off with it.", "off", &[c("off", 0.0), c("2", 1.0), c("3", 2.0), c("4", 3.0)]),
    launcher("fg_proxy", "FSR frame generation pacing", "on: AMD's swap chain (not over Streamline's); off: the layer paces.", "on", &[c("on", 0.0), c("off", 1.0)]),
    launcher("fsr_fg_version", "FSR frame generation version", "default: the newest the card offers.", "default", &[c("default", 0.0), c("3.1", 1.0), c("4.0", 2.0)]),
    launcher("fg_hudless", "Frame generation without HUD", "Generated frames made from the picture without the HUD.", "off", &[c("off", 0.0), c("on", 1.0)]),
    launcher("dlss_preset", "DLSS model preset", "DLSS Super Resolution's model: K quality, M fast, L sharper, J less ghosting.", "default", &[c("default", 0.0), c("k", 1.0), c("j", 2.0), c("l", 3.0), c("m", 4.0)]),
    launcher("dlss_nr", "DLSS 5 neural rendering", "DLSS 5's 3D-Guided Neural Rendering after DLSS (the model added in the launcher).", "off", &[c("off", 0.0), c("on", 1.0)]),
    launcher("dlss_nr_build", "DLSS 5 model build", "standard for RTX 50, fp16 for older RTX cards.", "standard", &[c("standard", 0.0), c("fp16", 1.0)]),
    launcher("dlss_nr_intensity", "DLSS 5 intensity", "How much of the model's picture shows.", "1.0", &[c("1.0", 0.0), c("0.75", 1.0), c("0.5", 2.0), c("0.25", 3.0)]),
    launcher("dlss_nr_structure", "DLSS 5 structure", "Surface detail the model adds.", "0.7", &[c("0.7", 0.0), c("1.0", 1.0), c("0.5", 2.0), c("0.3", 3.0), c("0", 4.0)]),
    launcher("dlss_nr_tone", "DLSS 5 tone", "How much the model changes lighting.", "0.3", &[c("0.3", 0.0), c("0.5", 1.0), c("0.7", 2.0), c("0.1", 3.0), c("0", 4.0)]),
    launcher("dlss_nr_skin", "DLSS 5 characters", "Structure strength on characters.", "0.5", &[c("0.5", 0.0), c("0.3", 1.0), c("0.7", 2.0), c("1.0", 3.0), c("0", 4.0)]),
    launcher("dlss_nr_model", "DLSS 5 look", "NVIDIA's three looks.", "a", &[c("a", 0.0), c("b", 1.0), c("c", 2.0)]),
    launcher("dlss_nr_network", "DLSS 5 network", "b lighter, a full.", "b", &[c("b", 0.0), c("a", 1.0)]),
    launcher("dlss_nr_automask", "DLSS 5 auto mask", "The model finds characters itself.", "on", &[c("on", 0.0), c("off", 1.0)]),
    launcher("hdr", "HDR10 output", "HDR when Windows' HDR is on; the game then offers its HDR mode and menu.", "off", &[c("off", 0.0), c("on", 1.0)]),
    launcher("hdr_paper_white", "HDR menu and HUD brightness", "Paper white in nits.", "150", &[c("150", 0.0), c("100", 1.0), c("200", 2.0), c("250", 3.0), c("300", 4.0)]),
    launcher("hdr_max_nits", "HDR peak brightness", "display: what Windows reports.", "display", &[c("display", 0.0), c("400", 1.0), c("600", 2.0), c("1000", 3.0), c("1500", 4.0), c("4000", 5.0)]),
    launcher("frame_pacing", "Frame pacing", "smooth: the game's frames held to the time they have lately taken, so they come evenly (frame generation's pictures with them); cap: as fast as the frame cap lets them.", "cap", &[c("smooth", 0.0), c("cap", 1.0)]),
    launcher("weather", "Weather fix", "classic: the stuck sunny weather walks through every weather type, so rain, storms and fog come back (after ZiZc3's VI-Patch, via CNF's larp).", "off", &[c("off", 0.0), c("classic", 1.0)]),
    launcher("aim_vignette", "Aim and speed vignette", "The black vignette when aiming or moving fast (after ZiZc3's VI-Patch, via Darner and CNF's larp).", "on", &[c("on", 0.0), c("off", 1.0)]),
    launcher("lens_flare", "Lens flare", "The game's lens flares (after ZiZc3's VI-Patch, via Darner and CNF's larp).", "on", &[c("on", 0.0), c("off", 1.0)]),
    launcher("pad_hides_cursor", "Hide cursor on controller", "In fullscreen the cursor hides while a pad plays; the mouse or a key shows it again (from CNF's larp).", "on", &[c("on", 0.0), c("off", 1.0)]),
    launcher("monitor", "Monitor", "The monitor the game opens on: primary, or its number in Windows' order (the launcher's Display tab also lists them by name).", "primary", &[c("primary", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0)]),
    launcher("prompts", "Button prompts", "Which buttons the game's hints show.", "auto", &[c("auto", 0.0), c("xbox", 1.0), c("playstation", 2.0), c("keys", 3.0)]),
    launcher("precompile", "Precompile before start", "Builds the shaders of earlier runs before the game starts.", "on", &[c("on", 0.0), c("off", 1.0)]),
    launcher("compile_async", "Build shaders in the background", "A draw whose shader is not built is skipped meanwhile, not waited for.", "on", &[c("on", 0.0), c("off", 1.0)]),
    launcher("cull_first", "Visible shaders first", "The visibility shaders are built first and waited for.", "on", &[c("on", 0.0), c("off", 1.0)]),
    launcher("threads_auto", "Thread pools by CPU", "Worker counts from the CPU's cores.", "on", &[c("on", 0.0), c("off", 1.0)]),
    launcher("compile_threads", "Shader build threads", "Threads that build shaders.", "default", &[c("default", 0.0), c("max", 1.0), c("8", 2.0), c("4", 3.0)]),
    launcher("pipeline_hold", "First screen waits for", "all: every shader made before; drawn: those drawn before.", "all", &[c("all", 0.0), c("drawn", 1.0)]),
    launcher("pipeline_wait", "When a shader is late", "full waits; a number skips the draw after that many ms (new materials can show black).", "full", &[c("full", 0.0), c("8", 1.0), c("4", 2.0)]),
    launcher("cpu_cores", "CPU cores", "fast: the fast cores; free: Windows places the threads.", "fast", &[c("fast", 0.0), c("free", 1.0), c("title", 2.0)]),
    launcher("kept_textures", "Kept texture levels (MB)", "The most detail the layer keeps of textures the game let go.", "default", &[c("default", 0.0), c("16384", 1.0), c("8192", 2.0), c("4096", 3.0), c("2048", 4.0)]),
    launcher("card_budget", "Video memory larp may use (MB)", "A lower budget than Windows' own.", "default", &[c("default", 0.0), c("24576", 1.0), c("16384", 2.0), c("12288", 3.0), c("10240", 4.0), c("8192", 5.0)]),
    launcher("stream_budget", "Game's streaming budget (MB)", "Lower only for a card whose memory fills.", "default", &[c("default", 0.0), c("5000", 1.0), c("4000", 2.0), c("3000", 3.0), c("2000", 4.0)]),
    launcher("heap_first_lane", "AMD: RX 6000 world crash fix", "default: on for RX 6000. Rebuilds all shaders.", "default", &[c("default", 0.0), c("on", 1.0), c("off", 2.0)]),
    launcher("heap_nonuniform", "AMD: RX 6000 cutscene fix", "default: on for RX 6000. Rebuilds all shaders.", "default", &[c("default", 0.0), c("on", 1.0), c("off", 2.0)]),
    launcher("no_live_quads", "AMD: world-entry crash fix", "default: three known shaders; all takes hours to build.", "default", &[c("default", 0.0), c("off", 1.0), c("all", 2.0)]),
    launcher("amd_leave_out", "AMD: RX 9000 mission crash fix", "default: on RX 9000.", "default", &[c("default", 0.0), c("off", 1.0), c("on", 2.0)]),
    launcher("wave_lanes", "AMD: shader wave width", "RX 9000 with a black picture: 32. Rebuilds all shaders.", "default", &[c("default", 0.0), c("32", 1.0), c("64", 2.0)]),
    launcher("gpu_debug", "GPU crash data", "For crash reports; costs speed.", "off", &[c("off", 0.0), c("on", 1.0)]),
    launcher("audio_reverb", "Audio reverb", "The game's convolution reverb.", "on", &[c("on", 0.0), c("off", 1.0)]),
    launcher("audio_gain", "Audio gain", "Louder or quieter than the game's mix.", "default", &[c("default", 0.0), c("0.5", 1.0), c("1.5", 2.0), c("2", 3.0)]),
];
