//! Text helpers the shell's rows are built from: a one-line ellipsis and the
//! platform's key caps, plus the keystroke spelling the command directory
//! parses with.

use gpui::{
    App, FontWeight, IntoElement, Keystroke, RenderOnce, SharedString, Window, div, prelude::*,
};

use super::theme::{ActiveTheme, Platform, Radius, TextSize};

/// One line of text that ends in an ellipsis when its box is too narrow.
#[derive(IntoElement)]
pub struct Ellipsis {
    text: SharedString,
}

impl Ellipsis {
    /// `text`, cut with an ellipsis if its row runs out of room.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl RenderOnce for Ellipsis {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .child(self.text)
    }
}

/// Keystrokes in gpui's syntax, spelled for a platform.
pub mod keys {
    use gpui::{Keystroke, OperatingSystem};

    use super::super::theme::Platform;

    /// One keystroke in gpui key syntax, `secondary` read for `platform`.
    pub fn keystroke(source: &str, platform: Platform) -> Keystroke {
        let secondary = if platform == Platform::Mac {
            "cmd"
        } else {
            "ctrl"
        };
        let spelled: Vec<&str> = source
            .split('-')
            .map(|part| if part == "secondary" { secondary } else { part })
            .collect();
        Keystroke::parse_with_os(&spelled.join("-"), os(platform))
            .unwrap_or_else(|error| panic!("bad keystroke {source:?}: {error}"))
    }

    /// The system whose modifier names gpui spells for `platform`.
    pub fn os(platform: Platform) -> OperatingSystem {
        match platform {
            Platform::Mac => OperatingSystem::Mac,
            Platform::Windows => OperatingSystem::Windows,
            Platform::Linux => OperatingSystem::Linux,
        }
    }

    /// Caps for one keystroke, modifiers first, in platform order.
    pub fn keystroke_labels(stroke: &Keystroke, platform: Platform) -> Vec<String> {
        let m = &stroke.modifiers;
        let mac = platform == Platform::Mac;
        let super_key = if platform == Platform::Windows {
            "Win"
        } else {
            "Super"
        };
        let order: [(bool, &str, &str); 5] = [
            (m.control, "⌃", "Ctrl"),
            (m.alt, "⌥", "Alt"),
            (m.shift, "⇧", "Shift"),
            (m.platform, "⌘", super_key),
            (m.function, "fn", "Fn"),
        ];
        let mut labels: Vec<String> = order
            .iter()
            .filter(|(held, _, _)| *held)
            .map(|(_, mac_label, label)| if mac { *mac_label } else { *label }.to_string())
            .collect();
        labels.push(key_label(&stroke.key, platform));
        labels
    }

    /// Cap text for a gpui key name.
    pub fn key_label(key: &str, platform: Platform) -> String {
        let mac = platform == Platform::Mac;
        let named = match key {
            "enter" => Some(if mac { "↩" } else { "Enter" }),
            "escape" => Some(if mac { "⎋" } else { "Esc" }),
            "tab" => Some(if mac { "⇥" } else { "Tab" }),
            "backspace" => Some(if mac { "⌫" } else { "Backspace" }),
            "delete" => Some(if mac { "⌦" } else { "Del" }),
            "space" => Some("Space"),
            "up" => Some("↑"),
            "down" => Some("↓"),
            "left" => Some("←"),
            "right" => Some("→"),
            "home" => Some("Home"),
            "end" => Some("End"),
            "pageup" => Some("PgUp"),
            "pagedown" => Some("PgDn"),
            _ => None,
        };
        match named {
            Some(label) => label.to_string(),
            None => key.to_uppercase(),
        }
    }
}

fn cap(label: String, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    div()
        .min_w(theme.text_size(TextSize::Xs) * 1.8)
        .px_1()
        .flex()
        .justify_center()
        .rounded(theme.radius(Radius::Sm))
        .border_1()
        .border_b_2()
        .border_color(theme.colors.border_strong)
        .bg(theme.colors.surface)
        .text_size(theme.text_size(TextSize::Xs))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.colors.fg_muted)
        .child(label)
}

/// A chord sequence such as `"secondary-k secondary-s"`, each key in a cap.
#[derive(IntoElement)]
pub struct KbdCombo {
    source: SharedString,
}

impl KbdCombo {
    /// Chords separated by spaces, each in gpui key syntax.
    pub fn new(source: &str) -> Self {
        Self {
            source: SharedString::from(source.to_string()),
        }
    }
}

impl RenderOnce for KbdCombo {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let platform = cx.theme().platform;
        let strokes: Vec<Keystroke> = self
            .source
            .split_whitespace()
            .map(|source| keys::keystroke(source, platform))
            .collect();
        let subtle = cx.theme().colors.fg_subtle;
        let spelled = platform != Platform::Mac;
        div()
            .flex()
            .items_center()
            .gap_2()
            .children(strokes.iter().map(|stroke| {
                let labels = keys::keystroke_labels(stroke, platform);
                let last = labels.len().saturating_sub(1);
                div().flex().items_center().gap_0p5().children(
                    labels.into_iter().enumerate().flat_map(|(ix, label)| {
                        let mut parts = vec![cap(label, cx).into_any_element()];
                        if spelled && ix < last {
                            parts.push(div().text_color(subtle).child("+").into_any_element());
                        }
                        parts
                    }),
                )
            }))
    }
}
