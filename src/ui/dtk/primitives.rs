//! The overlay and focus primitives every raised surface is built from: a
//! scrim, a focus scope that traps Tab, the focus takeover a dialog borrows,
//! and the small chevron/severity vocabulary rows use.

use std::f32::consts::FRAC_PI_2;

use gpui::{
    AnyElement, AnyView, App, Div, ElementId, Entity, FocusHandle, Global, Hsla,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Subscription, WeakEntity,
    Window, actions, div, prelude::*, radians,
};

/// The icon vocabulary rides with the primitives, at the path the shell's
/// rows have always imported it from.
pub use super::icons::{Icon, IconName};
use super::theme::{ActiveTheme, IconSize, Palette, Radius, TextSize};

actions!(
    zenix_ui,
    [
        /// Moves focus to the next Tab stop.
        FocusNext,
        /// Moves focus to the previous Tab stop.
        FocusPrev
    ]
);

/// The key context of every `FocusScope`; Tab and Shift-Tab bind under it.
pub(crate) const CONTEXT: &str = "ZenixFocus";

/// Binds the scope's Tab handling. Called once by the shell's init.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        gpui::KeyBinding::new("tab", FocusNext, Some(CONTEXT)),
        gpui::KeyBinding::new("shift-tab", FocusPrev, Some(CONTEXT)),
    ]);
}

/// Focus-colored border while focused. Give the element a 1px border.
pub trait FocusRing: InteractiveElement + Sized {
    /// Turns the border focus-colored while focused.
    fn focus_ring(self, cx: &App) -> Self {
        let ring = cx.theme().colors.focus;
        self.focus(move |style| style.border_color(ring))
    }
}

impl<E: InteractiveElement> FocusRing for E {}

/// Owns Tab and Shift-Tab for its subtree. `trap` keeps focus inside.
#[derive(IntoElement)]
pub struct FocusScope {
    base: Div,
    handle: FocusHandle,
    trap: bool,
    node: Option<Node>,
}

/// What assistive technology reads when the scope itself holds focus.
struct Node {
    id: ElementId,
    role: Role,
    label: SharedString,
    description: Option<SharedString>,
}

impl FocusScope {
    /// A scope that tracks `handle` and owns Tab inside it.
    pub fn new(handle: &FocusHandle) -> Self {
        Self {
            base: div().key_context(CONTEXT).track_focus(handle),
            handle: handle.clone(),
            trap: false,
            node: None,
        }
    }

    /// Reads as `role` named `label` while it holds focus.
    pub fn node(
        mut self,
        id: impl Into<ElementId>,
        role: Role,
        label: impl Into<SharedString>,
        description: Option<SharedString>,
    ) -> Self {
        self.node = Some(Node {
            id: id.into(),
            role,
            label: label.into(),
            description,
        });
        self
    }

    /// Keeps Tab and Shift-Tab inside, as a dialog does.
    pub fn trap(mut self) -> Self {
        self.trap = true;
        self
    }
}

impl Styled for FocusScope {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl ParentElement for FocusScope {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.base.extend(elements);
    }
}

impl RenderOnce for FocusScope {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let (next, prev) = (self.handle.clone(), self.handle);
        let trap = self.trap;
        let base = self
            .base
            .on_action(move |_: &FocusNext, window, cx| step(&next, trap, true, window, cx))
            .on_action(move |_: &FocusPrev, window, cx| step(&prev, trap, false, window, cx));
        match self.node {
            Some(node) => base
                .id(node.id)
                .role(node.role)
                .aria_label(node.label)
                .when_some(node.description, |scope, text| scope.aria_description(text))
                .into_any_element(),
            None => base.into_any_element(),
        }
    }
}

fn step(scope: &FocusHandle, trap: bool, forward: bool, window: &mut Window, cx: &mut App) {
    let advance = |window: &mut Window, cx: &mut App| {
        if forward {
            window.focus_next(cx)
        } else {
            window.focus_prev(cx)
        }
    };
    if !trap {
        advance(window, cx);
        return;
    }
    let origin = window.focused(cx);
    let mut first = None;
    loop {
        advance(window, cx);
        let focused = window.focused(cx);
        if scope.contains_focused(window, cx) && focused.as_ref() != Some(scope) {
            return;
        }
        if focused.is_none() || focused == origin || (first.is_some() && focused == first) {
            break;
        }
        if first.is_none() {
            first = focused;
        }
    }
    if let Some(origin) = origin {
        window.focus(&origin, cx);
    }
}

/// Overlays holding focus: their focus and the prior one.
#[derive(Default)]
struct Holders(Vec<Holder>);

struct Holder {
    takeover: WeakEntity<Takeover>,
    focus: FocusHandle,
}

impl Global for Holders {}

/// Focus an overlay holds while open, and what it held before.
#[doc(hidden)]
pub struct Takeover {
    pub focus: FocusHandle,
    previous: Option<FocusHandle>,
    taken: bool,
    returned: bool,
    _lost: Subscription,
}

/// Keyed focus for an overlay; focused on its first render.
#[doc(hidden)]
pub fn take_focus(
    key: impl Into<ElementId>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Takeover> {
    let state = window.use_keyed_state(key, cx, |window, cx| Takeover {
        focus: cx.focus_handle(),
        previous: None,
        taken: false,
        returned: false,
        _lost: cx.on_focus_lost(window, |takeover: &mut Takeover, window, cx| {
            if !takeover.returned {
                window.focus(&takeover.focus, cx);
            }
        }),
    });
    if !state.read(cx).taken {
        let previous = window.focused(cx);
        window.focus(&state.read(cx).focus.clone(), cx);
        let holder = Holder {
            takeover: state.downgrade(),
            focus: state.read(cx).focus.clone(),
        };
        cx.default_global::<Holders>().0.push(holder);
        state.update(cx, |takeover, _| {
            takeover.previous = previous;
            takeover.taken = true;
        });
    }
    state
}

/// Whether an open overlay holds the window's focus.
#[doc(hidden)]
pub fn lent(window: &Window, cx: &App) -> bool {
    cx.try_global::<Holders>().is_some_and(|holders| {
        (holders.0.iter())
            .any(|holder| holder.takeover.upgrade().is_some() && holder.focus.is_focused(window))
    })
}

/// Returns focus to whatever held it before the overlay opened.
#[doc(hidden)]
pub fn give_back(state: &Entity<Takeover>, window: &mut Window, cx: &mut App) {
    let closed = state.downgrade();
    cx.default_global::<Holders>()
        .0
        .retain(|holder| holder.takeover != closed);
    let previous = state.update(cx, |takeover, _| {
        takeover.returned = true;
        takeover.previous.clone()
    });
    if let Some(previous) = previous {
        window.focus(&previous, cx);
    }
}

/// A focus handle kept for `id`, a Tab stop while enabled.
#[doc(hidden)]
pub fn tab_stop(id: ElementId, enabled: bool, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(id, cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
        .tab_stop(enabled)
}

/// Where a [`Backdrop`] holds its children.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// In the middle.
    #[default]
    Center,
    /// Along the left edge, full height.
    Left,
    /// Along the right edge, full height.
    Right,
    /// Along the top edge, full width.
    Top,
    /// Along the bottom edge, full height.
    Bottom,
}

type Dismiss = std::rc::Rc<dyn Fn(&mut Window, &mut App)>;

/// Full-window scrim. Children sit above it, centered or on an edge.
#[derive(IntoElement)]
pub struct Backdrop {
    id: ElementId,
    place: Place,
    on_dismiss: Option<Dismiss>,
    children: Vec<AnyElement>,
}

impl Backdrop {
    /// A centered scrim under `id`.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            place: Place::Center,
            on_dismiss: None,
            children: Vec::new(),
        }
    }

    /// Edges stretch children along that edge.
    pub fn place(mut self, place: Place) -> Self {
        self.place = place;
        self
    }

    /// Runs on a click outside the children.
    pub fn on_dismiss(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(std::rc::Rc::new(handler));
        self
    }
}

impl ParentElement for Backdrop {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Backdrop {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scrim = div()
            .id(self.id)
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(cx.theme().colors.backdrop)
            .occlude()
            .when_some(self.on_dismiss, |scrim, dismiss| {
                scrim.on_mouse_down(MouseButton::Left, move |_, window, cx| dismiss(window, cx))
            });
        let layer = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .map(|layer| match self.place {
                Place::Center => layer.items_center().justify_center(),
                Place::Left => layer.flex_row().justify_start(),
                Place::Right => layer.flex_row().justify_end(),
                Place::Top => layer.flex_col().justify_start(),
                Place::Bottom => layer.flex_col().justify_end(),
            })
            .child(scrim)
            .children(
                self.children
                    .into_iter()
                    .map(|child| div().relative().occlude().child(child)),
            );
        // The layer positions itself against the window's frame (the shell's
        // root is `relative`). It is not wrapped in `anchored()`: an anchored
        // box is sized by its child, so a `size_full()` child resolves against
        // a zero-sized box at the window origin and the scrim and its card
        // collapse into the top-left corner (R2-2's drive caught it on every
        // modal).
        layer
    }
}

/// A chevron that points right when shut and down when open.
#[derive(IntoElement)]
pub struct Disclosure {
    _id: ElementId,
    open: bool,
    size: IconSize,
    color: Option<Hsla>,
}

impl Disclosure {
    /// A chevron under `id`, open or shut.
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        Self {
            _id: id.into(),
            open,
            size: IconSize::Xs,
            color: None,
        }
    }

    /// Its icon size.
    pub fn size(mut self, size: IconSize) -> Self {
        self.size = size;
        self
    }

    /// Its color; the subtle foreground unless set.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl RenderOnce for Disclosure {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or(cx.theme().colors.fg_subtle);
        Icon::new(IconName::ChevronRight)
            .size(self.size)
            .color(color)
            .rotate(radians(if self.open { FRAC_PI_2 } else { 0.0 }))
    }
}

/// How much a message matters, with the color and icon that say so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// News that needs no action.
    Info,
    /// Something worked.
    Success,
    /// Something may go wrong.
    Warning,
    /// Something failed or cannot be undone.
    Danger,
}

impl Severity {
    /// Its color in `colors`.
    pub fn color(self, colors: &Palette) -> Hsla {
        match self {
            Self::Info => colors.info,
            Self::Success => colors.success,
            Self::Warning => colors.warning,
            Self::Danger => colors.danger,
        }
    }

    /// The quiet fill behind its icon or a banner.
    pub fn subtle(self, colors: &Palette) -> Hsla {
        match self {
            Self::Info => colors.info_subtle,
            Self::Success => colors.success_subtle,
            Self::Warning => colors.warning_subtle,
            Self::Danger => colors.danger_subtle,
        }
    }

    /// Its icon.
    pub fn icon(self) -> IconName {
        match self {
            Self::Info => IconName::Info,
            Self::Success => IconName::CircleCheck,
            Self::Warning => IconName::TriangleAlert,
            Self::Danger => IconName::CircleAlert,
        }
    }
}

/// Tooltip body for gpui's `.tooltip()`.
pub struct Tooltip {
    title: SharedString,
    meta: Option<SharedString>,
}

impl Tooltip {
    /// A tooltip that reads `title`.
    pub fn text(title: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
        let title = title.into();
        move |_, cx| {
            cx.new(|_| Tooltip {
                title: title.clone(),
                meta: None,
            })
            .into()
        }
    }

    /// Title plus a quiet trailing hint, such as a shortcut.
    pub fn with_meta(
        title: impl Into<SharedString>,
        meta: impl Into<SharedString>,
    ) -> impl Fn(&mut Window, &mut App) -> AnyView {
        let (title, meta) = (title.into(), meta.into());
        move |_, cx| {
            cx.new(|_| Tooltip {
                title: title.clone(),
                meta: Some(meta.clone()),
            })
            .into()
        }
    }
}

impl Render for Tooltip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let body = div()
            .max_w(theme.tooltip_max_width())
            .px_2()
            .py_1()
            .rounded(theme.radius(Radius::Md))
            .bg(theme.colors.tooltip_bg)
            .text_color(theme.colors.tooltip_fg)
            .font_family(theme.font_family.clone())
            .text_size(theme.text_size(TextSize::Sm))
            .shadow(theme.elevation(super::theme::Elevation::Floating))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(self.title.clone())
                    .when_some(self.meta.clone(), |row, meta| {
                        row.child(
                            div()
                                .text_color(theme.colors.tooltip_fg.opacity(0.6))
                                .child(meta),
                        )
                    }),
            );
        div().pt(theme.cursor_offset()).child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Empty, Point, TestAppContext, point, px, size};

    /// A backdrop fills the window it sits in and centers its card there. It
    /// used to wrap its layer in `anchored()`, whose box is sized by its child:
    /// the `size_full()` layer then resolved against a zero-sized box at the
    /// window origin, and every modal (palette, settings, review, confirm)
    /// collapsed into the top-left corner.
    #[gpui::test]
    fn a_backdrop_centers_its_child_in_the_window(cx: &mut TestAppContext) {
        cx.update(|cx| {
            super::super::theme::Theme::install(
                cx,
                super::super::theme::Mode::Dark,
                super::super::theme::Palette::dark(),
                super::super::theme::Density::Comfortable,
            );
        });
        let (_, cx) = cx.add_window_view(|_, _| Empty);
        cx.draw(Point::default(), size(px(800.), px(600.)), |_, _| {
            div().relative().size_full().child(
                Backdrop::new("backdrop-test").child(
                    div()
                        .debug_selector(|| "backdrop-card".to_string())
                        .size(px(200.)),
                ),
            )
        });
        let card = cx
            .debug_bounds("backdrop-card")
            .expect("the card is laid out");
        assert_eq!(card.center(), point(px(400.), px(300.)));
    }
}
