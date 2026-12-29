//! The installed copy is updated by its digest-verified per-user NSIS installer.
//! A portable ZIP or a developer build must never create a new installation.
use anyhow::{ensure, Context, Result};
use std::{env, fs, os::windows::fs::MetadataExt, path::Path, process::Command};

const REPARSE_POINT: u32 = 0x400;

fn regular(path: &Path, directory: bool) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| {
        m.file_attributes() & REPARSE_POINT == 0 && if directory { m.is_dir() } else { m.is_file() }
    })
}

fn matches_install(local: &Path, app: &Path, version: &str) -> bool {
    let programs = local.join("Programs");
    let dir = programs.join("MatchFrame");
    let marker = dir.join("matchframe.install");
    let expected = dir.join("MatchFrame.exe");
    let Ok(actual) = app.canonicalize() else {
        return false;
    };
    // NSIS checks the HKCU ownership record and writable files again at install time.
    expected.canonicalize().is_ok_and(|p| p == actual)
        && regular(&programs, true)
        && regular(&dir, true)
        && regular(&dir.join("models"), true)
        && regular(&expected, false)
        && regular(&dir.join("Uninstall.exe"), false)
        && regular(&marker, false)
        && fs::metadata(&marker).is_ok_and(|m| m.len() < 256)
        && fs::read_to_string(marker).is_ok_and(|v| v == format!("MatchFrame {version}"))
}

pub(super) fn eligible(app: &Path) -> bool {
    env::var_os("LOCALAPPDATA").is_some_and(|local| {
        let local = Path::new(&local);
        local.is_absolute() && matches_install(local, app, env!("CARGO_PKG_VERSION"))
    })
}

pub(super) fn install(package: &Path, version: &str, app: &Path) -> Result<()> {
    ensure!(eligible(app), "Windows installation changed");
    ensure!(
        package.is_absolute() && regular(package, false),
        "Invalid update package"
    );
    let status = Command::new(package)
        .args([
            "/S",
            "/UPDATE",
            concat!("/FROM=", env!("CARGO_PKG_VERSION")),
        ])
        .status()
        .context("Could not start the Windows installer")?;
    ensure!(status.success(), "Windows installer failed ({status})");
    let local = env::var_os("LOCALAPPDATA").context("Missing LOCALAPPDATA")?;
    ensure!(
        matches_install(Path::new(&local), app, version),
        "Windows update did not install the requested version"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_only_match_an_existing_installation_and_exact_version() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let local = tmp.path();
        let dir = local.join("Programs/MatchFrame");
        let app = dir.join("MatchFrame.exe");
        let marker = dir.join("matchframe.install");
        let version = "0.3.1-beta.1";
        fs::create_dir_all(dir.join("models"))?;
        fs::write(&app, b"app")?;
        fs::write(&marker, format!("MatchFrame {version}"))?;
        assert!(!matches_install(local, &app, version));
        fs::write(dir.join("Uninstall.exe"), b"uninstall")?;
        assert!(matches_install(local, &app, version));
        assert!(!matches_install(local, &app, "0.3.1"));
        let portable = local.join("MatchFrame.exe");
        fs::copy(&app, &portable)?;
        assert!(!matches_install(local, &portable, version));
        fs::write(marker, "another program")?;
        assert!(!matches_install(local, &app, version));
        Ok(())
    }
}
