use std::f32::consts::{FRAC_PI_2, TAU};

use rune::{El, Shape, canvas};

use super::{ACCENT, BORDER, color};

#[derive(Clone, Copy)]
pub(super) enum Icon {
    Logo,
    Tasks,
    Clock,
    Chart,
    Check,
    Play,
    Stop,
    Add,
    Calendar,
    Tag,
    Search,
}

pub(super) fn icon(kind: Icon, tone: &str) -> El {
    let ink = color(tone);
    let shape = Shape::new();
    let shape = match kind {
        Icon::Logo => shape
            .stroke([[3., 13.], [7., 3.], [10., 10.], [13., 3.]], 1.8, ink)
            .stroke([[8., 13.], [13., 13.]], 1.8, ink),
        Icon::Tasks => shape
            .stroke([[2.5, 4.5], [4., 6.], [6., 3.5]], 1.25, ink)
            .stroke([[8.5, 4.75], [13.5, 4.75]], 1.25, ink)
            .stroke([[3., 10.75], [5.5, 10.75]], 1.25, ink)
            .stroke([[8.5, 10.75], [13.5, 10.75]], 1.25, ink),
        Icon::Clock => shape.stroke(arc(8., 5.5, 1., 32), 1.25, ink).stroke(
            [[8., 5.], [8., 8.], [10.2, 9.4]],
            1.25,
            ink,
        ),
        Icon::Chart => shape
            .stroke([[2.7, 3.], [2.7, 13.], [13.6, 13.]], 1.25, ink)
            .stroke(
                [[5.8, 10.2], [8.5, 7.8], [10.4, 9.1], [13.4, 5.]],
                1.25,
                ink,
            ),
        Icon::Check => shape.stroke([[3.6, 8.2], [6.7, 11.1], [12.4, 5.3]], 1.6, ink),
        Icon::Play => shape.fill([[5., 3.1], [12.7, 8.], [5., 12.9]], ink),
        Icon::Stop => shape.rounded_rect([4., 4., 8., 8.], 1.4, ink),
        Icon::Add => {
            shape
                .stroke([[4., 8.], [12., 8.]], 1.5, ink)
                .stroke([[8., 4.], [8., 12.]], 1.5, ink)
        }
        Icon::Search => shape.stroke(arc(7., 4.25, 1., 24), 1.3, ink).stroke(
            [[10., 10.], [13.4, 13.4]],
            1.3,
            ink,
        ),
        Icon::Tag => shape
            .stroke(
                [
                    [2.5, 3.],
                    [8., 3.],
                    [13.6, 8.5],
                    [8.5, 13.6],
                    [2.5, 7.8],
                    [2.5, 3.],
                ],
                1.2,
                ink,
            )
            .rounded_rect([4.6, 4.9, 1.6, 1.6], 0.8, ink),
        Icon::Calendar => shape
            .stroke(
                [[3., 4.], [13., 4.], [13., 13.], [3., 13.], [3., 4.]],
                1.1,
                ink,
            )
            .stroke([[3., 7.], [13., 7.]], 1.1, ink)
            .stroke([[5.4, 2.5], [5.4, 5.2]], 1.1, ink)
            .stroke([[10.6, 2.5], [10.6, 5.2]], 1.1, ink),
    };
    canvas(shape).size(16., 16.)
}

fn arc(center: f32, radius: f32, fraction: f32, steps: usize) -> Vec<[f32; 2]> {
    (0..=steps)
        .map(|index| {
            let angle = index as f32 / steps as f32 * TAU * fraction - FRAC_PI_2;
            [center + radius * angle.cos(), center + radius * angle.sin()]
        })
        .collect()
}

pub(super) fn dial(progress: f32, center: El) -> El {
    const SIZE: f32 = 94.;
    let mut shape = Shape::new().stroke(arc(47., 38., 1., 80), 2., color(BORDER));
    if progress > 0. {
        shape = shape.stroke(arc(47., 38., progress.min(1.), 80), 3., color(ACCENT));
    }
    for index in 0..12 {
        let angle = index as f32 / 12. * TAU - FRAC_PI_2;
        let inner = if index % 3 == 0 { 42. } else { 44. };
        let point = |radius: f32| [47. + radius * angle.cos(), 47. + radius * angle.sin()];
        shape = shape.stroke([point(inner), point(46.)], 1., color(BORDER));
    }
    rune::el()
        .size(SIZE, SIZE)
        .center()
        .shape(shape)
        .child(center)
}
