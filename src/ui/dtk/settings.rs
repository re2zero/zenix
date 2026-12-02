//! The settings page's own vocabulary: a section of rows, the appearance
//! selector, and the accent picker with its hex well.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FontWeight, Hsla, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, anchored, deferred, div, prelude::*,
};

use super::buttons::SegmentedControl;
use super::forms::{Input, TextInput};
use super::icons::IconName;
use super::theme::{ActiveTheme, ControlSize, Elevation, Radius, TextSize};

/// A titled group of settings rows, with a line of context under the title.
#[derive(IntoElement)]
pub struct SettingsSection {
    title: SharedString,
    description: Option<SharedString>,
    rows: Vec<AnyElement>,
}

impl SettingsSection {
    /// A section titled `title`, with no description.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            rows: Vec::new(),
        }
    }

    /// The line of context under the title.
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// A row after the others.
    pub fn row(mut self, row: impl IntoElement) -> Self {
        self.rows.push(row.into_any_element());
        self
    }
}

impl RenderOnce for SettingsSection {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_size(theme.text_size(TextSize::Md))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.fg)
                    .child(self.title),
            )
            .children(self.description.map(|text| {
                div()
                    .text_size(theme.text_size(TextSize::Sm))
                    .text_color(theme.colors.fg_muted)
                    .child(text)
            }))
            .child(div().flex().flex_col().pt_2().children(self.rows))
    }
}

/// One setting: its name and a line on what it does, and its control at the
/// end of the line, or below them where the line is too narrow.
#[derive(IntoElement)]
pub struct SettingsRow {
    title: SharedString,
    description: Option<SharedString>,
    control: Option<AnyElement>,
}

impl SettingsRow {
    /// A row named `title`, with no description or control.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            control: None,
        }
    }

    /// The line on what it does.
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// Its control, at the end of the line.
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }
}

impl RenderOnce for SettingsRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let id = SharedString::from(format!("settings-row-{}", self.title));
        div()
            .id(id)
            .role(Role::Group)
            .aria_label(self.title.clone())
            .when_some(self.description.clone(), |row, text| {
                row.aria_description(text)
            })
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_x_4()
            .gap_y_2()
            .py_3()
            .border_b_1()
            .border_color(theme.colors.border)
            .child(
                div()
                    .flex_1()
                    .min_w(gpui::px(220.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(theme.text_size(TextSize::Sm))
                            .text_color(theme.colors.fg)
                            .child(self.title),
                    )
                    .children(self.description.map(|text| {
                        div()
                            .text_size(theme.text_size(TextSize::Xs))
                            .text_color(theme.colors.fg_muted)
                            .child(text)
                    })),
            )
            .children(self.control)
    }
}

/// How an app picks light or dark: always one, or as the system does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    /// Always light.
    Light,
    /// Always dark.
    Dark,
    /// As the system is.
    System,
}

type OnAppearance = Rc<dyn Fn(Appearance, &mut Window, &mut App)>;

/// Light, dark, or as the system does, as three segments with their icons.
#[derive(IntoElement)]
pub struct ThemeSelector {
    id: ElementId,
    appearance: Appearance,
    on_change: OnAppearance,
}

impl ThemeSelector {
    /// A selector under `id` showing `appearance`; `on_change` gets the one picked.
    pub fn new(
        id: impl Into<ElementId>,
        appearance: Appearance,
        on_change: impl Fn(Appearance, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            appearance,
            on_change: Rc::new(on_change),
        }
    }
}

impl RenderOnce for ThemeSelector {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let on_change = self.on_change;
        let selected = match self.appearance {
            Appearance::Light => "light",
            Appearance::Dark => "dark",
            Appearance::System => "system",
        };
        SegmentedControl::new(self.id, selected)
            .segment(
                "light",
                crate::i18n::t("theme.mode.light"),
                Some(IconName::Sun),
            )
            .segment(
                "dark",
                crate::i18n::t("theme.mode.dark"),
                Some(IconName::Moon),
            )
            .segment(
                "system",
                crate::i18n::t("theme.mode.system"),
                Some(IconName::Monitor),
            )
            .on_change(move |value, window, cx| {
                let picked = match value.as_ref() {
                    "light" => Appearance::Light,
                    "dark" => Appearance::Dark,
                    _ => Appearance::System,
                };
                on_change(picked, window, cx);
            })
    }
}

type OnColor = Rc<dyn Fn(Hsla, &mut Window, &mut App)>;

#[derive(Default)]
struct WellState {
    open: bool,
    anchor: gpui::Bounds<gpui::Pixels>,
}

/// An accent picked from named presets, or any color typed into the well.
#[derive(IntoElement)]
pub struct AccentColorPicker {
    id: ElementId,
    color: Hsla,
    presets: Vec<(SharedString, Hsla)>,
    on_change: OnColor,
}

impl AccentColorPicker {
    /// A picker under `id` showing `color`, offering `presets` by name.
    pub fn new(
        id: impl Into<ElementId>,
        color: impl Into<Hsla>,
        presets: impl IntoIterator<Item = (impl Into<SharedString>, impl Into<Hsla>)>,
        on_change: impl Fn(Hsla, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            color: color.into(),
            presets: presets
                .into_iter()
                .map(|(name, color)| (name.into(), color.into()))
                .collect(),
            on_change: Rc::new(on_change),
        }
    }
}

impl RenderOnce for AccentColorPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let on_change = self.on_change;
        let well = window.use_keyed_state((id.clone(), "well"), cx, |_, _| WellState::default());
        let hex = window.use_keyed_state((id.clone(), "hex"), cx, |window, cx| {
            TextInput::new(window, cx)
        });
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let (open, anchor) = {
            let state = well.read(cx);
            (state.open, state.anchor)
        };
        let swatches = self
            .presets
            .into_iter()
            .enumerate()
            .map(|(ix, (name, color))| {
                let picked = on_change.clone();
                let chosen = self.color == color;
                div()
                    .id((id.clone(), format!("swatch-{ix}")))
                    .role(Role::Button)
                    .aria_label(name.clone())
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(gpui::px(22.))
                    .rounded_full()
                    .bg(color)
                    .border_2()
                    .border_color(if chosen { colors.fg } else { colors.border })
                    .cursor_pointer()
                    .tooltip(super::primitives::Tooltip::text(name))
                    .on_click(move |_, window, cx| picked(color, window, cx))
            })
            .collect::<Vec<_>>();
        let swatch = self.color;
        let toggle = well.clone();
        let trigger = div()
            .id((id.clone(), "custom"))
            .role(Role::Button)
            .aria_label(crate::i18n::t("theme.accent.custom"))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(gpui::px(22.))
            .rounded_full()
            .bg(swatch)
            .border_2()
            .border_color(colors.border_strong)
            .cursor_pointer()
            .tooltip(super::primitives::Tooltip::text(crate::i18n::t(
                "theme.accent.custom",
            )))
            .on_click(move |_, _, cx| {
                toggle.update(cx, |state, cx| {
                    state.open = !state.open;
                    cx.notify();
                });
            })
            .child(
                gpui::canvas(
                    {
                        let anchor_well = well.clone();
                        move |bounds, _, cx| {
                            anchor_well.update(cx, |state, _| state.anchor = bounds);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
        let mut row = div()
            .id(id.clone())
            .flex()
            .items_center()
            .gap_2()
            .children(swatches)
            .child(trigger);
        if open {
            let field = hex.clone();
            let apply = on_change.clone();
            let close = well.clone();
            let close_click = close.clone();
            let panel = div()
                .id((id.clone(), "panel"))
                .flex()
                .flex_col()
                .gap_2()
                .w(gpui::px(220.))
                .p_3()
                .rounded(theme.radius(Radius::Lg))
                .border_1()
                .border_color(colors.border)
                .bg(colors.overlay)
                .shadow(theme.elevation(Elevation::Floating))
                .child(
                    div()
                        .text_size(theme.text_size(TextSize::Xs))
                        .text_color(colors.fg_muted)
                        .child(crate::i18n::t("theme.accent.hex")),
                )
                .child(Input::new(&field))
                .child(
                    super::buttons::Button::new((id, "apply"), crate::i18n::t("general.apply"))
                        .variant(super::buttons::ButtonVariant::Primary)
                        .size(ControlSize::Sm)
                        .on_click(move |_, window, cx| {
                            let text = field.read(cx).text().trim().to_owned();
                            if let Some(color) = parse_hex(&text) {
                                apply(color, window, cx);
                                close_click.update(cx, |state, cx| {
                                    state.open = false;
                                    cx.notify();
                                });
                            }
                        }),
                )
                .on_mouse_down_out(move |_, _, cx| {
                    close.update(cx, |state, cx| {
                        state.open = false;
                        cx.notify();
                    });
                });
            row = row.child(
                deferred(
                    anchored()
                        .position(anchor.bottom_left())
                        .snap_to_window_with_margin(gpui::px(8.))
                        .child(panel),
                )
                .with_priority(1),
            );
        }
        row
    }
}

/// A `#rrggbb` string as a color; anything else is nothing.
fn parse_hex(text: &str) -> Option<Hsla> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 {
        return None;
    }
    let hex = u32::from_str_radix(digits, 16).ok()?;
    Some(gpui::rgb(hex).into())
}
