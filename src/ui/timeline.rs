use chrono::{DateTime, Local, NaiveDate};
use rune::{Cursor, El, Shape, Tx, canvas_with, col, el, row};

use super::{
    BACKGROUND, BORDER, Button, FIGURE, FOCUS_BORDER, FOCUS_SURFACE, HEADING, INK, LABEL, META,
    MUTED, button, color, divider, heading, label, panel,
};
use crate::workspace::{DaySession, DayTimeline, Filter, State};

const TRACK: f32 = 27.;
const GUTTER: f32 = 6.;
const TRACK_COLORS: [&str; 5] = ["#99c0ff", "#8fd8ed", "#a6aafa", "#87b6e3", "#839ab8"];
const NAMED_TRACKS: usize = TRACK_COLORS.len() - 1;

fn set_day(state: &mut State, today: NaiveDate, date: NaiveDate) {
    state.timeline_date = (date < today).then_some(date);
    state.timeline_session = None;
}

fn reveal_task(state: &mut State, index: usize, tx: &mut Tx) {
    if !state.includes_task(&state.tasks()[index]) {
        state.filter = Filter::All;
        state.tag_filter = None;
    }
    state.select(index);
    let key = format!("select-{index}");
    tx.scroll_into_view(&key);
    tx.focus(key, true);
}

struct Mark {
    session: usize,
    track: usize,
    span: [f32; 2],
    running: bool,
}

fn track_for(tracks: &[usize], task: usize) -> usize {
    tracks
        .iter()
        .position(|&index| index == task)
        .unwrap_or(NAMED_TRACKS)
}

fn plot(day: &DayTimeline, selected: Option<usize>, tracks: &[usize], rows: usize) -> El {
    let now = day.now.as_ref().map(|(position, _)| *position);
    let hours = day.hours;
    let marks: Vec<_> = day
        .sessions
        .iter()
        .map(|session| Mark {
            session: session.index,
            track: track_for(tracks, session.task),
            span: session.span,
            running: session.running,
        })
        .collect();
    let hit_test: Vec<_> = marks
        .iter()
        .map(|mark| (mark.session, mark.track, mark.span))
        .collect();
    let graph = canvas_with(move |[width, height], _| {
        let mut shape = Shape::new();
        let span = (width - GUTTER * 2.).max(1.);
        let x = |fraction| GUTTER + span * fraction;
        for track in 0..rows {
            let y = track as f32 * TRACK;
            shape = shape.rounded_rect([0., y + 3., width, TRACK - 6.], 4., color(BACKGROUND));
        }
        for pair in hours.windows(2) {
            for index in 0..4 {
                let fraction = pair[0] + (pair[1] - pair[0]) * index as f32 / 4.;
                shape = shape.rect(
                    [x(fraction), 1., 1., height - 2.],
                    color(BORDER).alpha(if index == 0 { 0.9 } else { 0.38 }),
                );
            }
        }
        shape = shape.rect([x(1.), 1., 1., height - 2.], color(BORDER));
        for mark in &marks {
            let [from, to] = mark.span.map(x);
            let width = (to - from).max(2.);
            let color = color(TRACK_COLORS[mark.track]);
            let y = mark.track as f32 * TRACK;
            let highlighted = mark.running || selected == Some(mark.session);
            shape = shape.rounded_rect(
                [from, y + 5., width, TRACK - 10.],
                3.,
                color.alpha(if highlighted { 1. } else { 0.67 }),
            );
            if highlighted {
                shape = shape.rounded_rect([from, y + 6., width, 2.], 1., color);
            }
        }
        if let Some(now) = now {
            let x = x(now);
            shape = shape
                .rect([x, 2., 1., height - 3.], color(INK))
                .fill([[x - 4., 0.], [x + 5., 0.], [x + 0.5, 6.]], color(INK));
        }
        shape
    })
    .key("timeline-plot")
    .w_full()
    .h(rows as f32 * TRACK);
    if hit_test.is_empty() {
        return graph;
    }
    graph
        .cursor(Cursor::Pointer)
        .on_press(move |state: &mut State, tx: &mut Tx| {
            let Some(point) = tx.press_point() else {
                return;
            };
            let width = (point.w - GUTTER * 2.).max(1.);
            let position = (point.x - GUTTER) / width;
            let track = (point.y / TRACK).floor() as usize;
            if let Some((session, _, _)) = hit_test.iter().rev().find(|(_, lane, [start, end])| {
                *lane == track && position >= *start - 3. / width && position <= *end + 3. / width
            }) {
                tx.instant();
                state.timeline_session = Some(*session);
            }
        })
}

fn axis(hours: [f32; 7]) -> El {
    let mut labels = el().w_full().h(20.);
    for (index, position) in hours.into_iter().enumerate() {
        let caption = label(format!("{:02}", index * 4), META, MUTED);
        let anchor = row()
            .pin(Some(0.), Some(0.), Some(0.), None)
            .h(20.)
            .center_y()
            .px(GUTTER);
        labels = labels.child(if index == 6 {
            anchor.justify_end().child(caption)
        } else {
            anchor.child(el().w_frac(position).h(1.)).child(caption)
        });
    }
    labels
}

fn session_controls(state: &State, sessions: &[DaySession], index: usize) -> El {
    let session = &sessions[index];
    let range = if session.running {
        format!("{}–now", session.start.format("%H:%M"))
    } else {
        format!(
            "{}–{}",
            session.start.format("%H:%M"),
            session.end.format("%H:%M")
        )
    };
    let prior = index.checked_sub(1).map(|index| sessions[index].index);
    let next = sessions.get(index + 1).map(|session| session.index);
    let task = session.task;
    row()
        .w_full()
        .center_y()
        .gap(7.)
        .child(
            button(
                "timeline-session-prior",
                "‹",
                Button::Secondary,
                prior.is_some(),
                move |state, tx| {
                    tx.instant();
                    state.timeline_session = prior;
                },
            )
            .h(29.)
            .label("Previous session"),
        )
        .child(
            button(
                "timeline-session-next",
                "›",
                Button::Secondary,
                next.is_some(),
                move |state, tx| {
                    tx.instant();
                    state.timeline_session = next;
                },
            )
            .h(29.)
            .label("Next session"),
        )
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(1.)
                .child(
                    label(&state.tasks()[task].title, LABEL, INK)
                        .w_full()
                        .truncate_fade(),
                )
                .child(label(
                    format!("{range}  {}", super::duration(session.seconds)),
                    META,
                    MUTED,
                )),
        )
        .child(
            button(
                "timeline-open-task",
                "View task",
                Button::Secondary,
                true,
                move |state, tx| reveal_task(state, task, tx),
            )
            .h(29.),
        )
}

pub(super) fn view(state: &State, now: DateTime<Local>) -> El {
    let today = now.date_naive();
    let date = state.timeline_date.unwrap_or(today);
    let day = state.day_timeline(date, now);
    let selected = state
        .timeline_session
        .and_then(|index| {
            day.sessions
                .iter()
                .position(|session| session.index == index)
        })
        .or_else(|| day.sessions.len().checked_sub(1));
    let mut tracks = Vec::new();
    let mut others = false;
    for session in &day.sessions {
        if !tracks.contains(&session.task) {
            if tracks.len() < NAMED_TRACKS {
                tracks.push(session.task);
            } else {
                others = true;
            }
        }
    }
    let rows = (tracks.len() + usize::from(others)).max(3);
    let mut names = col().w(94.).min_w(94.);
    for (index, &task) in tracks.iter().enumerate() {
        names = names.child(track_label(&state.tasks()[task].title, TRACK_COLORS[index]));
    }
    if others {
        names = names.child(track_label("Other tasks", TRACK_COLORS[NAMED_TRACKS]));
    }
    let total = day.total();
    let count = day.sessions.len();
    let track_graph = plot(
        &day,
        selected.map(|index| day.sessions[index].index),
        &tracks,
        rows,
    );
    let mut graph = col()
        .w_full()
        .key("timeline-chart")
        .role("group")
        .label("Focus sessions by time of day")
        .child(
            row().w_full().gap(8.).child(names).child(
                col()
                    .grow(1.)
                    .min_w(0.)
                    .child(track_graph)
                    .child(axis(day.hours)),
            ),
        );
    if count == 0 {
        graph = graph.child(
            el().pin(Some(0.), Some(14.), Some(0.), None)
                .h(48.)
                .center()
                .child(label("No sessions recorded", LABEL, MUTED).role("status")),
        );
    }
    let previous = date.pred_opt();
    let next = date.succ_opt().filter(|&date| date <= today);
    let day_caption = if date == today {
        "Today".into()
    } else {
        date.format("%b %-d").to_string()
    };
    let footer = if let Some(index) = selected {
        session_controls(state, &day.sessions, index)
    } else {
        row().w_full().h(37.).center_y().child(label(
            "Start focus on a task to put time on the timeline.",
            LABEL,
            MUTED,
        ))
    };

    panel()
        .key("focus-timeline")
        .fill(color(FOCUS_SURFACE))
        .border(1., color(FOCUS_BORDER))
        .child(
            col()
                .w_full()
                .padding(15.)
                .gap(11.)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .gap(8.)
                        .child(heading("Focus timeline", 2, HEADING))
                        .child(
                            row()
                                .gap(5.)
                                .center_y()
                                .child(
                                    button(
                                        "timeline-prev-day",
                                        "‹",
                                        Button::Secondary,
                                        previous.is_some(),
                                        move |state, tx| {
                                            if let Some(date) = previous {
                                                tx.instant();
                                                set_day(state, today, date);
                                            }
                                        },
                                    )
                                    .h(29.)
                                    .label("Previous day"),
                                )
                                .child(
                                    button(
                                        "timeline-today",
                                        &day_caption,
                                        Button::Secondary,
                                        date != today,
                                        move |state, tx| {
                                            tx.instant();
                                            set_day(state, today, today);
                                        },
                                    )
                                    .h(29.)
                                    .label(if date == today {
                                        "Today"
                                    } else {
                                        "Return to today"
                                    }),
                                )
                                .child(
                                    button(
                                        "timeline-next-day",
                                        "›",
                                        Button::Secondary,
                                        next.is_some(),
                                        move |state, tx| {
                                            if let Some(date) = next {
                                                tx.instant();
                                                set_day(state, today, date);
                                            }
                                        },
                                    )
                                    .h(29.)
                                    .label("Next day"),
                                ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .gap(5.)
                        .child(
                            row()
                                .center_y()
                                .gap(8.)
                                .child(
                                    label(super::duration(total), FIGURE, INK)
                                        .key("timeline-total"),
                                )
                                .child(label("focused", LABEL, MUTED)),
                        )
                        .child(label(
                            match &day.now {
                                Some((_, now)) => format!("Now {}", now.format("%H:%M")),
                                None => format!(
                                    "{count} {}",
                                    if count == 1 { "session" } else { "sessions" }
                                ),
                            },
                            META,
                            MUTED,
                        )),
                )
                .child(graph),
        )
        .child(divider())
        .child(col().w_full().px(15.).py(8.).child(footer))
}

fn track_label(title: &str, tone: &str) -> El {
    row()
        .w_full()
        .h(TRACK)
        .center_y()
        .gap(5.)
        .child(el().size(7., 7.).radius(2.).fill(color(tone)))
        .child(
            label(title, LABEL, MUTED)
                .grow(1.)
                .min_w(0.)
                .truncate_fade(),
        )
}
