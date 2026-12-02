//! The review sheet: the focused repository's changes, as git spells them.
//!
//! The redesign has no review surface, so this one borrows the frame the
//! project already accepted for `layout_sheet` — an 840px modal over a scrim,
//! opened from the command directory — and spends the width on the one thing a
//! reader needs: the diff. The left column is the index in two sections
//! (staged, then unstaged and untracked); the right is the selected file's
//! unified diff, one row per line, coloured by what the line is.
//!
//! Nothing here reads git: `crate::review` owns the worker thread and the two
//! caches, and this module only turns what it found into rows. A select — a
//! pressed row or an arrow key — asks for one file's diff and carries the
//! state's generation, so a slow read of the file the reader left cannot land
//! on the one they are looking at, and a refresh that dropped the picked file
//! sends the sheet back to the pick hint.

use crate::ui::dtk::{
    buttons::{Button, ButtonVariant, IconButton},
    layout::{ScrollArea, bring_into_view},
    primitives::{Backdrop, FocusScope, Icon, IconName, give_back, take_focus},
    theme::{ActiveTheme, ControlSize, Elevation, IconSize, Radius, TextSize},
    typography::Ellipsis,
};
use gpui::{
    AnyElement, App, Axis, Entity, IntoElement, ParentElement, ScrollHandle, SharedString, Styled,
    Window, canvas, div, point, prelude::*, px,
};

use super::shell::Root;
use crate::i18n::t;
use crate::review::{ChangedFile, DiffState, ReviewState};

/// The modal's widest card and the room it keeps from the window.
const WIDTH: f32 = 840.;
const MARGIN: f32 = 48.;
/// The file column: wide enough for a path and its counts.
const FILES: f32 = 280.;

/// The sheet's own state: open, the picked file, and a note for the case where
/// there is no repository to read at all. The two scroll handles are owned so
/// the keyboard can bring the picked row into view and a new sheet starts at
/// the head instead of where the last one was left.
#[derive(Default)]
pub(crate) struct State {
    open: bool,
    note: Option<String>,
    selected: Option<Selected>,
    generation: u64,
    scroll: ScrollHandle,
    diff_scroll: ScrollHandle,
}

/// The file the right column shows, and which side of the index asked for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Selected {
    pub(crate) path: String,
    pub(crate) staged: bool,
    pub(crate) untracked: bool,
}

impl State {
    pub(crate) fn open(&mut self, note: Option<String>) {
        self.open = true;
        self.note = note;
        self.selected = None;
        self.generation = self.generation.wrapping_add(1);
        let head = point(px(0.), px(0.));
        self.scroll.set_offset(head);
        self.diff_scroll.set_offset(head);
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
        self.note = None;
        self.selected = None;
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub(crate) fn selected(&self) -> Option<&Selected> {
        self.selected.as_ref()
    }

    /// Pick a file and hand back the generation the read belongs to. The diff
    /// column restarts: another file is read from its first line, not from
    /// where the last one was scrolled to.
    pub(crate) fn select(&mut self, path: String, staged: bool, untracked: bool) -> u64 {
        self.selected = Some(Selected {
            path,
            staged,
            untracked,
        });
        self.generation = self.generation.wrapping_add(1);
        self.diff_scroll.set_offset(point(px(0.), px(0.)));
        self.generation
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// Drops the selection when the listing no longer holds it: a refresh that
    /// removed the file sends the right column back to the pick hint instead of
    /// holding a diff of a file that is gone. The side is part of the match —
    /// a file only in the worktree is not the staged row the reader picked.
    /// The generation moves with the drop, so a read already in flight for the
    /// vanished file cannot land on anything.
    pub(crate) fn prune_selection(&mut self, files: &[ChangedFile]) -> bool {
        let Some(selected) = self.selected.as_ref() else {
            return false;
        };
        let kept = files.iter().any(|file| {
            file.path == selected.path
                && if selected.staged {
                    file.staged()
                } else {
                    file.unstaged()
                }
        });
        if kept {
            return false;
        }
        self.selected = None;
        self.generation = self.generation.wrapping_add(1);
        true
    }
}

/// What one diff line is, from its first character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DiffKind {
    /// `diff --git`, `index`, `---`/`+++`, mode and rename lines: git's own
    /// header, drawn quiet.
    Meta,
    Hunk,
    Added,
    Removed,
    Context,
}

/// Classify a unified diff line. The header checks come first: `--- ` and
/// `+++ ` are file headers, not a removed and an added line.
pub(crate) fn diff_kind(line: &str) -> DiffKind {
    if line.starts_with("diff ")
        || line.starts_with("index ")
        || line.starts_with("--- ")
        || line.starts_with("+++ ")
        || line.starts_with("new file")
        || line.starts_with("deleted file")
        || line.starts_with("old mode")
        || line.starts_with("new mode")
        || line.starts_with("similarity index")
        || line.starts_with("rename ")
        || line.starts_with("Binary files")
        || line.starts_with("\\ No newline")
    {
        return DiffKind::Meta;
    }
    if line.starts_with("@@") {
        return DiffKind::Hunk;
    }
    match line.chars().next() {
        Some('+') => DiffKind::Added,
        Some('-') => DiffKind::Removed,
        _ => DiffKind::Context,
    }
}

/// The diff as rows ready to draw.
pub(crate) fn diff_rows(text: &str) -> Vec<(DiffKind, String)> {
    text.lines()
        .map(|line| (diff_kind(line), line.to_owned()))
        .collect()
}

/// The file rows one side of the index holds, in the order git listed them.
fn side<'a>(files: impl Iterator<Item = &'a ChangedFile>) -> Vec<&'a ChangedFile> {
    files.collect()
}

/// The file an arrow key lands on: one row down or up the drawn order (staged,
/// then unstaged), clamped at the ends; with nothing picked, down takes the
/// first row and up the last. Rows are told apart by path *and* side, so the
/// same path on both index sides is two stops.
pub(crate) fn step(files: &[Selected], current: Option<&Selected>, down: bool) -> Option<Selected> {
    let at = |index: usize| files.get(index).cloned();
    let position = current.and_then(|picked| {
        files
            .iter()
            .position(|file| file.path == picked.path && file.staged == picked.staged)
    });
    match position {
        None if down => files.first().cloned(),
        None => files.last().cloned(),
        Some(index) if down => at(index + 1).or_else(|| files.last().cloned()),
        Some(0) => files.first().cloned(),
        Some(index) => at(index - 1),
    }
}

/// The modal over the shell, or nothing while it is closed.
pub(crate) fn overlay(
    state: &State,
    review: &ReviewState,
    diff: &DiffState,
    root: &Entity<Root>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    if !state.is_open() {
        return None;
    }
    let takeover = take_focus("review-dialog-takeover", window, cx);
    let focus = takeover.read(cx).focus.clone();
    // The picked row's one-shot reveal guard: the generation the canvas last
    // moved the column for, so a manual scroll afterwards is not undone.
    let revealed = window.use_keyed_state("review-reveal", cx, |_, _| None::<u64>);
    let theme = cx.theme();
    let colors = &theme.colors;
    let close = {
        let root = root.clone();
        let takeover = takeover.clone();
        move |window: &mut Window, cx: &mut App| {
            give_back(&takeover, window, cx);
            root.update(cx, |root, cx| root.close_review(cx));
        }
    };

    let repo = review
        .root
        .rsplit('/')
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or_default()
        .to_owned();

    let refresh = {
        let root = root.clone();
        Button::new("review-refresh", t("shell.review.refresh"))
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Sm)
            .on_click(move |_, _, cx| {
                root.update(cx, |root, cx| root.refresh_review(cx));
            })
    };

    let staged = side(review.staged());
    let unstaged = side(review.unstaged());
    let total = staged.len() + unstaged.len();
    // The rows an arrow walks, in the order they are drawn.
    let order: Vec<Selected> = staged
        .iter()
        .map(|file| Selected {
            path: file.path.clone(),
            staged: true,
            untracked: file.untracked,
        })
        .chain(unstaged.iter().map(|file| Selected {
            path: file.path.clone(),
            staged: false,
            untracked: file.untracked,
        }))
        .collect();

    let mut files = div().w_full().flex().flex_col();
    files = files.child(section_head(t("shell.review.staged"), staged.len(), cx));
    files = files.child(file_list(&staged, true, true, state, root, &revealed, cx));
    files = files.child(section_head(t("shell.review.unstaged"), unstaged.len(), cx));
    files = files.child(file_list(
        &unstaged,
        false,
        staged.is_empty(),
        state,
        root,
        &revealed,
        cx,
    ));
    if total == 0 && review.error.is_none() && state.note().is_none() {
        files = files.child(
            div()
                .px_3()
                .py_2()
                .text_size(theme.text_size(TextSize::Xs))
                .text_color(colors.fg_muted)
                .child(t("shell.review.empty")),
        );
    }

    let mut body = div()
        .flex_1()
        .min_h_0()
        .flex()
        .border_t_1()
        .border_color(colors.border);
    body = body.child(
        div().w(px(FILES)).flex_none().min_h_0().child(
            ScrollArea::new("review-files")
                .vertical()
                .track_scroll(&state.scroll)
                .size_full()
                .child(files),
        ),
    );
    body = body.child(
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(colors.border)
            .child(diff_body(state, diff, cx)),
    );

    let reason = state
        .note()
        .map(str::to_owned)
        .or_else(|| review.error.clone());
    let card = div()
        .w(px(WIDTH).min(window.viewport_size().width - px(MARGIN)))
        .max_h(window.viewport_size().height * 0.88)
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(theme.radius(Radius::Xl))
        .border_1()
        .border_color(colors.border_strong)
        .bg(colors.bg)
        .shadow(theme.elevation(Elevation::Modal))
        .child(
            div()
                .h(px(46.))
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .border_b_1()
                .border_color(colors.border)
                .child(
                    Icon::new(IconName::GitBranch)
                        .size(IconSize::Sm)
                        .color(colors.accent),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(theme.text_size(TextSize::Sm))
                        .text_color(colors.fg)
                        .child(t("shell.review.title")),
                )
                .when(!repo.is_empty(), |head| {
                    head.child(
                        div()
                            .flex_none()
                            .text_size(theme.text_size(TextSize::Xs))
                            .text_color(colors.fg_subtle)
                            .child(SharedString::from(repo)),
                    )
                })
                .when_some(review.branch.clone(), |head, branch| {
                    head.child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_1()
                            .rounded(theme.radius(Radius::Sm))
                            .bg(colors.sunken)
                            .text_size(theme.text_size(TextSize::Xs))
                            .text_color(colors.fg_muted)
                            .child(branch),
                    )
                    .when(review.ahead > 0, |head| {
                        head.child(gap_mark(format!("+{}", review.ahead), colors.success))
                    })
                    .when(review.behind > 0, |head| {
                        head.child(gap_mark(format!("−{}", review.behind), colors.danger))
                    })
                })
                .child(div().flex_1())
                .child(refresh)
                .child({
                    let close = close.clone();
                    IconButton::new("review-close", IconName::X)
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Sm)
                        .on_click(move |_, window, cx| close(window, cx))
                }),
        )
        .child(body)
        .child(
            div()
                .h(px(42.))
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .border_t_1()
                .border_color(colors.border)
                .child(
                    div()
                        .min_w_0()
                        .text_size(theme.text_size(TextSize::Xs))
                        .text_color(colors.fg_subtle)
                        .child(Ellipsis::new(SharedString::from(
                            rust_i18n::t!("shell.review.foot", count = total).to_string(),
                        ))),
                )
                .when_some(reason, |foot, reason| {
                    foot.child(
                        div()
                            .min_w_0()
                            .text_size(theme.text_size(TextSize::Xs))
                            .text_color(colors.danger)
                            .child(Ellipsis::new(SharedString::from(reason))),
                    )
                })
                .child(div().flex_1())
                .child({
                    let close = close.clone();
                    Button::new("review-done", t("settings.close"))
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Sm)
                        .on_click(move |_, window, cx| close(window, cx))
                }),
        );

    let escaped = close.clone();
    let picked = state.selected().cloned();
    let arrow_root = root.clone();
    Some(
        Backdrop::new("review-scrim")
            .on_dismiss(move |window, cx| close(window, cx))
            .child(
                div()
                    .on_key_down(move |event, window, cx| {
                        match event.keystroke.key.as_str() {
                            "escape" => {
                                cx.stop_propagation();
                                escaped(window, cx);
                            }
                            // The file column answers the keyboard too: the
                            // next row is picked like a pressed one, so the
                            // diff read carries the same generation guard.
                            "up" | "down" => {
                                cx.stop_propagation();
                                let Some(next) =
                                    step(&order, picked.as_ref(), event.keystroke.key == "down")
                                else {
                                    return;
                                };
                                arrow_root.update(cx, |root, cx| {
                                    root.select_review_file(
                                        next.path,
                                        next.staged,
                                        next.untracked,
                                        cx,
                                    )
                                });
                            }
                            _ => {}
                        }
                    })
                    .child(
                        FocusScope::new(&focus)
                            .trap()
                            .node(
                                "review-dialog-scope",
                                gpui::Role::Dialog,
                                t("shell.review.title"),
                                None::<SharedString>,
                            )
                            .child(card),
                    ),
            )
            .into_any_element(),
    )
}

fn gap_mark(label: String, color: gpui::Hsla) -> AnyElement {
    let theme_color = color;
    div()
        .flex_none()
        .text_size(px(11.))
        .text_color(theme_color)
        .child(label)
        .into_any_element()
}

fn section_head(name: String, count: usize, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    div()
        .px_3()
        .pt_2()
        .pb_1()
        .flex()
        .items_center()
        .gap_1()
        .text_size(theme.text_size(TextSize::Xs))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(colors.fg_subtle)
        .child(name)
        .child(
            div()
                .text_color(colors.fg_disabled)
                .child(format!("· {count}")),
        )
        .into_any_element()
}

/// The picked row's one-shot scroll: a canvas the size of the row that, once
/// per pick — the sheet's generation is the guard, kept in keyed window state —
/// moves the file column so the row sits fully inside it. The arrows must not
/// walk the selection past what the window shows, and a manual scroll after a
/// pick is not undone because the guard only fires on a new generation. The
/// same shape as the library's `reveal_when_focused`, keyed on the pick
/// instead of focus. The listing's very first row is told apart: bringing it
/// into view alone would leave the section heads cropped above it, so it
/// resets the column to its head instead.
fn reveal_stop(
    scroll: &ScrollHandle,
    generation: u64,
    revealed: &Entity<Option<u64>>,
    first_row: bool,
) -> AnyElement {
    let (scroll, revealed) = (scroll.clone(), revealed.clone());
    canvas(
        move |bounds, window, cx| {
            if revealed.read(cx) == &Some(generation) {
                return;
            }
            revealed.update(cx, |revealed, _| *revealed = Some(generation));
            let moved = if first_row {
                let offset = scroll.offset();
                if offset.y != px(0.) {
                    scroll.set_offset(point(offset.x, px(0.)));
                    true
                } else {
                    false
                }
            } else {
                bring_into_view(&scroll, bounds, Axis::Vertical)
            };
            if moved {
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

fn file_list(
    files: &[&ChangedFile],
    staged: bool,
    holds_first: bool,
    state: &State,
    root: &Entity<Root>,
    revealed: &Entity<Option<u64>>,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    let mut list = div().flex().flex_col();
    for (ix, file) in files.iter().enumerate() {
        let picked = state
            .selected()
            .is_some_and(|selected| selected.path == file.path && selected.staged == staged);
        let letter = file.letter(staged);
        let (additions, deletions) = if staged {
            (file.staged_additions, file.staged_deletions)
        } else {
            (file.worktree_additions, file.worktree_deletions)
        };
        let path = file.path.clone();
        let untracked = file.untracked;
        let open = root.clone();
        list = list.child(
            div()
                .id(gpui::ElementId::from(SharedString::from(format!(
                    "review-file-{staged}-{}",
                    file.path
                ))))
                .w_full()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_1()
                .rounded(theme.radius(Radius::Sm))
                .when(picked, |row| {
                    row.bg(colors.active).child(reveal_stop(
                        &state.scroll,
                        state.generation(),
                        revealed,
                        holds_first && ix == 0,
                    ))
                })
                .hover(|style| style.bg(colors.hover))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    let path = path.clone();
                    open.update(cx, |root, cx| {
                        root.select_review_file(path, staged, untracked, cx)
                    });
                })
                .child(
                    div()
                        .w(px(16.))
                        .flex_none()
                        .text_size(theme.text_size(TextSize::Xs))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(letter_color(letter, colors))
                        .child(letter.to_string()),
                )
                .child(
                    div()
                        .min_w_0()
                        .text_size(theme.text_size(TextSize::Xs))
                        .text_color(colors.fg_muted)
                        .child(Ellipsis::new(SharedString::from(file.path.clone()))),
                )
                .child(div().flex_1())
                .when(additions > 0 || deletions > 0, |row| {
                    row.child(
                        div()
                            .flex_none()
                            .flex()
                            .gap_1()
                            .font_family(theme.mono_family.clone())
                            .text_size(theme.text_size(TextSize::Xs))
                            .child(
                                div()
                                    .text_color(colors.success)
                                    .child(format!("+{additions}")),
                            )
                            .child(
                                div()
                                    .text_color(colors.danger)
                                    .child(format!("−{deletions}")),
                            ),
                    )
                }),
        );
    }
    list.into_any_element()
}

fn letter_color(letter: char, colors: &crate::ui::dtk::theme::Palette) -> gpui::Hsla {
    match letter {
        'A' => colors.success,
        'D' => colors.danger,
        'R' | 'C' => colors.warning,
        'M' => colors.accent,
        _ => colors.fg_subtle,
    }
}

fn diff_body(state: &State, diff: &DiffState, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    let selected = match state.selected() {
        Some(selected) => selected,
        None => {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(theme.text_size(TextSize::Xs))
                .text_color(colors.fg_muted)
                .child(t("shell.review.pick"))
                .into_any_element();
        }
    };
    let side_name = if selected.staged {
        t("shell.review.staged")
    } else if selected.untracked {
        t("shell.review.new_file")
    } else {
        t("shell.review.unstaged")
    };
    let header = div()
        .px_3()
        .py_2()
        .flex()
        .items_center()
        .gap_2()
        .text_size(theme.text_size(TextSize::Xs))
        .text_color(colors.fg_muted)
        .child(
            div()
                .min_w_0()
                .font_family(theme.mono_family.clone())
                .child(Ellipsis::new(SharedString::from(selected.path.clone()))),
        )
        .child(
            div()
                .flex_none()
                .px_1()
                .rounded(theme.radius(Radius::Sm))
                .bg(colors.sunken)
                .text_color(colors.fg_subtle)
                .child(side_name),
        );
    // A read for another file (or another side) is not this file's answer yet.
    let current = diff.generation == state.generation()
        && diff.path.as_deref() == Some(selected.path.as_str())
        && diff.staged == selected.staged;
    if !current {
        return div()
            .flex_1()
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .px_3()
                    .text_size(theme.text_size(TextSize::Xs))
                    .text_color(colors.fg_subtle)
                    .child(t("shell.review.reading")),
            )
            .into_any_element();
    }
    if let Some(error) = diff.error.as_deref() {
        return div()
            .flex_1()
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .px_3()
                    .text_size(theme.text_size(TextSize::Xs))
                    .text_color(colors.danger)
                    .child(SharedString::from(error.to_owned())),
            )
            .into_any_element();
    }
    let rows = diff_rows(&diff.text);
    let mut lines = div().flex().flex_col().py_1();
    for (kind, line) in &rows {
        let (ink, wash) = match kind {
            DiffKind::Meta => (colors.fg_subtle, None),
            DiffKind::Hunk => (colors.accent, None),
            DiffKind::Added => (colors.success, Some(colors.success_subtle)),
            DiffKind::Removed => (colors.danger, Some(colors.danger.opacity(0.10))),
            DiffKind::Context => (colors.fg_muted, None),
        };
        let mut row = div()
            .w_full()
            .px_3()
            .flex()
            .gap_2()
            .font_family(theme.mono_family.clone())
            .text_size(theme.text_size(TextSize::Xs))
            .text_color(ink);
        if let Some(wash) = wash {
            row = row.bg(wash);
        }
        lines = lines.child(
            row.child(
                // The diff's own indentation is its content: leading spaces travel
                // as no-break ones so a wrapped row keeps them.
                div()
                    .min_w_0()
                    .child(SharedString::from(line.replace(' ', "\u{a0}"))),
            ),
        );
    }
    let mut column = div().flex_1().min_h_0().flex().flex_col().child(header);
    column = column.child(
        div().flex_1().min_h_0().child(
            ScrollArea::new("review-diff")
                .vertical()
                .track_scroll(&state.diff_scroll)
                .size_full()
                .child(lines),
        ),
    );
    if diff.truncated {
        column = column.child(
            div()
                .px_3()
                .py_1()
                .text_size(theme.text_size(TextSize::Xs))
                .text_color(colors.warning)
                .child(t("shell.review.truncated")),
        );
    }
    column.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_read_by_its_first_marker_not_its_words() {
        assert_eq!(diff_kind("diff --git a/x b/x"), DiffKind::Meta);
        assert_eq!(diff_kind("--- a/x"), DiffKind::Meta);
        assert_eq!(diff_kind("+++ b/x"), DiffKind::Meta);
        assert_eq!(diff_kind("@@ -1,2 +1,3 @@"), DiffKind::Hunk);
        assert_eq!(diff_kind("+added"), DiffKind::Added);
        assert_eq!(diff_kind("-removed"), DiffKind::Removed);
        assert_eq!(diff_kind(" unchanged"), DiffKind::Context);
        assert_eq!(diff_kind("\\ No newline at end of file"), DiffKind::Meta);
        assert_eq!(diff_kind(""), DiffKind::Context);
    }

    #[test]
    fn the_rows_keep_the_text_verbatim() {
        let rows = diff_rows("@@ -1 +1 @@\n-old\n+new");
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0], (DiffKind::Hunk, "@@ -1 +1 @@".into()));
        assert_eq!(rows[1], (DiffKind::Removed, "-old".into()));
        assert_eq!(rows[2], (DiffKind::Added, "+new".into()));
    }

    #[test]
    fn a_select_advances_the_generation() {
        let mut state = State::default();
        assert_eq!(state.generation(), 0);
        let first = state.select("a.txt".into(), false, false);
        assert_eq!(first, 1);
        let second = state.select("b.txt".into(), true, false);
        assert_eq!(second, 2);
        assert_eq!(state.selected().map(|s| s.path.as_str()), Some("b.txt"));
        assert!(state.selected().unwrap().staged);
    }

    #[test]
    fn a_new_sheet_starts_at_the_head() {
        let mut state = State::default();
        state.select("a.txt".into(), false, false);
        state.scroll.set_offset(point(px(0.), px(-40.)));
        state.diff_scroll.set_offset(point(px(0.), px(-90.)));
        state.open(None);
        assert_eq!(
            state.scroll.offset(),
            point(px(0.), px(0.)),
            "the reopened sheet lists the staged section first"
        );
        assert_eq!(state.diff_scroll.offset(), point(px(0.), px(0.)));
    }

    #[test]
    fn a_new_pick_reads_its_diff_from_the_first_line() {
        let mut state = State::default();
        state.diff_scroll.set_offset(point(px(0.), px(-90.)));
        state.select("a.txt".into(), false, false);
        assert_eq!(state.diff_scroll.offset(), point(px(0.), px(0.)));
        state.diff_scroll.set_offset(point(px(0.), px(-90.)));
        state.select("a.txt".into(), true, false);
        assert_eq!(
            state.diff_scroll.offset(),
            point(px(0.), px(0.)),
            "the other side of the same path is another pick"
        );
    }

    #[test]
    fn a_selection_the_listing_still_holds_is_kept() {
        let mut state = State::default();
        state.select("a.txt".into(), false, false);
        let worktree = ChangedFile {
            path: "a.txt".into(),
            worktree: 'M',
            ..ChangedFile::default()
        };
        assert!(!state.prune_selection(&[worktree]));
        assert_eq!(state.selected().map(|s| s.path.as_str()), Some("a.txt"));
    }

    #[test]
    fn a_selection_vanished_from_the_listing_is_dropped() {
        let mut state = State::default();
        state.select("a.txt".into(), true, false);
        let before = state.generation();
        // The file is still there, but only on the worktree side: the staged
        // row the reader picked is gone. (`index: ' '` is porcelain's "the
        // index side is clean"; the struct's default is no letter at all.)
        let only_worktree = ChangedFile {
            path: "a.txt".into(),
            index: ' ',
            worktree: 'M',
            ..ChangedFile::default()
        };
        assert!(state.prune_selection(&[only_worktree]));
        assert!(state.selected().is_none());
        assert_eq!(state.generation(), before + 1);
    }

    #[test]
    fn the_arrows_walk_the_drawn_order_and_clamp() {
        let files = vec![
            Selected {
                path: "s.txt".into(),
                staged: true,
                untracked: false,
            },
            Selected {
                path: "u1.txt".into(),
                staged: false,
                untracked: true,
            },
            Selected {
                path: "u2.txt".into(),
                staged: false,
                untracked: false,
            },
        ];
        assert_eq!(
            step(&files, None, true).map(|s| s.path),
            Some("s.txt".to_string())
        );
        assert_eq!(
            step(&files, None, false).map(|s| s.path),
            Some("u2.txt".to_string())
        );
        let first = files[0].clone();
        assert_eq!(
            step(&files, Some(&first), true).map(|s| s.path),
            Some("u1.txt".to_string())
        );
        let last = files[2].clone();
        assert_eq!(
            step(&files, Some(&last), true).map(|s| s.path),
            Some("u2.txt".to_string())
        );
        assert_eq!(
            step(&files, Some(&first), false).map(|s| s.path),
            Some("s.txt".to_string())
        );
    }

    #[test]
    fn a_path_on_both_sides_is_two_stops() {
        let files = vec![
            Selected {
                path: "a.txt".into(),
                staged: true,
                untracked: false,
            },
            Selected {
                path: "a.txt".into(),
                staged: false,
                untracked: false,
            },
        ];
        let staged = files[0].clone();
        assert_eq!(
            step(&files, Some(&staged), true),
            Some(files[1].clone()),
            "the next stop is the same path's other side",
        );
    }
}
