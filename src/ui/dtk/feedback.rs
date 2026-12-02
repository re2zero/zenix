//! Empty states and the window's short-lived messages.

use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, ParentElement, RenderOnce,
    SharedString, Task, Window, div, prelude::*,
};

use super::buttons::{ButtonVariant, IconButton};
use super::icons::{Icon, IconName};
use super::primitives::Severity;
use super::theme::{ActiveTheme, ControlSize, Elevation, IconSize, Radius, TextSize};

/// What a view shows with nothing in it: an icon on a soft disc, a title, a
/// line of help and actions.
#[derive(IntoElement)]
pub struct EmptyState {
    icon: IconName,
    title: SharedString,
    body: Option<SharedString>,
    actions: Vec<AnyElement>,
}

impl EmptyState {
    /// An empty state that shows `icon` and `title`.
    pub fn new(
        _id: impl Into<gpui::ElementId>,
        icon: IconName,
        title: impl Into<SharedString>,
    ) -> Self {
        Self {
            icon,
            title: title.into(),
            body: None,
            actions: Vec::new(),
        }
    }

    /// A line under the title.
    pub fn body(mut self, text: impl Into<SharedString>) -> Self {
        self.body = Some(text.into());
        self
    }

    /// Adds an action under the words.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors.clone();
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .p_6()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(gpui::px(48.))
                    .rounded_full()
                    .bg(colors.sunken)
                    .child(
                        Icon::new(self.icon)
                            .size(IconSize::Xl)
                            .color(colors.fg_muted),
                    ),
            )
            .child(
                div()
                    .text_size(theme.text_size(TextSize::Lg))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.fg)
                    .child(self.title),
            )
            .when_some(self.body, |el, body| {
                el.child(
                    div()
                        .max_w(gpui::px(420.))
                        .text_center()
                        .text_size(theme.text_size(TextSize::Base))
                        .text_color(colors.fg_muted)
                        .child(body),
                )
            })
            .when(!self.actions.is_empty(), |el| {
                el.child(div().flex().items_center().gap_2().children(self.actions))
            })
    }
}

/// How long a toast stays.
const STAY: Duration = Duration::from_secs(5);
/// A toast past this many sends the oldest away.
const MOST: usize = 4;

/// A short message for a [`ToastViewport`].
#[derive(Clone)]
pub struct Toast {
    title: SharedString,
    body: Option<SharedString>,
    severity: Option<Severity>,
}

impl Toast {
    /// A toast titled `title`, gone after five seconds.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            body: None,
            severity: None,
        }
    }

    /// A line under the title.
    pub fn body(mut self, text: impl Into<SharedString>) -> Self {
        self.body = Some(text.into());
        self
    }

    /// Its severity's color and icon.
    pub fn severity(mut self, severity: Severity) -> Self {
        self.severity = Some(severity);
        self
    }
}

struct Live {
    id: u64,
    toast: Toast,
    _timer: Task<()>,
}

/// The toasts a [`ToastViewport`] shows. Keep one per window and push to it.
#[derive(Default)]
pub struct Toaster {
    live: Vec<Live>,
    next: u64,
}

impl Toaster {
    /// Shows `toast`; the id sends it away early.
    pub fn push(&mut self, toast: Toast, cx: &mut Context<Self>) -> u64 {
        let id = self.next;
        self.next += 1;
        let timer = cx.spawn(async move |toaster, cx| {
            cx.background_executor().timer(STAY).await;
            let _ = toaster.update(cx, |toaster, cx| {
                toaster.live.retain(|live| live.id != id);
                cx.notify();
            });
        });
        self.live.push(Live {
            id,
            toast,
            _timer: timer,
        });
        while self.live.len() > MOST {
            self.live.remove(0);
        }
        cx.notify();
        id
    }

    /// Sends a toast away now.
    pub fn dismiss(&mut self, id: u64, cx: &mut Context<Self>) {
        self.live.retain(|live| live.id != id);
        cx.notify();
    }
}

/// Draws the toaster's stack in the window's bottom-right corner.
#[derive(IntoElement)]
pub struct ToastViewport {
    id: gpui::ElementId,
    toaster: Entity<Toaster>,
}

impl ToastViewport {
    /// A viewport under `id` over `toaster`.
    pub fn new(id: impl Into<gpui::ElementId>, toaster: &Entity<Toaster>) -> Self {
        Self {
            id: id.into(),
            toaster: toaster.clone(),
        }
    }
}

impl RenderOnce for ToastViewport {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let toasts = self
            .toaster
            .read(cx)
            .live
            .iter()
            .map(|live| {
                let severity = live.toast.severity;
                let ink = severity
                    .map(|severity| severity.color(&colors))
                    .unwrap_or(colors.fg_muted);
                let close = self.toaster.clone();
                let id = live.id;
                div()
                    .id(("toast", id))
                    .flex()
                    .items_start()
                    .gap_2()
                    .w(gpui::px(320.))
                    .p_3()
                    .rounded(theme.radius(Radius::Lg))
                    .border_1()
                    .border_color(ink)
                    .bg(colors.overlay)
                    .shadow(theme.elevation(Elevation::Floating))
                    .child(
                        Icon::new(severity.map(|s| s.icon()).unwrap_or(IconName::Info))
                            .size(IconSize::Sm)
                            .color(ink),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(theme.text_size(TextSize::Sm))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(colors.fg)
                                    .child(live.toast.title.clone()),
                            )
                            .when_some(live.toast.body.clone(), |el, body| {
                                el.child(
                                    div()
                                        .text_size(theme.text_size(TextSize::Xs))
                                        .text_color(colors.fg_muted)
                                        .child(body),
                                )
                            }),
                    )
                    .child(
                        IconButton::new(("toast-close", id), IconName::X)
                            .variant(ButtonVariant::Ghost)
                            .size(ControlSize::Sm)
                            .on_click(move |_, _, cx| {
                                close.update(cx, |toaster, cx| toaster.dismiss(id, cx));
                            }),
                    )
            })
            .collect::<Vec<_>>();
        div()
            .id(self.id)
            .absolute()
            .right(gpui::px(12.))
            .bottom(gpui::px(12.))
            .flex()
            .flex_col()
            .gap_2()
            .children(toasts)
    }
}

/// Re-exported for callers that hold a toaster entity.
pub type ToasterEntity = Entity<Toaster>;

/// A toast's action handler.
pub type Run = Rc<dyn Fn(&mut Window, &mut App)>;
