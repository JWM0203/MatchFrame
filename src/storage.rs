use crate::{domain::*, media::*};
use anyhow::{ensure, Context, Result};
use fs2::FileExt;
use rusqlite::{params, Connection, DatabaseName, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};
pub fn fingerprint(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut chunk = vec![0; 1024 * 1024];
    loop {
        let n = file.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        hash.update(&chunk[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}
pub fn root() -> PathBuf {
    if let Some(p) = std::env::var_os("MATCHFRAME_HOME") {
        PathBuf::from(p)
    } else {
        #[cfg(target_os = "macos")]
        return PathBuf::from(std::env::var_os("HOME").expect("HOME"))
            .join("Library/Application Support/MatchFrame");
        #[cfg(windows)]
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into()))
            .join("MatchFrame")
    }
}
pub fn unique(dir: &Path, base: &str, ext: &str) -> PathBuf {
    let name: String = base
        .chars()
        .map(|c| {
            if r#"\/:*?"<>|"#.contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .take(55)
        .collect();
    for i in 0.. {
        let post = if i == 0 {
            String::new()
        } else {
            format!(" ({i})")
        };
        let p = dir.join(format!("{name}{post}.{ext}"));
        if !p.exists() {
            return p;
        }
    }
    unreachable!()
}
pub fn atomic(path: &Path, b: &[u8], replace: bool) -> Result<()> {
    let dir = path.parent().context("无输出目录")?;
    fs::create_dir_all(dir)?;
    let mut t = tempfile::NamedTempFile::new_in(dir)?;
    t.write_all(b)?;
    t.as_file().sync_all()?;
    if replace {
        t.persist(path)?;
    } else {
        t.persist_noclobber(path)?;
    }
    Ok(())
}
pub fn jpg(img: &image::RgbaImage, width: u32) -> Result<Vec<u8>> {
    let pic = image::DynamicImage::ImageRgba8(img.clone());
    let mut buf = vec![];
    let scaled = if width < img.width() {
        pic.thumbnail(width, width)
    } else {
        pic
    };
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 92)
        .encode_image(&scaled.to_rgb8())?;
    Ok(buf)
}
pub fn png(img: &image::RgbaImage) -> Result<Vec<u8>> {
    let mut c = Cursor::new(vec![]);
    img.write_to(&mut c, image::ImageFormat::Png)?;
    Ok(c.into_inner())
}
pub struct Store {
    db: Connection,
    pub path: PathBuf,
    _lock: fs::File,
}
impl Store {
    fn open(path: &Path, create: bool) -> Result<Self> {
        let lock = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.with_extension("mfcase.lock"))?;
        FileExt::try_lock_exclusive(&lock).context("此工程已在另一个窗口编辑")?;
        if !create {
            ensure!(path.is_file(), "工程不存在")
        }
        let db = Connection::open(path)?;
        db.execute_batch(
            "PRAGMA trusted_schema=OFF;PRAGMA synchronous=FULL;PRAGMA foreign_keys=ON;",
        )?;
        if create {
            db.execute_batch("BEGIN; PRAGMA user_version=1;CREATE TABLE document(id INTEGER PRIMARY KEY, data TEXT NOT NULL); CREATE TABLE still(t INTEGER PRIMARY KEY, thumb BLOB NOT NULL, full BLOB);COMMIT;")?;
        }
        Ok(Self {
            db,
            path: path.into(),
            _lock: lock,
        })
    }
    pub fn create(dir: &Path, p: &Project) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let path = unique(dir, &p.name, "mfcase");
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        let mut s = Self::open(&path, true)?;
        s.save(p)?;
        Ok(s)
    }
    pub fn load(path: &Path) -> Result<(Self, Project)> {
        let s = Self::open(path, false)?;
        let text: String =
            s.db.query_row("SELECT data FROM document WHERE id=1", [], |r| r.get(0))
                .context("无法读取工程")?;
        let p: Project = serde_json::from_str(&text)?;
        p.validate()?;
        Ok((s, p))
    }
    pub fn save(&mut self, p: &Project) -> Result<()> {
        p.validate()?;
        let text = serde_json::to_string(p)?;
        let tx = self.db.transaction()?;
        tx.execute("INSERT INTO document(id,data) SELECT 2,data FROM document WHERE id=1 ON CONFLICT(id) DO UPDATE SET data=excluded.data",[])?;
        tx.execute("INSERT OR REPLACE INTO document VALUES (1,?)", [text])?;
        tx.commit()?;
        Ok(())
    }
    pub fn put_frame(&self, t: Tick, thumb: &[u8], full: Option<&[u8]>) -> Result<()> {
        self.db.execute("INSERT INTO still VALUES (?,?,?) ON CONFLICT(t) DO UPDATE SET thumb=excluded.thumb,full=coalesce(excluded.full,full)",params![t,thumb,full])?;
        Ok(())
    }
    pub fn still(&self, t: Tick, full: bool) -> Option<image::RgbaImage> {
        let data: Vec<u8> = self
            .db
            .query_row(
                if full {
                    "SELECT coalesce(full,thumb) FROM still WHERE t=?"
                } else {
                    "SELECT thumb FROM still WHERE t=?"
                },
                [t],
                |r| r.get(0),
            )
            .optional()
            .ok()??;
        image::load_from_memory(&data).ok().map(|i| i.to_rgba8())
    }
    pub fn backup(&self, to: &Path) -> Result<()> {
        ensure!(!to.exists(), "目标文件已存在，请选择新名称");
        let t =
            tempfile::NamedTempFile::new_in(to.parent().context("目标路径错误")?)?.into_temp_path();
        self.db.backup(DatabaseName::Main, &t, None)?;
        {
            let check = Connection::open(&t)?;
            let v: String = check.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
            ensure!(v == "ok", "备份校验失败");
        }
        t.persist_noclobber(to)?;
        Ok(())
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Recent {
    pub title: String,
    pub path: PathBuf,
    pub source: PathBuf,
    pub t: Tick,
}
pub fn history() -> Vec<Recent> {
    fs::read(root().join("recent.json"))
        .ok()
        .and_then(|d| serde_json::from_slice(&d).ok())
        .unwrap_or_default()
}
pub fn record(items: &[Recent]) -> Result<()> {
    atomic(
        &root().join("recent.json"),
        &serde_json::to_vec_pretty(items)?,
        true,
    )
}
pub fn remember(items: &mut Vec<Recent>, p: &Project, path: &Path) -> Result<()> {
    items.retain(|i| i.path != path);
    items.insert(
        0,
        Recent {
            title: p.name.clone(),
            path: path.into(),
            source: p.source.clone(),
            t: p.last,
        },
    );
    items.truncate(40);
    record(items)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::sport::*;
    #[test]
    fn second_sport_roundtrip() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut p = Project::new(
            &Badminton,
            "demo.mp4".into(),
            Info {
                dur: 14 * SEC,
                num: 30,
                den: 1,
                ..Default::default()
            },
            "stub".into(),
        );
        for i in [1, 8] {
            let parent = p.mark(i * SEC, 0);
            for t in 1..4 {
                p.mark((i + t) * SEC, 2);
                let e = p.events.last_mut().unwrap();
                e.parent = Some(parent);
                e.point = Some([0.2, 0.8]);
                e.roles = vec![Role {
                    role: "双打搭档".into(),
                    participant: "乙".into(),
                }];
            }
        }
        p.queue = vec![5, 1];
        let db = Store::create(tmp.path(), &p)?;
        assert!(Store::load(&db.path).is_err());
        let copy = tmp.path().join("备份.mfcase");
        db.backup(&copy)?;
        let (_, restored) = Store::load(&copy)?;
        assert_eq!(restored.queue, [5, 1]);
        assert!(restored.csv().contains("双打搭档"));
        assert_eq!(
            restored
                .sport()
                .summarize(&restored.events.iter().collect::<Vec<_>>()),
            "2 个回合　6 次击球"
        );
        Ok(())
    }
    #[test]
    fn range_and_player() {
        let mut p = Project::new(
            &Football,
            "demo.mp4".into(),
            Info {
                dur: 7 * SEC,
                num: 25,
                den: 1,
                ..Default::default()
            },
            "".into(),
        );
        p.mark(5 * SEC, 0);
        let e = &mut p.events[0];
        assert_eq!((e.start, e.end), (0, 7 * SEC));
        e.player = "17 号".into();
        assert!(!e.matches("7号"));
        assert!(e.matches("17号"));
        e.title = "=cmd".into();
        assert!(p.csv().contains("'=cmd"));
    }
}
