// Hallmark app screen. Geist dark tokens, a task list, and a live time breakdown.
// Review the empty, populated, and narrow layouts using Rune's headless renderer.

mod charts;

use chrono::Local;
use rune::{Color, Cursor, Cx, El, ScrollSpec, TextStyle, Tx, col, el, row, text, text_input};

use crate::workspace::{Chart, Filter, Period, State, Task};

const BACKGROUND: &str = "#0a0a0a";
const SURFACE: &str = "#111111";
const HOVER: &str = "#1a1a1a";
const ACTIVE: &str = "#242424";
const BORDER: &str = "#2e2e2e";
const CONTROL_BORDER: &str = "#505050";
const INK: &str = "#ededed";
const MUTED: &str = "#a1a1a1";
const SOLID: &str = "#fafafa";
const SOLID_HOVER: &str = "#d6d6d6";
const SOLID_ACTIVE: &str = "#b8b8b8";
const BLUE: &str = "#62a8ff";
const BLUE_SURFACE: &str = "#10233a";
const ERROR: &str = "#ff9996";

const TITLE: TextStyle = TextStyle::new(36.0, 600.0).tracking(-1.6).lh(44.0);
const HEADING: TextStyle = TextStyle::new(17.0, 600.0).tracking(-0.3).lh(24.0);
const BODY: TextStyle = TextStyle::new(14.0, 400.0).lh(20.0);
const LABEL: TextStyle = TextStyle::new(13.0, 500.0).lh(18.0);
const META: TextStyle = TextStyle::new(12.0, 400.0).mono().lh(18.0);
const FIGURE: TextStyle = TextStyle::new(23.0, 500.0).mono().tracking(-0.8).lh(30.0);
const TIMER: TextStyle = TextStyle::new(44.0, 500.0).mono().tracking(-2.0).lh(52.0);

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
    let primary = kind == Button::Primary && enabled;
    let (fill, hover, pressed, border, ink) = if primary {
        (SOLID, SOLID_HOVER, SOLID_ACTIVE, SOLID, BACKGROUND)
    } else if kind == Button::Selected {
        (ACTIVE, ACTIVE, HOVER, ACTIVE, INK)
    } else if kind == Button::Quiet {
        (SURFACE, HOVER, ACTIVE, SURFACE, MUTED)
    } else {
        (
            SURFACE,
            HOVER,
            ACTIVE,
            CONTROL_BORDER,
            if enabled { INK } else { MUTED },
        )
    };
    let control = el()
        .key(key)
        .role("button")
        .label(caption)
        .disabled(!enabled)
        .focusable(enabled)
        .focus_ring(2.0, 2.0, color(BLUE))
        .h(36.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(color(fill))
        .border(1.0, color(border))
        .child(label(caption, LABEL, ink));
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
        .radius(10.0)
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
        1..=59 => "<1m".into(),
        60..=3599 => format!("{}m", seconds / 60),
        _ => format!("{}h {:02}m", seconds / 3600, seconds / 60 % 60),
    }
}

fn metric(caption: &str, value: String) -> El {
    col()
        .grow(1.0)
        .flex_basis(0.0)
        .gap(6.0)
        .child(label(caption, LABEL, MUTED))
        .child(label(value, FIGURE, INK))
}

fn task_row(index: usize, task: &Task, state: &State) -> El {
    let selected = state.selected == Some(index);
    let active = state.active() == Some(index);
    let check = el()
        .size(40.0, 44.0)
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
        .focus_ring(2.0, -2.0, color(BLUE))
        .radius(6.0)
        .cursor(Cursor::Pointer)
        .hover_fill(color(HOVER))
        .press_fill(color(ACTIVE))
        .on_press(move |state: &mut State| state.toggle_done(index))
        .child(
            el().size(16.0, 16.0)
                .radius(4.0)
                .center()
                .fill(color(if task.done { SOLID } else { SURFACE }))
                .border(1.0, color(if task.done { SOLID } else { CONTROL_BORDER }))
                .child(label(if task.done { "✓" } else { "" }, LABEL, BACKGROUND)),
        );
    let mut details = row()
        .grow(1.0)
        .min_w(0.0)
        .center_y()
        .gap(10.0)
        .h(44.0)
        .pr(10.0)
        .key(format!("select-{index}"))
        .role("button")
        .label(format!("Select {}", task.title))
        .checked(selected)
        .focusable(true)
        .focus_ring(2.0, -2.0, color(BLUE))
        .radius(6.0)
        .cursor(Cursor::Pointer)
        .hover_fill(color(HOVER))
        .press_fill(color(ACTIVE))
        .on_press(move |state: &mut State| state.select(index))
        .child(
            label(&task.title, BODY, if task.done { MUTED } else { INK })
                .grow(1.0)
                .min_w(0.0)
                .truncate_fade(),
        );
    if active {
        details = details.child(label("Timing", LABEL, BLUE));
    }
    if let Some(minutes) = task.planned_minutes {
        details = details.child(label(duration(u64::from(minutes) * 60), META, MUTED));
    }
    row()
        .key(format!("task-{index}"))
        .w_full()
        .center_y()
        .pl(8.0)
        .pr(8.0)
        .gap(4.0)
        .fill(color(if selected { ACTIVE } else { SURFACE }))
        .child(check)
        .child(details)
}

fn task_list(state: &State) -> El {
    let add_label = if state.editing { "Save" } else { "Add task" };
    let title = text_input(&state.title, BODY)
        .key("task-title")
        .label("Task name")
        .placeholder(
            if state.editing {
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
        .radius(6.0)
        .fill(color(BACKGROUND))
        .border(1.0, color(CONTROL_BORDER))
        .focus_border(color(BLUE))
        .on_edit(|state: &mut State| &mut state.title)
        .on_submit(State::submit);
    let estimate = text_input(&state.estimate, META)
        .key("task-estimate")
        .label("Estimated minutes, optional")
        .placeholder("Min", color(MUTED))
        .color(color(INK))
        .single_line()
        .w(64.0)
        .h(36.0)
        .px(10.0)
        .py(9.0)
        .radius(6.0)
        .fill(color(BACKGROUND))
        .border(1.0, color(CONTROL_BORDER))
        .focus_border(color(BLUE))
        .on_edit(|state: &mut State| &mut state.estimate)
        .on_submit(State::submit);
    let form = row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(title)
        .child(estimate)
        .child(button(
            "submit-task",
            add_label,
            Button::Primary,
            true,
            State::submit,
        ));
    let mut tools = col().w_full().gap(10.0).padding(16.0).child(form);
    if let Some(error) = state.draft_error {
        tools = tools.child(label(error, LABEL, ERROR).key("task-error").role("alert"));
    }
    if state.editing {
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
    let mut list = col().w_full().min_h(196.0);
    let mut has_tasks = false;
    for (index, task) in state.tasks().iter().enumerate() {
        if state.filter.includes(task) {
            if has_tasks {
                list = list.child(divider().key(format!("task-divider-{index}")));
            }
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
                .gap(6.0)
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
                .child(heading("Tasks", 2, HEADING))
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
        .child(list)
}

fn focus_panel(state: &State) -> El {
    let active = state.active();
    let target = active.or(state.selected);
    let task = target.map(|index| &state.tasks()[index]);
    let detail = task.map_or("Select a task to start tracking.", |task| {
        task.title.as_str()
    });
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
            "Start timer",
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
            true,
            move |state, tx| {
                state.edit(index, tx);
            },
        ));
    }
    let status = if active.is_some() { "Running" } else { "Idle" };
    panel()
        .padding(16.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(heading("Focus timer", 2, HEADING))
                .child(
                    el().px(8.0)
                        .h(24.0)
                        .center()
                        .radius(6.0)
                        .fill(color(if active.is_some() {
                            BLUE_SURFACE
                        } else {
                            ACTIVE
                        }))
                        .child(label(
                            status,
                            LABEL,
                            if active.is_some() { BLUE } else { MUTED },
                        )),
                ),
        )
        .child(label(elapsed(state.seconds), TIMER, INK).key("elapsed"))
        .child(label(detail, BODY, MUTED).w_full().max_lines(2))
        .child(actions)
}

fn breakdown(state: &State, totals: &[u64], total: u64, today: chrono::NaiveDate) -> El {
    let content = if total == 0 {
        col()
            .min_h(92.0)
            .padding(16.0)
            .child(label("Tracked time will appear here.", BODY, MUTED))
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
                .child(heading("Time breakdown", 2, HEADING))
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

pub fn view(state: &State, cx: &mut Cx<State>) -> El {
    let wide = cx.window_size().0 >= 800.0;
    let gutter = if wide { 36.0 } else { 20.0 };
    let today = Local::now().date_naive();
    let date = today.format("%a, %b %-d").to_string();
    let header = row()
        .w_full()
        .max_w(1160.0)
        .h(58.0)
        .px(gutter)
        .justify_between()
        .center_y()
        .child(
            row()
                .center_y()
                .gap(10.0)
                .child(
                    el().size(26.0, 26.0)
                        .radius(6.0)
                        .fill(color(SOLID))
                        .center()
                        .child(label("B", HEADING, BACKGROUND)),
                )
                .child(label("Bono", HEADING, INK)),
        )
        .child(label(date, META, MUTED));
    let totals = state.totals(today);
    let tracked = totals.iter().copied().fold(0_u64, u64::saturating_add);
    let planned: u64 = state
        .tasks()
        .iter()
        .filter(|task| !task.done)
        .map(|task| u64::from(task.planned_minutes.unwrap_or_default()) * 60)
        .sum();
    let done = state.tasks().iter().filter(|task| task.done).count();
    let summary = row()
        .w_full()
        .padding(16.0)
        .gap(12.0)
        .child(metric("Planned (open)", duration(planned)))
        .child(metric(
            "Completed",
            format!("{done}/{}", state.tasks().len()),
        ))
        .child(metric(
            match state.period {
                Period::Today => "Tracked today",
                Period::Week => "Tracked (7 days)",
                Period::All => "All time tracked",
            },
            duration(tracked),
        ));

    let tasks = task_list(state);
    let time = col()
        .gap(16.0)
        .min_w(0.0)
        .child(focus_panel(state))
        .child(breakdown(state, &totals, tracked, today));
    let columns = if wide {
        row()
            .w_full()
            .gap(16.0)
            .items_start()
            .child(col().grow(3.0).flex_basis(0.0).min_w(0.0).child(tasks))
            .child(time.grow(2.0).flex_basis(0.0))
    } else {
        col().w_full().gap(16.0).child(tasks).child(time.w_full())
    };

    let mut body = col()
        .w_full()
        .max_w(1160.0)
        .px(gutter)
        .py(28.0)
        .gap(16.0)
        .child(
            col()
                .w_full()
                .gap(2.0)
                .child(heading("Workspace", 1, TITLE))
                .child(label(
                    "Plan tasks and see where your time goes.",
                    BODY,
                    MUTED,
                )),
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
    body = body.child(panel().child(summary)).child(columns);
    col()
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
        )
}
