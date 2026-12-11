use rune::edit::{Key, KeyEvent};
use rune::{Color, Cursor, El, ScrollSpec, Tx, col, el, row, text_input};

use super::icons::Icon;
use super::{
    ACCENT, ACCENT_SURFACE, ACTIVE, BACKGROUND, BODY, BORDER, Button, HEADING, HOVER, INK, LABEL,
    META, MUTED, SURFACE, button, button_frame, color, divider, icon, label,
};
use crate::workspace::{Chart, Filter, State};

const TRIGGER: &str = "open-commands";
const QUERY: &str = "command-query";
const LIST: &str = "command-results";

#[derive(Clone)]
enum Action {
    NewTask,
    StartFocus,
    StopFocus,
    Filter(Filter),
    Chart(Chart),
    Task(usize),
    Tag(String),
}

struct ResultRow<'a> {
    title: &'a str,
    icon: Icon,
    action: Action,
}

impl ResultRow<'_> {
    fn category(&self) -> &'static str {
        match self.action {
            Action::Task(_) => "Task",
            Action::Tag(_) => "Tag",
            _ => "Action",
        }
    }
}

fn results(state: &State) -> Vec<ResultRow<'_>> {
    let timer = if state.active().is_some() {
        ("Stop and log focus", Icon::Stop, Action::StopFocus)
    } else {
        ("Start focus", Icon::Play, Action::StartFocus)
    };
    let mut entries: Vec<_> = [
        ("New task", Icon::Add, Action::NewTask),
        timer,
        ("Show open tasks", Icon::Tasks, Action::Filter(Filter::Open)),
        (
            "Show completed tasks",
            Icon::Check,
            Action::Filter(Filter::Done),
        ),
        ("Show all tasks", Icon::Tasks, Action::Filter(Filter::All)),
        ("Show time trend", Icon::Chart, Action::Chart(Chart::Trend)),
    ]
    .into_iter()
    .filter(|(_, _, action)| {
        !matches!(action, Action::StartFocus)
            || state
                .selected
                .is_some_and(|index| !state.tasks()[index].done)
    })
    .map(|(title, icon, action)| ResultRow {
        title,
        icon,
        action,
    })
    .collect();
    entries.extend(
        state
            .tasks()
            .iter()
            .enumerate()
            .map(|(index, task)| ResultRow {
                title: &task.title,
                icon: Icon::Tasks,
                action: Action::Task(index),
            }),
    );
    entries.extend(state.known_tags().into_iter().map(|tag| ResultRow {
        title: tag,
        icon: Icon::Tag,
        action: Action::Tag(tag.to_owned()),
    }));
    let query = state.palette.query.text.trim().to_lowercase();
    if !query.is_empty() {
        entries.retain(|entry| {
            let mut terms = format!(
                "{} {}",
                entry.title.to_lowercase(),
                entry.category().to_lowercase()
            );
            if let Action::Task(index) = entry.action {
                for tag in &state.tasks()[index].tags {
                    terms.push(' ');
                    terms.push_str(tag);
                }
            }
            query.split_whitespace().all(|word| terms.contains(word))
        });
    }
    entries
}

fn shortcut(key: &KeyEvent) -> bool {
    !key.mods.alt
        && !key.mods.shift
        && (key.is_command('k')
            || ((key.mods.ctrl || key.mods.logo)
                && matches!(&key.key, Key::Text(text) if text.eq_ignore_ascii_case("k"))))
}

pub(super) fn handle_shortcut(state: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    if !shortcut(key) {
        return false;
    }
    if !tx.key_repeat() {
        toggle(state, tx);
    }
    true
}

pub(super) fn toggle(state: &mut State, tx: &mut Tx) {
    if state.palette.open {
        close(state, tx);
    } else {
        tx.instant();
        state.palette.open = true;
        state.palette.query.replace_text("");
        state.palette.selected = 0;
        state.palette.return_focus = tx.focused().map(str::to_owned);
        tx.focus(QUERY, false);
    }
}

fn close(state: &mut State, tx: &mut Tx) {
    tx.instant();
    state.palette.open = false;
    tx.return_focus(
        state
            .palette
            .return_focus
            .take()
            .unwrap_or_else(|| TRIGGER.into()),
        true,
    );
}

fn run(state: &mut State, action: Action, tx: &mut Tx) {
    close(state, tx);
    match action {
        Action::NewTask => {
            tx.scroll_into_view("task-title");
            tx.focus("task-title", true);
        }
        Action::StartFocus => state.start(tx),
        Action::StopFocus => state.stop(),
        Action::Filter(filter) => {
            state.filter = filter;
            state.tag_filter = None;
            tx.scroll_into_view("task-title");
        }
        Action::Chart(chart) => {
            state.chart = chart;
            tx.scroll_into_view("chart-trend");
        }
        Action::Task(index) => {
            if !state.includes_task(&state.tasks()[index]) {
                state.filter = Filter::All;
                state.tag_filter = None;
            }
            state.select(index);
            let key = format!("select-{index}");
            tx.scroll_into_view(&key);
            tx.focus(key, true);
        }
        Action::Tag(tag) => {
            let key = format!("tag-filter-{tag}");
            state.tag_filter = Some(tag);
            tx.scroll_into_view(&key);
            tx.focus(key, true);
        }
    }
}

fn run_selected(state: &mut State, tx: &mut Tx) {
    if let Some(entry) = results(state).into_iter().nth(state.palette.selected) {
        run(state, entry.action, tx);
    }
}

fn key_input(state: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    let down = match key.key {
        Key::Down => true,
        Key::Up => false,
        _ => return false,
    };
    let count = results(state).len();
    if count > 0 {
        let selected = state.palette.selected.min(count - 1);
        state.palette.selected = if down {
            (selected + 1) % count
        } else {
            selected.checked_sub(1).unwrap_or(count - 1)
        };
        tx.instant();
        tx.scroll_into_view_in(LIST, format!("command-result-{}", state.palette.selected));
    }
    true
}

fn keycap(caption: &str) -> El {
    el().center()
        .h(21.)
        .px(5.)
        .radius(4.)
        .fill(color(ACTIVE))
        .child(label(caption, META, MUTED))
}

pub(super) fn trigger() -> El {
    let shortcut = if cfg!(target_os = "macos") {
        "⌘ K"
    } else {
        "Ctrl+K"
    };
    button_frame(
        TRIGGER,
        "Open command palette",
        Button::Secondary,
        true,
        toggle,
    )
    .child(
        row()
            .center_y()
            .gap(7.)
            .child(icon(Icon::Search, MUTED))
            .child(keycap(shortcut)),
    )
}

pub(super) fn view(state: &State, window_height: f32) -> El {
    let matches = results(state);
    let mut query = text_input(&state.palette.query, BODY)
        .key(QUERY)
        .label("Search tasks, tags, and actions")
        .placeholder("Search tasks, tags, and actions", color(MUTED))
        .color(color(INK))
        .single_line()
        .grow(1.)
        .min_w(0.)
        .h(39.)
        .px(10.)
        .py(9.)
        .radius(7.)
        .fill(color(BACKGROUND))
        .border(1., color(BORDER))
        .focus_border(color(ACCENT))
        .on_edit(|state: &mut State| &mut state.palette.query)
        .on_input_key(key_input)
        .on_input_change(|state: &mut State, tx| {
            state.palette.selected = 0;
            tx.scroll_into_view_in(LIST, "command-result-0");
        })
        .on_submit(run_selected);
    if !matches.is_empty() {
        query = query.active_descendant(format!("command-result-{}", state.palette.selected));
    }

    let mut list = col().gap(4.).padding(8.);
    if matches.is_empty() {
        list = list.child(
            row()
                .h(56.)
                .center()
                .child(label("No matches", BODY, MUTED).role("status")),
        );
    }
    let count = matches.len();
    for (index, entry) in matches.into_iter().enumerate() {
        let selected = index == state.palette.selected;
        let category = entry.category();
        list = list.child(
            row()
                .key(format!("command-result-{index}"))
                .role("option")
                .label(entry.title)
                .description(category)
                .checked(selected)
                .focusable(true)
                .press_on_return()
                .focus_ring(2., -2., color(ACCENT))
                .w_full()
                .h(38.)
                .px(11.)
                .gap(10.)
                .center_y()
                .radius(7.)
                .fill(color(if selected { ACCENT_SURFACE } else { SURFACE }))
                .hover_fill(color(HOVER))
                .cursor(Cursor::Pointer)
                .on_press(move |state: &mut State, tx: &mut Tx| {
                    run(state, entry.action.clone(), tx)
                })
                .child(icon(entry.icon, if selected { ACCENT } else { MUTED }))
                .child(
                    label(entry.title, BODY, INK)
                        .grow(1.)
                        .min_w(0.)
                        .truncate_fade(),
                )
                .child(label(category, LABEL, MUTED)),
        );
    }
    let list_height = (count.max(1) as f32 * 42. + 12.)
        .max(72.)
        .min((window_height - 184.).min(314.));
    let dialog = col()
        .key("command-palette")
        .role("dialog")
        .label("Command palette")
        .modal_tx(true, close)
        .on_key_preview(handle_shortcut)
        .on_escape(close)
        .w_full()
        .max_w(550.)
        .radius(13.)
        .border(1., color(BORDER))
        .fill(color(SURFACE))
        .shadow(12., 30., Color::BLACK.alpha(0.5))
        .child(
            col()
                .padding(14.)
                .gap(10.)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .child(
                            label("Command palette", HEADING, INK)
                                .role("heading")
                                .level(2),
                        )
                        .child(
                            button("close-commands", "Close", Button::Quiet, true, close).h(28.),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.)
                        .child(icon(Icon::Search, ACCENT))
                        .child(query),
                ),
        )
        .child(divider())
        .child(
            col()
                .key(LIST)
                .role("listbox")
                .label("Search results")
                .w_full()
                .h(list_height)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(list),
        )
        .child(divider())
        .child(
            row()
                .h(43.)
                .px(14.)
                .center_y()
                .gap(7.)
                .child(keycap("↑↓"))
                .child(label("Navigate", LABEL, MUTED))
                .child(keycap("Enter"))
                .child(label("Run", LABEL, MUTED))
                .child(keycap("Esc"))
                .child(label("Close", LABEL, MUTED)),
        );
    el().key("command-scrim")
        .pin(Some(0.), Some(0.), Some(0.), Some(0.))
        .padding(18.)
        .fill(Color::BLACK.alpha(0.62))
        .center()
        .child(dialog)
}
