use chrono::{DateTime, Local, NaiveDate};
use rune::{Cursor, El, Shape, Tx, canvas_with, col, el, row};

use super::icons::Icon;
use super::{
    ACCENT, BACKGROUND, BORDER, Button, DATA, FIGURE, HOVER, INK, LABEL, META, MUTED, button,
    color, label, panel, section_title,
};
use crate::workspace::{DaySession, DayTimeline, Filter, State};

const TRACK: f32 = 29.;
const GUTTER: f32 = 6.;
const NAMED_TRACKS: usize = 4;

fn set_day(state: &mut State, today: NaiveDate, date: NaiveDate) {
    state.timeline_date = (date < today).then_some(date);
    state.timeline_session = None;
}

pub(super) fn show_session(
    state: &mut State,
    today: NaiveDate,
    date: NaiveDate,
    session: usize,
    tx: &mut Tx,
) {
    tx.instant();
    set_day(state, today, date);
    state.timeline_session = Some(session);
    tx.scroll_into_view("focus-timeline");
    tx.focus("timeline-open-task", true);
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
            shape = shape.rounded_rect([0., y + 3., width, TRACK - 6.], 5., color(HOVER));
        }
        for pair in hours.windows(2) {
            for index in 0..2 {
                let fraction = pair[0] + (pair[1] - pair[0]) * index as f32 / 2.;
                shape = shape.rect(
                    [x(fraction), 1., 1., height - 2.],
                    color(BORDER).alpha(if index == 0 { 1.0 } else { 0.45 }),
                );
            }
        }
        shape = shape.rect([x(1.), 1., 1., height - 2.], color(BORDER));
        for mark in &marks {
            let [from, to] = mark.span.map(x);
            let width = (to - from).max(2.);
            let y = mark.track as f32 * TRACK;
            let highlighted = mark.running || selected == Some(mark.session);
            shape = shape.rounded_rect(
                [from, y + 5., width, TRACK - 10.],
                3.,
                color(if highlighted { ACCENT } else { DATA }).alpha(if highlighted {
                    1.
                } else {
                    0.7
                }),
            );
        }
        if let Some(now) = now {
            let x = x(now);
            shape = shape
                .rect([x, 2., 1., height - 3.], color(MUTED))
                .fill([[x - 4., 0.], [x + 5., 0.], [x + 0.5, 6.]], color(MUTED));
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
    let rows = if tracks.is_empty() {
        2
    } else {
        tracks.len() + usize::from(others)
    };
    let mut names = col().w_frac(0.29).min_w(85.).max_w(180.);
    for &task in &tracks {
        names = names.child(track_label(&state.tasks()[task].title));
    }
    if others {
        names = names.child(track_label("Other tasks"));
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
        .padding(10.0)
        .radius(12.0)
        .fill(color(BACKGROUND))
        .role("group")
        .label("Focus sessions by time of day")
        .child(
            row()
                .w_full()
                .gap(10.)
                .children((!tracks.is_empty()).then_some(names))
                .child(
                    col()
                        .grow(1.)
                        .min_w(0.)
                        .child(track_graph)
                        .child(axis(day.hours)),
                ),
        );
    if count == 0 {
        graph = graph.child(
            el().key("timeline-empty")
                .pin(Some(0.), Some(15.), Some(0.), None)
                .h(48.)
                .center()
                .child(label("Start focus to record a session", LABEL, MUTED).role("status")),
        );
    }
    let previous = date.pred_opt();
    let next = date.succ_opt().filter(|&date| date <= today);
    let day_caption = if date == today {
        "Today".into()
    } else {
        date.format("%b %-d").to_string()
    };
    panel()
        .key("focus-timeline")
        .justify_between()
        .child(
            col()
                .w_full()
                .padding(12.)
                .gap(8.)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .gap(8.)
                        .child(section_title(Icon::Calendar, "Focus timeline"))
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
                        .child(
                            row()
                                .center_y()
                                .gap(8.0)
                                .child(label(
                                    format!(
                                        "{count} {}",
                                        if count == 1 { "session" } else { "sessions" }
                                    ),
                                    META,
                                    MUTED,
                                ))
                                .children(day.now.as_ref().map(|(_, now)| {
                                    el().px(7.0).py(3.0).radius(6.0).fill(color(HOVER)).child(
                                        label(format!("Now {}", now.format("%H:%M")), META, ACCENT),
                                    )
                                })),
                        ),
                )
                .child(graph),
        )
        .children(selected.map(|index| {
            col()
                .key("timeline-session-detail")
                .w_full()
                .px(14.)
                .pb(12.)
                .child(session_controls(state, &day.sessions, index))
        }))
}

fn track_label(title: &str) -> El {
    row()
        .w_full()
        .h(TRACK)
        .center_y()
        .gap(5.)
        .child(el().size(7., 7.).radius(2.).fill(color(DATA)))
        .child(
            label(title, LABEL, MUTED)
                .grow(1.)
                .min_w(0.)
                .truncate_fade(),
        )
}
