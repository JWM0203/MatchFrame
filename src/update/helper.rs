//! Run from a private staged copy, so the original executable can be replaced.
//! The pipe stays open until process exit; do not race a still-running instance.
use super::*;
use anyhow::{ensure, Context};
use std::{
    fs::File,
    io::Read,
    process::{Command, Stdio},
    time::Duration,
};

const FLAG: &str = "--apply-signed-update";
const HELPER: &str = if cfg!(windows) { "apply.exe" } else { "apply" };

pub(super) fn application() -> Option<PathBuf> {
    let path = std::env::current_exe().ok()?;
    #[cfg(target_os = "macos")]
    let path = path.ancestors().nth(3)?.to_path_buf();
    Some(path)
}

pub(super) fn instance(dir: &Path) -> Option<File> {
    fs::create_dir_all(dir).ok()?;
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("running.lock"))
        .ok()?;
    fs2::FileExt::try_lock_shared(&file).ok()?;
    Some(file)
}

pub(super) fn launch(dir: tempfile::TempDir, app: &Path) -> Result<()> {
    ensure!(platform::eligible(app), "not installed");
    let me = std::env::current_exe()?;
    let helper = dir.path().join(HELPER);
    fs::copy(&me, &helper)?;
    let child = Command::new(&helper)
        .arg(FLAG)
        .arg(app)
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let _ = dir.keep();
    // Retain the sole writer until the OS closes handles. No timer-based restart.
    std::mem::forget(child);
    Ok(())
}

fn apply(stage: &Path, app: &Path) -> Result<()> {
    let root = stage.parent().context("missing parent")?;
    let lock = File::options()
        .read(true)
        .write(true)
        .open(root.join("running.lock"))?;
    // Let the OS finish closing the parent executable, but never update over
    // another running copy or wait indefinitely for a second instance.
    std::thread::sleep(Duration::from_millis(500));
    fs2::FileExt::try_lock_exclusive(&lock)?;
    ensure!(platform::eligible(app), "not installed");
    let offer: Offer =
        serde_json::from_slice(&releases::limited(&stage.join("offer.json"), 1024)?)?;
    let (package, _pinned_file) = offer.verify(stage)?;
    platform::install(&package, &offer.version, app)
}
pub(super) fn failure(dir: &Path) {
    let _ = fs::write(dir.join("failed"), b"1");
}

pub(crate) fn entry() -> bool {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_none_or(|s| s != FLAG) {
        return false;
    }
    let Some(app) = args.next().map(PathBuf::from) else {
        return true;
    };
    let Ok(exe) = std::env::current_exe() else {
        return true;
    };
    let Some(stage) = exe.parent() else {
        return true;
    };
    let dir = directory();
    if exe.file_name() != Some(HELPER.as_ref())
        || !stage
            .file_name()
            .is_some_and(|p| p.to_string_lossy().starts_with("stage-"))
        || !stage.parent().is_some_and(|p| {
            p.canonicalize()
                .is_ok_and(|p| Some(p) == dir.canonicalize().ok())
        })
        || !stage.symlink_metadata().is_ok_and(|m| m.is_dir())
    {
        return true;
    }
    let mut eof = [0u8; 1];
    if !matches!(std::io::stdin().read(&mut eof), Ok(0)) {
        return true;
    }
    if apply(stage, &app).is_err() {
        failure(&dir);
    }
    // Leave only this running helper behind on Windows. No recursive removal
    // of a directory supplied by a command line or an untrusted manifest.
    if let Ok(entries) = fs::read_dir(stage) {
        for entry in entries.flatten() {
            let n = entry.file_name();
            let s = n.to_string_lossy();
            if matches!(
                s.as_ref(),
                "SHA256SUMS.txt" | "SHA256SUMS.txt.sig" | "offer.json" | HELPER
            ) || s.starts_with("MatchFrame-")
                && (s.ends_with(".dmg") || s.ends_with("-setup.exe"))
            {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    let _ = fs::remove_dir(stage);
    true
}
