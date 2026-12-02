//! Form controls: text fields on gpui-base's editing engine, a DTK switch, a
//! select, a checkbox, a path field and a stepper.
//!
//! [`TextInput`] is the shell's field state: an entity wrapping gpui-base's
//! [`InputState`] (selection, undo, IME and clipboard are its own) with the
//! event vocabulary the shell subscribes to ([`InputEvent`]). [`Input`] frames
//! one through DTK's `line_edit`, so a field wears the DTK palette and height.
//! [`TextArea`] is the same shape over the multi-line editing engine
//! ([`TextareaState`]), drawn bare because its owner composes the frame — the
//! conversation's composer card is one. The rest are drawn here with the same
//! palette.

use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    App, Bounds, ClickEvent, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, MouseButton, ParentElement, PathPromptOptions, Pixels, Render,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Subscription, Window,
    anchored, canvas, deferred, div, prelude::*,
};
use gpui_kit::base::input::{InputEvent as BaseEvent, InputState, Textarea, TextareaState};

use super::buttons::{Button, ButtonVariant, IconButton};
use super::icons::{Icon, IconName};
use super::primitives::tab_stop;
use super::theme::{ActiveTheme, ControlSize, IconSize, Radius, TextSize};
use super::typography::Ellipsis;

/// What a text input tells its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputEvent {
    /// The text changed.
    Changed,
    /// Enter was pressed.
    Submit,
    /// The field took focus.
    Focus,
    /// The field lost focus.
    Blur,
}

/// Editable text: one line, with selection, undo, IME and clipboard.
pub struct TextInput {
    /// The editing engine the field renders through.
    pub(crate) state: Entity<InputState>,
    /// What it shows while empty.
    placeholder: SharedString,
    /// What the engine was last told to show while empty.
    engine_placeholder: SharedString,
    /// The text last seen; reads stay in step with the engine.
    text: String,
    /// A programmatic replacement waiting for the next paint's window.
    pending: Option<SharedString>,
    /// Whether the engine masks its characters (a key field).
    masked: bool,
    /// Whether the engine was last told to mask.
    engine_masked: bool,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<InputEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextInput {
    /// An empty one-line field; a Tab stop.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| InputState::new(window, cx));
        let focus = state.read(cx).focus_handle(cx).clone();
        let subscription = cx.subscribe(
            &state,
            |this: &mut TextInput, state: Entity<InputState>, event: &BaseEvent, cx| match event {
                BaseEvent::Change => {
                    this.text = state.read(cx).value().to_string();
                    cx.emit(InputEvent::Changed);
                }
                BaseEvent::PressEnter { shift, .. } => {
                    if !shift {
                        cx.emit(InputEvent::Submit);
                    }
                }
                BaseEvent::Focus => cx.emit(InputEvent::Focus),
                BaseEvent::Blur => cx.emit(InputEvent::Blur),
            },
        );
        Self {
            state,
            placeholder: SharedString::default(),
            engine_placeholder: SharedString::default(),
            text: String::new(),
            pending: None,
            masked: false,
            engine_masked: false,
            focus,
            _subscriptions: vec![subscription],
        }
    }

    /// What it shows while empty.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Hides the characters on screen and keeps them off the clipboard.
    pub fn masked(mut self) -> Self {
        self.masked = true;
        self
    }

    /// The text as it stands.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replaces the whole text; the field shows it on its next paint.
    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        self.text = text.to_string();
        self.pending = Some(text);
        cx.notify();
    }

    /// Replaces the text now, with a window at hand: the open field shows it in
    /// this frame, not the next. Used where the field is about to be focused
    /// and read back in the same gesture (the history row's rename).
    pub(crate) fn set_text_now(
        &mut self,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text: SharedString = text.into();
        self.text = text.to_string();
        self.pending = None;
        self.state
            .update(cx, |state, cx| state.set_value(text, window, cx));
    }

    /// The field's focus handle.
    pub fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    /// The caret's box in window coordinates, once it has been painted; the
    /// IME's candidate window anchors here.
    pub fn caret_bounds(&self, cx: &App) -> Option<Bounds<Pixels>> {
        let state = self.state.read(cx);
        let cursor = state.cursor();
        state.range_to_bounds(&(cursor..cursor))
    }

    /// The editing engine, for a frame that draws it.
    pub(crate) fn state(&self) -> &Entity<InputState> {
        &self.state
    }

    /// Applies a pending replacement now that a window is at hand.
    pub(crate) fn settle(&mut self, window: &mut Window, cx: &mut App) {
        if self.masked != self.engine_masked {
            self.engine_masked = self.masked;
            let masked = self.masked;
            self.state
                .update(cx, |state, cx| state.set_masked(masked, window, cx));
        }
        let Some(text) = self.pending.take() else {
            return;
        };
        self.state
            .update(cx, |state, cx| state.set_value(text, window, cx));
    }

    /// Puts the placeholder on the engine when it differs.
    pub(crate) fn settle_placeholder(&mut self, window: &mut Window, cx: &mut App) {
        if self.engine_placeholder == self.placeholder {
            return;
        }
        let placeholder = self.placeholder.clone();
        self.engine_placeholder = placeholder.clone();
        self.state.update(cx, |state, cx| {
            state.set_placeholder(placeholder, window, cx)
        });
    }
}

/// A bare field renders as itself, so `Entity<TextInput>` can sit directly in
/// a row; adornments go through [`Input`].
impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.settle_placeholder(window, cx);
        self.settle(window, cx);
        let inner = self.state.clone();
        let field = dtk_gpui::widgets::line_edit(&inner, cx);
        let height = dtk_gpui::widgets::line_edit_height_for(cx);
        let border = cx.theme().colors.border_strong;
        gpui_kit::Styled::h(field, gpui::px(height as f32))
            .border_1()
            .border_color(border)
    }
}

/// Editable multi-line text: the same engine and event vocabulary as
/// [`TextInput`], drawn bare so the owner composes the frame around it (the
/// conversation's composer card draws its own border, radius and focus ring).
/// Enter submits when the owner asks it to; Shift-Enter keeps the line break.
pub struct TextArea {
    state: Entity<TextareaState>,
    /// What it shows while empty.
    placeholder: SharedString,
    /// What the engine was last told to show while empty.
    engine_placeholder: SharedString,
    /// The text last seen; reads stay in step with the engine.
    text: String,
    /// A programmatic replacement waiting for the next paint's window.
    pending: Option<SharedString>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<InputEvent> for TextArea {}

impl Focusable for TextArea {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextArea {
    /// An empty multi-line field; a Tab stop.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| TextareaState::new(window, cx));
        let focus = state.read(cx).focus_handle(cx).clone();
        let subscription = cx.subscribe(
            &state,
            |this: &mut TextArea, state: Entity<TextareaState>, event: &BaseEvent, cx| match event {
                BaseEvent::Change => {
                    this.text = state.read(cx).value().to_string();
                    cx.emit(InputEvent::Changed);
                }
                BaseEvent::PressEnter { shift, .. } => {
                    if !shift {
                        cx.emit(InputEvent::Submit);
                    }
                }
                BaseEvent::Focus => cx.emit(InputEvent::Focus),
                BaseEvent::Blur => cx.emit(InputEvent::Blur),
            },
        );
        Self {
            state,
            placeholder: SharedString::default(),
            engine_placeholder: SharedString::default(),
            text: String::new(),
            pending: None,
            focus,
            _subscriptions: vec![subscription],
        }
    }

    /// Grows with the content from `min_rows` through `max_rows`.
    pub fn auto_grow(self, min_rows: usize, max_rows: usize, cx: &mut Context<Self>) -> Self {
        self.state
            .update(cx, |state, cx| state.set_auto_grow(min_rows, max_rows, cx));
        self
    }

    /// Whether Enter is a submit (and Shift-Enter the line break). Off, both
    /// break the line, which is the engine's own default.
    pub fn submit_on_enter(self, submit: bool, cx: &mut Context<Self>) -> Self {
        self.state
            .update(cx, |state, cx| state.set_submit_on_enter(submit, cx));
        self
    }

    /// What it shows while empty.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// The text as it stands.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replaces the whole text; the field shows it on its next paint, with the
    /// caret at its end.
    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        self.text = text.to_string();
        self.pending = Some(text);
        cx.notify();
    }

    /// The field's focus handle.
    pub fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    /// The caret's box in window coordinates, once it has been painted; the
    /// IME's candidate window anchors here.
    pub fn caret_bounds(&self, cx: &App) -> Option<Bounds<Pixels>> {
        let state = self.state.read(cx);
        let cursor = state.cursor();
        state.range_to_bounds(&(cursor..cursor))
    }

    /// The caret as a byte offset into the text.
    pub fn cursor(&self, cx: &App) -> usize {
        self.state.read(cx).cursor()
    }

    /// Applies a pending replacement now that a window is at hand.
    pub(crate) fn settle(&mut self, window: &mut Window, cx: &mut App) {
        if self.engine_placeholder != self.placeholder {
            let placeholder = self.placeholder.clone();
            self.engine_placeholder = placeholder.clone();
            self.state.update(cx, |state, cx| {
                state.set_placeholder(placeholder, window, cx)
            });
        }
        let Some(text) = self.pending.take() else {
            return;
        };
        let end = text.len();
        self.state.update(cx, |state, cx| {
            state.set_value(text, window, cx);
            // A programmatic write leaves the multi-line engine's selection at
            // the start; the reader asked to see and continue this text, so the
            // caret goes to its end.
            state.set_selected_range(end..end, cx);
        });
    }
}

impl Render for TextArea {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.settle(window, cx);
        let state = self.state.clone();
        Textarea::new(&state)
    }
}

fn text_size(size: ControlSize) -> TextSize {
    match size {
        ControlSize::Sm => TextSize::Sm,
        ControlSize::Md => TextSize::Base,
        ControlSize::Lg => TextSize::Md,
    }
}

/// A field's frame: DTK's line edit around the editing engine, with optional
/// adornments at either end.
#[derive(IntoElement)]
pub struct Input {
    state: Entity<TextInput>,
    size: ControlSize,
    prefix: Option<gpui::AnyElement>,
    suffix: Option<gpui::AnyElement>,
    clearable: bool,
    invalid: bool,
}

impl Input {
    /// The frame around `state`.
    pub fn new(state: &Entity<TextInput>) -> Self {
        Self {
            state: state.clone(),
            size: ControlSize::default(),
            prefix: None,
            suffix: None,
            clearable: false,
            invalid: false,
        }
    }

    /// Its height and text size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Drawn inside the field, before the text.
    pub fn prefix(mut self, prefix: impl IntoElement) -> Self {
        self.prefix = Some(prefix.into_any_element());
        self
    }

    /// Drawn inside the field, after the text.
    pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
        self.suffix = Some(suffix.into_any_element());
        self
    }

    /// Offers a clear button while the field has text.
    pub fn clearable(mut self) -> Self {
        self.clearable = true;
        self
    }

    /// Paints the frame in the danger tone.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
}

impl RenderOnce for Input {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The field owns its engine; the frame only settles what a programmatic
        // write queued while no window was at hand.
        self.state.update(cx, |input, cx| {
            input.settle_placeholder(window, cx);
            input.settle(window, cx);
        });
        let inner = self.state.read(cx).state().clone();
        let mut field = dtk_gpui::widgets::line_edit(&inner, cx);
        if let Some(prefix) = self.prefix {
            field = field.prefix(prefix);
        }
        if let Some(suffix) = self.suffix {
            field = field.suffix(suffix);
        }
        if self.clearable {
            field = field.cleanable(true);
        }
        let height = dtk_gpui::widgets::line_edit_height_for(cx);
        let border = if self.invalid {
            cx.theme().colors.danger
        } else {
            cx.theme().colors.border_strong
        };
        gpui_kit::Styled::h(field, gpui::px(height as f32))
            .border_1()
            .border_color(border)
    }
}

type OnFlag = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// An on-off switch.
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    on: bool,
    label: Option<SharedString>,
    disabled: bool,
    on_change: Option<OnFlag>,
}

impl Switch {
    /// A switch under `id`, on or off.
    pub fn new(id: impl Into<ElementId>, on: bool) -> Self {
        Self {
            id: id.into(),
            on,
            label: None,
            disabled: false,
            on_change: None,
        }
    }

    /// Text beside it.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Dims it and takes no press.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Runs with the new state on each press.
    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let next = !self.on;
        let handler = self.on_change;
        let disabled = self.disabled;
        let button = dtk_gpui::widgets::SwitchButton::new(self.id)
            .checked(self.on)
            .disabled(disabled)
            .on_change(move |value, window, cx| {
                if let Some(handler) = &handler {
                    handler(*value, window, cx);
                }
            });
        match self.label {
            Some(label) => div()
                .flex()
                .items_center()
                .gap_2()
                .child(button)
                .child(label),
            None => {
                let _ = next;
                div().child(button)
            }
        }
    }
}

/// One row of a select's list.
#[derive(Clone, Debug)]
pub struct Choice {
    value: SharedString,
    label: SharedString,
    icon: Option<IconName>,
    disabled: bool,
}

impl Choice {
    /// A choice carrying `value` and showing `label`.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            icon: None,
            disabled: false,
        }
    }

    /// An icon before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Dims it and takes no press.
    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }
}

type OnValue = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

#[derive(Default)]
struct PickerState {
    open: bool,
    anchor: Bounds<Pixels>,
    highlighted: usize,
}

/// A button that opens a list and shows the one chosen.
#[derive(IntoElement)]
pub struct Select {
    id: ElementId,
    choices: Vec<Choice>,
    selected: Option<SharedString>,
    placeholder: Option<SharedString>,
    label: Option<SharedString>,
    size: ControlSize,
    disabled: bool,
    on_change: Option<OnValue>,
}

impl Select {
    /// A select under `id` over `choices`, nothing chosen.
    pub fn new(id: impl Into<ElementId>, choices: impl IntoIterator<Item = Choice>) -> Self {
        Self {
            id: id.into(),
            choices: choices.into_iter().collect(),
            selected: None,
            placeholder: None,
            label: None,
            size: ControlSize::default(),
            disabled: false,
            on_change: None,
        }
    }

    /// The name assistive technology reads; nothing is drawn.
    pub fn label(mut self, text: impl Into<SharedString>) -> Self {
        self.label = Some(text.into());
        self
    }

    /// The value chosen.
    pub fn selected(mut self, value: impl Into<SharedString>) -> Self {
        self.selected = Some(value.into());
        self
    }

    /// What it shows with nothing chosen.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = Some(text.into());
        self
    }

    /// Its height and text size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Dims it and takes no press.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Runs with the value picked.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = tab_stop(
            (self.id.clone(), "focus").into(),
            !self.disabled,
            window,
            cx,
        );
        let picker = window.use_keyed_state((self.id.clone(), "picker"), cx, |_, _| {
            PickerState::default()
        });
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let shown = self
            .selected
            .as_ref()
            .and_then(|value| self.choices.iter().find(|choice| choice.value == *value))
            .cloned();
        let placeholder = self
            .placeholder
            .clone()
            .unwrap_or_else(|| SharedString::from("…"));
        let (open, anchor, highlighted) = {
            let state = picker.read(cx);
            (state.open, state.anchor, state.highlighted)
        };
        let trigger = div()
            .id(self.id.clone())
            .role(Role::ComboBox)
            .aria_expanded(open)
            .when_some(self.label.clone(), |el, name| el.aria_label(name))
            .track_focus(&focus)
            .tab_index(0)
            .relative()
            .flex()
            .items_center()
            .gap_2()
            .h(theme.control_height(self.size))
            .px(theme.control_padding(self.size))
            .rounded(theme.radius(Radius::Md))
            .border_1()
            .border_color(if focus.is_focused(window) {
                colors.focus
            } else {
                colors.border_strong
            })
            .bg(if self.disabled {
                colors.sunken
            } else {
                colors.surface
            })
            .text_size(theme.text_size(text_size(self.size)))
            .when(!self.disabled, |el| el.cursor_pointer())
            .when(self.disabled, |el| el.opacity(0.5))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(shown.is_none(), |el| el.text_color(colors.fg_subtle))
                    .child(Ellipsis::new(
                        shown
                            .as_ref()
                            .map(|choice| choice.label.clone())
                            .unwrap_or(placeholder),
                    )),
            )
            .child(
                Icon::new(IconName::ChevronsUpDown)
                    .size(IconSize::Xs)
                    .color(colors.fg_subtle),
            )
            .child(
                canvas(
                    {
                        let anchor_picker = picker.clone();
                        move |bounds, _, cx| {
                            anchor_picker.update(cx, |state, _| state.anchor = bounds);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
        if self.disabled {
            return trigger;
        }
        let toggle = picker.clone();
        let choices = self.choices.clone();
        let keys = picker.clone();
        let rows = choices.clone();
        let trigger = trigger
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                let open = toggle.read(cx).open;
                toggle.update(cx, |state, cx| {
                    state.open = !open;
                    state.highlighted = state.highlighted.min(rows.len().saturating_sub(1));
                    cx.notify();
                });
            })
            .on_key_down({
                let choices = choices.clone();
                let enter = picker.clone();
                let pick = self.on_change.clone();
                move |event, window, cx| {
                    let key = event.keystroke.key.as_str();
                    let state = keys.read(cx);
                    let open = state.open;
                    let at = state.highlighted;
                    if !open {
                        if matches!(key, "down" | "up" | "enter" | "space") {
                            cx.stop_propagation();
                            keys.update(cx, |state, cx| {
                                state.open = true;
                                cx.notify();
                            });
                        }
                        return;
                    }
                    match key {
                        "down" => {
                            cx.stop_propagation();
                            keys.update(cx, |state, cx| {
                                state.highlighted =
                                    (state.highlighted + 1).min(choices.len().saturating_sub(1));
                                cx.notify();
                            });
                        }
                        "up" => {
                            cx.stop_propagation();
                            keys.update(cx, |state, cx| {
                                state.highlighted = state.highlighted.saturating_sub(1);
                                cx.notify();
                            });
                        }
                        "enter" | "space" => {
                            cx.stop_propagation();
                            if let Some(choice) = choices.get(at)
                                && !choice.disabled
                            {
                                let value = choice.value.clone();
                                enter.update(cx, |state, cx| {
                                    state.open = false;
                                    cx.notify();
                                });
                                if let Some(pick) = &pick {
                                    pick(&value, window, cx);
                                }
                            }
                        }
                        "escape" => {
                            cx.stop_propagation();
                            keys.update(cx, |state, cx| {
                                state.open = false;
                                cx.notify();
                            });
                        }
                        _ => {}
                    }
                }
            });
        if !open {
            return trigger;
        }
        let list_base = self.id.clone();
        let list_rows = self.choices.into_iter().enumerate().map(|(ix, choice)| {
            let checked = Some(&choice.value) == self.selected.as_ref();
            let fg = if checked { colors.fg } else { colors.fg_muted };
            let (id, picker, pick) = (self.id.clone(), picker.clone(), self.on_change.clone());
            let value = choice.value.clone();
            div()
                .id((id, format!("row-{ix}")))
                .role(Role::ListBoxOption)
                .aria_selected(checked)
                .flex()
                .items_center()
                .gap_2()
                .h(theme.control_height(ControlSize::Md))
                .px(theme.control_padding(ControlSize::Md))
                .rounded(theme.radius(Radius::Sm))
                .text_size(theme.text_size(TextSize::Base))
                .text_color(fg)
                .when(ix == highlighted, |el| el.bg(colors.hover))
                .when(checked, |el| el.bg(colors.selection))
                .when(choice.disabled, |el| el.opacity(0.45))
                .when_some(choice.icon, |el, icon| {
                    el.child(Icon::new(icon).size(IconSize::Sm).color(fg))
                })
                .child(Ellipsis::new(choice.label))
                .when(checked, |el| {
                    el.child(
                        div().ml_auto().child(
                            Icon::new(IconName::Check)
                                .size(IconSize::Xs)
                                .color(colors.accent),
                        ),
                    )
                })
                .when(!choice.disabled, |el| {
                    el.cursor_pointer()
                        .hover(|style| style.bg(colors.active))
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            picker.update(cx, |state, cx| {
                                state.open = false;
                                cx.notify();
                            });
                            if let Some(pick) = &pick {
                                pick(&value, window, cx);
                            }
                        })
                })
        });
        let list = div()
            .id((list_base, "list"))
            .flex()
            .flex_col()
            .gap_0p5()
            .min_w(anchor.size.width)
            .max_w(window.viewport_size().width - gpui::px(16.))
            .max_h(gpui::px(280.))
            .overflow_y_scroll()
            .p_1()
            .rounded(theme.radius(Radius::Lg))
            .border_1()
            .border_color(colors.border)
            .bg(colors.overlay)
            .shadow(theme.elevation(super::theme::Elevation::Floating))
            .children(list_rows)
            .on_mouse_down_out({
                let close = picker.clone();
                move |_, _, cx| {
                    close.update(cx, |state, cx| {
                        state.open = false;
                        cx.notify();
                    });
                }
            });
        trigger.child(
            deferred(
                anchored()
                    .position(anchor.bottom_left())
                    .snap_to_window_with_margin(gpui::px(8.))
                    .child(list),
            )
            .with_priority(1),
        )
    }
}

type OnChoose = Rc<dyn Fn(PathBuf, &mut Window, &mut App)>;

/// Opens the system's file dialog; `then` gets the chosen paths back in the window.
pub fn choose(
    what: SharedString,
    options: PathPromptOptions,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(Vec<PathBuf>, &mut Window, &mut App) + 'static,
) {
    let chosen = cx.prompt_for_paths(options);
    window
        .spawn(cx, async move |cx| {
            let paths = match chosen.await {
                Ok(Ok(Some(paths))) => paths,
                Ok(Ok(None)) | Ok(Err(_)) | Err(_) => return,
            };
            if paths.is_empty() {
                return;
            }
            if let Err(error) = cx.update(|window, cx| then(paths, window, cx)) {
                tracing::error!(%error, "{what}: window closed first");
            }
        })
        .detach();
}

/// A path field with Browse, which opens the system's file dialog.
#[derive(IntoElement)]
pub struct PathInput {
    id: ElementId,
    state: Entity<TextInput>,
    directories: bool,
    on_choose: Option<OnChoose>,
}

impl PathInput {
    /// A field under `id` over `state`, with Browse for files.
    pub fn new(id: impl Into<ElementId>, state: &Entity<TextInput>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            directories: false,
            on_choose: None,
        }
    }

    /// Hands the chosen path whole to `handler`, not the field.
    pub fn on_choose(mut self, handler: impl Fn(PathBuf, &mut Window, &mut App) + 'static) -> Self {
        self.on_choose = Some(Rc::new(handler));
        self
    }

    /// Chooses folders instead of files.
    pub fn directories(mut self) -> Self {
        self.directories = true;
        self
    }
}

impl RenderOnce for PathInput {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let subtle = cx.theme().colors.fg_subtle;
        let (state, directories, on_choose) =
            (self.state.clone(), self.directories, self.on_choose);
        let icon = if directories {
            IconName::Folder
        } else {
            IconName::File
        };
        Input::new(&self.state)
            .prefix(Icon::new(icon).size(IconSize::Sm).color(subtle))
            .suffix(
                Button::new(self.id, SharedString::from("…"))
                    .size(ControlSize::Sm)
                    .variant(ButtonVariant::Ghost)
                    .on_click(move |_, window, cx| {
                        let (state, on_choose) = (state.clone(), on_choose.clone());
                        let options = PathPromptOptions {
                            files: !directories,
                            directories,
                            multiple: false,
                            prompt: None,
                        };
                        choose(
                            SharedString::from("path input"),
                            options,
                            window,
                            cx,
                            move |paths, window, cx| {
                                let Some(path) = paths.first() else {
                                    return;
                                };
                                let text = path.to_string_lossy().to_string();
                                state.update(cx, |input, cx| input.set_text(text, cx));
                                if let Some(on_choose) = &on_choose {
                                    on_choose(path.clone(), window, cx);
                                }
                            },
                        );
                    }),
            )
    }
}

type OnNumber = Rc<dyn Fn(f64, &mut Window, &mut App)>;

/// Minus and plus around a number that cannot be typed.
#[derive(IntoElement)]
pub struct Stepper {
    id: ElementId,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    precision: usize,
    on_change: Option<OnNumber>,
}

impl Stepper {
    /// Minus and plus around `value` under `id`, unbounded, in steps of 1.
    pub fn new(id: impl Into<ElementId>, value: f64) -> Self {
        Self {
            id: id.into(),
            value,
            min: f64::MIN,
            max: f64::MAX,
            step: 1.0,
            precision: 0,
            on_change: None,
        }
    }

    /// Its least and greatest value.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    /// How far a press moves it.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// Decimal places shown.
    pub fn precision(mut self, places: usize) -> Self {
        self.precision = places;
        self
    }

    /// Runs with each new value.
    pub fn on_change(mut self, handler: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Stepper {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (value, min, max) = (self.value, self.min, self.max);
        let nudge = |by: f64| {
            let (id, on_change) = (self.id.clone(), self.on_change.clone());
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                let next = (value + by).clamp(min, max);
                tracing::debug!("stepper {id:?}: {next}");
                if let Some(on_change) = &on_change {
                    on_change(next, window, cx);
                }
            }
        };
        div()
            .flex()
            .items_center()
            .h(theme.control_height(ControlSize::Md))
            .p_0p5()
            .rounded(theme.radius(Radius::Md))
            .border_1()
            .border_color(theme.colors.border_strong)
            .bg(theme.colors.surface)
            .child(
                IconButton::new((self.id.clone(), "less"), IconName::Minus)
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Sm)
                    .disabled(value <= min)
                    .on_click(nudge(-self.step)),
            )
            .child(
                div()
                    .min_w(theme.control_height(ControlSize::Md))
                    .text_center()
                    .text_size(theme.text_size(TextSize::Base))
                    .text_color(theme.colors.fg)
                    .child(format!("{value:.precision$}", precision = self.precision)),
            )
            .child(
                IconButton::new((self.id.clone(), "more"), IconName::Plus)
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Sm)
                    .disabled(value >= max)
                    .on_click(nudge(self.step)),
            )
    }
}

type OnFlagCheck = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// A box that is on or off, with an optional label beside it.
#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    on: bool,
    label: Option<SharedString>,
    disabled: bool,
    on_change: Option<OnFlagCheck>,
}

impl Checkbox {
    /// A box under `id`, on or off.
    pub fn new(id: impl Into<ElementId>, on: bool) -> Self {
        Self {
            id: id.into(),
            on,
            label: None,
            disabled: false,
            on_change: None,
        }
    }

    /// Text beside the box; a press on it toggles too.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Dims it and takes no press.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Runs with the new state on each press.
    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let handler = self.on_change;
        let box_ = dtk_gpui::widgets::CheckBox::new(self.id)
            .checked(self.on)
            .disabled(self.disabled)
            .on_change(move |value, window, cx| {
                if let Some(handler) = &handler {
                    handler(*value, window, cx);
                }
            });
        match self.label {
            Some(label) => box_.label(label),
            None => box_,
        }
    }
}
