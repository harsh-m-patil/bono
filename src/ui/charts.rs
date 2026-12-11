use rune::{El, LineCap, Shape, canvas_with, col, el, row};

use super::{
    ACTIVE, BORDER, CONTROL_BORDER, DATA, INK, LABEL, META, MUTED, color, duration, label,
};
use crate::workspace::{State, TimeBucket};

const SHARE_TONES: [&str; 5] = [INK, DATA, "#8c8c8c", "#656565", CONTROL_BORDER];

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
                            .fill(color(DATA)),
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
    for ((title, seconds), tone) in groups.into_iter().zip(SHARE_TONES) {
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
    let fractions: Vec<_> = buckets
        .iter()
        .map(|bucket| bucket.seconds as f32 / peak as f32)
        .collect();
    let plot = canvas_with(move |[width, height], _| {
        let mut shape = Shape::new();
        let baseline = height - 1.0;
        for tick in 0..=4 {
            let y = 1.0 + (baseline - 1.0) * tick as f32 / 4.0;
            shape = shape.line([0.0, y], [width, y], 1.0, LineCap::Butt, color(BORDER));
        }
        let column = width / fractions.len().max(1) as f32;
        let bar_width = (column * 0.48).min(26.0);
        for (index, &fraction) in fractions.iter().enumerate() {
            if fraction > 0.0 {
                let bar_height = ((baseline - 2.0) * fraction).max(1.0);
                let x = column * (index as f32 + 0.5) - bar_width / 2.0;
                shape = shape.rounded_rect(
                    [x, baseline - bar_height, bar_width, bar_height],
                    2.0,
                    color(DATA),
                );
            }
        }
        shape
    })
    .w_full()
    .h(94.0);
    let mut values = row().w_full();
    let mut periods = row().w_full();
    for bucket in buckets {
        let compact = if bucket.seconds < 3600 {
            duration(bucket.seconds)
        } else {
            format!("{:.1}h", bucket.seconds as f64 / 3600.0)
        };
        values = values.child(
            el().grow(1.0)
                .flex_basis(0.0)
                .min_w(0.0)
                .center()
                .role("group")
                .label(format!("{}, {}", bucket.label, duration(bucket.seconds)))
                .child(label(compact, META, MUTED)),
        );
        periods = periods.child(
            el().grow(1.0)
                .flex_basis(0.0)
                .min_w(0.0)
                .center()
                .child(label(&bucket.label, LABEL, MUTED)),
        );
    }
    col()
        .w_full()
        .padding(16.0)
        .gap(7.0)
        .child(values)
        .child(plot)
        .child(periods)
}
