use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use chrono::{DateTime, Datelike, Days, Local, Months, NaiveDate, Utc};
use rune::{Tx, edit::TextEdit};
use serde::{Deserialize, Serialize};

#[derive(Default, Deserialize, Serialize)]
struct Workspace {
    tasks: Vec<Task>,
    sessions: Vec<Session>,
}

#[derive(Deserialize, Serialize)]
pub struct Task {
    pub title: String,
    pub planned_minutes: Option<u32>,
    pub done: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

#[derive(Deserialize, Serialize)]
struct Session {
    task: usize,
    start: DateTime<Utc>,
    seconds: u64,
}

struct Storage {
    path: PathBuf,
    _lock: File,
}

impl Storage {
    fn open(path: PathBuf) -> io::Result<(Self, Workspace)> {
        let parent = path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path.with_extension("lock"))?;
        lock.try_lock().map_err(io::Error::from)?;
        let workspace = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Workspace::default(),
            Err(error) => return Err(error),
        };
        Ok((Self { path, _lock: lock }, workspace))
    }

    fn save(&self, workspace: &Workspace) -> io::Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(
            self.path
                .parent()
                .filter(|path| !path.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )?;
        serde_json::to_writer(&mut file, workspace)?;
        file.flush()?;
        file.as_file().sync_all()?;
        file.persist(&self.path)?;
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Filter {
    #[default]
    Open,
    Done,
    All,
}

impl Filter {
    pub fn includes(self, task: &Task) -> bool {
        match self {
            Self::Open => !task.done,
            Self::Done => task.done,
            Self::All => true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Period {
    #[default]
    Today,
    Week,
    All,
}

fn local_timestamp(date: NaiveDate, hour: u32) -> i64 {
    let boundary = date.and_hms_opt(hour, 0, 0).expect("valid hour");
    // A timezone can skip a wall-clock boundary during a daylight-saving change.
    (0..=48)
        .find_map(|step| {
            (boundary + chrono::TimeDelta::minutes(step * 30))
                .and_local_timezone(Local)
                .earliest()
        })
        .map_or_else(|| boundary.and_utc().timestamp(), |time| time.timestamp())
}

impl Period {
    fn since(self, today: NaiveDate) -> i64 {
        match self {
            Self::Today => local_timestamp(today, 0),
            Self::Week => local_timestamp(today - Days::new(6), 0),
            Self::All => i64::MIN,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Chart {
    #[default]
    Bars,
    Share,
    Trend,
}

pub struct TimeBucket {
    pub label: String,
    pub seconds: u64,
}

pub struct DaySession {
    pub index: usize,
    pub task: usize,
    pub start: DateTime<Local>,
    pub end: DateTime<Local>,
    pub seconds: u64,
    pub span: [f32; 2],
    pub running: bool,
}

pub struct DayTimeline {
    pub hours: [f32; 7],
    pub now: Option<(f32, DateTime<Local>)>,
    pub sessions: Vec<DaySession>,
}

impl DayTimeline {
    pub fn total(&self) -> u64 {
        self.sessions
            .iter()
            .fold(0, |sum, session| sum.saturating_add(session.seconds))
    }
}

impl Session {
    fn end(&self) -> i64 {
        self.start
            .timestamp()
            .saturating_add(self.seconds.min(i64::MAX as u64) as i64)
    }

    fn overlap(&self, start: i64, end: i64) -> u64 {
        self.end()
            .min(end)
            .saturating_sub(self.start.timestamp().max(start))
            .max(0) as u64
    }
}

struct Timer {
    session: usize,
    start: f64,
}

#[derive(Clone, Copy)]
pub enum PaletteView {
    Search,
    Task { back_to_search: bool },
}

#[derive(Default)]
pub struct CommandPalette {
    pub view: Option<PaletteView>,
    pub query: TextEdit,
    pub selected: usize,
    pub return_focus: Option<String>,
}

#[derive(Default)]
pub struct State {
    workspace: Workspace,
    storage: Option<Storage>,
    timer: Option<Timer>,
    clock: f64,
    visible_minute: i64,
    pub timeline_date: Option<NaiveDate>,
    pub timeline_session: Option<usize>,
    pub storage_error: Option<String>,
    pub draft_error: Option<&'static str>,
    pub title: TextEdit,
    pub estimate: TextEdit,
    pub tags: TextEdit,
    pub tag_filter: Option<String>,
    pub selected: Option<usize>,
    pub filter: Filter,
    pub period: Period,
    pub chart: Chart,
    pub editing: Option<usize>,
    pub palette: CommandPalette,
    pub seconds: u64,
}

impl State {
    pub fn load() -> Self {
        let path = std::env::var_os("BONO_DATA_FILE")
            .map(PathBuf::from)
            .or_else(|| {
                dirs::data_local_dir()
                    .map(|directory| directory.join("bono").join("workspace.json"))
            });
        let mut state = Self::default();
        match path
            .ok_or_else(|| io::Error::other("No local data directory"))
            .and_then(Storage::open)
        {
            Ok((storage, workspace)) => {
                state.selected = workspace.tasks.iter().position(|task| !task.done);
                state.workspace = workspace;
                state.storage = Some(storage);
            }
            Err(error) => {
                state.storage_error = Some(format!(
                    "Could not open local workspace. Changes will stay in memory. {error}"
                ));
            }
        }
        state
    }

    pub fn tasks(&self) -> &[Task] {
        &self.workspace.tasks
    }

    pub fn active(&self) -> Option<usize> {
        self.timer
            .as_ref()
            .map(|timer| self.workspace.sessions[timer.session].task)
    }

    pub fn select(&mut self, task: usize) {
        self.selected = Some(task);
    }

    pub fn edit(&mut self, index: usize) {
        self.clear_draft();
        let task = &self.workspace.tasks[index];
        self.title.replace_text(&task.title);
        self.estimate.replace_text(
            task.planned_minutes
                .map(|minutes| minutes.to_string())
                .unwrap_or_default(),
        );
        self.tags.replace_text(task.tags.join(", "));
        self.selected = Some(index);
        self.editing = Some(index);
    }

    pub fn submit(&mut self, tx: &mut Tx) -> bool {
        let title = self.title.text.trim();
        if title.is_empty() || title.chars().count() > 160 {
            self.draft_error = Some("Enter a task name between 1 and 160 characters.");
            tx.focus("task-title", true);
            return false;
        }
        let estimate = self.estimate.text.trim();
        let planned_minutes = if estimate.is_empty() {
            None
        } else if let Ok(minutes @ 1..=1440) = estimate.parse::<u32>() {
            Some(minutes)
        } else {
            self.draft_error = Some("Enter an estimate from 1 to 1440 minutes.");
            tx.focus("task-estimate", true);
            return false;
        };

        let mut tags = Vec::new();
        for tag in self
            .tags
            .text
            .split(',')
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
        {
            let tag = tag.to_lowercase();
            if tags.contains(&tag) {
                continue;
            }
            if tags.len() == 8 || tag.chars().count() > 24 {
                self.draft_error = Some("Use up to 8 tags, with up to 24 characters each.");
                tx.focus("task-tags", true);
                return false;
            }
            tags.push(tag);
        }

        if let Some(index) = self.editing {
            let task = &mut self.workspace.tasks[index];
            task.title = title.to_owned();
            task.planned_minutes = planned_minutes;
            task.tags = tags;
            if self
                .tag_filter
                .as_ref()
                .is_some_and(|tag| !self.known_tags().contains(&tag.as_str()))
            {
                self.tag_filter = None;
            }
        } else {
            if self
                .tag_filter
                .as_ref()
                .is_some_and(|tag| !tags.contains(tag))
            {
                self.tag_filter = None;
            }
            self.selected = Some(self.workspace.tasks.len());
            self.workspace.tasks.push(Task {
                title: title.to_owned(),
                planned_minutes,
                done: false,
                tags,
            });
            if self.filter == Filter::Done {
                self.filter = Filter::Open;
            }
        }
        self.save();
        true
    }

    pub fn clear_draft(&mut self) {
        self.title = TextEdit::default();
        self.estimate = TextEdit::default();
        self.tags = TextEdit::default();
        self.draft_error = None;
        self.editing = None;
    }

    pub fn toggle_done(&mut self, index: usize) {
        let task = &mut self.workspace.tasks[index];
        task.done = !task.done;
        if task.done && self.active() == Some(index) {
            self.stop();
        } else {
            self.save();
        }
    }

    pub fn start(&mut self, tx: &mut Tx) {
        let Some(task) = self.selected.filter(|&index| !self.tasks()[index].done) else {
            return;
        };
        self.start_task(task, tx);
    }

    pub fn start_task(&mut self, task: usize, tx: &mut Tx) {
        if self.tasks()[task].done || self.timer.is_some() {
            return;
        }
        self.selected = Some(task);
        self.seconds = 0;
        self.timer = Some(Timer {
            session: self.workspace.sessions.len(),
            start: self.clock,
        });
        self.workspace.sessions.push(Session {
            task,
            start: Utc::now(),
            seconds: 0,
        });
        tx.wake_after(Duration::from_secs(1));
    }

    pub fn stop(&mut self) {
        self.tick();
        if let Some(timer) = self.timer.take() {
            if self.workspace.sessions[timer.session].seconds == 0 {
                self.workspace.sessions.pop();
            }
            self.seconds = 0;
            self.save();
        }
    }

    fn tick(&mut self) -> bool {
        let Some(timer) = &self.timer else {
            return false;
        };
        let seconds = (self.clock - timer.start).max(0.0) as u64;
        let previous = std::mem::replace(&mut self.seconds, seconds);
        self.workspace.sessions[timer.session].seconds = seconds;
        if seconds / 5 != previous / 5 {
            self.save();
        }
        seconds != previous
    }

    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        self.clock = now;
        let timestamp = Utc::now().timestamp();
        let minute = timestamp.div_euclid(60);
        let minute_changed = std::mem::replace(&mut self.visible_minute, minute) != minute;
        if self.timer.is_none() {
            tx.wake_after(Duration::from_secs((60 - timestamp.rem_euclid(60)) as u64));
            return minute_changed;
        }
        tx.wake_after(Duration::from_secs(1));
        self.tick() || minute_changed
    }

    pub fn save(&mut self) {
        if let Some(storage) = &self.storage {
            self.storage_error = storage
                .save(&self.workspace)
                .err()
                .map(|error| format!("Could not save changes. {error}"));
        }
    }

    pub fn can_retry_save(&self) -> bool {
        self.storage.is_some() && self.storage_error.is_some()
    }

    pub fn known_tags(&self) -> Vec<&str> {
        let mut tags: Vec<_> = self
            .tasks()
            .iter()
            .flat_map(|task| task.tags.iter().map(String::as_str))
            .collect();
        tags.sort_unstable();
        tags.dedup();
        tags
    }

    pub fn includes_task(&self, task: &Task) -> bool {
        self.filter.includes(task)
            && self
                .tag_filter
                .as_ref()
                .is_none_or(|tag| task.tags.contains(tag))
    }

    pub fn recent_sessions(&self) -> impl Iterator<Item = (usize, &Task, DateTime<Local>, u64)> {
        let running = self.timer.as_ref().map(|timer| timer.session);
        self.workspace
            .sessions
            .iter()
            .enumerate()
            .rev()
            .filter_map(move |(index, session)| {
                if session.seconds == 0 || running == Some(index) {
                    return None;
                }
                self.tasks().get(session.task).map(|task| {
                    (
                        index,
                        task,
                        session.start.with_timezone(&Local),
                        session.seconds,
                    )
                })
            })
    }

    pub fn totals(&self, today: NaiveDate) -> Vec<u64> {
        let since = self.period.since(today);
        let mut totals = vec![0_u64; self.tasks().len()];
        for session in &self.workspace.sessions {
            if let Some(total) = totals.get_mut(session.task) {
                *total = total.saturating_add(session.overlap(since, i64::MAX));
            }
        }
        totals
    }

    pub fn task_time_on(&self, task: usize, date: NaiveDate) -> u64 {
        let start = local_timestamp(date, 0);
        let end = date
            .succ_opt()
            .map_or(start, |next| local_timestamp(next, 0));
        self.workspace
            .sessions
            .iter()
            .filter(|session| session.task == task)
            .fold(0, |sum, session| {
                sum.saturating_add(session.overlap(start, end))
            })
    }

    pub fn day_timeline(&self, date: NaiveDate, now: DateTime<Local>) -> DayTimeline {
        let start = local_timestamp(date, 0);
        let end = date
            .succ_opt()
            .map_or(start, |next| local_timestamp(next, 0));
        let fraction =
            |time| ((time - start) as f64 / (end - start).max(1) as f64).clamp(0.0, 1.0) as f32;
        let hours = std::array::from_fn(|index| {
            if index == 6 {
                1.0
            } else {
                fraction(local_timestamp(date, index as u32 * 4))
            }
        });
        let running = self.timer.as_ref().map(|timer| timer.session);
        let mut sessions: Vec<_> = self
            .workspace
            .sessions
            .iter()
            .enumerate()
            .filter_map(|(index, session)| {
                let from = session.start.timestamp().max(start);
                let to = session.end().min(end);
                if session.task >= self.tasks().len()
                    || from >= end
                    || (from >= to && running != Some(index))
                {
                    return None;
                }
                // A running timer started before this day only appears if it has reached this day.
                if to < from {
                    return None;
                }
                Some(DaySession {
                    index,
                    task: session.task,
                    start: DateTime::from_timestamp(from, 0)?.with_timezone(&Local),
                    end: DateTime::from_timestamp(to, 0)?.with_timezone(&Local),
                    seconds: to.saturating_sub(from) as u64,
                    span: [fraction(from), fraction(to)],
                    running: running == Some(index),
                })
            })
            .collect();
        sessions.sort_by_key(|session| session.start);
        DayTimeline {
            hours,
            now: (now.date_naive() == date).then(|| (fraction(now.timestamp()), now)),
            sessions,
        }
    }

    pub fn trend(&self, today: NaiveDate) -> Vec<TimeBucket> {
        let boundaries: Vec<(i64, String)> = match self.period {
            Period::Today => (0..24)
                .step_by(4)
                .map(|hour| (local_timestamp(today, hour), format!("{hour:02}:00")))
                .collect(),
            Period::Week => (0..7)
                .rev()
                .map(|days| {
                    let date = today - Days::new(days);
                    (local_timestamp(date, 0), date.format("%a").to_string())
                })
                .collect(),
            Period::All => {
                let this_month = today.with_day(1).expect("first day of month");
                std::iter::once((i64::MIN, "Earlier".into()))
                    .chain((0..5).rev().map(|months| {
                        let month = this_month - Months::new(months);
                        (local_timestamp(month, 0), month.format("%b").to_string())
                    }))
                    .collect()
            }
        };
        boundaries
            .iter()
            .enumerate()
            .map(|(index, (start, label))| {
                let end = boundaries.get(index + 1).map_or(i64::MAX, |(end, _)| *end);
                let seconds = self
                    .workspace
                    .sessions
                    .iter()
                    .filter(|session| session.task < self.tasks().len())
                    .map(|session| session.overlap(*start, end))
                    .fold(0_u64, u64::saturating_add);
                TimeBucket {
                    label: label.clone(),
                    seconds,
                }
            })
            .collect()
    }

    pub fn example(&mut self) {
        *self = Self::default();
        self.workspace.tasks = [
            (
                "Outline next week's priorities",
                25,
                false,
                &["planning"][..],
            ),
            (
                "Write project brief",
                90,
                false,
                &["writing", "deep work"][..],
            ),
            ("Review design feedback", 45, false, &["design"][..]),
            ("Clear inbox", 20, true, &["admin"][..]),
        ]
        .into_iter()
        .map(|(title, minutes, done, tags)| Task {
            title: title.into(),
            planned_minutes: Some(minutes),
            done,
            tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
        })
        .collect();
        self.selected = Some(1);
        self.period = Period::All;
        self.filter = Filter::All;
        self.workspace.sessions = [(3, 960, 4), (2, 1080, 2)]
            .into_iter()
            .map(|(task, seconds, days_ago)| Session {
                task,
                start: Utc::now() - chrono::TimeDelta::days(days_ago),
                seconds,
            })
            .collect();
        let now = Utc::now();
        let start = local_timestamp(now.with_timezone(&Local).date_naive(), 0);
        let available = now.timestamp().saturating_sub(start);
        self.workspace.sessions.extend(
            [
                (3, 0.43, 1320),
                (1, 0.53, 2580),
                (0, 0.67, 1440),
                (1, 0.75, 1920),
                (2, 0.88, 1560),
            ]
            .into_iter()
            .filter_map(|(task, point, length)| {
                let timestamp = start + (available as f64 * point) as i64;
                Some(Session {
                    task,
                    start: DateTime::from_timestamp(timestamp, 0)?,
                    seconds: length.min(now.timestamp().saturating_sub(timestamp)) as u64,
                })
            }),
        );
    }
}

impl Drop for State {
    fn drop(&mut self) {
        self.stop();
    }
}
