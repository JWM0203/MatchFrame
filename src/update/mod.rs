//! Opt-in unattended installation, independent of local video analysis.
mod helper;
#[cfg(target_os = "macos")]
mod macos;
mod releases;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(windows)]
mod windows;
use anyhow::Result;
pub(crate) use helper::entry;
use matchframe::storage::{atomic, root};
use releases::{Offer, Progress};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{atomic::Ordering, mpsc, Arc},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
#[cfg(windows)]
use windows as platform;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Options {
    pub check: bool,
    pub beta: bool,
    pub auto: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            check: true,
            beta: false,
            auto: false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Idle,
    Checking,
    Current,
    Failed,
    Available(String),
    Downloading(String, u8),
    Ready(String),
    InstallFailed,
}

#[derive(Default, Serialize, Deserialize)]
struct Cache {
    time: u64,
    beta: bool,
    offer: Option<Offer>,
    dismissed: bool,
}
fn directory() -> PathBuf {
    root().join("updates")
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
const DAY: u64 = 86400;

impl Cache {
    fn fresh(&self, beta: bool, at: u64) -> bool {
        self.time > 0 && self.beta == beta && at.checked_sub(self.time).is_some_and(|d| d < DAY)
    }
    fn save(&self) {
        if let Ok(bytes) = serde_json::to_vec(self) {
            let _ = atomic(&directory().join("last.json"), &bytes, true);
        }
    }
}
enum Outcome {
    Checked(Option<Offer>),
    Downloaded(tempfile::TempDir),
}
struct Job {
    result: mpsc::Receiver<Result<Outcome>>,
    progress: Arc<Progress>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.progress.cancel.store(true, Ordering::Relaxed);
    }
}
impl Job {
    fn run(
        ctx: &egui::Context,
        task: impl FnOnce(&Progress) -> Result<Outcome> + Send + 'static,
    ) -> Self {
        let ctx = ctx.clone();
        let (tx, result) = mpsc::channel();
        let progress = Arc::new(Progress::default());
        let p = progress.clone();
        std::thread::spawn(move || {
            let _ = tx.send(task(&p));
            ctx.request_repaint();
        });
        Self { result, progress }
    }
}

pub(crate) struct Updater {
    options: Options,
    cache: Cache,
    state: Status,
    installed: Option<PathBuf>,
    staged: Option<tempfile::TempDir>,
    job: Option<Job>,
    due: Option<Instant>,
    _instance: Option<fs::File>,
}
impl Updater {
    pub fn new(options: Options, testing: bool) -> Self {
        let dir = directory();
        let guard = (!testing).then(|| helper::instance(&dir)).flatten();
        let installed = guard
            .as_ref()
            .and_then(|_| helper::application())
            .filter(|p| platform::eligible(p));
        let mut cache: Cache = if !testing {
            releases::limited(&dir.join("last.json"), 4096)
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default()
        } else {
            Cache::default()
        };
        let mut state = Status::Idle;
        let mut due = None;
        if options.check && !testing {
            let at = now();
            if cache.fresh(options.beta, at) {
                if let Some(offer) = &cache.offer {
                    if offer.valid(options.beta) {
                        state = Status::Available(offer.version.clone());
                    } else {
                        cache.offer = None;
                    }
                }
                due = Some(Instant::now() + Duration::from_secs(DAY - (at - cache.time)));
            } else {
                due = Some(Instant::now() + Duration::from_secs(4));
            }
        } else {
            cache = Cache::default();
        }
        if !testing && fs::remove_file(dir.join("failed")).is_ok() {
            state = Status::InstallFailed;
            cache.dismissed = false;
            // Do not repeatedly apply an update that failed on this machine.
            due = None;
        }
        Self {
            options,
            cache,
            state,
            installed,
            staged: None,
            job: None,
            due,
            _instance: guard,
        }
    }
    pub fn eligible(&self) -> bool {
        self.installed.is_some() && self.cache.offer.as_ref().is_none_or(Offer::installable)
    }
    pub fn status(&self, beta: bool) -> Status {
        if beta != self.cache.beta && !matches!(self.state, Status::InstallFailed) {
            return Status::Idle;
        }
        if let (Status::Downloading(v, _), Some(job)) = (&self.state, &self.job) {
            return Status::Downloading(v.clone(), job.progress.percent.load(Ordering::Relaxed));
        }
        self.state.clone()
    }
    pub fn reminder(&self, beta: bool) -> Option<String> {
        if self.cache.dismissed {
            return None;
        }
        match self.status(beta) {
            Status::Available(v) | Status::Ready(v) => Some(v),
            _ => None,
        }
    }
    pub fn dismiss(&mut self) {
        self.cache.dismissed = true;
        self.cache.save();
    }
    pub fn open_release(&self) {
        let url = match &self.cache.offer {
            Some(o) if o.valid(self.cache.beta) => format!("{}/tag/v{}", releases::SITE, o.version),
            _ => releases::SITE.to_string(),
        };
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::Shell::ShellExecuteW;
            let wide: Vec<_> = url.encode_utf16().chain(Some(0)).collect();
            unsafe {
                ShellExecuteW(
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    wide.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    1,
                );
            }
        }
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("/usr/bin/open").arg(url).spawn();
    }
    pub fn check(&mut self, ctx: &egui::Context, beta: bool) {
        if self.staged.is_some() || matches!(self.state, Status::Downloading(..)) {
            return;
        }
        self.cache = Cache {
            beta,
            ..Default::default()
        };
        self.state = Status::Checking;
        self.job = Some(Job::run(ctx, move |p| {
            Ok(Outcome::Checked(releases::query(beta, p)?))
        }));
        self.due = None;
    }
    pub fn download(&mut self, ctx: &egui::Context) {
        if !self.eligible()
            || self.job.is_some()
            || self.cache.beta != self.options.beta
            || self.staged.is_some()
        {
            return;
        }
        let Some(offer) = self
            .cache
            .offer
            .clone()
            .filter(|o| o.valid(self.options.beta))
        else {
            return;
        };
        self.state = Status::Downloading(offer.version.clone(), 0);
        self.job = Some(Job::run(ctx, move |p| {
            Ok(Outcome::Downloaded(offer.download(&directory(), p)?))
        }));
    }
    pub fn cancel(&mut self) {
        self.job = None;
        self.staged = None;
        self.state = self
            .cache
            .offer
            .as_ref()
            .map_or(Status::Idle, |o| Status::Available(o.version.clone()));
        self.dismiss();
    }
    fn should_download(&self) -> bool {
        self.eligible()
            && self.options.auto
            && self.options.check
            && self.cache.beta == self.options.beta
            && matches!(self.state, Status::Available(_))
            && !self.cache.dismissed
    }
    pub fn tick(&mut self, ctx: &egui::Context, options: Options) {
        if options != self.options {
            self.options = options;
            self.job = None;
            self.staged = None;
            self.state = Status::Idle;
            self.cache = Cache {
                beta: options.beta,
                ..Default::default()
            };
            self.cache.save();
            self.due = options.check.then(Instant::now);
        }
        if let Some(job) = &self.job {
            match job.result.try_recv() {
                Ok(Ok(Outcome::Checked(offer))) => {
                    self.job = None;
                    self.cache.time = now();
                    self.cache.offer = offer;
                    self.state = self
                        .cache
                        .offer
                        .as_ref()
                        .map_or(Status::Current, |o| Status::Available(o.version.clone()));
                    if self.cache.beta == options.beta {
                        self.cache.save();
                    }
                    self.due = options
                        .check
                        .then(|| Instant::now() + Duration::from_secs(DAY));
                }
                Ok(Ok(Outcome::Downloaded(dir))) => {
                    self.job = None;
                    self.staged = Some(dir);
                    self.cache.dismissed = false;
                    self.state = Status::Ready(self.cache.offer.as_ref().unwrap().version.clone());
                }
                Err(mpsc::TryRecvError::Empty) => {
                    if matches!(self.state, Status::Downloading(..)) {
                        ctx.request_repaint_after(Duration::from_millis(350));
                    }
                    return;
                }
                _ => {
                    self.job = None;
                    self.state = Status::Failed;
                    self.cache.dismissed = true;
                    self.cache.time = now();
                    if options.beta == self.cache.beta {
                        self.cache.save();
                    }
                    self.due = options
                        .check
                        .then(|| Instant::now() + Duration::from_secs(DAY));
                }
            }
        }
        if self.should_download() {
            self.download(ctx);
            return;
        }
        if let Some(due) = self.due {
            if self.staged.is_none() {
                if Instant::now() >= due {
                    self.check(ctx, options.beta);
                } else {
                    ctx.request_repaint_after(due.saturating_duration_since(Instant::now()));
                }
            }
        }
    }
    pub fn discard_on_abort(&mut self) {
        self.staged = None;
        self.job = None;
    }
    pub fn exit(&mut self) {
        if let (Some(stage), Some(app)) = (self.staged.take(), self.installed.as_ref()) {
            if helper::launch(stage, app).is_err() {
                helper::failure(&directory());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_settings_only_enable_checks() {
        let p: Options = serde_json::from_str("{}").unwrap();
        assert!(p.check && !p.auto && !p.beta);
        let cached = Cache {
            time: 100,
            ..Default::default()
        };
        assert!(cached.fresh(false, 100 + DAY - 1));
        assert!(!cached.fresh(false, 100 + DAY));
        assert!(!cached.fresh(true, 110));
        assert!(!cached.fresh(false, 99));
    }
    #[test]
    fn beta_or_portable_cannot_trigger_automatic_stable_install() {
        let opts = Options {
            auto: true,
            ..Default::default()
        };
        let mut u = Updater::new(opts, true);
        u.cache.beta = true;
        u.state = Status::Available("0.4.0-beta.1".into());
        assert!(!u.should_download());
        assert!(u.reminder(false).is_none());
        u.cache.beta = false;
        assert!(!u.should_download());
        let d = tempfile::tempdir().unwrap();
        let path = d.path().to_owned();
        u.staged = Some(d);
        u.discard_on_abort();
        assert!(!path.exists());
    }
}
