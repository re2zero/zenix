//! Layout pieces: a scroll area, a measured grid, the shell's column frame,
//! and the one helper that brings a row into view.

use gpui::{
    AnyElement, App, Axis, Bounds, Div, ElementId, IntoElement, ParentElement, Pixels, RenderOnce,
    ScrollHandle, StyleRefinement, Styled, Window, div, prelude::*,
};

use super::theme::ActiveTheme;

/// Scrolls `item` into view along `axis`; true when moved.
pub fn bring_into_view(scroll: &ScrollHandle, item: Bounds<Pixels>, axis: Axis) -> bool {
    let (frame, offset) = (scroll.bounds(), scroll.offset());
    let ((start, end), (first, last)) = match axis {
        Axis::Horizontal => ((item.left(), item.right()), (frame.left(), frame.right())),
        Axis::Vertical => ((item.top(), item.bottom()), (frame.top(), frame.bottom())),
    };
    let shift = if start < first {
        first - start
    } else if end > last {
        (last - end).max(first - start)
    } else {
        Pixels::ZERO
    };
    if shift != Pixels::ZERO {
        scroll.set_offset(match axis {
            Axis::Horizontal => gpui::point(offset.x + shift, offset.y),
            Axis::Vertical => gpui::point(offset.x, offset.y + shift),
        });
    }
    shift != Pixels::ZERO
}

/// A region that scrolls, with the owner's handle when it wants one.
#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    base: Div,
    vertical: bool,
    handle: Option<ScrollHandle>,
    body: Vec<AnyElement>,
}

impl ScrollArea {
    /// A region under `id` that scrolls both ways.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            base: div(),
            vertical: false,
            handle: None,
            body: Vec::new(),
        }
    }

    /// Scrolls through the owner's handle, which it can move.
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }

    /// Soft edges where content continues.
    pub fn shadows(self) -> Self {
        self
    }

    /// Scrolls down only; content keeps the area's width.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
}

impl Styled for ScrollArea {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl ParentElement for ScrollArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.body.extend(elements);
    }
}

impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ScrollHandle::new());
        let handle = match self.handle {
            Some(handle) => handle,
            None => state.read(cx).clone(),
        };
        self.base.id(self.id).relative().overflow_hidden().child(
            div()
                .id("scroll-body")
                .size_full()
                .when(self.vertical, |body| {
                    body.overflow_y_scroll().overflow_x_hidden()
                })
                .when(!self.vertical, |body| body.overflow_scroll())
                .track_scroll(&handle)
                .map(|body| match self.vertical {
                    true => body.flex().flex_col().children(
                        self.body
                            .into_iter()
                            .map(|child| div().w_full().min_w_0().child(child)),
                    ),
                    false => body.children(self.body),
                }),
        )
    }
}

/// Columns at least `min` wide, `gap` apart, measured against the drawn width.
#[derive(IntoElement)]
pub struct SimpleGrid {
    id: ElementId,
    base: Div,
    min: Pixels,
    gap: Pixels,
    children: Vec<AnyElement>,
}

impl SimpleGrid {
    /// Columns at least `min` wide, `gap` apart.
    pub fn new(id: impl Into<ElementId>, min: Pixels, gap: Pixels) -> Self {
        Self {
            id: id.into(),
            base: div(),
            min,
            gap,
            children: Vec::new(),
        }
    }
}

impl Styled for SimpleGrid {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl ParentElement for SimpleGrid {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SimpleGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let width = window.use_keyed_state(self.id, cx, |_, _| Pixels::ZERO);
        let drawn = *width.read(cx);
        let columns = if drawn <= Pixels::ZERO || self.min <= Pixels::ZERO {
            1
        } else {
            ((drawn + self.gap) / (self.min + self.gap))
                .floor()
                .max(1.0) as usize
        };
        self.base
            .relative()
            .grid()
            .grid_cols(columns.min(u16::MAX as usize) as u16)
            .gap(self.gap)
            .children(self.children)
            .child(
                gpui::canvas(
                    move |bounds, _, cx| {
                        if *width.read(cx) != bounds.size.width {
                            width.update(cx, |width, _| *width = bounds.size.width);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
    }
}

/// The window's column frame: a title bar, a sidebar, the body and a status bar.
#[derive(Default, IntoElement)]
pub struct AppShell {
    title_bar: Option<AnyElement>,
    sidebar: Option<AnyElement>,
    status_bar: Option<AnyElement>,
    body: Vec<AnyElement>,
}

impl AppShell {
    /// An empty frame.
    pub fn new() -> Self {
        Self::default()
    }

    /// The bar across the top.
    pub fn title_bar(mut self, bar: impl IntoElement) -> Self {
        self.title_bar = Some(bar.into_any_element());
        self
    }

    /// The column at the left.
    pub fn sidebar(mut self, sidebar: impl IntoElement) -> Self {
        self.sidebar = Some(sidebar.into_any_element());
        self
    }

    /// The bar across the bottom.
    pub fn status_bar(mut self, bar: impl IntoElement) -> Self {
        self.status_bar = Some(bar.into_any_element());
        self
    }
}

impl ParentElement for AppShell {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.body.extend(elements);
    }
}

impl RenderOnce for AppShell {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.colors.bg)
            .text_color(theme.colors.fg)
            .children(self.title_bar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .children(self.sidebar)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .children(self.body),
                    ),
            )
            .children(self.status_bar)
    }
}
