<img src="assets/icon.svg" width="64" height="64" alt="">

# Bono

Bono is a native desktop workspace for planning tasks and tracking where your time goes. It is built with [Rune](https://github.com/anomalyco/rune) and uses the [Geist design system](https://vercel.com/geist/introduction), with Geist and Geist Mono bundled under the [SIL Open Font License](assets/fonts/OFL.txt).

## Run

With Rust 1.99.1 and a native C toolchain installed, run:

```sh
cargo run --locked
```

On NixOS, enter the supplied development shell with `nix develop` first. If the app is already built, launch it with `nix develop .#runtime --command ./target/debug/bono`.

Choose **New task** or press `Ctrl+N` (`Cmd+N` on macOS) to open the task composer. Add a name and, optionally, an estimate in minutes and comma-separated tags. Use the tag filters to narrow the queue. Start focus directly from a task row. Select a task and choose **Edit task** to open it in the composer. Stopping the timer or completing the active task logs the elapsed time. The daily timeline plots focus sessions at the time they happened. Browse previous days, click a block or step through sessions, and jump straight to the task behind a session. Time breakdown has three views for today, the last seven calendar days, or all time. Bars compare tasks, Share shows the proportion spent on each task, and Trend groups tracked time by hour block, day, or month.

Press `Ctrl+K` (`Cmd+K` on macOS) to search tasks, tags, and actions. Use the arrow keys to move and Enter to run the highlighted item. The **New task** action opens the composer inside the palette. Escape returns to search from the composer and closes the palette from search.

Bono starts with an empty workspace. Tasks and time are stored on this machine in `bono/workspace.json` inside the platform's local application data directory. Set `BONO_DATA_FILE` to use a different file.

## Preview sample data

Rune can render the app and write its element tree without opening a window:

```sh
cargo run --locked -- --scene example --snap target/bono.png --tree target/bono.json
```
