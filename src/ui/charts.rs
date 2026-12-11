use rune::{El, col, el, row};

use super::{ACTIVE, BLUE, BORDER, INK, LABEL, META, MUTED, color, duration, label};
use crate::workspace::{State, TimeBucket};

const SHARE_COLORS: [&str; 5] = ["#62a8ff", "#3578c9", "#9ac5ff", "#265388", "#666666"];

fn ranked(totals: &[u64]) -> Vec<(usize, u64)> {
    let mut entries: Vec<_> = totals
        .iter()
        .copied()
        .enumerate()
        .filter(|&(_, seconds)| seconds > 0)
        .collect();
    entries.sort_by_key(|&(_, seconds)| std::cmp::Reverse(seconds));
    entries
}

pub(super) fn bars(state: &State, totals: &[u64], total: u64) -> El {
    let mut content = col().w_full().gap(14.0).padding(16.0);
    for (index, seconds) in ranked(totals) {
        content = content.child(
            col()
                .key(format!("time-{index}"))
                .w_full()
                .gap(5.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(10.0)
                        .child(
                            label(&state.tasks()[index].title, LABEL, INK)
                                .grow(1.0)
                                .min_w(0.0)
                                .truncate_fade(),
                        )
                        .child(label(duration(seconds), META, MUTED)),
                )
                .child(
                    el().w_full().h(5.0).radius(2.5).fill(color(ACTIVE)).child(
                        el().w_frac(seconds as f32 / total as f32)
                            .h_full()
                            .radius(2.5)
                            .fill(color(BLUE)),
                    ),
                ),
        );
    }
    content
}

pub(super) fn share(state: &State, totals: &[u64], total: u64) -> El {
    let entries = ranked(totals);
    let mut groups: Vec<_> = entries
        .iter()
        .take(4)
        .map(|&(index, seconds)| (state.tasks()[index].title.as_str(), seconds))
        .collect();
    if entries.len() > 4 {
        groups.push((
            "Other tasks",
            entries[4..].iter().map(|&(_, seconds)| seconds).sum(),
        ));
    }

    let mut legend = col().w_full().gap(8.0);
    let mut stack = row().w_full().h(16.0).radius(4.0).clip_rounded(4.0);
    for ((title, seconds), tone) in groups.into_iter().zip(SHARE_COLORS) {
        let fraction = seconds as f64 / total as f64;
        let percent = 100.0 * fraction;
        stack = stack.child(el().w_frac(fraction as f32).h_full().fill(color(tone)));
        legend = legend.child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(el().size(8.0, 8.0).radius(2.0).fill(color(tone)))
                .child(
                    label(title, LABEL, INK)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate_fade(),
                )
                .child(label(duration(seconds), META, MUTED))
                .child(
                    label(
                        if percent < 1.0 {
                            "<1%".to_owned()
                        } else {
                            format!("{percent:.0}%")
                        },
                        META,
                        MUTED,
                    )
                    .w(34.0),
                ),
        );
    }
    col()
        .w_full()
        .padding(16.0)
        .gap(14.0)
        .child(stack)
        .child(legend)
}

pub(super) fn trend(buckets: &[TimeBucket]) -> El {
    let peak = buckets
        .iter()
        .map(|bucket| bucket.seconds)
        .max()
        .unwrap_or(0)
        .max(1);
    let mut timeline = row().w_full().gap(4.0);
    for bucket in buckets {
        let fraction = bucket.seconds as f32 / peak as f32;
        let compact = match bucket.seconds {
            0 => "0m".to_owned(),
            1..=59 => "<1m".to_owned(),
            60..=3599 => format!("{}m", bucket.seconds / 60),
            _ => format!("{:.1}h", bucket.seconds as f64 / 3600.0),
        };
        timeline = timeline.child(
            col()
                .grow(1.0)
                .flex_basis(0.0)
                .min_w(0.0)
                .items_center()
                .gap(6.0)
                .role("group")
                .label(format!("{}, {}", bucket.label, duration(bucket.seconds)))
                .child(label(compact, META, MUTED))
                .child(
                    col()
                        .w_full()
                        .h(64.0)
                        .items_center()
                        .justify_end()
                        .border_sides([0.0, 0.0, 1.0, 0.0], color(BORDER))
                        .child(
                            el().w_frac(0.52)
                                .max_w(24.0)
                                .h(63.0 * fraction)
                                .radius(2.0)
                                .fill(color(BLUE)),
                        ),
                )
                .child(label(&bucket.label, LABEL, MUTED)),
        );
    }
    col().w_full().padding(16.0).child(timeline)
}
