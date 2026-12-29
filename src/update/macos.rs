//! The update helper runs after the app exits. The caller has rechecked the
//! release signature and the DMG hash. Never ask for elevated privileges.
use anyhow::{bail, ensure, Context, Result};
use std::{
    ffi::{c_char, c_int, c_uint, CString},
    fs,
    io::Read,
    path::Path,
    process::{Command, Stdio},
};
use tempfile::TempDir;

const APP: &str = "MatchFrame.app";
const BIN: &str = "Contents/MacOS/MatchFrame";

unsafe extern "C" {
    fn access(path: *const c_char, mode: c_int) -> c_int;
    fn renamex_np(from: *const c_char, to: *const c_char, flags: c_uint) -> c_int;
}

fn allowed(app: &Path, home: Option<&Path>) -> bool {
    app == Path::new("/Applications/MatchFrame.app")
        || home.is_some_and(|h| h.is_absolute() && app == h.join("Applications").join(APP))
}

pub(super) fn eligible(app: &Path) -> bool {
    if !cfg!(target_arch = "aarch64")
        || !allowed(app, std::env::home_dir().as_deref())
        || !app.canonicalize().is_ok_and(|p| p == app)
        || !app.join(BIN).is_file()
    {
        return false;
    }
    // W_OK | X_OK on both directories, without creating probe files at launch.
    [app, app.parent().unwrap()].iter().all(|dir| {
        CString::new(dir.as_os_str().as_encoded_bytes()).is_ok_and(|p| {
            // SAFETY: p is a live, NUL-terminated Unix path.
            unsafe { access(p.as_ptr(), 3) == 0 }
        })
    })
}

fn run(cmd: &mut Command) -> Result<Vec<u8>> {
    let out = cmd.stdin(Stdio::null()).output()?;
    ensure!(
        out.status.success(),
        "{:?} failed: {}",
        cmd.get_program(),
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(out.stdout)
}

fn verify(app: &Path, version: &str) -> Result<()> {
    ensure!(
        app.is_dir() && app.canonicalize()? == app,
        "Invalid app location"
    );
    for name in [
        BIN,
        "Contents/MacOS/ffmpeg",
        "Contents/MacOS/ffprobe",
        "Contents/Resources/models/libonnxruntime.dylib",
    ] {
        let file = app.join(name);
        ensure!(
            file.is_file() && file.canonicalize()? == file,
            "Invalid bundle component"
        );
        // Our arm64 packages contain thin 64-bit Mach-O binaries.
        let mut header = [0; 8];
        fs::File::open(file)?.read_exact(&mut header)?;
        ensure!(
            header == [0xcf, 0xfa, 0xed, 0xfe, 12, 0, 0, 1],
            "Expected arm64"
        );
    }
    let info = app.join("Contents/Info.plist");
    ensure!(
        info.is_file() && info.canonicalize()? == info,
        "Missing bundle metadata"
    );
    for (key, expected) in [
        ("CFBundleIdentifier", "local.matchframe.desktop"),
        ("CFBundleExecutable", "MatchFrame"),
        ("CFBundlePackageType", "APPL"),
        ("CFBundleShortVersionString", version),
        (
            "CFBundleVersion",
            version.split_once('-').map_or(version, |(v, _)| v),
        ),
    ] {
        let value = run(Command::new("/usr/bin/plutil")
            .args(["-extract", key, "raw", "-o", "-"])
            .arg(&info))?;
        ensure!(
            std::str::from_utf8(&value)?.trim_end() == expected,
            "Unexpected {key}"
        );
    }
    run(Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(app))?;
    Ok(())
}

fn copy_image(package: &Path, version: &str, staged: &Path) -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let mount = scratch.path().canonicalize()?.join("volume");
    let source = mount.join(APP);
    let image = package.canonicalize()?;
    let result = run(Command::new("/usr/bin/hdiutil")
        .args(["attach", "-readonly", "-nobrowse", "-mountpoint"])
        .arg(&mount)
        .arg(&image))
    .and_then(|_| {
        verify(&source, version)?;
        run(Command::new("/usr/bin/ditto").arg(&source).arg(staged))?;
        Ok(())
    });
    if mount.exists() {
        let detach = || run(Command::new("/usr/bin/hdiutil").arg("detach").arg(&mount));
        if detach().is_err() {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if let Err(err) = detach() {
                // Never recursively remove a directory with a live mount.
                let _ = scratch.keep();
                return Err(err).with_context(|| format!("Could not detach {}", mount.display()));
            }
        }
    }
    result?;
    verify(staged, version)
}

fn exchange(a: &Path, b: &Path) -> Result<()> {
    const RENAME_SWAP: c_uint = 2;
    let a = CString::new(a.as_os_str().as_encoded_bytes())?;
    let b = CString::new(b.as_os_str().as_encoded_bytes())?;
    // SAFETY: Both paths are NUL-terminated and owned throughout the call.
    if unsafe { renamex_np(a.as_ptr(), b.as_ptr(), RENAME_SWAP) } != 0 {
        return Err(std::io::Error::last_os_error()).context("Could not swap app bundles");
    }
    Ok(())
}

fn replace(app: &Path, stage: TempDir, version: &str) -> Result<()> {
    let candidate = stage.path().join(APP);
    // One same-volume exchange. A failed swap leaves the old app in place.
    exchange(app, &candidate)?;
    if let Err(err) = verify(app, version) {
        if exchange(app, &candidate).is_err() {
            let backup = stage.keep().join(APP);
            bail!(
                "Rollback failed. Original app preserved at {}",
                backup.display()
            );
        }
        return Err(err).context("Restored the original app");
    }
    Ok(())
}

pub(super) fn install(package: &Path, version: &str, app: &Path) -> Result<()> {
    ensure!(
        eligible(app),
        "Move MatchFrame to a writable Applications folder"
    );
    let mut builder = tempfile::Builder::new();
    builder.prefix(".matchframe-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let stage = builder.tempdir_in(app.parent().context("Missing Applications folder")?)?;
    copy_image(package, version, &stage.path().join(APP))?;
    // Do not replace a different installation that appeared during staging.
    verify(app, env!("CARGO_PKG_VERSION"))?;
    replace(app, stage, version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restrict_installation_paths() {
        let home = Some(Path::new("/Users/coach"));
        assert!(allowed(Path::new("/Applications/MatchFrame.app"), home));
        assert!(allowed(
            Path::new("/Users/coach/Applications/MatchFrame.app"),
            home
        ));
        for path in [
            "/Volumes/Test/MatchFrame.app",
            "/Applications/Other.app",
            "/Users/coach/Downloads/MatchFrame.app",
        ] {
            assert!(!allowed(Path::new(path), home));
        }
    }

    #[test]
    fn rollback_keeps_the_old_bundle() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let app = dir.path().canonicalize()?.join(APP);
        fs::create_dir(&app)?;
        fs::write(app.join("old"), "old")?;
        let stage = tempfile::tempdir_in(app.parent().unwrap())?;
        fs::create_dir(stage.path().join(APP))?;
        assert!(replace(&app, stage, "invalid")
            .unwrap_err()
            .to_string()
            .contains("Restored"));
        assert_eq!(fs::read(app.join("old"))?, b"old");
        Ok(())
    }

    #[test]
    #[ignore = "requires MATCHFRAME_TEST_DMG from the current build"]
    fn install_image_in_isolation() -> Result<()> {
        let image = std::env::var_os("MATCHFRAME_TEST_DMG").context("Missing test DMG")?;
        let version = env!("CARGO_PKG_VERSION");
        let dir = tempfile::tempdir()?;
        let root = dir.path().canonicalize()?.join("测试 Applications");
        fs::create_dir(&root)?;
        let app = root.join(APP);
        fs::create_dir(&app)?;
        fs::write(app.join("old"), "old")?;
        assert!(!eligible(&app));
        let stage = tempfile::tempdir_in(&root)?;
        copy_image(Path::new(&image), version, &stage.path().join(APP))?;
        replace(&app, stage, version)?;
        assert!(!app.join("old").exists());
        assert!(verify(&app, "0.0.0-wrong").is_err());
        verify(&app, version)
    }
}
