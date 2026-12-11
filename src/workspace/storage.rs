use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex},
    thread::{self, JoinHandle},
};

use super::Workspace;

pub(super) struct Storage {
    path: PathBuf,
    _lock: File,
}

impl Storage {
    pub(super) fn open(path: PathBuf) -> io::Result<(Self, Workspace)> {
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

#[derive(Default)]
struct SaveQueue {
    pending: Option<Workspace>,
    writing: bool,
    result: Option<io::Result<()>>,
    closing: bool,
}

pub(super) struct SaveWorker {
    queue: Arc<(Mutex<SaveQueue>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}

impl SaveWorker {
    pub(super) fn start(storage: Storage) -> io::Result<Self> {
        let queue = Arc::new((Mutex::new(SaveQueue::default()), Condvar::new()));
        let thread_queue = Arc::clone(&queue);
        let thread = thread::Builder::new()
            .name("bono-save".into())
            .spawn(move || {
                let (lock, wake) = &*thread_queue;
                loop {
                    let snapshot = {
                        let mut queue = wake
                            .wait_while(lock.lock().unwrap(), |queue| {
                                queue.pending.is_none() && !queue.closing
                            })
                            .unwrap();
                        let Some(snapshot) = queue.pending.take() else {
                            break;
                        };
                        queue.writing = true;
                        snapshot
                    };
                    let result = storage.save(&snapshot);
                    let mut queue = lock.lock().unwrap();
                    queue.writing = false;
                    if queue.pending.is_none() {
                        queue.result = Some(result);
                    }
                }
            })?;
        Ok(Self {
            queue,
            thread: Some(thread),
        })
    }

    pub(super) fn submit(&self, snapshot: Workspace) {
        let (lock, wake) = &*self.queue;
        // A newer snapshot includes every change in the pending one.
        let replaced = {
            let mut queue = lock.lock().unwrap();
            queue.result = None;
            queue.pending.replace(snapshot)
        };
        wake.notify_one();
        drop(replaced);
    }

    pub(super) fn status(&self) -> (bool, Option<io::Result<()>>) {
        let mut queue = self.queue.0.lock().unwrap();
        let pending = queue.writing || queue.pending.is_some();
        (pending, queue.result.take())
    }
}

impl Drop for SaveWorker {
    fn drop(&mut self) {
        let (lock, wake) = &*self.queue;
        lock.lock().unwrap().closing = true;
        wake.notify_one();
        // Keep the writer and workspace lock alive until the final snapshot is saved.
        if let Some(thread) = self.thread.take() {
            if thread.join().is_err() {
                eprintln!("Bono's workspace writer stopped unexpectedly.");
            }
        }
        if let (_, Some(Err(error))) = self.status() {
            eprintln!("Could not save changes. {error}");
        }
    }
}
