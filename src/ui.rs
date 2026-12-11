mod charts;
mod icons;
mod palette;
mod timeline;

use chrono::{Local, NaiveDate};
use icons::{Icon, dial, icon};
use rune::edit::{Key, KeyEvent};
use rune::{Color, Cursor, Cx, El, ScrollSpec, TextStyle, Tx, col, el, row, text};

use crate::workspace::{Chart, Filter, Period, State, Task};

const BACKGROUND: &str = "#000000";
const SURFACE: &str = "#111111";
const HOVER: &str = "#1a1a1a";
const ACTIVE: &str = "#292929";
const BORDER: &str = "#262626";
const CONTROL_BORDER: &str = "#454545";
const INK: &str = "#ededed";
const MUTED: &str = "#a1a1a1";
const ACCENT: &str = "#fafafa";
const ACCENT_HOVER: &str = "#e5e5e5";
const ACCENT_PRESSED: &str = "#cccccc";
const ACCENT_INK: &str = "#0a0a0a";
const ACCENT_SURFACE: &str = "#282828";
const DATA: &str = "#c0c0c0";

const HEADING: TextStyle = TextStyle::new(17.0, 600.0).tracking(-0.3).lh(23.0);
const BODY: TextStyle = TextStyle::new(14.0, 400.0).lh(20.0);
const LABEL: TextStyle = TextStyle::new(13.0, 500.0).lh(18.0);
const META: TextStyle = TextStyle::new(12.0, 400.0).mono().lh(18.0);
const FIGURE: TextStyle = TextStyle::new(32.0, 500.0).tracking(-1.5).lh(38.0);
const TIMER: TextStyle = TextStyle::new(24.0, 500.0).mono().tracking(-1.3).lh(31.0);

fn color(token: &str) -> Color {
    rune::color::hex(token).expect("valid interface color")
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
        (ACTIVE, CONTROL_BORDER, HOVER, CONTROL_BORDER)
    } else if kind == Button::Quiet {
        (SURFACE, HOVER, ACTIVE, SURFACE)
    } else {
        (HOVER, ACTIVE, SURFACE, BORDER)
    };
    let control = el()
        .key(key)
        .role("button")
        .press_on_return()
        .label(caption)
        .disabled(!enabled)
        .focusable(enabled)
        .focus_ring(2.0, 2.0, color(ACCENT))
        .h(36.0)
        .px(12.0)
        .center()
        .radius(10.0)
        .fill(color(fill))
        .border(1.0, color(border));
    if enabled {
        control
            .cursor(Cursor::Pointer)
            .hover_fill(color(hover))
            .press_fill(color(pressed))
            .press_scale(0.97)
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
    .h(30.0)
    .px(10.0)
    .radius(8.0)
}

fn panel() -> El {
    col()
        .w_full()
        .min_w(0.0)
        .radius(20.0)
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
        .child(
            el().size(28.0, 28.0)
                .radius(8.0)
                .center()
                .fill(color(HOVER))
                .child(icon(kind, MUTED)),
        )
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
        .press_on_return()
        .size(34.0, 34.0)
        .center()
        .radius(17.0)
        .focusable(enabled)
        .disabled(!enabled)
        .focus_ring(2.0, 1.0, color(ACCENT))
        .child(icon(kind, if enabled { INK } else { MUTED }));
    if enabled {
        control
            .fill(color(HOVER))
            .hover_fill(color(ACTIVE))
            .press_fill(color(HOVER))
            .press_scale(0.97)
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
        .radius(8.5)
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
        .fill(color(if active {
            ACCENT_SURFACE
        } else if selected {
            HOVER
        } else {
            SURFACE
        }))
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

fn task_list(state: &State, done: usize, planned: u64) -> El {
    let mut list = col().w_full().px(8.0).py(6.0).gap(2.0);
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
                "Add a task to plan your first focus session.",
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
                .padding(18.0)
                .gap(6.0)
                .child(
                    el().size(34.0, 34.0)
                        .radius(10.0)
                        .center()
                        .fill(color(ACTIVE))
                        .child(icon(Icon::Tasks, ACCENT)),
                )
                .child(label(title, HEADING, INK))
                .child(label(help, BODY, MUTED))
                .children(state.tasks().is_empty().then(|| {
                    button(
                        "empty-new-task",
                        "New task",
                        Button::Secondary,
                        true,
                        palette::new_task,
                    )
                })),
        );
    }
    panel()
        .key("task-queue")
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .padding(12.0)
                .child(
                    col()
                        .min_w(0.0)
                        .gap(2.0)
                        .child(section_title(Icon::Tasks, "Task queue"))
                        .child(
                            label(
                                format!(
                                    "{done}/{} done · {} planned",
                                    state.tasks().len(),
                                    duration(planned)
                                ),
                                META,
                                MUTED,
                            )
                            .truncate_fade(),
                        ),
                )
                .child(
                    row()
                        .gap(2.0)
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
    let can_start = task.is_some_and(|task| !task.done);
    let (status, detail) = match task {
        Some(task) if active.is_some() => ("Focusing", task.title.as_str()),
        Some(task) if can_start => ("Ready", task.title.as_str()),
        Some(task) => ("Completed", task.title.as_str()),
        None => ("Idle", "Choose a task to start"),
    };
    let running = active.is_some();
    let (key, caption, symbol, press): (_, _, _, fn(&mut State, &mut Tx)) = if running {
        ("stop-timer", "Stop and log", Icon::Stop, |state, _| {
            state.stop()
        })
    } else {
        ("start-timer", "Start focus", Icon::Play, State::start)
    };
    let mut actions = col().w_full().gap(6.0).child(
        button_frame(key, caption, Button::Primary, running || can_start, press)
            .w_full()
            .h(34.0)
            .px(7.0)
            .child(
                row()
                    .center_y()
                    .gap(7.0)
                    .child(icon(
                        symbol,
                        if running || can_start {
                            ACCENT_INK
                        } else {
                            MUTED
                        },
                    ))
                    .child(label(
                        caption,
                        LABEL,
                        if running || can_start {
                            ACCENT_INK
                        } else {
                            MUTED
                        },
                    )),
            ),
    );
    if let Some(index) = target {
        actions = actions.child(
            button(
                "edit-task",
                "Edit task",
                Button::Secondary,
                true,
                move |state, tx| palette::edit_task(state, tx, index),
            )
            .h(32.0),
        );
    }
    let progress = estimate
        .filter(|&seconds| seconds != 0)
        .map(|seconds| state.seconds as f32 / seconds as f32);
    let dial_fraction = progress.unwrap_or((state.seconds % 60) as f32 / 60.0);
    let dial_caption = match (estimate, progress) {
        (Some(seconds), Some(progress)) if running => {
            format!("{:.0}% of {}", progress * 100.0, duration(seconds))
        }
        (Some(seconds), _) => format!("{} estimate", duration(seconds)),
        _ => "Elapsed".into(),
    };
    let dial_center = col()
        .items_center()
        .gap(1.0)
        .child(
            label(elapsed(state.seconds), TIMER, INK)
                .key("elapsed")
                .max_lines(1),
        )
        .child(label(dial_caption, LABEL, MUTED));
    let mut task_detail = col().w_full().gap(2.0).child(
        label(detail, BODY, if task.is_some() { INK } else { MUTED })
            .w_full()
            .max_lines(2),
    );
    if let Some(index) = target {
        task_detail = task_detail.child(label(
            format!("{} today", duration(state.task_time_on(index, today))),
            META,
            MUTED,
        ));
    }
    panel()
        .key("focus-panel")
        .border(1.0, color(if running { MUTED } else { BORDER }))
        .linear_gradient(0.9, [(0.0, color(HOVER)), (1.0, color(SURFACE))])
        .padding(12.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .gap(8.0)
                .child(section_title(Icon::Clock, "Focus timer"))
                .child(
                    row()
                        .h(25.0)
                        .px(9.0)
                        .gap(6.0)
                        .center_y()
                        .radius(12.5)
                        .fill(color(if running { ACCENT_SURFACE } else { HOVER }))
                        .child(
                            el().size(6.0, 6.0)
                                .radius(3.0)
                                .fill(color(if running || can_start { ACCENT } else { MUTED })),
                        )
                        .child(label(status, LABEL, if running { ACCENT } else { MUTED })),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(12.0)
                .child(dial(dial_fraction, running, dial_center))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(10.0)
                        .child(task_detail)
                        .child(actions),
                ),
        )
}

fn recent_sessions(state: &State, today: NaiveDate) -> El {
    let mut entries = col().w_full().px(8.0).pb(8.0).gap(2.0);
    let mut sessions = state.recent_sessions().take(4).peekable();
    if sessions.peek().is_none() {
        entries = entries.px(16.0).pb(16.0).child(
            label("Finished focus sessions appear here.", BODY, MUTED).key("empty-sessions"),
        );
    }
    for (index, task, start, seconds) in sessions {
        let day = start.date_naive();
        let when = if day == today {
            format!("Today, {}", start.format("%H:%M"))
        } else {
            start.format("%b %-d, %H:%M").to_string()
        };
        let length = duration(seconds);
        entries = entries.child(
            row()
                .key(format!("recent-{index}"))
                .role("button")
                .label(format!("View session for {}, {when}, {length}", task.title))
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, -1.0, color(ACCENT))
                .cursor(Cursor::Pointer)
                .hover_fill(color(HOVER))
                .press_fill(color(ACTIVE))
                .on_press(move |state: &mut State, tx: &mut Tx| {
                    timeline::show_session(state, today, day, index, tx);
                })
                .w_full()
                .h(48.0)
                .px(8.0)
                .radius(10.0)
                .center_y()
                .gap(10.0)
                .child(
                    el().size(28.0, 28.0)
                        .center()
                        .radius(8.0)
                        .fill(color(HOVER))
                        .child(icon(Icon::Clock, MUTED)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(label(&task.title, LABEL, INK).w_full().truncate_fade())
                        .child(label(when, META, MUTED)),
                )
                .child(label(length, META, DATA))
                .child(icon(Icon::Chevron, MUTED)),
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
                .gap(10.0)
                .px(16.0)
                .pt(14.0)
                .pb(10.0)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .gap(6.0)
                        .child(section_title(Icon::Chart, "Time breakdown"))
                        .child(
                            label(duration(total), FIGURE, INK)
                                .shrink()
                                .min_w(0.0)
                                .truncate_fade(),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .justify_between()
                        .gap(6.0)
                        .child(
                            row()
                                .gap(2.0)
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
                        )
                        .child(
                            row()
                                .gap(2.0)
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
                        ),
                ),
        )
        .child(divider())
        .child(content.key(match state.chart {
            Chart::Bars => "view-bars",
            Chart::Share => "view-share",
            Chart::Trend => "view-trend",
        }))
}

fn command_shortcut(key: &KeyEvent, letter: char) -> bool {
    !key.mods.alt
        && !key.mods.shift
        && (key.is_command(letter)
            || ((key.mods.ctrl || key.mods.logo)
                && matches!(&key.key, Key::Text(value)
                    if value.len() == 1
                        && value.as_bytes()[0].eq_ignore_ascii_case(&(letter as u8)))))
}

pub fn on_key(state: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    palette::handle_shortcut(state, key, tx)
}

pub fn view(state: &State, cx: &mut Cx<State>) -> El {
    let width = cx.window_size().0;
    let wide = width >= 880.0;
    let compact = width < 620.0;
    let gutter = if wide { 20.0 } else { 12.0 };
    let now = Local::now();
    let today = now.date_naive();
    let date = today
        .format(if compact { "%b %-d" } else { "%A, %B %-d" })
        .to_string();
    let shortcut = if cfg!(target_os = "macos") {
        "⌘ N"
    } else {
        "Ctrl+N"
    };
    let header = row()
        .w_full()
        .max_w(1600.0)
        .h(52.0)
        .px(gutter)
        .gap(10.0)
        .justify_between()
        .center_y()
        .child(
            row()
                .center_y()
                .gap(8.0)
                .child(
                    el().size(25.0, 25.0)
                        .radius(7.0)
                        .fill(color(ACCENT))
                        .center()
                        .child(icon(Icon::Logo, ACCENT_INK)),
                )
                .child(heading("Bono", 1, HEADING))
                .child(el().w(1.0).h(16.0).fill(color(BORDER)))
                .child(label(date, LABEL, MUTED)),
        )
        .child(
            row()
                .center_y()
                .gap(6.0)
                .child(palette::trigger(compact).h(34.0).px(9.0))
                .child(
                    button_frame(
                        "new-task",
                        "New task",
                        Button::Primary,
                        true,
                        palette::new_task,
                    )
                    .h(34.0)
                    .px(9.0)
                    .child(
                        row()
                            .center_y()
                            .gap(6.0)
                            .child(icon(Icon::Add, ACCENT_INK))
                            .child(label("New task", LABEL, ACCENT_INK))
                            .children((!compact).then(|| label(shortcut, META, "#525252"))),
                    ),
                ),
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
    let tasks = task_list(state, done, planned);
    let focus = focus_panel(state, today);
    let activity = breakdown(state, &totals, tracked, today);
    let recent = recent_sessions(state, today);
    let day = timeline::view(state, now);
    let dashboard = if wide {
        row()
            .w_full()
            .gap(12.0)
            .items_start()
            .child(
                col()
                    .grow(17.0)
                    .flex_basis(0.0)
                    .min_w(0.0)
                    .gap(12.0)
                    .child(day)
                    .child(tasks),
            )
            .child(
                col()
                    .grow(10.0)
                    .flex_basis(0.0)
                    .min_w(316.0)
                    .gap(12.0)
                    .child(focus)
                    .child(activity)
                    .child(recent),
            )
    } else {
        col()
            .w_full()
            .gap(12.0)
            .child(focus)
            .child(tasks)
            .child(day)
            .child(activity)
            .child(recent)
    };
    let mut body = col().w_full().max_w(1600.0).px(gutter).py(12.0).gap(12.0);
    if let Some(error) = &state.storage_error {
        let mut notice = panel()
            .padding(12.0)
            .gap(8.0)
            .child(label(error, BODY, INK).role("alert"));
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
    body = body.child(dashboard);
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
    if let Some(view) = state.palette.view {
        root = root.child(palette::view(state, view, cx.window_size().1));
    }
    root
}
