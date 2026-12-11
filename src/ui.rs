mod charts;
mod icons;
mod palette;
mod timeline;

use chrono::{Local, NaiveDate};
use icons::{Icon, dial, icon};
use rune::edit::{Key, KeyEvent};
use rune::{Color, Cursor, Cx, El, ScrollSpec, TextStyle, Tx, col, el, row, text, text_input};

use crate::workspace::{Chart, Filter, Period, State, Task};

const BACKGROUND: &str = "#0d1015";
const SURFACE: &str = "#151a22";
const HOVER: &str = "#202837";
const ACTIVE: &str = "#293345";
const BORDER: &str = "#303c4d";
const CONTROL_BORDER: &str = "#495b74";
const INK: &str = "#f0f4fa";
const MUTED: &str = "#a8b3c5";
const ACCENT: &str = "#99c0ff";
const ACCENT_HOVER: &str = "#b7d3ff";
const ACCENT_PRESSED: &str = "#7cabf1";
const ACCENT_INK: &str = "#10213c";
const ACCENT_SURFACE: &str = "#203552";
const FOCUS_SURFACE: &str = "#151f30";
const FOCUS_BORDER: &str = "#364e71";
const ERROR: &str = "#ffaaa5";

const TITLE: TextStyle = TextStyle::new(39.0, 600.0).tracking(-1.9).lh(46.0);
const HEADING: TextStyle = TextStyle::new(17.0, 600.0).tracking(-0.35).lh(23.0);
const BODY: TextStyle = TextStyle::new(14.0, 400.0).lh(20.0);
const LABEL: TextStyle = TextStyle::new(13.0, 500.0).lh(18.0);
const META: TextStyle = TextStyle::new(12.0, 400.0).mono().lh(18.0);
const FIGURE: TextStyle = TextStyle::new(23.0, 500.0).mono().tracking(-1.0).lh(30.0);
const TIMER: TextStyle = TextStyle::new(43.0, 500.0).mono().tracking(-1.9).lh(51.0);

fn color(token: &str) -> Color {
    rune::color::hex(token).expect("valid Geist color token")
}

fn label(value: impl Into<String>, style: TextStyle, tone: &str) -> El {
    text(value.into()).font(style).color(color(tone))
}

fn heading(value: &str, level: u32, style: TextStyle) -> El {
    label(value, style, INK).role("heading").level(level)
}

fn divider() -> El {
    el().w_full().h(1.0).fill(color(BORDER))
}

#[derive(PartialEq)]
enum Button {
    Primary,
    Secondary,
    Quiet,
    Selected,
}

fn button(
    key: &str,
    caption: &str,
    kind: Button,
    enabled: bool,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let tone = if kind == Button::Primary && enabled {
        ACCENT_INK
    } else if kind == Button::Quiet || !enabled {
        MUTED
    } else {
        INK
    };
    button_frame(key, caption, kind, enabled, press).child(label(caption, LABEL, tone))
}

fn button_frame(
    key: &str,
    caption: &str,
    kind: Button,
    enabled: bool,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let primary = kind == Button::Primary && enabled;
    let (fill, hover, pressed, border) = if primary {
        (ACCENT, ACCENT_HOVER, ACCENT_PRESSED, ACCENT)
    } else if kind == Button::Selected {
        (ACTIVE, HOVER, ACTIVE, CONTROL_BORDER)
    } else if kind == Button::Quiet {
        (SURFACE, HOVER, ACTIVE, SURFACE)
    } else {
        (SURFACE, HOVER, ACTIVE, CONTROL_BORDER)
    };
    let control = el()
        .key(key)
        .role("button")
        .label(caption)
        .disabled(!enabled)
        .focusable(enabled)
        .focus_ring(2.0, 2.0, color(ACCENT))
        .h(36.0)
        .px(12.0)
        .center()
        .radius(7.0)
        .fill(color(fill))
        .border(1.0, color(border));
    if enabled {
        control
            .cursor(Cursor::Pointer)
            .hover_fill(color(hover))
            .press_fill(color(pressed))
            .on_press(press)
    } else {
        control
    }
}

fn tab(
    caption: &str,
    key: &str,
    selected: bool,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    button(
        key,
        caption,
        if selected {
            Button::Selected
        } else {
            Button::Quiet
        },
        true,
        move |state, tx| {
            tx.instant();
            press(state, tx);
        },
    )
    .checked(selected)
}

fn panel() -> El {
    col()
        .w_full()
        .min_w(0.0)
        .radius(14.0)
        .border(1.0, color(BORDER))
        .fill(color(SURFACE))
}

fn elapsed(seconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn duration(seconds: u64) -> String {
    match seconds {
        0 => "0m".into(),
        1..=59 => format!("{seconds}s"),
        60..=3599 => format!("{}m", seconds / 60),
        _ => format!("{}h {:02}m", seconds / 3600, seconds / 60 % 60),
    }
}

fn section_title(kind: Icon, caption: &str) -> El {
    row()
        .center_y()
        .gap(9.0)
        .child(icon(kind, MUTED))
        .child(heading(caption, 2, HEADING))
}

fn action_icon(
    key: String,
    caption: String,
    kind: Icon,
    enabled: bool,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let control = el()
        .key(key)
        .label(caption)
        .role("button")
        .size(34.0, 34.0)
        .center()
        .radius(8.0)
        .focusable(enabled)
        .disabled(!enabled)
        .focus_ring(2.0, 1.0, color(ACCENT))
        .child(icon(kind, if enabled { ACCENT } else { MUTED }));
    if enabled {
        control
            .fill(color(ACCENT_SURFACE))
            .hover_fill(color(ACTIVE))
            .press_fill(color(HOVER))
            .cursor(Cursor::Pointer)
            .on_press(press)
    } else {
        control
    }
}

fn task_name(task: &Task) -> El {
    let mut name = col().grow(1.0).min_w(0.0).gap(3.0).child(
        label(&task.title, BODY, if task.done { MUTED } else { INK })
            .w_full()
            .truncate_fade(),
    );
    if !task.tags.is_empty() {
        let mut tags = row().w_full().gap(4.0);
        for tag in task.tags.iter().take(2) {
            tags = tags.child(
                el().max_w(104.0)
                    .min_w(0.0)
                    .shrink()
                    .px(5.0)
                    .radius(4.0)
                    .fill(color(ACTIVE))
                    .child(label(tag, META, MUTED).truncate_fade()),
            );
        }
        if task.tags.len() > 2 {
            tags = tags.child(label(format!("+{}", task.tags.len() - 2), META, MUTED));
        }
        name = name.child(tags);
    }
    name
}

fn tag_filters(state: &State) -> El {
    let mut filters = row()
        .key("tag-filters")
        .w_full()
        .flex_wrap()
        .center_y()
        .gap(5.0)
        .px(16.0)
        .py(8.0);
    let known = state.known_tags();
    if known.is_empty() {
        return filters.h(0.0).py(0.0);
    }
    filters = filters.child(icon(Icon::Tag, MUTED));
    for (key, tag) in std::iter::once(("tag-filter-clear".to_owned(), None)).chain(
        known
            .into_iter()
            .map(|tag| (format!("tag-filter-{tag}"), Some(tag))),
    ) {
        let selected = state.tag_filter.as_deref() == tag;
        let tag_value = tag.map(str::to_owned);
        let title = tag.unwrap_or("All tags");
        filters = filters.child(
            button_frame(
                &key,
                title,
                if selected {
                    Button::Selected
                } else {
                    Button::Quiet
                },
                true,
                move |state, tx| {
                    tx.instant();
                    state.tag_filter.clone_from(&tag_value);
                },
            )
            .h(28.0)
            .px(8.0)
            .max_w(180.0)
            .checked(selected)
            .child(label(title, LABEL, if selected { INK } else { MUTED }).truncate_fade()),
        );
    }
    filters
}

fn task_row(index: usize, task: &Task, state: &State) -> El {
    let selected = state.selected == Some(index);
    let active = state.active() == Some(index);
    let height = if task.tags.is_empty() { 46.0 } else { 55.0 };
    let checkbox = el()
        .size(17.0, 17.0)
        .radius(5.0)
        .center()
        .fill(color(if task.done { ACCENT } else { BACKGROUND }))
        .border(1.0, color(if task.done { ACCENT } else { CONTROL_BORDER }));
    let check = el()
        .size(36.0, height)
        .center()
        .key(format!("done-{index}"))
        .role("checkbox")
        .checked(task.done)
        .label(format!(
            "{} {}",
            if task.done { "Reopen" } else { "Complete" },
            task.title
        ))
        .focusable(true)
        .focus_ring(2.0, -2.0, color(ACCENT))
        .radius(8.0)
        .cursor(Cursor::Pointer)
        .hover_fill(color(HOVER))
        .press_fill(color(ACTIVE))
        .on_press(move |state: &mut State| state.toggle_done(index))
        .child(if task.done {
            checkbox.child(icon(Icon::Check, ACCENT_INK))
        } else {
            checkbox
        });

    let mut details = row()
        .grow(1.0)
        .min_w(0.0)
        .center_y()
        .gap(10.0)
        .h(height)
        .key(format!("select-{index}"))
        .role("button")
        .label(format!("Select {}", task.title))
        .checked(selected)
        .focusable(true)
        .focus_ring(2.0, -2.0, color(ACCENT))
        .radius(8.0)
        .cursor(Cursor::Pointer)
        .hover_fill(color(HOVER))
        .press_fill(color(ACTIVE))
        .on_press(move |state: &mut State| state.select(index))
        .description(if task.tags.is_empty() {
            String::new()
        } else {
            format!("Tags: {}", task.tags.join(", "))
        })
        .child(task_name(task));
    if active {
        details = details.child(label("Focusing", LABEL, ACCENT));
    }
    if let Some(minutes) = task.planned_minutes {
        details = details.child(label(duration(u64::from(minutes) * 60), META, MUTED));
    }

    let action = if active {
        action_icon(
            format!("stop-row-{index}"),
            format!("Stop timing {}", task.title),
            Icon::Stop,
            true,
            |state, _| state.stop(),
        )
    } else if !task.done {
        action_icon(
            format!("start-row-{index}"),
            format!("Start timing {}", task.title),
            Icon::Play,
            state.active().is_none(),
            move |state, tx| state.start_task(index, tx),
        )
    } else {
        el().w(34.0)
    };

    row()
        .key(format!("task-{index}"))
        .w_full()
        .center_y()
        .pl(8.0)
        .pr(10.0)
        .gap(7.0)
        .radius(8.0)
        .fill(color(if selected || active { HOVER } else { SURFACE }))
        .border_sides(
            [0.0, 0.0, 0.0, 2.0],
            color(if active {
                ACCENT
            } else if selected {
                CONTROL_BORDER
            } else {
                SURFACE
            }),
        )
        .child(check)
        .child(details)
        .child(action)
}

fn task_list(state: &State) -> El {
    let add_label = if state.editing.is_some() {
        "Save"
    } else {
        "Add task"
    };
    let title = text_input(&state.title, BODY)
        .key("task-title")
        .label("Task name")
        .placeholder(
            if state.editing.is_some() {
                "Edit task name"
            } else {
                "New task"
            },
            color(MUTED),
        )
        .color(color(INK))
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .h(36.0)
        .px(10.0)
        .py(8.0)
        .radius(7.0)
        .fill(color(BACKGROUND))
        .border(1.0, color(CONTROL_BORDER))
        .focus_border(color(ACCENT))
        .on_edit(|state: &mut State| &mut state.title)
        .on_submit(State::submit);
    let estimate = text_input(&state.estimate, META)
        .key("task-estimate")
        .label("Estimated minutes, optional")
        .placeholder("Est. min", color(MUTED))
        .color(color(INK))
        .single_line()
        .w(80.0)
        .h(36.0)
        .px(10.0)
        .py(9.0)
        .radius(7.0)
        .fill(color(BACKGROUND))
        .border(1.0, color(CONTROL_BORDER))
        .focus_border(color(ACCENT))
        .on_edit(|state: &mut State| &mut state.estimate)
        .on_submit(State::submit);
    let submit = if state.editing.is_some() {
        button(
            "submit-task",
            add_label,
            Button::Primary,
            true,
            State::submit,
        )
    } else {
        button_frame(
            "submit-task",
            add_label,
            Button::Primary,
            true,
            State::submit,
        )
        .child(
            row()
                .center_y()
                .gap(6.0)
                .child(icon(Icon::Add, ACCENT_INK))
                .child(label(add_label, LABEL, ACCENT_INK)),
        )
    };
    let form = row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(title)
        .child(estimate)
        .child(submit);
    let tags = text_input(&state.tags, BODY)
        .key("task-tags")
        .label("Tags, optional, separated by commas")
        .placeholder("Tags, separated by commas", color(MUTED))
        .color(color(INK))
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .h(32.0)
        .px(9.0)
        .py(6.0)
        .radius(7.0)
        .fill(color(BACKGROUND))
        .border(1.0, color(CONTROL_BORDER))
        .focus_border(color(ACCENT))
        .on_edit(|state: &mut State| &mut state.tags)
        .on_submit(State::submit);
    let mut tools = col().w_full().gap(8.0).padding(16.0).child(form).child(
        row()
            .w_full()
            .center_y()
            .gap(8.0)
            .child(icon(Icon::Tag, MUTED))
            .child(tags),
    );
    if let Some(error) = state.draft_error {
        tools = tools.child(label(error, LABEL, ERROR).key("task-error").role("alert"));
    }
    if state.editing.is_some() {
        tools = tools.child(row().key("edit-actions").child(button(
            "cancel-edit",
            "Cancel edit",
            Button::Quiet,
            true,
            |state, _| {
                state.clear_draft();
            },
        )));
    }
    let mut list = col().w_full().min_h(166.0).px(10.0).py(8.0).gap(3.0);
    let mut has_tasks = false;
    for (index, task) in state.tasks().iter().enumerate() {
        if state.includes_task(task) {
            has_tasks = true;
            list = list.child(task_row(index, task, state));
        }
    }
    if !has_tasks {
        let (title, help) = if state.tasks().is_empty() {
            (
                "No tasks yet",
                "Add a task above to plan your first focus session.",
            )
        } else if state.tag_filter.is_some() {
            ("No matching tasks", "Try another tag or task status.")
        } else if state.filter == Filter::Done {
            ("No completed tasks", "Check off a task to see it here.")
        } else {
            (
                "You're caught up",
                "Add a task or switch to All to review your list.",
            )
        };
        list = list.center().child(
            col()
                .key("empty-tasks")
                .w_full()
                .items_center()
                .padding(22.0)
                .gap(8.0)
                .child(
                    el().size(34.0, 34.0)
                        .radius(10.0)
                        .center()
                        .fill(color(ACTIVE))
                        .child(icon(Icon::Tasks, ACCENT)),
                )
                .child(label(title, HEADING, INK))
                .child(label(help, BODY, MUTED)),
        );
    }
    panel()
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .padding(16.0)
                .child(section_title(Icon::Tasks, "Task queue"))
                .child(
                    row()
                        .gap(3.0)
                        .child(tab(
                            "Open",
                            "filter-open",
                            state.filter == Filter::Open,
                            |state, _| state.filter = Filter::Open,
                        ))
                        .child(tab(
                            "Done",
                            "filter-done",
                            state.filter == Filter::Done,
                            |state, _| state.filter = Filter::Done,
                        ))
                        .child(tab(
                            "All",
                            "filter-all",
                            state.filter == Filter::All,
                            |state, _| state.filter = Filter::All,
                        )),
                ),
        )
        .child(divider())
        .child(tools)
        .child(divider())
        .child(tag_filters(state))
        .child(list)
}

fn focus_panel(state: &State, today: NaiveDate) -> El {
    let active = state.active();
    let target = active.or(state.selected);
    let task = target.map(|index| &state.tasks()[index]);
    let estimate = task
        .and_then(|task| task.planned_minutes)
        .map(|minutes| u64::from(minutes) * 60);
    let detail = task.map_or("Choose a task to start", |task| task.title.as_str());
    let timer_button = if active.is_some() {
        button(
            "stop-timer",
            "Stop and log",
            Button::Primary,
            true,
            |state, _| state.stop(),
        )
    } else {
        button(
            "start-timer",
            "Start focus",
            Button::Primary,
            task.is_some_and(|task| !task.done),
            State::start,
        )
    };
    let mut actions = row().gap(8.0).child(timer_button);
    if let Some(index) = target {
        actions = actions.child(button(
            "edit-task",
            "Edit task",
            Button::Secondary,
            state.editing.is_none(),
            move |state, tx| state.edit(index, tx),
        ));
    }
    let status = match (active, task) {
        (Some(_), _) => "In progress",
        (None, Some(task)) if !task.done => "Ready",
        _ => "Idle",
    };
    let progress = estimate
        .filter(|&seconds| seconds != 0)
        .map_or(0.0, |seconds| state.seconds as f32 / seconds as f32);
    let dial_center = if estimate.is_some() {
        label(
            format!("{:.0}%", progress.min(1.0) * 100.0),
            META,
            if active.is_some() { ACCENT } else { MUTED },
        )
        .role("group")
        .label("Estimate progress")
    } else {
        icon(Icon::Clock, MUTED)
    };
    panel()
        .fill(color(FOCUS_SURFACE))
        .border(1.0, color(FOCUS_BORDER))
        .linear_gradient(
            0.88,
            [(0.0, color(FOCUS_SURFACE)), (1.0, color(ACCENT_SURFACE))],
        )
        .padding(17.0)
        .gap(10.0)
        .justify_between()
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(section_title(Icon::Clock, "Focus session"))
                .child(
                    el().h(24.0)
                        .px(8.0)
                        .radius(6.0)
                        .center()
                        .fill(color(if active.is_some() {
                            ACCENT_SURFACE
                        } else {
                            HOVER
                        }))
                        .child(label(
                            status,
                            LABEL,
                            if active.is_some() { ACCENT } else { MUTED },
                        )),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    col()
                        .min_w(0.0)
                        .grow(1.0)
                        .child(
                            label(elapsed(state.seconds), TIMER, INK)
                                .key("elapsed")
                                .max_lines(1),
                        )
                        .child(
                            label(detail, BODY, if task.is_some() { INK } else { MUTED })
                                .max_lines(1),
                        )
                        .child(label(
                            estimate.map_or("No estimate".into(), |seconds| {
                                format!("{} estimated", duration(seconds))
                            }),
                            META,
                            MUTED,
                        )),
                )
                .child(dial(progress, dial_center)),
        )
        .child(actions)
        .child(if let Some(index) = target {
            col().w_full().gap(8.).child(divider()).child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .gap(6.)
                    .child(label("On this task today", LABEL, MUTED))
                    .child(label(
                        duration(state.task_time_on(index, today)),
                        META,
                        ACCENT,
                    )),
            )
        } else {
            el()
        })
}

fn recent_sessions(state: &State, today: NaiveDate) -> El {
    let mut entries = col().w_full().px(16.0).py(8.0);
    let mut sessions = state.recent_sessions().take(4).peekable();
    if sessions.peek().is_none() {
        entries = entries.py(16.0).child(
            label("Finished focus sessions appear here.", BODY, MUTED).key("empty-sessions"),
        );
    }
    for (index, task, date, seconds) in sessions {
        let date = if date.date_naive() == today {
            format!("Today, {}", date.format("%H:%M"))
        } else {
            date.format("%b %-d, %H:%M").to_string()
        };
        entries = entries.child(
            row()
                .key(format!("recent-{index}"))
                .w_full()
                .h(43.0)
                .center_y()
                .gap(10.0)
                .child(
                    el().size(26.0, 26.0)
                        .center()
                        .radius(7.0)
                        .fill(color(HOVER))
                        .child(icon(Icon::Clock, MUTED)),
                )
                .child(
                    label(&task.title, BODY, INK)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate_fade(),
                )
                .child(label(date, META, MUTED))
                .child(label(duration(seconds), META, ACCENT)),
        );
    }
    panel()
        .child(
            row()
                .w_full()
                .px(16.0)
                .py(13.0)
                .child(section_title(Icon::Clock, "Recent sessions")),
        )
        .child(divider())
        .child(entries)
}

fn breakdown(state: &State, totals: &[u64], total: u64, today: chrono::NaiveDate) -> El {
    let content = if total == 0 {
        col().min_h(92.0).padding(16.0).child(label(
            "Track a focus session to see how you spend your time.",
            BODY,
            MUTED,
        ))
    } else {
        match state.chart {
            Chart::Bars => charts::bars(state, totals, total),
            Chart::Share => charts::share(state, totals, total),
            Chart::Trend => charts::trend(&state.trend(today)),
        }
    };
    panel()
        .child(
            col()
                .w_full()
                .gap(8.0)
                .padding(16.0)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(section_title(Icon::Chart, "Time breakdown"))
                        .child(label(duration(total), FIGURE, INK)),
                )
                .child(
                    row()
                        .gap(3.0)
                        .child(tab(
                            "Today",
                            "period-today",
                            state.period == Period::Today,
                            |state, _| state.period = Period::Today,
                        ))
                        .child(tab(
                            "7 days",
                            "period-week",
                            state.period == Period::Week,
                            |state, _| state.period = Period::Week,
                        ))
                        .child(tab(
                            "All time",
                            "period-all",
                            state.period == Period::All,
                            |state, _| state.period = Period::All,
                        )),
                ),
        )
        .child(divider())
        .child(
            row()
                .w_full()
                .gap(3.0)
                .px(16.0)
                .py(6.0)
                .child(tab(
                    "Bars",
                    "chart-bars",
                    state.chart == Chart::Bars,
                    |state, _| state.chart = Chart::Bars,
                ))
                .child(tab(
                    "Share",
                    "chart-share",
                    state.chart == Chart::Share,
                    |state, _| state.chart = Chart::Share,
                ))
                .child(tab(
                    "Trend",
                    "chart-trend",
                    state.chart == Chart::Trend,
                    |state, _| state.chart = Chart::Trend,
                )),
        )
        .child(content.key(match state.chart {
            Chart::Bars => "view-bars",
            Chart::Share => "view-share",
            Chart::Trend => "view-trend",
        }))
}

pub fn on_key(state: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    if palette::handle_shortcut(state, key, tx) {
        return true;
    }
    if state.palette.open {
        return false;
    }
    if key.is_command('n') {
        tx.instant();
        tx.scroll_into_view("task-title");
        tx.focus("task-title", true);
        return true;
    }
    if key.key == Key::Escape && state.editing.is_some() {
        tx.instant();
        state.clear_draft();
        tx.focus("task-title", true);
        return true;
    }
    false
}

pub fn view(state: &State, cx: &mut Cx<State>) -> El {
    let wide = cx.window_size().0 >= 860.0;
    let gutter = if wide { 30.0 } else { 18.0 };
    let now = Local::now();
    let today = now.date_naive();
    let date = today.format("%a, %b %-d").to_string();
    let header = row()
        .w_full()
        .max_w(1280.0)
        .h(54.0)
        .px(gutter)
        .justify_between()
        .center_y()
        .child(
            row()
                .center_y()
                .gap(9.0)
                .child(
                    el().size(27.0, 27.0)
                        .radius(7.0)
                        .fill(color(ACCENT))
                        .center()
                        .child(icon(Icon::Logo, ACCENT_INK)),
                )
                .child(label("Bono", HEADING, INK)),
        )
        .child(
            row()
                .center_y()
                .gap(14.0)
                .child(
                    row()
                        .center_y()
                        .gap(7.0)
                        .child(icon(Icon::Calendar, MUTED))
                        .child(label(date, META, MUTED)),
                )
                .child(palette::trigger()),
        );

    let totals = state.totals(today);
    let tracked = totals.iter().copied().fold(0_u64, u64::saturating_add);
    let planned: u64 = state
        .tasks()
        .iter()
        .filter(|task| !task.done)
        .map(|task| u64::from(task.planned_minutes.unwrap_or_default()) * 60)
        .sum();
    let done = state.tasks().iter().filter(|task| task.done).count();
    let tasks = task_list(state);
    let focus = focus_panel(state, today);
    let activity = breakdown(state, &totals, tracked, today);
    let recent = recent_sessions(state, today);
    let day = timeline::view(state, now);
    let hero = if cx.window_size().0 >= 1040.0 {
        row()
            .w_full()
            .gap(14.)
            .items_stretch()
            .child(col().grow(1.).min_w(0.).child(day.grow(1.)))
            .child(col().w(348.).min_w(348.).child(focus.grow(1.)))
    } else {
        col().w_full().gap(14.).child(day).child(focus)
    };
    let columns = if wide {
        row()
            .w_full()
            .gap(14.)
            .items_start()
            .child(col().grow(11.).flex_basis(0.).min_w(0.).child(tasks))
            .child(
                col()
                    .grow(9.)
                    .flex_basis(0.)
                    .min_w(0.)
                    .gap(14.)
                    .child(activity)
                    .child(recent),
            )
    } else {
        col()
            .w_full()
            .gap(14.)
            .child(tasks)
            .child(activity)
            .child(recent)
    };
    let shortcut = if cfg!(target_os = "macos") {
        "⌘ N"
    } else {
        "Ctrl+N"
    };
    let new_task_label = if state.editing.is_some() {
        "Continue edit"
    } else {
        "New task"
    };
    let new_task = button_frame(
        "new-task",
        new_task_label,
        Button::Secondary,
        true,
        |_, tx| {
            tx.scroll_into_view("task-title");
            tx.focus("task-title", true);
        },
    )
    .child(
        row()
            .center_y()
            .gap(9.0)
            .child(label(new_task_label, LABEL, INK))
            .child(
                el().center()
                    .px(5.0)
                    .h(21.0)
                    .radius(4.0)
                    .fill(color(ACTIVE))
                    .child(label(shortcut, META, MUTED)),
            ),
    );
    let mut body = col()
        .w_full()
        .max_w(1280.0)
        .px(gutter)
        .py(22.0)
        .gap(16.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(heading("Your day", 1, TITLE))
                .child(new_task),
        );
    if let Some(error) = &state.storage_error {
        let mut notice = panel()
            .padding(12.0)
            .gap(8.0)
            .child(label(error, BODY, ERROR).role("alert"));
        if state.can_retry_save() {
            notice = notice.child(row().child(button(
                "retry-save",
                "Retry save",
                Button::Secondary,
                true,
                |state, _| state.save(),
            )));
        }
        body = body.child(notice);
    }
    let task_summary = row()
        .w_full()
        .center_y()
        .justify_between()
        .gap(8.)
        .px(2.)
        .child(label(
            format!("{done}/{} tasks completed", state.tasks().len()),
            LABEL,
            MUTED,
        ))
        .child(label(format!("{} planned", duration(planned)), META, MUTED));
    body = body.child(hero).child(task_summary).child(columns);
    let mut root = col()
        .on_key_preview(palette::handle_shortcut)
        .w_full()
        .h_full()
        .fill(color(BACKGROUND))
        .child(col().w_full().items_center().child(header).child(divider()))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(col().w_full().items_center().child(body)),
        );
    if state.palette.open {
        root = root.child(palette::view(state, cx.window_size().1));
    }
    root
}
