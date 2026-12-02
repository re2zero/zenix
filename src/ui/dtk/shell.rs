//! The shell's own pieces: the activity rail, the status bar, the window tab
//! strip, and the drag ghost a tab leaves under the pointer.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Context, ElementId, Entity, EntityId, FontWeight, IntoElement,
    MouseButton, ParentElement, Render, RenderOnce, Role, SharedString, StatefulInteractiveElement,
    Styled, Window, div, prelude::*,
};

use super::buttons::{ButtonVariant, IconButton};
use super::icons::{Icon, IconName};
use super::primitives::Tooltip;
use super::theme::{ActiveTheme, ControlSize, Elevation, IconSize, Radius, TextSize};
use super::typography::Ellipsis;

/// One destination on the rail: its id, its icon and the word that names it.
#[derive(Clone)]
pub struct ActivityItem {
    id: SharedString,
    icon: IconName,
    label: SharedString,
    badge: Option<u32>,
}

impl ActivityItem {
    /// An item named `id`: its `icon`, and `label` for tips and screen readers.
    pub fn new(
        id: impl Into<SharedString>,
        icon: IconName,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            badge: None,
        }
    }

    /// A count drawn at the item's corner.
    pub fn badge(mut self, count: u32) -> Self {
        self.badge = Some(count);
        self
    }
}

type OnSelect = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// The 46px rail: destinations at the top, the gear at the foot.
#[derive(IntoElement)]
pub struct ActivityBar {
    id: ElementId,
    items: Vec<ActivityItem>,
    footer: Vec<ActivityItem>,
    selected: Option<SharedString>,
    on_select: Option<OnSelect>,
}

impl ActivityBar {
    /// An empty rail under `id`.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            footer: Vec::new(),
            selected: None,
            on_select: None,
        }
    }

    /// Adds an item at the top.
    pub fn item(mut self, item: ActivityItem) -> Self {
        self.items.push(item);
        self
    }

    /// Adds an item at the bottom.
    pub fn footer(mut self, item: ActivityItem) -> Self {
        self.footer.push(item);
        self
    }

    /// Marks the item `id` selected.
    pub fn selected(mut self, id: impl Into<SharedString>) -> Self {
        self.selected = Some(id.into());
        self
    }

    /// Runs with an item's id when it is pressed.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

const RAIL_WIDTH: f32 = 46.0;

impl RenderOnce for ActivityBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let entry = |item: ActivityItem, selected: bool| {
            let on_select = self.on_select.clone();
            let id = item.id.clone();
            div()
                .id(item.id.clone())
                .role(Role::Button)
                .aria_label(item.label.clone())
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .size(gpui::px(RAIL_WIDTH))
                .cursor_pointer()
                .tooltip(Tooltip::text(item.label.clone()))
                .on_click(move |_, window, cx| {
                    if let Some(select) = &on_select {
                        select(&id, window, cx);
                    }
                })
                .child(Icon::new(item.icon).size(IconSize::Lg).color(if selected {
                    colors.fg
                } else {
                    colors.fg_subtle
                }))
                .when(selected, |entry| {
                    entry
                        .bg(colors.hover)
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top_0()
                                .bottom_0()
                                .w(gpui::px(2.))
                                .bg(colors.accent),
                        )
                        .child(
                            div()
                                .absolute()
                                .right_0()
                                .top_0()
                                .bottom_0()
                                .w(gpui::px(2.))
                                .bg(colors.accent),
                        )
                })
                .when_some(item.badge, |entry, count| {
                    entry.child(
                        div()
                            .absolute()
                            .right(gpui::px(4.))
                            .top(gpui::px(4.))
                            .min_w(gpui::px(16.))
                            .h(gpui::px(16.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(colors.accent)
                            .text_color(colors.on_accent)
                            .text_size(gpui::px(9.))
                            .child(count.to_string()),
                    )
                })
        };
        let selected = self.selected.clone();
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .items_center()
            .w(gpui::px(RAIL_WIDTH))
            .h_full()
            .flex_none()
            .bg(colors.bg)
            .border_r_1()
            .border_color(colors.border)
            .children(self.items.into_iter().map(|item| {
                let on = selected.as_ref() == Some(&item.id);
                entry(item, on)
            }))
            .child(div().flex_1())
            .children(self.footer.into_iter().map(|item| {
                let on = selected.as_ref() == Some(&item.id);
                entry(item, on)
            }))
    }
}

/// The bar along the window's foot: items at either end.
#[derive(IntoElement)]
pub struct StatusBar {
    base: gpui::Div,
    left: Vec<AnyElement>,
    right: Vec<AnyElement>,
}

impl Default for StatusBar {
    fn default() -> Self {
        Self {
            base: div(),
            left: Vec::new(),
            right: Vec::new(),
        }
    }
}

impl StatusBar {
    /// An empty status bar.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an item at the left.
    pub fn left(mut self, item: impl IntoElement) -> Self {
        self.left.push(item.into_any_element());
        self
    }

    /// Adds an item at the right.
    pub fn right(mut self, item: impl IntoElement) -> Self {
        self.right.push(item.into_any_element());
        self
    }
}

impl Styled for StatusBar {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for StatusBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let side = || {
            div()
                .flex()
                .items_center()
                .gap_0p5()
                .h_full()
                .min_w_0()
                .overflow_hidden()
        };
        self.base
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(theme.control_height(ControlSize::Sm))
            .px_1()
            .bg(theme.colors.bg)
            .border_t_1()
            .border_color(theme.colors.border)
            .text_size(theme.text_size(TextSize::Xs))
            .text_color(theme.colors.fg_muted)
            .gap_2()
            .child(side().flex_shrink_1().children(self.left))
            .child(side().flex_shrink_1().justify_end().children(self.right))
    }
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// One status: an icon, a label, or both. Clickable when given a handler.
#[derive(IntoElement)]
pub struct StatusBarItem {
    id: ElementId,
    leading: Option<AnyElement>,
    icon: Option<IconName>,
    label: Option<SharedString>,
    tooltip: Option<SharedString>,
    on_click: Option<ClickHandler>,
}

impl StatusBarItem {
    /// An empty item under `id`.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            leading: None,
            icon: None,
            label: None,
            tooltip: None,
            on_click: None,
        }
    }

    /// Drawn before the icon, such as a mark with a count.
    pub fn leading(mut self, leading: impl IntoElement) -> Self {
        self.leading = Some(leading.into_any_element());
        self
    }

    /// An icon before its label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Its text.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The tip it shows on hover.
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Makes it a button that runs `handler`.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for StatusBarItem {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let hover = theme.colors.hover;
        let name = self
            .label
            .clone()
            .or_else(|| self.tooltip.clone())
            .or_else(|| {
                self.icon
                    .map(|icon| SharedString::from(format!("{icon:?}")))
            });
        let item = div()
            .id(self.id)
            .flex()
            .flex_shrink_1()
            .min_w_0()
            .items_center()
            .gap_1()
            .h_full()
            .px_1p5()
            .rounded(theme.radius(Radius::Sm))
            .children(self.leading)
            .when_some(self.icon, |item, icon| {
                item.child(
                    Icon::new(icon)
                        .size(IconSize::Xs)
                        .color(theme.colors.fg_muted),
                )
            })
            .when_some(self.label, |item, label| {
                item.child(div().min_w_0().child(Ellipsis::new(label)))
            })
            .when_some(name, |item, name| item.aria_label(name));
        match self.tooltip {
            Some(tooltip) => item.tooltip(Tooltip::text(tooltip)),
            None => item,
        }
        .map(|item| match self.on_click {
            Some(handler) => item
                .cursor_pointer()
                .tab_index(0)
                .hover(|style| style.bg(hover))
                .on_click(handler),
            None => item,
        })
    }
}

/// One tab on a window's strip.
#[derive(Clone)]
pub struct WindowTab {
    id: SharedString,
    title: SharedString,
    icon: Option<IconName>,
}

impl WindowTab {
    /// A tab named `id` that reads `title`.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: None,
        }
    }

    /// An icon before the title.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

struct TabDrag {
    owner: EntityId,
    from: usize,
}

/// The ghost a dragged tab leaves under the pointer.
struct DragGhost {
    title: SharedString,
    icon: Option<IconName>,
}

impl DragGhost {
    fn new(title: SharedString, icon: Option<IconName>, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self { title, icon })
    }
}

impl Render for DragGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .gap_1p5()
            .px_2()
            .py_1()
            .rounded(theme.radius(Radius::Md))
            .bg(theme.colors.overlay)
            .border_1()
            .border_color(theme.colors.border)
            .shadow(theme.elevation(Elevation::Floating))
            .font_family(theme.font_family.clone())
            .text_size(theme.text_size(TextSize::Sm))
            .text_color(theme.colors.fg)
            .when_some(self.icon, |ghost, icon| {
                ghost.child(
                    Icon::new(icon)
                        .size(IconSize::Sm)
                        .color(theme.colors.fg_muted),
                )
            })
            .child(self.title.clone())
    }
}

type OnTab = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type OnAdd = Rc<dyn Fn(&mut Window, &mut App)>;
type OnReorder = Rc<dyn Fn(usize, usize, &mut Window, &mut App)>;

/// Browser-style tabs across the top of a window.
#[derive(IntoElement)]
pub struct TabBar {
    id: ElementId,
    tabs: Vec<WindowTab>,
    selected: Option<SharedString>,
    on_select: Option<OnTab>,
    on_close: Option<OnTab>,
    on_add: Option<OnAdd>,
    on_reorder: Option<OnReorder>,
}

impl TabBar {
    /// An empty bar under `id`.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            tabs: Vec::new(),
            selected: None,
            on_select: None,
            on_close: None,
            on_add: None,
            on_reorder: None,
        }
    }

    /// Adds a tab.
    pub fn tab(mut self, tab: WindowTab) -> Self {
        self.tabs.push(tab);
        self
    }

    /// Marks the tab `id` selected.
    pub fn selected(mut self, id: impl Into<SharedString>) -> Self {
        self.selected = Some(id.into());
        self
    }

    /// Runs with a tab's id when it is pressed.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Shows a close button on the selected tab.
    pub fn on_close(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// Shows a new-tab button after the tabs.
    pub fn on_add(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_add = Some(Rc::new(handler));
        self
    }

    /// Lets tabs drag; reports `(from, to)` indexes on drop.
    pub fn on_reorder(
        mut self,
        handler: impl Fn(usize, usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reorder = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for TabBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let owner = window
            .use_keyed_state(self.id.clone(), cx, |_, _| ())
            .entity_id();
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let tabs = self.tabs.into_iter().enumerate().map(|(ix, tab)| {
            let selected = self.selected.as_ref() == Some(&tab.id);
            let (select, close, reorder) = (
                self.on_select.clone(),
                self.on_close.clone(),
                self.on_reorder.clone(),
            );
            let (id, close_id) = (tab.id.clone(), tab.id.clone());
            let (title, icon) = (tab.title.clone(), tab.icon);
            div()
                .id(tab.id.clone())
                .flex()
                .flex_1()
                .items_center()
                .gap_2()
                .min_w(gpui::px(92.))
                .max_w(gpui::px(220.))
                .h(theme.control_height(ControlSize::Md))
                .pl_3()
                .pr_1()
                .rounded(theme.radius(Radius::Md))
                .border_1()
                .text_size(theme.text_size(TextSize::Sm))
                .map(|el| {
                    if selected {
                        el.bg(colors.surface)
                            .border_color(colors.border)
                            .text_color(colors.fg)
                            .font_weight(FontWeight::MEDIUM)
                    } else {
                        el.border_color(gpui::transparent_black())
                            .text_color(colors.fg_muted)
                            .hover(|style| style.bg(colors.hover))
                    }
                })
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_, window, cx| {
                    if let Some(select) = &select {
                        select(&id, window, cx);
                    }
                })
                .when_some(reorder, |el, reorder| {
                    el.on_drag(TabDrag { owner, from: ix }, move |_, _, _, cx| {
                        DragGhost::new(title.clone(), icon, cx)
                    })
                    .drag_over::<TabDrag>(move |style, drag, _, _| {
                        if drag.owner == owner {
                            style.border_color(colors.focus)
                        } else {
                            style
                        }
                    })
                    .on_drop(move |drag: &TabDrag, window, cx| {
                        if drag.owner == owner && drag.from != ix {
                            reorder(drag.from, ix, window, cx);
                        }
                    })
                })
                .when_some(tab.icon, |el, icon| {
                    el.child(Icon::new(icon).size(IconSize::Sm).color(if selected {
                        colors.fg
                    } else {
                        colors.fg_subtle
                    }))
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Ellipsis::new(tab.title.clone())),
                )
                .when_some(close, |el, close| {
                    el.child(
                        div().when(!selected, |slot| slot.invisible()).child(
                            IconButton::new(("close", ix), IconName::X)
                                .variant(ButtonVariant::Ghost)
                                .size(ControlSize::Sm)
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    close(&close_id, window, cx);
                                }),
                        ),
                    )
                })
        });
        div()
            .id(self.id)
            .flex()
            .items_center()
            .gap_1()
            .min_w_0()
            .children(tabs)
            .when_some(self.on_add, |bar, add| {
                bar.child(
                    IconButton::new("new-tab", IconName::Plus)
                        .size(ControlSize::Sm)
                        .on_click(move |_, window, cx| add(window, cx)),
                )
            })
    }
}

/// The width of the rail, for callers that place content beside it.
pub const fn rail_width() -> f32 {
    RAIL_WIDTH
}
