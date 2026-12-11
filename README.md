<img src="assets/icon.svg" width="64" height="64" alt="">

# Bono

Bono is a native desktop workspace for planning tasks and tracking where your time goes. It is built with [Rune](https://github.com/anomalyco/rune) and uses the [Geist design system](https://vercel.com/geist/introduction), with Geist and Geist Mono bundled under the [SIL Open Font License](assets/fonts/OFL.txt).

## Run

With Rust 1.99.1 and a native C toolchain installed, run:

```sh
cargo run --locked
```

On NixOS, enter the supplied development shell with `nix develop` first. If the app is already built, launch it with `nix develop .#runtime --command ./target/debug/bono`.

Add a task and optionally enter an estimate in minutes. Select a task to start its timer or edit its details. Stopping the timer or completing the active task logs the elapsed time. Time breakdown has three views for today, the last seven calendar days, or all time. Bars compare tasks, Share shows the proportion spent on each task, and Trend groups tracked time by hour block, day, or month.

Bono starts with an empty workspace. Tasks and time are stored on this machine in `bono/workspace.json` inside the platform's local application data directory. Set `BONO_DATA_FILE` to use a different file.

## Preview sample data

Rune can render the app and write its element tree without opening a window:

```sh
cargo run --locked -- --scene example --snap target/bono.png --tree target/bono.json
```
