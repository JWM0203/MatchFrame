//! Anonymous GitHub release discovery. Asset links, labels and shell commands are
//! never taken from the API. Only the signed digest of the exact versioned file
//! for this platform is eligible for installation.
use super::*;
use anyhow::{bail, ensure, Context};
use ed25519_dalek::{Signature, VerifyingKey};
use semver::Version;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Write},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, AtomicU8, Ordering},
};
pub(super) const SITE: &str = "https://github.com/JWM0203/MatchFrame/releases";
const API: &str = "https://api.github.com/repos/JWM0203/MatchFrame/releases?per_page=100";
const MAX_BYTES: u64 = 512 * 1024 * 1024;
const SUMS: &str = "SHA256SUMS.txt";
const SIG: &str = "SHA256SUMS.txt.sig";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    prerelease: bool,
    draft: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    state: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub(super) struct Offer {
    pub version: String,
    size: u64,
    signed: bool,
}

pub(super) fn allowed(v: &str, beta: bool) -> bool {
    if v.len() > 64 {
        return false;
    }
    let Ok(parsed) = Version::parse(v) else {
        return false;
    };
    parsed.build.is_empty()
        && (parsed.pre.is_empty()
            || beta
                && (parsed.pre.as_str() == "beta"
                    || parsed
                        .pre
                        .as_str()
                        .strip_prefix("beta.")
                        .is_some_and(|n| n.parse::<u32>().is_ok())))
}

fn asset_name(version: &str) -> String {
    if cfg!(windows) {
        format!("MatchFrame-{version}-windows-x64-setup.exe")
    } else {
        format!("MatchFrame-{version}-macos-arm64.dmg")
    }
}
fn select(json: &[u8], beta: bool, current: &str) -> Result<Option<Offer>> {
    let here = Version::parse(current)?;
    let list: Vec<Release> = serde_json::from_slice(json)?;
    let mut best = None;
    let mut max = here;
    for rel in list {
        let Some(tag) = rel.tag_name.strip_prefix('v') else {
            continue;
        };
        if rel.draft || !allowed(tag, beta) {
            continue;
        }
        let candidate = Version::parse(tag)?;
        if rel.prerelease == candidate.pre.is_empty() || candidate <= max {
            continue;
        }
        let find = |name: &str| {
            rel.assets
                .iter()
                .find(|a| a.name == name && a.state == "uploaded" && a.size > 0)
        };
        let Some(pkg) = find(&asset_name(tag)) else {
            continue;
        };
        let signed =
            find(SUMS).is_some_and(|a| a.size <= 65536) && find(SIG).is_some_and(|a| a.size <= 256);
        max = candidate;
        best = Some(Offer {
            version: tag.to_string(),
            size: pkg.size,
            signed,
        });
    }
    Ok(best)
}

#[derive(Default)]
pub(super) struct Progress {
    pub cancel: AtomicBool,
    pub percent: AtomicU8,
}

fn request(url: &str, out: &mut dyn Write, max: u64, progress: &Progress) -> Result<u64> {
    #[cfg(windows)]
    let curl =
        PathBuf::from(std::env::var_os("SystemRoot").context("Windows")?).join("System32/curl.exe");
    #[cfg(target_os = "macos")]
    let curl = Path::new("/usr/bin/curl");
    let mut command = Command::new(curl);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    // -q disables user curlrc. Keep HTTPS and certificate verification for all hops.
    let mut proc = command
        .args([
            "-q",
            "--fail",
            "--silent",
            "--location",
            "--max-redirs",
            "4",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            if max > 8 * 1024 * 1024 { "900" } else { "28" },
            "--speed-limit",
            "1024",
            "--speed-time",
            "25",
            "--user-agent",
            concat!("MatchFrame/", env!("CARGO_PKG_VERSION")),
            "--url",
            url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let result = (|| -> Result<u64> {
        let mut pipe = proc.stdout.take().context("missing curl output")?;
        let mut bytes = 0;
        let mut buf = [0u8; 65536];
        loop {
            let n = pipe.read(&mut buf)?;
            if progress.cancel.load(Ordering::Relaxed) {
                bail!("cancelled");
            }
            if n == 0 {
                break;
            }
            bytes += n as u64;
            ensure!(bytes <= max, "oversize");
            out.write_all(&buf[..n])?;
            if max > 8 * 1024 * 1024 {
                progress
                    .percent
                    .store((bytes * 100 / max).min(99) as u8, Ordering::Relaxed);
            }
        }
        Ok(bytes)
    })();
    if result.is_err() {
        let _ = proc.kill();
    }
    let status = proc.wait()?;
    ensure!(status.success(), "network error");
    result
}
fn small(url: &str, max: u64, progress: &Progress) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    request(url, &mut data, max, progress)?;
    Ok(data)
}
pub(super) fn query(beta: bool, progress: &Progress) -> Result<Option<Offer>> {
    select(
        &small(API, 8 * 1024 * 1024, progress)?,
        beta,
        env!("CARGO_PKG_VERSION"),
    )
}

fn hex<const N: usize>(s: &str) -> Result<[u8; N]> {
    ensure!(s.len() == N * 2 && s.is_ascii(), "invalid hex");
    let mut a = [0; N];
    for (i, n) in a.iter_mut().enumerate() {
        *n = u8::from_str_radix(&s[2 * i..2 * i + 2], 16)?;
    }
    Ok(a)
}

fn signed_hash(data: &[u8], sig: &[u8], name: &str, public: &[u8; 32]) -> Result<[u8; 32]> {
    ensure!(data.len() <= 65536 && sig.len() <= 256, "manifest size");
    let signature = Signature::from_bytes(&hex(std::str::from_utf8(sig)?.trim())?);
    let msg = [b"MatchFrame/release/v1\n".as_slice(), data].concat();
    VerifyingKey::from_bytes(public)?.verify_strict(&msg, &signature)?;
    let mut hash = None;
    for line in std::str::from_utf8(data)?.lines() {
        let (h, f) = line.split_once("  ").context("bad checksum row")?;
        if f == name {
            ensure!(hash.is_none(), "duplicate checksum");
            hash = Some(hex(h)?);
        }
    }
    hash.context("missing platform checksum")
}
fn pinned() -> Result<[u8; 32]> {
    hex(include_str!("public-key.txt").trim())
}

impl Offer {
    pub(super) fn valid(&self, beta: bool) -> bool {
        allowed(&self.version, beta)
            && (1..=MAX_BYTES).contains(&self.size)
            && Version::parse(&self.version).unwrap()
                > Version::parse(env!("CARGO_PKG_VERSION")).unwrap()
    }
    pub(super) fn installable(&self) -> bool {
        self.signed && self.valid(true)
    }
    fn stage(&self, dir: &Path, progress: &Progress) -> Result<()> {
        ensure!(self.installable(), "invalid update");
        let base = format!("{SITE}/download/v{}/", self.version);
        let data = small(&format!("{base}{SUMS}"), 65536, progress)?;
        let sig = small(&format!("{base}{SIG}"), 256, progress)?;
        let name = asset_name(&self.version);
        signed_hash(&data, &sig, &name, &pinned()?)?;
        fs::write(dir.join(SUMS), data)?;
        fs::write(dir.join(SIG), sig)?;
        fs::write(dir.join("offer.json"), serde_json::to_vec(self)?)?;
        let mut file = File::create_new(dir.join(&name))?;
        let n = request(&format!("{base}{name}"), &mut file, self.size, progress)?;
        ensure!(n == self.size, "incomplete");
        file.sync_all()?;
        drop(file);
        self.verify(dir)?;
        Ok(())
    }
    pub(super) fn verify(&self, dir: &Path) -> Result<(PathBuf, File)> {
        ensure!(self.installable(), "invalid version");
        let name = asset_name(&self.version);
        let path = dir.join(&name);
        let expected = signed_hash(
            &limited(&dir.join(SUMS), 65536)?,
            &limited(&dir.join(SIG), 256)?,
            &name,
            &pinned()?,
        )?;
        let mut options = File::options();
        options.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(1);
        }
        ensure!(path.symlink_metadata()?.is_file(), "invalid file");
        let mut file = options.open(&path)?;
        ensure!(file.metadata()?.len() == self.size, "wrong size");
        let mut hash = Sha256::new();
        std::io::copy(&mut file, &mut hash)?;
        ensure!(
            <[u8; 32]>::from(hash.finalize()) == expected,
            "checksum mismatch"
        );
        Ok((path, file))
    }
    pub(super) fn download(&self, root: &Path, p: &Progress) -> Result<tempfile::TempDir> {
        fs::create_dir_all(root)?;
        let dir = tempfile::Builder::new().prefix("stage-").tempdir_in(root)?;
        self.stage(dir.path(), p)?;
        Ok(dir)
    }
}
pub(super) fn limited(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    File::open(path)?.take(limit + 1).read_to_end(&mut data)?;
    ensure!(data.len() as u64 <= limit, "oversize");
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use serde_json::json;
    fn row(version: &str, pre: bool) -> serde_json::Value {
        json!({"tag_name":format!("v{version}"),"prerelease":pre,"draft":false,
            "assets":[{"name":asset_name(version),"size":123,"state":"uploaded"},{"name":SUMS,"size":44,"state":"uploaded"},{"name":SIG,"size":129,"state":"uploaded"}]})
    }
    #[test]
    fn channel_uses_semver_and_stable_supersedes_beta() -> Result<()> {
        let mut draft = row("1.0.0", false);
        draft["draft"] = json!(true);
        let mut broken = row("0.9.0", false);
        broken["assets"][0]["state"] = json!("starter");
        let data = serde_json::to_vec(&vec![
            draft,
            row("0.4.0-beta.2", true),
            row("0.3.10", false),
            broken,
            row("0.4.0-beta.12", true),
            row("5.0.0-beta.2", false),
            row("6.0.0", true),
            row("7.0.0-rc.1", true),
            row("0.3.9", false),
        ])?;
        assert_eq!(select(&data, false, "0.3.2")?.unwrap().version, "0.3.10");
        assert_eq!(
            select(&data, true, "0.3.2")?.unwrap().version,
            "0.4.0-beta.12"
        );
        assert!(select(&data, false, "0.4.0-beta.2")?.is_none());
        assert!(select(&data, true, "0.4.0-beta.12")?.is_none());
        let release = serde_json::to_vec(&vec![row("0.4.0", false)])?;
        assert_eq!(
            select(&release, true, "0.4.0-beta.12")?.unwrap().version,
            "0.4.0"
        );
        for invalid in [
            "../4.0.0",
            "0.3.0+build",
            "0.4.0-beta.01",
            "0.4.0-rc",
            "1.0.0 /S",
        ] {
            assert!(!allowed(invalid, true));
        }
        Ok(())
    }
    #[test]
    fn unsigned_is_manual_only_and_zero_length_is_not_offered() -> Result<()> {
        let mut entry = row("3.0.0", false);
        entry["assets"].as_array_mut().unwrap().pop();
        let offer = select(&serde_json::to_vec(&vec![entry.clone()])?, false, "0.1.0")?.unwrap();
        assert!(!offer.installable());
        entry["assets"][0]["size"] = json!(0);
        assert!(select(&serde_json::to_vec(&vec![entry])?, false, "0.1.0")?.is_none());
        Ok(())
    }
    #[test]
    fn manifest_binds_platform_version_and_content() -> Result<()> {
        let signer = SigningKey::from_bytes(&[0x56; 32]);
        let pk = signer.verifying_key().to_bytes();
        assert_ne!(pk, pinned()?);
        let name = asset_name("1.0.0");
        let data = format!("{:x}  {name}\n", Sha256::digest(b"package"));
        let sign = |bytes: &[u8]| -> String {
            let msg = [b"MatchFrame/release/v1\n".as_slice(), bytes].concat();
            signer
                .sign(&msg)
                .to_bytes()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect()
        };
        let sig = sign(data.as_bytes());
        let checksum = signed_hash(data.as_bytes(), sig.as_bytes(), &name, &pk)?;
        assert_eq!(checksum, <[u8; 32]>::from(Sha256::digest(b"package")));
        assert!(signed_hash(data.as_bytes(), sig.as_bytes(), &name, &pinned()?).is_err());
        assert!(signed_hash(data.as_bytes(), sig.as_bytes(), &asset_name("1.0.1"), &pk).is_err());
        assert!(signed_hash(data.trim().as_bytes(), sig.as_bytes(), &name, &pk).is_err());
        let dup = data.repeat(2);
        assert!(signed_hash(dup.as_bytes(), sign(dup.as_bytes()).as_bytes(), &name, &pk).is_err());
        Ok(())
    }
    #[test]
    fn optional_live_public_release_test() -> Result<()> {
        let Ok(version) = std::env::var("MATCHFRAME_VERIFY_PUBLIC_RELEASE") else {
            return Ok(());
        };
        let p = Progress::default();
        let json = small(API, 8 * 1024 * 1024, &p)?;
        if version == "no-platform-asset" {
            ensure!(!serde_json::from_slice::<Vec<Release>>(&json)?.is_empty());
            ensure!(select(&json, true, "0.0.0")?.is_none());
            return Ok(());
        }
        let release = select(&json, true, "0.0.0")?.context("no release")?;
        println!("Latest public release: {}", release.version);
        ensure!(release.version == version, "unexpected release");
        if version == env!("CARGO_PKG_VERSION") {
            ensure!(!release.valid(true), "update loop");
            let base = format!("{SITE}/download/v{version}/");
            let name = asset_name(&version);
            let hash = signed_hash(
                &small(&format!("{base}{SUMS}"), 65536, &p)?,
                &small(&format!("{base}{SIG}"), 256, &p)?,
                &name,
                &pinned()?,
            )?;
            let mut hasher = Sha256::new();
            ensure!(
                request(&format!("{base}{name}"), &mut hasher, release.size, &p)? == release.size
            );
            ensure!(<[u8; 32]>::from(hasher.finalize()) == hash);
        }
        Ok(())
    }
}
