//! The command palette: a query field over grouped rows, with the recency
//! group leading while the query is empty.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FontWeight, IntoElement, MouseButton, ParentElement, RenderOnce,
    Role, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::*,
};

use super::forms::{Input, TextInput};
use super::icons::{Icon, IconName};
use super::layout::ScrollArea;
use super::primitives::{Backdrop, FocusScope, give_back, take_focus};
use super::theme::{ActiveTheme, ControlSize, Elevation, IconSize, Radius, TextSize};
use super::typography::{Ellipsis, KbdCombo};

/// One row a palette can run.
#[derive(Clone, Debug)]
pub struct Command {
    /// What a run reports.
    pub value: SharedString,
    /// What the row shows.
    pub label: SharedString,
    /// An icon before the label.
    pub icon: Option<IconName>,
    /// A keystroke shown at the row's end, in gpui key syntax.
    pub keys: Option<SharedString>,
}

impl Command {
    /// A command whose value is `value` and whose text is `label`.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            icon: None,
            keys: None,
        }
    }

    /// An icon before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Its chord in gpui key syntax, such as `"secondary-shift-p"`.
    pub fn keys(mut self, keys: impl Into<SharedString>) -> Self {
        self.keys = Some(keys.into());
        self
    }
}

struct Group {
    title: SharedString,
    rows: Vec<Command>,
}

type OnValue = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type Run = Rc<dyn Fn(&mut Window, &mut App)>;
type Pick = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type Step = Rc<dyn Fn(isize, &mut App)>;

#[derive(Default)]
struct Cursor {
    at: usize,
    query: Option<String>,
}

/// Commands in groups. Recent ones lead while the query is empty; a query
/// keeps the rows whose label contains it, case-insensitively.
#[derive(IntoElement)]
pub struct CommandPalette {
    id: ElementId,
    groups: Vec<Group>,
    recent: Vec<SharedString>,
    on_run: Option<OnValue>,
    on_close: Run,
}

impl CommandPalette {
    /// Render it while open; `on_close` runs on Escape, a click outside, or a run.
    pub fn new(
        id: impl Into<ElementId>,
        on_close: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            groups: Vec::new(),
            recent: Vec::new(),
            on_run: None,
            on_close: Rc::new(on_close),
        }
    }

    /// Adds a group titled `title`.
    pub fn group(
        mut self,
        title: impl Into<SharedString>,
        commands: impl IntoIterator<Item = Command>,
    ) -> Self {
        self.groups.push(Group {
            title: title.into(),
            rows: commands.into_iter().collect(),
        });
        self
    }

    /// Values of recent commands, newest first.
    pub fn recent(mut self, values: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.recent = values.into_iter().map(Into::into).collect();
        self
    }

    /// Runs with the value of the command run.
    pub fn on_run(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_run = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for CommandPalette {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let input = window.use_keyed_state((self.id.clone(), "query"), cx, |window, cx| {
            TextInput::new(window, cx)
        });
        let cursor =
            window.use_keyed_state((self.id.clone(), "cursor"), cx, |_, _| Cursor::default());
        let takeover = take_focus((self.id.clone(), "takeover"), window, cx);
        let scope = takeover.read(cx).focus.clone();
        if scope.is_focused(window) {
            let handle = input.read(cx).focus().clone();
            window.focus(&handle, cx);
        }
        let close = self.on_close.clone();
        let close: Run = Rc::new(move |window, cx| {
            give_back(&takeover, window, cx);
            close(window, cx);
        });
        let text = input.read(cx).text().to_string();
        let query = text.trim().to_lowercase();
        if cursor.read(cx).query.as_deref() != Some(text.as_str()) {
            cursor.update(cx, |cursor, _| {
                cursor.at = 0;
                cursor.query = Some(text);
            });
        }
        // Rows: recents first while the query is empty, then every group.
        let mut rows: Vec<Command> = Vec::new();
        let mut heads: Vec<(SharedString, usize)> = Vec::new();
        let find = |value: &SharedString| {
            self.groups
                .iter()
                .flat_map(|group| group.rows.iter())
                .find(|command| command.value == *value)
                .cloned()
        };
        if query.is_empty() {
            let recent: Vec<Command> = self.recent.iter().filter_map(find).collect();
            if !recent.is_empty() {
                heads.push((SharedString::from("recent"), rows.len()));
                rows.extend(recent);
            }
            for group in &self.groups {
                let fresh: Vec<Command> = group
                    .rows
                    .iter()
                    .filter(|command| !self.recent.contains(&command.value))
                    .cloned()
                    .collect();
                if !fresh.is_empty() {
                    heads.push((group.title.clone(), rows.len()));
                    rows.extend(fresh);
                }
            }
        } else {
            for group in &self.groups {
                let fits: Vec<Command> = group
                    .rows
                    .iter()
                    .filter(|command| command.label.to_lowercase().contains(&query))
                    .cloned()
                    .collect();
                if !fits.is_empty() {
                    heads.push((group.title.clone(), rows.len()));
                    rows.extend(fits);
                }
            }
        }
        let count = rows.len();
        let at = cursor.read(cx).at.min(count.saturating_sub(1));
        let pick: Pick = {
            let (on_run, close, rows) = (self.on_run.clone(), close.clone(), rows.clone());
            Rc::new(move |ix, window, cx| {
                let Some(command) = rows.get(ix) else {
                    return;
                };
                let value = command.value.clone();
                close(window, cx);
                if let Some(on_run) = &on_run {
                    on_run(&value, window, cx);
                }
            })
        };
        let go: Step = {
            let cursor = cursor.clone();
            Rc::new(move |by: isize, cx: &mut App| {
                if count == 0 {
                    return;
                }
                cursor.update(cx, |cursor, cx| {
                    let at = cursor.at.min(count - 1) as isize;
                    cursor.at = (at + by).rem_euclid(count as isize) as usize;
                    cx.notify();
                });
            })
        };
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let mut children: Vec<AnyElement> = Vec::with_capacity(count + heads.len());
        let mut next_head = heads.into_iter().peekable();
        for (ix, command) in rows.iter().enumerate() {
            while let Some((title, head)) = next_head.peek() {
                if *head == ix {
                    children.push(
                        div()
                            .px_2()
                            .pt_3()
                            .pb_1()
                            .text_size(theme.text_size(TextSize::Xs))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(colors.fg_subtle)
                            .child(title.clone())
                            .into_any_element(),
                    );
                    next_head.next();
                } else {
                    break;
                }
            }
            let (here, pick, hover) = (ix, pick.clone(), cursor.clone());
            children.push(
                div()
                    .id(("row", ix))
                    .role(Role::ListBoxOption)
                    .aria_selected(ix == at)
                    .aria_label(command.label.clone())
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_3()
                    .h(theme.control_height(ControlSize::Lg))
                    .px_2()
                    .rounded(theme.radius(Radius::Md))
                    .when(ix == at, |row| row.bg(colors.hover))
                    .cursor_pointer()
                    .on_mouse_move(move |_, _, cx| {
                        if hover.read(cx).at != here {
                            hover.update(cx, |cursor, cx| {
                                cursor.at = here;
                                cx.notify();
                            });
                        }
                    })
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        pick(here, window, cx);
                    })
                    .when_some(command.icon, |line, icon| {
                        line.child(Icon::new(icon).size(IconSize::Sm).color(colors.fg_muted))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap_2()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(
                                div()
                                    .flex_none()
                                    .child(Ellipsis::new(command.label.clone())),
                            ),
                    )
                    .when_some(command.keys.clone(), |line, keys| {
                        line.child(div().flex_none().child(KbdCombo::new(&keys)))
                    })
                    .into_any_element(),
            );
        }
        let (up, down) = (go.clone(), go);
        let (enter, chosen) = (pick, cursor.clone());
        let escaped = close.clone();
        let card = div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .w(gpui::px(680.))
            .h(gpui::px(560.))
            .rounded(theme.radius(Radius::Xl))
            .bg(colors.overlay)
            .border_1()
            .border_color(colors.border)
            .shadow(theme.elevation(Elevation::Modal))
            .text_size(theme.text_size(TextSize::Sm))
            .text_color(colors.fg)
            .capture_action(move |_: &gpui_kit::base::input::MoveUp, _, cx| {
                cx.stop_propagation();
                up(-1, cx);
            })
            .capture_action(move |_: &gpui_kit::base::input::MoveDown, _, cx| {
                cx.stop_propagation();
                down(1, cx);
            })
            .on_key_down(
                move |event, window, cx| match event.keystroke.key.as_str() {
                    "enter" => {
                        cx.stop_propagation();
                        if count > 0 {
                            enter(chosen.read(cx).at.min(count - 1), window, cx);
                        }
                    }
                    "escape" => {
                        cx.stop_propagation();
                        escaped(window, cx);
                    }
                    _ => {}
                },
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(colors.border)
                    .text_size(theme.text_size(TextSize::Md))
                    .child(
                        Icon::new(IconName::Search)
                            .size(IconSize::Sm)
                            .color(colors.fg_subtle),
                    )
                    .child(div().flex_1().min_w_0().child(Input::new(&input))),
            )
            .child(
                div().flex().flex_col().flex_1().min_h_0().p_2().child(
                    ScrollArea::new((self.id, "list"))
                        .vertical()
                        .size_full()
                        .children(children)
                        .when(count == 0, |list| {
                            list.child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .items_center()
                                    .justify_center()
                                    .text_color(colors.fg_subtle)
                                    .child(SharedString::from("…")),
                            )
                        }),
                ),
            );
        Backdrop::new("palette-scrim")
            .on_dismiss({
                let close = close.clone();
                move |window, cx| close(window, cx)
            })
            .child(FocusScope::new(&scope).trap().child(div().child(card)))
    }
}
