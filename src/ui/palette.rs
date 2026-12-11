use rune::edit::{Key, KeyEvent};
use rune::{Color, Cursor, El, ScrollSpec, Tx, col, el, row, text_input};

use super::icons::Icon;
use super::{
    ACCENT, ACCENT_SURFACE, ACTIVE, BACKGROUND, BODY, BORDER, Button, CONTROL_BORDER, HEADING,
    HOVER, INK, LABEL, META, MUTED, SURFACE, button, button_frame, color, divider, icon, label,
};
use crate::workspace::{Chart, Filter, PaletteView, State};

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

pub(super) fn handle_shortcut(state: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    let action: fn(&mut State, &mut Tx) = if super::command_shortcut(key, 'k') {
        toggle
    } else if super::command_shortcut(key, 'n') {
        new_task
    } else {
        return false;
    };
    if !tx.key_repeat() {
        action(state, tx);
    }
    true
}

fn toggle(state: &mut State, tx: &mut Tx) {
    if state.palette.view.is_some() {
        close(state, tx);
    } else {
        tx.instant();
        state.palette.view = Some(PaletteView::Search);
        state.palette.query.replace_text("");
        state.palette.selected = 0;
        state.palette.return_focus = tx.focused().map(str::to_owned);
        tx.focus(QUERY, false);
    }
}

fn close(state: &mut State, tx: &mut Tx) {
    tx.instant();
    if matches!(state.palette.view, Some(PaletteView::Task { .. })) {
        state.clear_draft();
    }
    state.palette.view = None;
    tx.return_focus(
        state
            .palette
            .return_focus
            .take()
            .unwrap_or_else(|| TRIGGER.into()),
        true,
    );
}

fn back(state: &mut State, tx: &mut Tx) {
    if matches!(
        state.palette.view,
        Some(PaletteView::Task {
            back_to_search: true
        })
    ) {
        state.clear_draft();
        state.palette.view = Some(PaletteView::Search);
        tx.instant();
        tx.focus(QUERY, false);
        tx.scroll_into_view_in(LIST, format!("command-result-{}", state.palette.selected));
    } else {
        close(state, tx);
    }
}

pub(super) fn new_task(state: &mut State, tx: &mut Tx) {
    if matches!(state.palette.view, Some(PaletteView::Task { .. })) {
        tx.focus("task-title", true);
        return;
    }
    state.clear_draft();
    open_task(state, tx);
}

pub(super) fn edit_task(state: &mut State, tx: &mut Tx, index: usize) {
    state.edit(index);
    open_task(state, tx);
}

fn open_task(state: &mut State, tx: &mut Tx) {
    let back_to_search = matches!(state.palette.view, Some(PaletteView::Search));
    if state.palette.view.is_none() {
        state.palette.return_focus = tx.focused().map(str::to_owned);
    }
    state.palette.view = Some(PaletteView::Task { back_to_search });
    tx.instant();
    tx.focus("task-title", false);
}

fn submit_task(state: &mut State, tx: &mut Tx) {
    if state.submit(tx) {
        close(state, tx);
    }
}

fn run(state: &mut State, action: Action, tx: &mut Tx) {
    if !matches!(action, Action::NewTask) {
        close(state, tx);
    }
    match action {
        Action::NewTask => new_task(state, tx),
        Action::StartFocus => state.start(tx),
        Action::StopFocus => state.stop(),
        Action::Filter(filter) => {
            state.filter = filter;
            state.tag_filter = None;
            tx.scroll_into_view("task-queue");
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

pub(super) fn trigger(compact: bool) -> El {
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
            .children((!compact).then(|| label("Search", LABEL, INK)))
            .child(keycap(shortcut)),
    )
}

fn search(state: &State, window_height: f32) -> El {
    let matches = results(state);
    let mut query = text_input(&state.palette.query, BODY)
        .key(QUERY)
        .autofocus()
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

    let mut list = col().gap(2.).padding(6.);
    if matches.is_empty() {
        list = list.child(
            row()
                .h(40.)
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
                .h(36.)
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
    let list_height = (count as f32 * 38. + 10.)
        .max(52.)
        .min((window_height - 150.).min(278.));
    col()
        .key("command-search")
        .w_full()
        .child(
            row()
                .w_full()
                .padding(12.0)
                .center_y()
                .gap(9.0)
                .child(icon(Icon::Search, MUTED))
                .child(query)
                .child(
                    button("close-commands", "Esc", Button::Quiet, true, close)
                        .h(30.0)
                        .label("Close command menu"),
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
                .h(36.)
                .px(14.)
                .center_y()
                .gap(7.)
                .child(keycap("↑↓"))
                .child(label("Navigate", LABEL, MUTED))
                .child(keycap("Enter"))
                .child(label("Run", LABEL, MUTED)),
        )
}

fn composer(state: &State, back_to_search: bool) -> El {
    let editing = state.editing.is_some();
    let title = if editing { "Edit task" } else { "New task" };
    let field = |value: &rune::edit::TextEdit,
                 key,
                 caption,
                 hint,
                 edit: fn(&mut State) -> &mut rune::edit::TextEdit| {
        let input = text_input(value, BODY)
            .key(key)
            .label(caption)
            .placeholder(hint, color(MUTED))
            .color(color(INK))
            .single_line()
            .w_full()
            .h(38.0)
            .px(10.0)
            .py(9.0)
            .radius(9.0)
            .fill(color(BACKGROUND))
            .border(1.0, color(CONTROL_BORDER))
            .focus_border(color(ACCENT))
            .on_edit(edit)
            .on_submit(submit_task);
        col()
            .w_full()
            .min_w(0.0)
            .gap(5.0)
            .child(label(caption, LABEL, INK))
            .child(if key == "task-title" {
                input.autofocus()
            } else {
                input
            })
    };
    let mut fields = col()
        .w_full()
        .padding(16.0)
        .gap(12.0)
        .child(field(
            &state.title,
            "task-title",
            "Task name",
            "What needs doing?",
            |state| &mut state.title,
        ))
        .child(
            row()
                .w_full()
                .gap(10.0)
                .items_start()
                .child(col().w(112.0).child(field(
                    &state.estimate,
                    "task-estimate",
                    "Estimate",
                    "Minutes",
                    |state| &mut state.estimate,
                )))
                .child(col().grow(1.0).min_w(0.0).child(field(
                    &state.tags,
                    "task-tags",
                    "Tags",
                    "Comma-separated",
                    |state| &mut state.tags,
                ))),
        );
    if let Some(error) = state.draft_error {
        fields = fields.child(label(error, LABEL, INK).key("task-error").role("alert"));
    }
    col()
        .key("task-composer")
        .w_full()
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .px(16.0)
                .py(12.0)
                .child(icon(if editing { Icon::Tasks } else { Icon::Add }, MUTED))
                .child(label(title, HEADING, INK).role("heading").level(2)),
        )
        .child(divider())
        .child(fields)
        .child(divider())
        .child(
            row()
                .w_full()
                .center_y()
                .justify_end()
                .px(16.0)
                .py(12.0)
                .gap(8.0)
                .child(button(
                    "cancel-edit",
                    if back_to_search { "Back" } else { "Cancel" },
                    Button::Secondary,
                    true,
                    back,
                ))
                .child(button(
                    "submit-task",
                    if editing { "Save changes" } else { "Add task" },
                    Button::Primary,
                    true,
                    submit_task,
                )),
        )
}

pub(super) fn view(state: &State, view: PaletteView, window_height: f32) -> El {
    let (title, content) = match view {
        PaletteView::Search => ("Command menu", search(state, window_height)),
        PaletteView::Task { back_to_search } => (
            if state.editing.is_some() {
                "Edit task"
            } else {
                "New task"
            },
            composer(state, back_to_search),
        ),
    };
    let dialog = col()
        .key("command-palette")
        .role("dialog")
        .label(title)
        .modal_tx(true, close)
        .on_key_preview(handle_shortcut)
        .on_escape(back)
        .w_full()
        .max_w(510.0)
        .radius(20.0)
        .border(1.0, color(CONTROL_BORDER))
        .fill(color(SURFACE))
        .shadow(12.0, 30.0, Color::BLACK.alpha(0.5))
        .child(content);
    el().key("command-scrim")
        .pin(Some(0.), Some(0.), Some(0.), Some(0.))
        .padding(16.)
        .fill(Color::BLACK.alpha(0.68))
        .center()
        .child(dialog)
}
