//! The root GPUI view: title bar, three placeholder panes, and a status line.

use gpui::{Context, FocusHandle, KeyDownEvent, Window, div, prelude::*, rgb};

use crate::vim::VimState;

const NAV_ITEMS: [&str; 5] = ["Inbox", "Next Actions", "Projects", "Someday", "Log"];
const MAIN_ITEMS: [&str; 6] = [
    "Placeholder item 1",
    "Placeholder item 2",
    "Placeholder item 3",
    "Placeholder item 4",
    "Placeholder item 5",
    "Placeholder item 6",
];

const BG: u32 = 0x1e1e2e;
const PANE_BG: u32 = 0x181825;
const BORDER: u32 = 0x313244;
const TEXT: u32 = 0xcdd6f4;
const MUTED: u32 = 0x7f849c;
const SELECTED_BG: u32 = 0x45475a;

pub struct GoyoApp {
    vim: VimState,
    focus_handle: FocusHandle,
}

impl GoyoApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            vim: VimState::new(MAIN_ITEMS.len()),
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let changed = match keystroke.key_char.as_deref() {
            Some(ch) => self.vim.handle_char(ch),
            None => self.vim.handle_named_key(&keystroke.key),
        };
        if changed {
            cx.notify();
        }
    }
}

impl Render for GoyoApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("goyo-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .child(title_bar())
            .child(
                div()
                    .flex()
                    .flex_1()
                    .child(nav_pane())
                    .child(main_pane(self.vim.selected))
                    .child(inspector_pane(self.vim.selected)),
            )
            .child(status_bar(&self.vim))
    }
}

fn title_bar() -> impl IntoElement {
    div()
        .px_3()
        .py_2()
        .border_b_1()
        .border_color(rgb(BORDER))
        .text_lg()
        .child("Goyo 고요")
}

fn pane() -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .bg(rgb(PANE_BG))
        .border_r_1()
        .border_color(rgb(BORDER))
}

fn pane_heading(text: &'static str) -> impl IntoElement {
    div().pb_2().text_xs().text_color(rgb(MUTED)).child(text)
}

fn nav_pane() -> impl IntoElement {
    pane()
        .w(gpui::px(200.0))
        .child(pane_heading("NAVIGATION"))
        .children(NAV_ITEMS.iter().enumerate().map(|(index, label)| {
            // Placeholder: the nav list is static for now, first entry highlighted.
            row(label, index == 0)
        }))
}

fn main_pane(selected: usize) -> impl IntoElement {
    pane()
        .flex_1()
        .child(pane_heading("LIST / DETAIL"))
        .children(
            MAIN_ITEMS
                .iter()
                .enumerate()
                .map(|(index, label)| row(label, index == selected)),
        )
}

fn inspector_pane(selected: usize) -> impl IntoElement {
    pane()
        .w(gpui::px(260.0))
        .border_r_0()
        .child(pane_heading("INSPECTOR"))
        .child(format!("Selected: {}", MAIN_ITEMS[selected]))
        .child(
            div()
                .text_sm()
                .text_color(rgb(MUTED))
                .child("Details and status will appear here."),
        )
}

fn row(label: &'static str, selected: bool) -> impl IntoElement {
    let background = if selected { SELECTED_BG } else { PANE_BG };
    div()
        .px_2()
        .py_1()
        .rounded_md()
        .bg(rgb(background))
        .child(label)
}

fn status_bar(vim: &VimState) -> impl IntoElement {
    let mode = vim.mode;

    div()
        .flex()
        .justify_between()
        .px_3()
        .py_1()
        .border_t_1()
        .border_color(rgb(BORDER))
        .text_sm()
        .child(
            div()
                .text_color(rgb(MUTED))
                .child(format!("-- {} --", mode.label())),
        )
        .child(div().child(mode.prompt()))
        .child(
            div()
                .text_color(rgb(MUTED))
                .child("j/k move · / search · : command · esc cancel"),
        )
}
