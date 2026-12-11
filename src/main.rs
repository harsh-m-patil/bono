#![forbid(unsafe_code)]

mod ui;
mod workspace;

use rune::AppSpec;
use workspace::State;

fn main() {
    rune::run(AppSpec {
        min_size: Some((420.0, 500.0)),
        fonts: &[
            include_bytes!("../assets/fonts/Geist.ttf"),
            include_bytes!("../assets/fonts/GeistMono.ttf"),
        ],
        families: ("Geist", "Geist Mono"),
        poll: Some(State::poll),
        on_key: Some(ui::on_key),
        scenes: &[("example", State::example)],
        ..AppSpec::new("Bono", (1160.0, 850.0), State::load, ui::view)
    });
}
