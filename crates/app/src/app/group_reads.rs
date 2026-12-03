//! Native group navigation. Only the owning UI thread commits a directory; Shell reads and
//! watcher creation may wait for a drive or the network on one of two workers.
use super::{App, DirWatcher, FenceId, ItemId, sync};
use crate::state::{KnownNames, PreparedFolder};
use std::collections::{HashMap, VecDeque};
use std::io;
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::Relaxed},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reason {
    Enter,
    Activate(ItemId),
    Up,
    Forward,
    Home,
    Refresh,
}

#[derive(Clone)]
struct Read {
    fence: FenceId,
    hwnd: isize,
    source: Option<PathBuf>,
    target: PathBuf,
    reason: Reason,
    cancelled: Arc<AtomicBool>,
    source_dirty: Arc<AtomicBool>,
}

impl Read {
    fn new(
        fence: FenceId,
        hwnd: isize,
        source: Option<PathBuf>,
        target: PathBuf,
        reason: Reason,
    ) -> Self {
        Self {
            fence,
            hwnd,
            source,
            target,
            reason,
            cancelled: Default::default(),
            source_dirty: Default::default(),
        }
    }
}

#[derive(Default)]
pub(super) struct GroupReads {
    latest: HashMap<FenceId, Read>,
    waiting: VecDeque<Read>,
    running: usize,
}

impl GroupReads {
    fn schedule(&mut self, read: Read) {
        if let Some(old) = self.latest.get(&read.fence) {
            if old.hwnd == read.hwnd && old.source == read.source {
                if read.reason == Reason::Refresh {
                    old.source_dirty.store(true, Relaxed);
                    return;
                }
                if old.target == read.target && old.reason == read.reason {
                    return;
                }
                read.source_dirty.store(
                    old.source_dirty.load(Relaxed) || old.reason == Reason::Refresh,
                    Relaxed,
                );
            }
            self.cancel(read.fence);
        }
        self.latest.insert(read.fence, read.clone());
        self.waiting.push_back(read);
    }

    pub(super) fn cancel(&mut self, fence: FenceId) -> bool {
        if let Some(old) = self.latest.remove(&fence) {
            old.cancelled.store(true, Relaxed);
            self.waiting.retain(|r| r.fence != fence);
            return old.reason == Reason::Refresh || old.source_dirty.load(Relaxed);
        }
        false
    }

    fn next(&mut self) -> Option<Read> {
        if self.running >= 2 {
            return None;
        }
        let read = self.waiting.pop_front()?;
        self.running += 1;
        Some(read)
    }

    fn finish(&mut self, read: &Read) -> bool {
        self.running -= 1;
        if self
            .latest
            .get(&read.fence)
            .is_some_and(|latest| Arc::ptr_eq(&latest.cancelled, &read.cancelled))
        {
            self.latest.remove(&read.fence);
            true
        } else {
            false
        }
    }
}

type Listing = io::Result<Option<PreparedFolder>>;

impl App {
    pub(super) fn request_group_read(&mut self, fence: FenceId, target: PathBuf, reason: Reason) {
        let Some(window) = self.window_for(fence) else {
            return;
        };
        let read = Read::new(
            fence,
            window.hwnd().0 as isize,
            self.state.portal_path(fence),
            target,
            reason,
        );
        self.group_reads.schedule(read);
        self.pump_group_reads();
    }

    fn pump_group_reads(&mut self) {
        while let Some(read) = self.group_reads.next() {
            let jobs = self.light.jobs.clone();
            let pending = self.fs_pending.clone();
            let control = self.control.hwnd().0 as isize;
            let known = if read.reason == Reason::Refresh {
                self.state.group_known_names(read.fence)
            } else {
                KnownNames::default()
            };
            let task = read.clone();
            let spawned = std::thread::Builder::new()
                .name("glassgroups-folder-read".into())
                .spawn(move || {
                    let _ole = pecofence_platform::com::OleGuard::init();
                    let changed = Arc::new(AtomicBool::new(false));
                    // Begin watching before listing. A change while the new page is still in flight
                    // needs one additional read after it becomes visible.
                    let watch = if task.reason != Reason::Refresh && !task.cancelled.load(Relaxed) {
                        let signal = changed.clone();
                        Some(DirWatcher::start(&task.target, move |events| {
                            signal.store(true, Relaxed);
                            sync::queue_fs_changes(control, &pending, events);
                        }))
                    } else {
                        None
                    };
                    let listing = PreparedFolder::read(&task.target, &known, &task.cancelled);
                    Self::post_job(
                        &jobs,
                        control,
                        Box::new(move |app| {
                            app.group_read_finished(task, listing, watch, changed);
                        }),
                    );
                });
            if let Err(error) = spawned {
                self.group_reads.finish(&read);
                tracing::warn!(%error, "could not start group directory read");
            }
        }
    }

    fn group_read_finished(
        &mut self,
        read: Read,
        listing: Listing,
        watch: Option<windows_core::Result<DirWatcher>>,
        changed: Arc<AtomicBool>,
    ) {
        if self.group_reads.finish(&read)
            && self.state.portal_path(read.fence) == read.source
            && self
                .window_for(read.fence)
                .is_some_and(|w| w.hwnd().0 as isize == read.hwnd)
        {
            let allowed = self
                .window_for(read.fence)
                .is_some_and(|w| match read.reason {
                    Reason::Refresh => true,
                    Reason::Home => w.active_fence() == read.fence,
                    _ => w.accepts_group_page(read.fence),
                });
            let mut refresh = read.source_dirty.load(Relaxed);
            if allowed {
                match listing {
                    Ok(Some(page)) => {
                        if read.reason == Reason::Refresh {
                            if self.state.apply_group_folder(read.fence, page, false) == Some(true)
                            {
                                self.refresh_portal_fences(&[read.fence]);
                            }
                        } else if self.apply_group_navigation(&read, page, watch) {
                            refresh = changed.load(Relaxed);
                        }
                    }
                    Err(error)
                        if read.reason == Reason::Refresh
                            && error.kind() == io::ErrorKind::NotFound =>
                    {
                        if self.state.portal_navigated(read.fence)
                            && let Some(root) = self.state.folder_root(read.fence)
                        {
                            self.request_group_read(read.fence, root, Reason::Home);
                        } else if self
                            .state
                            .mark_group_folder_missing(read.fence, &read.target)
                        {
                            self.refresh_portal_fences(&[read.fence]);
                        }
                    }
                    Err(error)
                        if read.reason == Reason::Home
                            && error.kind() == io::ErrorKind::NotFound =>
                    {
                        if self.state.set_missing_group_home(read.fence, &read.target) {
                            self.portal_forward.remove(&read.fence);
                            self.back_off_watcher(read.target.clone());
                            self.after_portal_navigation(read.fence, -1, None);
                        }
                    }
                    Err(error) => {
                        // A deleted subfolder or a denied read must leave the last usable page intact.
                        if read.reason == Reason::Forward && error.kind() == io::ErrorKind::NotFound
                        {
                            self.portal_forward.remove(&read.fence);
                        }
                        tracing::debug!(%error, reason=?read.reason, "group directory unavailable");
                    }
                    Ok(None) => {}
                }
            }
            if refresh && let Some(dir) = self.state.portal_path(read.fence) {
                self.request_group_read(read.fence, dir, Reason::Refresh);
            }
        }
        self.pump_group_reads();
    }

    fn apply_group_navigation(
        &mut self,
        read: &Read,
        page: PreparedFolder,
        watch: Option<windows_core::Result<DirWatcher>>,
    ) -> bool {
        let fence = read.fence;
        let path = page.path.clone();
        let select = if read.reason == Reason::Up {
            self.state.up_selection(fence)
        } else {
            None
        };
        if self.state.apply_group_folder(fence, page, true).is_none() {
            return false;
        }
        if let Reason::Activate(item) = read.reason {
            if read.source.is_none() {
                self.state.set_opened_by(fence, item);
            }
            self.note_opened(item);
        }
        match watch {
            Some(Ok(watcher)) => {
                self.watcher_retry.remove(&path);
                self.portal_watchers.insert(fence, (path, watcher));
            }
            Some(Err(_)) => self.back_off_watcher(path),
            None => {}
        }
        match read.reason {
            Reason::Up => {
                if let Some(dir) = &read.source {
                    self.portal_forward
                        .entry(fence)
                        .or_default()
                        .push(dir.clone());
                }
            }
            Reason::Forward => {
                if let Some(stack) = self.portal_forward.get_mut(&fence) {
                    stack.pop();
                }
            }
            _ => {
                self.portal_forward.remove(&fence);
            }
        }
        let direction = if matches!(read.reason, Reason::Up | Reason::Home) {
            -1
        } else {
            1
        };
        self.after_portal_navigation(fence, direction, select);
        true
    }

    pub(super) fn group_up(&mut self, fence: FenceId) {
        self.group_reads.cancel(fence);
        if self.state.portal_navigated(fence) {
            if let Some(parent) = self
                .state
                .portal_path(fence)
                .and_then(|p| p.parent().map(|p| p.to_owned()))
            {
                self.request_group_read(fence, parent, Reason::Up);
            }
        } else {
            self.portal_up(fence);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn read(fence: FenceId, target: &str, reason: Reason) -> Read {
        Read::new(fence, 1, Some("root".into()), target.into(), reason)
    }
    #[test]
    fn late_results_do_not_replace_new_navigation_and_reads_are_bounded() {
        let mut jobs = GroupReads::default();
        let fence = FenceId::new_v4();
        jobs.schedule(read(fence, "a", Reason::Enter));
        let stale = jobs.next().unwrap();
        jobs.schedule(read(fence, "b", Reason::Enter));
        let current = jobs.next().unwrap();
        for label in ["c", "d", "e"] {
            jobs.schedule(read(fence, label, Reason::Enter));
        }
        assert!(jobs.next().is_none());
        assert_eq!(jobs.waiting.len(), 1);
        assert!(stale.cancelled.load(Relaxed));
        assert!(!jobs.finish(&current));
        let last = jobs.next().unwrap();
        assert_eq!(last.target, PathBuf::from("e"));
        assert!(jobs.finish(&last));
        assert!(!jobs.finish(&stale));
        assert!(jobs.latest.is_empty());
    }
    #[test]
    fn watcher_bursts_do_not_steal_confirmed_navigation_and_folding_cancels_inflight_reads() {
        let mut jobs = GroupReads::default();
        let fence = FenceId::new_v4();
        jobs.schedule(read(fence, "folder", Reason::Enter));
        let open = jobs.next().unwrap();
        jobs.schedule(read(fence, "folder", Reason::Enter));
        for _ in 0..3 {
            jobs.schedule(read(fence, "root", Reason::Refresh));
        }
        assert!(jobs.next().is_none());
        assert!(open.source_dirty.load(Relaxed));
        assert!(!open.cancelled.load(Relaxed));
        jobs.cancel(fence);
        assert!(open.cancelled.load(Relaxed));
        assert!(!jobs.finish(&open));
    }
}
