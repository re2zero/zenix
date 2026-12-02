//! Buttons: a labeled button, a square icon button, and a segmented control.
//!
//! The shapes are DTK's (frame radius, control heights from the size mode,
//! the highlight as the one suggest color); the variants keep the shell's
//! vocabulary so a call site reads as it did before the re-shell.

use std::rc::Rc;

use gpui::{
    App, ClickEvent, ElementId, FocusHandle, FontWeight, Hsla, IntoElement, MouseButton,
    RenderOnce, Role, SharedString, Window, div, prelude::*, transparent_black,
};

use super::icons::{Icon, IconName};
use super::primitives::{FocusRing, Tooltip};
use super::theme::{ActiveTheme, ControlSize, Elevation, IconSize, Palette, Radius, TextSize};
use super::typography::{Ellipsis, keys};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// A button's look, from the filled accent to a bare link.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    /// Filled with the accent; the one action a view leads with.
    Primary,
    /// On the surface with a hairline border.
    #[default]
    Secondary,
    /// A strong border and no fill.
    Outline,
    /// No fill and no border until hovered.
    Ghost,
    /// A faint fill and no border.
    Subtle,
    /// Confirms a gain; green.
    Success,
    /// Destroys or removes; red.
    Danger,
    /// Text in the link color, nothing around it.
    Link,
}

struct Tone {
    bg: Hsla,
    hover: Hsla,
    pressed: Hsla,
    fg: Hsla,
    border: Hsla,
}

fn tone(variant: ButtonVariant, colors: &Palette) -> Tone {
    let clear = transparent_black();
    match variant {
        ButtonVariant::Primary => Tone {
            bg: colors.accent,
            hover: colors.accent_hover,
            pressed: colors.accent_hover,
            fg: colors.on_accent,
            border: clear,
        },
        ButtonVariant::Secondary => Tone {
            bg: colors.surface,
            hover: colors.hover,
            pressed: colors.active,
            fg: colors.fg,
            border: colors.border,
        },
        ButtonVariant::Outline => Tone {
            bg: clear,
            hover: colors.hover,
            pressed: colors.active,
            fg: colors.fg,
            border: colors.border_strong,
        },
        ButtonVariant::Ghost => Tone {
            bg: clear,
            hover: colors.hover,
            pressed: colors.active,
            fg: colors.fg,
            border: clear,
        },
        ButtonVariant::Subtle => Tone {
            bg: colors.hover,
            hover: colors.active,
            pressed: colors.active,
            fg: colors.fg,
            border: clear,
        },
        ButtonVariant::Success => Tone {
            bg: colors.success,
            hover: colors.success,
            pressed: colors.success,
            fg: colors.on_accent,
            border: clear,
        },
        ButtonVariant::Danger => Tone {
            bg: colors.danger,
            hover: colors.danger,
            pressed: colors.danger,
            fg: colors.on_accent,
            border: clear,
        },
        ButtonVariant::Link => Tone {
            bg: clear,
            hover: clear,
            pressed: clear,
            fg: colors.link,
            border: clear,
        },
    }
}

fn label_size(size: ControlSize) -> (TextSize, IconSize) {
    match size {
        ControlSize::Sm => (TextSize::Sm, IconSize::Xs),
        ControlSize::Md => (TextSize::Base, IconSize::Sm),
        ControlSize::Lg => (TextSize::Md, IconSize::Md),
    }
}

/// A pressable button: a label, an icon at either end, a shortcut hint.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    trailing_icon: Option<IconName>,
    shortcut: Option<SharedString>,
    variant: ButtonVariant,
    size: ControlSize,
    disabled: bool,
    loading: bool,
    full_width: bool,
    focus: Option<FocusHandle>,
    on_click: Option<ClickHandler>,
}

impl Button {
    /// A secondary button under `id` that reads `label`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            trailing_icon: None,
            shortcut: None,
            variant: ButtonVariant::default(),
            size: ControlSize::default(),
            disabled: false,
            loading: false,
            full_width: false,
            focus: None,
            on_click: None,
        }
    }

    /// Its look.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Turns it primary.
    pub fn primary(self) -> Self {
        self.variant(ButtonVariant::Primary)
    }

    /// Its height and text size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// An icon before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// An icon after the label.
    pub fn trailing_icon(mut self, icon: IconName) -> Self {
        self.trailing_icon = Some(icon);
        self
    }

    /// Shows the keystroke that also runs it, e.g. `"secondary-s"`.
    pub fn shortcut(mut self, keystroke: &str) -> Self {
        self.shortcut = Some(SharedString::from(keystroke.to_string()));
        self
    }

    /// Takes focus through the owner's handle.
    pub fn focus_handle(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }

    /// Dims it and takes no press.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Spins in place of its content and ignores presses.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Stretches it across its container.
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    /// Runs on a press, or on Enter or Space released while focused.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let tone = tone(self.variant, &theme.colors);
        let (text, icon_size) = label_size(self.size);
        let link = self.variant == ButtonVariant::Link;
        let icon = |name| Icon::new(name).size(icon_size).color(tone.fg);
        let radius = theme.radius(Radius::Md);
        let platform = theme.platform;
        let hint = self.shortcut.as_ref().map(|source| {
            keys::keystroke_labels(&keys::keystroke(source, platform), platform).join("+")
        });
        let label = self.label.clone();
        let parts = div()
            .flex()
            .min_w_0()
            .items_center()
            .gap_1p5()
            .when_some(self.icon, |el, name| el.child(icon(name)))
            .when(!label.is_empty(), |el| {
                el.child(div().min_w_0().child(Ellipsis::new(label.clone())))
            })
            .when_some(self.trailing_icon, |el, name| el.child(icon(name)))
            .when_some(hint, |el, hint| {
                el.child(
                    div()
                        .pl_1()
                        .font_weight(FontWeight::NORMAL)
                        .text_color(tone.fg.opacity(0.55))
                        .child(hint),
                )
            });
        let spinner_id = (self.id.clone(), "spinner");
        div()
            .id(self.id)
            .role(Role::Button)
            .when(!label.is_empty(), |el| el.aria_label(label))
            .flex()
            .flex_grow_0()
            .flex_shrink_1()
            .min_w_0()
            .items_center()
            .justify_center()
            .gap_1p5()
            .h(theme.control_height(self.size))
            .when(!link, |el| el.px(theme.control_padding(self.size)))
            .border_1()
            .border_color(tone.border)
            .rounded(radius)
            .text_size(theme.text_size(text))
            .font_weight(FontWeight::MEDIUM)
            .text_color(tone.fg)
            .bg(tone.bg)
            .when(self.full_width, |el| el.w_full())
            .map(|el| {
                if !self.loading {
                    return el.child(parts);
                }
                el.relative().child(parts.invisible()).child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            dtk_gpui::widgets::Spinner::new(spinner_id)
                                .size(16.0)
                                .running(true),
                        ),
                )
            })
            .map(|el| {
                if self.disabled {
                    return el.opacity(0.45).cursor_not_allowed();
                }
                let el = match &self.focus {
                    Some(handle) => el.track_focus(handle),
                    None => el.tab_index(0),
                };
                if self.loading {
                    return el
                        .focus_ring(cx)
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default());
                }
                el.cursor_pointer()
                    .hover(|style| {
                        let style = style.bg(tone.hover);
                        if link { style.underline() } else { style }
                    })
                    .active(|style| style.bg(tone.pressed))
                    .focus_ring(cx)
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .when_some(self.on_click, |el, handler| el.on_click(handler))
            })
    }
}

/// Square button holding one icon.
#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    icon: IconName,
    variant: ButtonVariant,
    size: ControlSize,
    disabled: bool,
    tooltip: Option<SharedString>,
    on_click: Option<ClickHandler>,
}

impl IconButton {
    /// A ghost button under `id` that shows `icon`; `tooltip` names it.
    pub fn new(id: impl Into<ElementId>, icon: IconName) -> Self {
        Self {
            id: id.into(),
            icon,
            variant: ButtonVariant::Ghost,
            size: ControlSize::default(),
            disabled: false,
            tooltip: None,
            on_click: None,
        }
    }

    /// Its look.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Its height and icon size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Dims it and takes no press.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Names what the icon does, on hover and to readers.
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Runs on a press, or on Enter or Space released while focused.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let tone = tone(self.variant, &theme.colors);
        let (_, icon_size) = label_size(self.size);
        let side = theme.control_height(self.size);
        div()
            .id(self.id)
            .role(Role::Button)
            .when_some(self.tooltip.clone(), |el, name| el.aria_label(name))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(side)
            .rounded(theme.radius(Radius::Md))
            .bg(tone.bg)
            .border_1()
            .border_color(tone.border)
            .child(Icon::new(self.icon).size(icon_size).color(tone.fg))
            .when_some(self.tooltip, |el, text| el.tooltip(Tooltip::text(text)))
            .map(|el| {
                if self.disabled {
                    return el.opacity(0.45).cursor_not_allowed();
                }
                el.cursor_pointer()
                    .tab_index(0)
                    .hover(|style| style.bg(tone.hover))
                    .active(|style| style.bg(tone.pressed))
                    .focus_ring(cx)
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .when_some(self.on_click, |el, handler| el.on_click(handler))
            })
    }
}

type OnChange = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// Mutually exclusive segments; the chosen one sits on a raised thumb.
#[derive(IntoElement)]
pub struct SegmentedControl {
    id: ElementId,
    segments: Vec<(SharedString, SharedString, Option<IconName>)>,
    selected: SharedString,
    size: ControlSize,
    on_change: Option<OnChange>,
}

impl SegmentedControl {
    /// A control under `id` with `selected` chosen.
    pub fn new(id: impl Into<ElementId>, selected: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            segments: Vec::new(),
            selected: selected.into(),
            size: ControlSize::default(),
            on_change: None,
        }
    }

    /// Adds a segment: its `value`, `label` and an optional icon.
    pub fn segment(
        mut self,
        value: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: Option<IconName>,
    ) -> Self {
        self.segments.push((value.into(), label.into(), icon));
        self
    }

    /// Its height and text size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Runs with the value of the segment pressed.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for SegmentedControl {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let (text, icon_size) = label_size(self.size);
        let base = self.id.clone();
        div()
            .id(self.id)
            .flex()
            .items_center()
            .gap_0p5()
            .p_0p5()
            .h(theme.control_height(self.size))
            .rounded(theme.radius(Radius::Md))
            .bg(colors.sunken)
            .border_1()
            .border_color(colors.border)
            .children(
                self.segments
                    .into_iter()
                    .enumerate()
                    .map(|(ix, (value, label, icon))| {
                        let on = value == self.selected;
                        let fg = if on { colors.fg } else { colors.fg_muted };
                        let change = self.on_change.clone();
                        let pressed = value.clone();
                        div()
                            .id((base.clone(), ix.to_string()))
                            .role(Role::RadioButton)
                            .aria_toggled(on.into())
                            .flex()
                            .flex_auto()
                            .min_w_0()
                            .items_center()
                            .justify_center()
                            .gap_1p5()
                            .h(theme.control_height(self.size))
                            .px(theme.control_padding(self.size))
                            .rounded(theme.radius(Radius::Sm))
                            .text_size(theme.text_size(text))
                            .font_weight(if on {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(fg)
                            .when(on, |el| {
                                el.bg(colors.surface)
                                    .border_1()
                                    .border_color(colors.border)
                                    .shadow(theme.elevation(Elevation::Raised))
                            })
                            .when_some(icon, |el, icon| {
                                el.child(Icon::new(icon).size(icon_size).color(fg))
                            })
                            .when(!label.is_empty(), |el| el.child(Ellipsis::new(label)))
                            .cursor_pointer()
                            .tab_index(0)
                            .hover(|style| style.bg(colors.hover))
                            .focus_ring(cx)
                            .when_some(change, |el, change| {
                                el.on_click(move |_, window, cx| change(&pressed, window, cx))
                            })
                    }),
            )
    }
}
