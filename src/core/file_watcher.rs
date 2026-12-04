use iced_futures::subscription;
use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::{app::Message, log_error};

#[derive(Debug, Clone)]
pub enum WatchCommand {
    Watch(PathBuf),
    SyncTreeDirs(Vec<PathBuf>),
    Unwatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchedEvent {
    ActiveFileModified(PathBuf),
    ActiveFileDeleted(PathBuf),
    DirectoryChanged(PathBuf),
}

pub struct FileWatcher {
    pub cmd_tx: Sender<WatchCommand>,
    pub events: Arc<Mutex<Option<Receiver<WatchedEvent>>>>,
}

fn is_ignored_path(path: &std::path::Path) -> bool {
    for component in path.components() {
        if let std::path::Component::Normal(name) = component {
            let s = name.to_string_lossy();
            if s == ".git"
                || s == ".svn"
                || s == ".hg"
                || s == "node_modules"
                || s == "target"
                || s == "build"
                || s == "dist"
                || s == "__pycache__"
                || s == ".venv"
                || s == "venv"
            {
                return true;
            }
        }
    }
    false
}

fn compute_desired_watch_dirs(
    active_parent: Option<&Path>,
    tree_dirs: &HashSet<PathBuf>,
) -> HashSet<PathBuf> {
    let mut desired = tree_dirs.clone();
    if let Some(parent) = active_parent {
        desired.insert(parent.to_path_buf());
    }
    desired
}

fn sync_watched_dirs(
    watcher: &mut RecommendedWatcher,
    watched_dirs: &mut HashSet<PathBuf>,
    active_parent: Option<&Path>,
    tree_dirs: &HashSet<PathBuf>,
) {
    let desired = compute_desired_watch_dirs(active_parent, tree_dirs);

    for removed in watched_dirs.difference(&desired) {
        let _ = watcher.unwatch(removed);
    }

    for added in desired.difference(watched_dirs) {
        if let Err(e) = watcher.watch(added, RecursiveMode::NonRecursive) {
            log_error!("FileWatcher: failed to watch {}: {}", added.display(), e);
        }
    }

    *watched_dirs = desired;
}

impl FileWatcher {
    pub fn new() -> Result<Self, String> {
        let (tx_notify, rx_notify) = mpsc::channel();
        let (tx_result, rx_result) = mpsc::channel();
        let (cmd_tx, cmd_rx) = mpsc::channel();

        let mut watcher = RecommendedWatcher::new(
            move |res: Result<notify::Event, notify::Error>| {
                if let Ok(event) = res {
                    let _ = tx_notify.send(event);
                }
            },
            Config::default(),
        )
        .map_err(|e| e.to_string())?;

        thread::spawn(move || {
            let mut current_path: Option<PathBuf> = None;
            let mut tree_dirs: HashSet<PathBuf> = HashSet::new();
            let mut watched_dirs: HashSet<PathBuf> = HashSet::new();
            let mut last_file_change: Option<Instant> = None;
            let mut pending_dir_changes: HashMap<PathBuf, Instant> = HashMap::new();

            loop {
                while let Ok(cmd) = cmd_rx.try_recv() {
                    match cmd {
                        WatchCommand::Watch(path) => {
                            if current_path.as_ref() == Some(&path) {
                                continue;
                            }
                            current_path = Some(path);
                            last_file_change = None;
                            sync_watched_dirs(
                                &mut watcher,
                                &mut watched_dirs,
                                current_path.as_deref().and_then(Path::parent),
                                &tree_dirs,
                            );
                        }
                        WatchCommand::SyncTreeDirs(dirs) => {
                            tree_dirs = dirs.into_iter().collect();
                            pending_dir_changes.retain(|dir, _| {
                                watched_dirs.contains(dir) || tree_dirs.contains(dir)
                            });
                            sync_watched_dirs(
                                &mut watcher,
                                &mut watched_dirs,
                                current_path.as_deref().and_then(Path::parent),
                                &tree_dirs,
                            );
                        }
                        WatchCommand::Unwatch => {
                            current_path = None;
                            tree_dirs.clear();
                            last_file_change = None;
                            pending_dir_changes.clear();
                            sync_watched_dirs(&mut watcher, &mut watched_dirs, None, &tree_dirs);
                        }
                    }
                }

                match rx_notify.recv_timeout(Duration::from_millis(50)) {
                    Ok(event) => {
                        if let Some(ref watched) = current_path {
                            let is_active_remove = matches!(event.kind, EventKind::Remove(_))
                                && event.paths.iter().any(|p| p == watched);

                            if is_active_remove {
                                let _ = tx_result
                                    .send(WatchedEvent::ActiveFileDeleted(watched.clone()));
                                last_file_change = None;
                                if let Some(parent) = watched.parent() {
                                    pending_dir_changes
                                        .insert(parent.to_path_buf(), Instant::now());
                                }
                                continue;
                            }

                            let is_active_modified =
                                matches!(event.kind, EventKind::Modify(_) | EventKind::Create(_))
                                    && event.paths.iter().any(|p| p == watched);

                            if is_active_modified {
                                last_file_change = Some(Instant::now());
                            }
                        }

                        if matches!(
                            event.kind,
                            EventKind::Create(_)
                                | EventKind::Remove(_)
                                | EventKind::Modify(notify::event::ModifyKind::Name(_))
                        ) {
                            let now = Instant::now();
                            for p in &event.paths {
                                if is_ignored_path(p) {
                                    continue;
                                }
                                if let Some(parent) = p.parent()
                                    && watched_dirs.contains(parent)
                                {
                                    pending_dir_changes.insert(parent.to_path_buf(), now);
                                }
                            }
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }

                // Debounce active file modified (150ms)
                if let Some(ref t) = last_file_change
                    && t.elapsed() >= Duration::from_millis(150)
                {
                    if let Some(ref path) = current_path {
                        let _ = tx_result.send(WatchedEvent::ActiveFileModified(path.clone()));
                    }
                    last_file_change = None;
                }

                // Debounce directory changes per-directory (250ms)
                let ready_dirs: Vec<PathBuf> = pending_dir_changes
                    .iter()
                    .filter(|(_, t)| t.elapsed() >= Duration::from_millis(250))
                    .map(|(dir, _)| dir.clone())
                    .collect();
                for dir in ready_dirs {
                    pending_dir_changes.remove(&dir);
                    if watched_dirs.contains(&dir) {
                        let _ = tx_result.send(WatchedEvent::DirectoryChanged(dir));
                    }
                }
            }
        });

        Ok(Self {
            cmd_tx,
            events: Arc::new(Mutex::new(Some(rx_result))),
        })
    }
}

pub struct FileWatcherRecipe {
    events: Arc<Mutex<Option<Receiver<WatchedEvent>>>>,
}

impl FileWatcherRecipe {
    pub fn new(events: Arc<Mutex<Option<Receiver<WatchedEvent>>>>) -> Self {
        Self { events }
    }
}

impl subscription::Recipe for FileWatcherRecipe {
    type Output = Message;

    fn hash(&self, state: &mut subscription::Hasher) {
        std::any::TypeId::of::<Self>().hash(state);
    }

    fn stream(
        self: Box<Self>,
        _input: subscription::EventStream,
    ) -> iced_futures::BoxStream<Self::Output> {
        let rx = self.events.lock().unwrap().take();
        match rx {
            Some(rx) => iced_futures::boxed_stream(iced::stream::channel(
                100,
                move |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
                    use iced::futures::SinkExt;
                    loop {
                        match rx.try_recv() {
                            Ok(event) => {
                                let msg = match event {
                                    WatchedEvent::ActiveFileModified(path) => {
                                        crate::app::messages::SystemMsg::ActiveFileModified(
                                            path.to_string_lossy().to_string(),
                                        )
                                    }
                                    WatchedEvent::ActiveFileDeleted(path) => {
                                        crate::app::messages::SystemMsg::ActiveFileDeleted(
                                            path.to_string_lossy().to_string(),
                                        )
                                    }
                                    WatchedEvent::DirectoryChanged(dir) => {
                                        crate::app::messages::SystemMsg::DirectoryChanged(dir)
                                    }
                                };
                                let _ = output.send(msg.into()).await;
                            }
                            Err(mpsc::TryRecvError::Empty) => {
                                tokio::time::sleep(Duration::from_millis(50)).await;
                            }
                            Err(mpsc::TryRecvError::Disconnected) => break,
                        }
                    }
                },
            )),
            None => iced_futures::boxed_stream(iced::futures::stream::empty()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn test_is_ignored_path() {
        assert!(is_ignored_path(Path::new("/home/user/project/.git/HEAD")));
        assert!(is_ignored_path(Path::new(
            "/home/user/project/node_modules/pkg/index.js"
        )));
        assert!(is_ignored_path(Path::new(
            "/home/user/project/target/debug/app"
        )));
        assert!(is_ignored_path(Path::new(
            "/home/user/project/__pycache__/mod.pyc"
        )));
        assert!(is_ignored_path(Path::new(
            "/home/user/project/.venv/bin/python"
        )));

        assert!(!is_ignored_path(Path::new("/tmp/test.md")));
        assert!(!is_ignored_path(Path::new("/home/user/docs/readme.txt")));
    }

    #[test]
    fn test_watched_event_equality() {
        let p1 = PathBuf::from("/tmp/test.md");
        let p2 = PathBuf::from("/tmp/test.md");
        assert_eq!(
            WatchedEvent::ActiveFileModified(p1.clone()),
            WatchedEvent::ActiveFileModified(p2.clone())
        );
        assert_ne!(
            WatchedEvent::ActiveFileModified(p1.clone()),
            WatchedEvent::ActiveFileDeleted(p2)
        );
    }

    #[test]
    fn test_compute_desired_watch_dirs_union() {
        let active_parent = Path::new("/proj/src");
        let mut tree_dirs = HashSet::new();
        tree_dirs.insert(PathBuf::from("/proj"));
        tree_dirs.insert(PathBuf::from("/proj/src"));

        let desired = compute_desired_watch_dirs(Some(active_parent), &tree_dirs);
        assert_eq!(desired.len(), 2);
        assert!(desired.contains(Path::new("/proj")));
        assert!(desired.contains(Path::new("/proj/src")));

        let tree_only = compute_desired_watch_dirs(None, &tree_dirs);
        assert_eq!(tree_only.len(), 2);
    }
}
