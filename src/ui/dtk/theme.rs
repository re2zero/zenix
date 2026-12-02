//! The shell's semantic theme, dressed by DTK.
//!
//! The vocabulary is zenix's own (the one the shell has drawn with since the
//! rebuild): a [`Palette`] of semantic colors, a type/radius/height scale, and
//! a [`Theme`] global every element reads through [`ActiveTheme`]. What is new
//! in the re-shell is where the colors come from: [`Palette::from_dtk`] derives
//! every semantic entry from the live `cx.dtk_palette()` — the window ground,
//! the base, the highlight, the text roles — so the shell and DTK's own
//! widgets (the titlebar, the frame, the message manager) speak one palette.
//! The design constants kept here (the ANSI chart, the code colors, the status
//! hues) are zenix's own values, not a library's.
//!
//! A test app or a startup before [`crate::ui::theme::init_dtk`] has no DTK
//! global; [`Palette::light`] / [`Palette::dark`] are then the fallback, and
//! they are the design's own values so a headless test renders deterministically.

use std::f32::consts::TAU;

use gpui::{
    App, BoxShadow, Global, Hsla, Pixels, Rems, SharedString, WindowAppearance, px, rems, rgb, rgba,
};

/// Light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Dark text on light grounds.
    #[default]
    Light,
    /// Light text on dark grounds.
    Dark,
}

impl From<WindowAppearance> for Mode {
    fn from(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Mode::Dark,
            WindowAppearance::Light | WindowAppearance::VibrantLight => Mode::Light,
        }
    }
}

impl From<dtk_gpui::theme::ColorType> for Mode {
    fn from(color: dtk_gpui::theme::ColorType) -> Self {
        match color {
            dtk_gpui::theme::ColorType::Dark => Mode::Dark,
            _ => Mode::Light,
        }
    }
}

/// Whose conventions the components follow: the key caps and the chords.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    /// macOS.
    Mac,
    /// Windows.
    Windows,
    /// Linux.
    Linux,
}

impl Platform {
    /// The system this build targets.
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Platform::Mac
        } else if cfg!(target_os = "windows") {
            Platform::Windows
        } else {
            Platform::Linux
        }
    }
}

/// How much room controls take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    /// Controls 4 px shorter.
    Compact,
    /// The default room.
    #[default]
    Standard,
    /// Controls 4 px taller.
    Comfortable,
}

/// How large a control is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlSize {
    /// 24 px tall at standard density.
    Sm,
    /// 28 px tall at standard density.
    #[default]
    Md,
    /// 32 px tall at standard density.
    Lg,
}

/// How large an icon is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconSize {
    /// 12 px.
    Xs,
    /// 14 px.
    Sm,
    /// 16 px.
    #[default]
    Md,
    /// 20 px.
    Lg,
    /// 24 px.
    Xl,
    /// 32 px.
    Xxl,
}

/// A step on the type scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextSize {
    /// 11 px.
    Xs,
    /// 12 px.
    Sm,
    /// 13 px, body text.
    Base,
    /// 14 px.
    Md,
    /// 16 px.
    Lg,
    /// 20 px.
    Xl,
    /// 24 px.
    Xxl,
    /// 32 px.
    Display,
}

/// How round a corner is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Radius {
    /// 4 px.
    Sm,
    /// 6 px.
    Md,
    /// 8 px.
    Lg,
    /// 12 px.
    Xl,
}

/// How high a box floats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Elevation {
    /// A shallow shadow.
    Raised,
    /// A middle shadow, for what floats over the page.
    Floating,
    /// The deepest shadow, for dialogs.
    Modal,
}

fn px_to_rems(value: f32) -> Rems {
    rems(value / 16.0)
}

/// Blends one value into another.
pub trait Mix {
    /// The blend a share `t` of the way to `to`: 0 is `self`, 1 is `to`.
    fn mix(&self, to: &Self, t: f32) -> Self;
}

impl Mix for Hsla {
    fn mix(&self, to: &Self, t: f32) -> Self {
        if t <= 0.0 {
            return *self;
        }
        if t >= 1.0 {
            return *to;
        }
        let (a, b) = (self.to_rgb(), to.to_rgb());
        let lerp = |x: f32, y: f32| x + (y - x) * t;
        gpui::Rgba {
            r: lerp(a.r, b.r),
            g: lerp(a.g, b.g),
            b: lerp(a.b, b.b),
            a: lerp(a.a, b.a),
        }
        .into()
    }
}

/// Code token colors.
#[derive(Clone, Debug, PartialEq)]
pub struct Syntax {
    /// Keywords: `fn`, `let`, `if`.
    pub keyword: Hsla,
    /// String literals.
    pub string: Hsla,
    /// Number literals.
    pub number: Hsla,
    /// Comments.
    pub comment: Hsla,
    /// Function names.
    pub function: Hsla,
    /// Type names.
    pub type_name: Hsla,
    /// Constants.
    pub constant: Hsla,
    /// Fields and properties.
    pub property: Hsla,
    /// Markup tags.
    pub tag: Hsla,
    /// Markup attributes and annotations.
    pub attribute: Hsla,
    /// Operators.
    pub operator: Hsla,
    /// Brackets, commas and the rest of the punctuation.
    pub punctuation: Hsla,
    /// Variables.
    pub variable: Hsla,
}

/// Semantic colors. Components read these, never literals.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    /// The window's ground.
    pub bg: Hsla,
    /// Cards, fields and raised boxes.
    pub surface: Hsla,
    /// Wells and tracks set below the surface.
    pub sunken: Hsla,
    /// Menus, popovers and dialogs.
    pub overlay: Hsla,
    /// A fill under the pointer.
    pub hover: Hsla,
    /// A fill while pressed.
    pub active: Hsla,
    /// Hairlines between parts.
    pub border: Hsla,
    /// Lines that must read: outlines and rules.
    pub border_strong: Hsla,
    /// Body text.
    pub fg: Hsla,
    /// Secondary text.
    pub fg_muted: Hsla,
    /// Hints and placeholders.
    pub fg_subtle: Hsla,
    /// Text that takes no input.
    pub fg_disabled: Hsla,
    /// The one accent: primary buttons and chosen items.
    pub accent: Hsla,
    /// The accent under the pointer.
    pub accent_hover: Hsla,
    /// Text and icons on the accent.
    pub on_accent: Hsla,
    /// Text and icons on a dark layer over pictures.
    pub on_media: Hsla,
    /// The focus ring.
    pub focus: Hsla,
    /// Links.
    pub link: Hsla,
    /// The wash behind selected text.
    pub selection: Hsla,
    /// Something worked.
    pub success: Hsla,
    /// Something may go wrong.
    pub warning: Hsla,
    /// Something failed or destroys.
    pub danger: Hsla,
    /// News that needs no action.
    pub info: Hsla,
    /// A soft fill behind success.
    pub success_subtle: Hsla,
    /// A soft fill behind a warning.
    pub warning_subtle: Hsla,
    /// A soft fill behind danger.
    pub danger_subtle: Hsla,
    /// A soft fill behind news.
    pub info_subtle: Hsla,
    /// The scrim under a dialog.
    pub backdrop: Hsla,
    /// The dark layer under pictures in a lightbox.
    pub media_backdrop: Hsla,
    /// The band that sweeps a skeleton.
    pub shimmer: Hsla,
    /// A pane the window's blur shows through.
    pub glass: Hsla,
    /// Shadows.
    pub shadow: Hsla,
    /// A tooltip's fill.
    pub tooltip_bg: Hsla,
    /// A tooltip's text.
    pub tooltip_fg: Hsla,
    /// The light ground of QR codes and barcodes, in both modes.
    pub paper: Hsla,
    /// The dark marks of QR codes and barcodes, in both modes.
    pub ink: Hsla,
    /// The chart's eight hues, named by [`HUE_NAMES`].
    pub chart: [Hsla; 8],
    /// The terminal's sixteen colors.
    pub ansi: [Hsla; 16],
    /// Code token colors.
    pub syntax: Syntax,
}

/// The chart's hues by name, for what wears one: an event, a label.
pub const HUE_NAMES: [&str; 8] = [
    "Blue", "Teal", "Ochre", "Rose", "Violet", "Green", "Rust", "Cyan",
];

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn c8<const N: usize>(hex: [u32; N]) -> [Hsla; N] {
    hex.map(c)
}

impl Palette {
    /// The chart color at `hue`.
    pub fn hue(&self, hue: usize) -> Option<Hsla> {
        self.chart.get(hue).copied()
    }

    /// The design's light palette, the fallback when DTK is not installed.
    pub fn light() -> Self {
        Self {
            bg: c(0xfcfaf7),
            surface: c(0xffffff),
            sunken: c(0xf6f4f1),
            overlay: c(0xffffff),
            hover: c(0xf2f0ed),
            active: c(0xe9e7e5),
            border: c(0xe1dfdd),
            border_strong: c(0xcccac8),
            fg: c(0x181613),
            fg_muted: c(0x605d5a),
            fg_subtle: c(0x696764),
            fg_disabled: c(0xacaaa8),
            accent: c(0x181613),
            accent_hover: c(0x302d2b),
            on_accent: c(0xfcfaf7),
            on_media: c(0xffffff),
            focus: c(0x3772bb),
            link: c(0x2863ab),
            selection: rgba(0x3772bb33).into(),
            success: c(0x267b4c),
            warning: c(0xa25f12),
            danger: c(0xba3e38),
            info: c(0x2e69b2),
            success_subtle: c(0xe7f9ec),
            warning_subtle: c(0xfef2dd),
            danger_subtle: c(0xffefec),
            info_subtle: c(0xebf4ff),
            backdrop: rgba(0x18161352).into(),
            media_backdrop: rgba(0x0e0d0bf8).into(),
            shimmer: rgba(0xffffffb3).into(),
            glass: rgba(0xfcfaf7b8).into(),
            shadow: c(0x181613),
            tooltip_bg: c(0x181613),
            tooltip_fg: c(0xfcfaf7),
            paper: c(0xffffff),
            ink: c(0x181613),
            chart: c8([
                0x5182c1, 0x009589, 0xaa732b, 0xb8636b, 0x8572bb, 0x539156, 0xb66946, 0x138db1,
            ]),
            ansi: c8([
                0x181613, 0xa34942, 0x287c42, 0x8c5f00, 0x346aac, 0x875093, 0x007c84, 0xacaaa8,
                0x605d5a, 0xbd6158, 0x439458, 0xa57710, 0x4c82c6, 0xa067ac, 0x00959c, 0xcccac8,
            ]),
            syntax: Syntax {
                keyword: c(0x714ca6),
                string: c(0x317a45),
                number: c(0xa3591b),
                comment: c(0x696764),
                function: c(0x2863ab),
                type_name: c(0x1e7777),
                constant: c(0xaa5529),
                property: c(0xa14759),
                tag: c(0xa14759),
                attribute: c(0x9f5d12),
                operator: c(0x605d5a),
                punctuation: c(0x605d5a),
                variable: c(0x181613),
            },
        }
    }

    /// The design's dark palette, the fallback when DTK is not installed.
    pub fn dark() -> Self {
        Self {
            bg: c(0x252525),
            surface: c(0x2c2c2c),
            sunken: c(0x202020),
            overlay: c(0x323232),
            hover: c(0x383838),
            active: c(0x3f3f3f),
            border: c(0x3f3f3f),
            border_strong: c(0x555555),
            fg: c(0xf3f1f0),
            fg_muted: c(0xc4c2c0),
            fg_subtle: c(0xacaaa8),
            fg_disabled: c(0x5c5a58),
            accent: c(0xf3f1f0),
            accent_hover: c(0xd9d7d5),
            on_accent: c(0x252525),
            on_media: c(0xffffff),
            focus: c(0x69a1e8),
            link: c(0x7eb1f3),
            selection: rgba(0x69a1e84d).into(),
            success: c(0x6bbc89),
            warning: c(0xe8b45e),
            danger: c(0xe5756e),
            info: c(0x77abec),
            success_subtle: c(0x182c1f),
            warning_subtle: c(0x342611),
            danger_subtle: c(0x3a1d1b),
            info_subtle: c(0x19273a),
            backdrop: rgba(0x00000080).into(),
            media_backdrop: rgba(0x000000f8).into(),
            shimmer: rgba(0xffffff10).into(),
            glass: rgba(0x252525b8).into(),
            shadow: c(0x000000),
            tooltip_bg: c(0x4a4a4a),
            tooltip_fg: c(0xf3f1f0),
            paper: c(0xf3f1f0),
            ink: c(0x181613),
            chart: c8([
                0x79a7e2, 0x4eb9ad, 0xcd995c, 0xdc8a90, 0xa998dd, 0x7cb57d, 0xd9906f, 0x56b2d4,
            ]),
            ansi: c8([
                0x3f3f3f, 0xe1897f, 0x6fb880, 0xc99d4e, 0x74a7e8, 0xc38ecf, 0x35b9c0, 0xafadab,
                0x5c5a58, 0xfda297, 0x89d298, 0xe3b667, 0x8dc1ff, 0xdda7ea, 0x56d3da, 0xf3f1f0,
            ]),
            syntax: Syntax {
                keyword: c(0xbba3e8),
                string: c(0x8ac596),
                number: c(0xeaab78),
                comment: c(0xacaaa8),
                function: c(0x85b6e9),
                type_name: c(0x84c9c8),
                constant: c(0xeda382),
                property: c(0xe29fa9),
                tag: c(0xe29fa9),
                attribute: c(0xe1b671),
                operator: c(0xafadab),
                punctuation: c(0xafadab),
                variable: c(0xf3f1f0),
            },
        }
    }

    /// The palette DTK's own roles describe: the window ground, the base and
    /// the text roles, with the design's status hues and code chart laid over.
    ///
    /// The accent is DTK's highlight — the appearance layer's accent reaches
    /// it through `DtkTheme::set_accent`, so this builder never overrides it.
    pub fn from_dtk(dtk: &dtk_gpui::theme::Palette) -> Self {
        use dtk_gpui::theme::{ColorGroup, Role};

        let dark = dtk.color_type.is_dark();
        let adjust = |color: Hsla, delta: f32| -> Hsla {
            dtk_gpui::theme::adjust_lightness(dtk_color(color), delta as i8).to_hsla()
        };
        let window = dtk.window().to_hsla();
        let base = dtk.base().to_hsla();
        let highlight = dtk.highlight().to_hsla();
        let item = dtk.item_background().to_hsla();
        let link = dtk.q(ColorGroup::Normal, Role::Link).to_hsla();
        let design = if dark { Self::dark() } else { Self::light() };
        let success = design.success;
        let warning = design.warning;
        let danger = design.danger;
        let info = link;
        Self {
            bg: window,
            surface: base,
            sunken: adjust(window, if dark { -6.0 } else { -4.0 }),
            overlay: base,
            hover: item,
            active: item.mix(&dtk.window_text().to_hsla(), 0.06),
            border: dtk.frame_border().to_hsla(),
            border_strong: dtk.frame_shadow_border().to_hsla(),
            fg: dtk.window_text().to_hsla(),
            fg_muted: dtk.text_tips().to_hsla(),
            fg_subtle: dtk.placeholder_text().to_hsla(),
            fg_disabled: dtk.q(ColorGroup::Disabled, Role::WindowText).to_hsla(),
            accent: highlight,
            accent_hover: adjust(highlight, if dark { 10.0 } else { -10.0 }),
            on_accent: dtk.highlighted_text().to_hsla(),
            on_media: design.on_media,
            focus: highlight,
            link,
            selection: highlight.alpha(0.2),
            success,
            warning,
            danger,
            info,
            success_subtle: success.alpha(0.12),
            warning_subtle: warning.alpha(0.12),
            danger_subtle: danger.alpha(0.12),
            info_subtle: info.alpha(0.12),
            backdrop: if dark {
                rgba(0x00000080).into()
            } else {
                rgba(0x18161352).into()
            },
            media_backdrop: design.media_backdrop,
            shimmer: design.shimmer,
            glass: design.glass,
            shadow: if dark { c(0x000000) } else { c(0x181613) },
            tooltip_bg: dtk.q(ColorGroup::Normal, Role::ToolTipBase).to_hsla(),
            tooltip_fg: dtk.q(ColorGroup::Normal, Role::ToolTipText).to_hsla(),
            paper: design.paper,
            ink: design.ink,
            chart: design.chart,
            ansi: design.ansi,
            syntax: design.syntax,
        }
    }
}

/// An [`Hsla`] as DTK spells it.
pub fn dtk_color(color: Hsla) -> dtk_gpui::theme::DtkColor {
    let rgb = color.to_rgb();
    dtk_gpui::theme::DtkColor::rgba(
        f64::from(rgb.r.clamp(0., 1.)),
        f64::from(rgb.g.clamp(0., 1.)),
        f64::from(rgb.b.clamp(0., 1.)),
        f64::from(color.a.clamp(0., 1.)),
    )
}

/// A code palette by name, one for each mode.
#[derive(Clone, Debug, PartialEq)]
pub struct SyntaxTheme {
    /// Its name.
    pub name: &'static str,
    /// Its colors in light mode.
    pub light: Syntax,
    /// Its colors in dark mode.
    pub dark: Syntax,
}

impl SyntaxTheme {
    /// Its colors in `mode`.
    pub fn of(&self, mode: Mode) -> Syntax {
        match mode {
            Mode::Light => self.light.clone(),
            Mode::Dark => self.dark.clone(),
        }
    }
}

fn syntax(hex: [u32; 13]) -> Syntax {
    let [
        keyword,
        string,
        number,
        comment,
        function,
        type_name,
        constant,
        property,
        tag,
        attribute,
        operator,
        punctuation,
        variable,
    ] = hex.map(c);
    Syntax {
        keyword,
        string,
        number,
        comment,
        function,
        type_name,
        constant,
        property,
        tag,
        attribute,
        operator,
        punctuation,
        variable,
    }
}

/// The design's code colors: the standard set, a quiet set that keeps to the
/// text's own inks, and a warm paper set.
pub fn syntax_themes() -> [SyntaxTheme; 3] {
    [
        SyntaxTheme {
            name: "Ely",
            light: Palette::light().syntax,
            dark: Palette::dark().syntax,
        },
        SyntaxTheme {
            name: "Quiet",
            light: syntax([
                0x3d3a36, 0x5b6f4a, 0x7a5a3a, 0x9a9793, 0x2f2c29, 0x4f5b66, 0x7a5a3a, 0x5a5550,
                0x4f5b66, 0x7a5a3a, 0x6b6865, 0x8a8784, 0x181613,
            ]),
            dark: syntax([
                0xd6d3d0, 0xa8b894, 0xd0b48f, 0x6e6b68, 0xf3f1f0, 0xa9b6c2, 0xd0b48f, 0xc2beba,
                0xa9b6c2, 0xd0b48f, 0x9b9895, 0x7f7c79, 0xf3f1f0,
            ]),
        },
        SyntaxTheme {
            name: "Paper",
            light: syntax([
                0x8a4f2b, 0x5f7a3a, 0x9a6a1f, 0xa39a8c, 0x3d5a80, 0x2f6f6a, 0x9a6a1f, 0x7a4b5c,
                0x7a4b5c, 0x8a4f2b, 0x6f6a62, 0x8f887e, 0x2a2622,
            ]),
            dark: syntax([
                0xd69a72, 0xa9c287, 0xe0b56e, 0x7d766b, 0x92b4d8, 0x7fc2ba, 0xe0b56e, 0xd49aae,
                0xd49aae, 0xd69a72, 0xa8a298, 0x8a8479, 0xece6dc,
            ]),
        },
    ]
}

/// A color's relative luminance, as WCAG reads it from sRGB.
pub fn luminance(color: Hsla) -> f32 {
    let rgb = gpui::Rgba::from(color);
    let linear = |channel: f32| {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(rgb.r) + 0.7152 * linear(rgb.g) + 0.0722 * linear(rgb.b)
}

/// The contrast between two colors, from 1 for none to 21 for black on white.
pub fn contrast(a: Hsla, b: Hsla) -> f32 {
    let (light, dark) = {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y), x.min(y))
    };
    (light + 0.05) / (dark + 0.05)
}

/// `text` laid over `background` as it shows: its alpha blends it in, in sRGB.
pub fn over(text: Hsla, background: Hsla) -> Hsla {
    let (fg, bg) = (gpui::Rgba::from(text), gpui::Rgba::from(background));
    let mix = |front: f32, back: f32| front * fg.a + back * (1.0 - fg.a);
    Hsla::from(gpui::Rgba {
        r: mix(fg.r, bg.r),
        g: mix(fg.g, bg.g),
        b: mix(fg.b, bg.b),
        a: 1.0,
    })
}

/// The design tokens on screen. One global per app.
pub struct Theme {
    mode: Mode,
    /// The semantic palette.
    pub colors: Palette,
    /// How much room controls take.
    pub density: Density,
    /// The face text sets in.
    pub font_family: SharedString,
    /// The face code and terminal cells set in.
    pub mono_family: SharedString,
    /// Whose key caps and chords the components draw.
    pub platform: Platform,
}

impl Global for Theme {}

/// Reads the theme from the app.
pub trait ActiveTheme {
    /// The app's theme.
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}

impl Theme {
    /// Installs a default theme so a test app can read one before a sync.
    pub fn init(cx: &mut App) {
        cx.set_global(Theme {
            mode: Mode::Dark,
            colors: Palette::dark(),
            density: Density::Standard,
            font_family: ".SystemUIFont".into(),
            mono_family: "JetBrains Mono".into(),
            platform: Platform::current(),
        });
    }

    /// Installs the theme for `mode`, dressed from DTK when it is present.
    pub fn install(cx: &mut App, mode: Mode, colors: Palette, density: Density) {
        let font = if cx.try_global::<dtk_gpui::theme::DtkTheme>().is_some() {
            dtk_gpui::theme::DtkTheme::font_config(cx)
        } else {
            dtk_gpui::theme::FontConfig::system()
        };
        let font_family = font
            .family
            .clone()
            .unwrap_or_else(|| ".SystemUIFont".into());
        // DTK leaves `mono_family` unset on most systems (its own docs say the
        // platform mono aliases do not carry across stacks). zenix's terminal
        // cannot run on a proportional face, and it embeds no font of its own,
        // so the first monospace family the platform actually has is named;
        // the UI face is the last resort on a machine with no mono at all.
        let mono_family = font
            .mono_family
            .clone()
            .unwrap_or_else(|| system_mono(cx, &font_family));
        cx.set_global(Theme {
            mode,
            colors,
            density,
            font_family,
            mono_family,
            platform: Platform::current(),
        });
    }

    /// The mode shown.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// A control's height at `size`, moved 4 px by density.
    pub fn control_height(&self, size: ControlSize) -> Rems {
        let base = match size {
            ControlSize::Sm => 24.0,
            ControlSize::Md => 28.0,
            ControlSize::Lg => 32.0,
        };
        let delta = match self.density {
            Density::Compact => -4.0,
            Density::Standard => 0.0,
            Density::Comfortable => 4.0,
        };
        px_to_rems(base + delta)
    }

    /// A control's side padding at `size`, moved 2 px by density.
    pub fn control_padding(&self, size: ControlSize) -> Rems {
        let base = match size {
            ControlSize::Sm => 8.0,
            ControlSize::Md => 12.0,
            ControlSize::Lg => 16.0,
        };
        let delta = match self.density {
            Density::Compact => -2.0,
            Density::Standard => 0.0,
            Density::Comfortable => 2.0,
        };
        px_to_rems(base + delta)
    }

    /// An icon's side at `size`.
    pub fn icon_size(&self, size: IconSize) -> Rems {
        px_to_rems(match size {
            IconSize::Xs => 12.0,
            IconSize::Sm => 14.0,
            IconSize::Md => 16.0,
            IconSize::Lg => 20.0,
            IconSize::Xl => 24.0,
            IconSize::Xxl => 32.0,
        })
    }

    /// A border's width, which does not scale.
    pub fn hairline(&self) -> Pixels {
        px(1.0)
    }

    /// A text caret's width.
    pub fn caret_width(&self) -> Rems {
        px_to_rems(1.5)
    }

    /// A scrollbar's thickness.
    pub fn scrollbar_thickness(&self) -> Rems {
        px_to_rems(6.0)
    }

    /// The strip a scrollbar's track takes; content keeps out.
    pub fn scrollbar_track(&self) -> Rems {
        px_to_rems(12.0)
    }

    /// The shortest a scrollbar's thumb gets.
    pub fn scrollbar_min_thumb(&self) -> Rems {
        px_to_rems(24.0)
    }

    /// A tooltip's widest line.
    pub fn tooltip_max_width(&self) -> Rems {
        px_to_rems(256.0)
    }

    /// The space between the pointer and a tooltip.
    pub fn cursor_offset(&self) -> Rems {
        px_to_rems(18.0)
    }

    /// A checkbox's mark.
    pub fn check_size(&self) -> Rems {
        px_to_rems(16.0)
    }

    /// Text at `size`.
    pub fn text_size(&self, size: TextSize) -> Rems {
        px_to_rems(match size {
            TextSize::Xs => 11.0,
            TextSize::Sm => 12.0,
            TextSize::Base => 13.0,
            TextSize::Md => 14.0,
            TextSize::Lg => 16.0,
            TextSize::Xl => 20.0,
            TextSize::Xxl => 24.0,
            TextSize::Display => 32.0,
        })
    }

    /// A corner's radius at `size`.
    pub fn radius(&self, size: Radius) -> Rems {
        px_to_rems(match size {
            Radius::Sm => 4.0,
            Radius::Md => 6.0,
            Radius::Lg => 8.0,
            Radius::Xl => 12.0,
        })
    }

    /// The shadows for `level` in the mode shown.
    pub fn elevation(&self, level: Elevation) -> Vec<BoxShadow> {
        let dark = self.mode == Mode::Dark;
        let layers: &[(f32, f32, f32)] = match (level, dark) {
            (Elevation::Raised, false) => &[(1.0, 2.0, 0.06)],
            (Elevation::Floating, false) => &[(1.0, 2.0, 0.04), (6.0, 16.0, 0.08)],
            (Elevation::Modal, false) => &[(2.0, 4.0, 0.04), (16.0, 40.0, 0.14)],
            (Elevation::Raised, true) => &[(1.0, 2.0, 0.4)],
            (Elevation::Floating, true) => &[(2.0, 4.0, 0.3), (8.0, 24.0, 0.45)],
            (Elevation::Modal, true) => &[(4.0, 8.0, 0.3), (20.0, 48.0, 0.55)],
        };
        layers
            .iter()
            .map(|&(y, blur, alpha)| {
                BoxShadow::new(px(0.), px(y), self.colors.shadow.alpha(alpha)).blur_radius(px(blur))
            })
            .collect()
    }
}

/// A full turn, for the rare element that spins.
pub const TURN: f32 = TAU;

/// The first installed monospace family, so the terminal's cell grid always
/// lands on a fixed advance. The order is the shell's preference, not a
/// requirement: a machine with any of these gets the first it has, and one
/// with none keeps the UI face rather than naming a family that is not there.
fn system_mono(cx: &App, ui_face: &SharedString) -> SharedString {
    const CANDIDATES: &[&str] = &[
        "JetBrains Mono",
        "Noto Sans Mono CJK SC",
        "Source Han Mono SC",
        "Noto Sans Mono",
        "Noto Mono",
        "DejaVu Sans Mono",
        "Liberation Mono",
    ];
    let installed = cx.text_system().all_font_names();
    CANDIDATES
        .iter()
        .find(|candidate| installed.iter().any(|name| name == *candidate))
        .map_or_else(|| ui_face.clone(), |family| SharedString::from(*family))
}
