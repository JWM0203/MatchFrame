mod history;
mod language;
mod preferences;
mod projects;
mod support;
use language::{localize, tr, Language};
mod ink;
mod probe_follow;
mod theme;
#[cfg(windows)]
mod tray;
#[cfg(target_os = "macos")]
mod tray {
    pub fn init(_: &eframe::CreationContext<'_>, _: bool) -> bool {
        false
    }
    pub fn available() -> bool {
        false
    }
    pub fn action() -> u32 {
        0
    }
    pub fn set_taskbar(_: bool) -> bool {
        false
    }
}
mod verify;
use history::Change;
mod latency;
use matchframe::{
    domain::{Event, Shape},
    draw::Scene,
    media::Frame,
};
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Prefs {
    updates: crate::update::Options,
    language: Language,
    detail: bool,
    turf: bool,
    close_tray: bool,
    show_taskbar: bool,
    auto: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            updates: Default::default(),
            language: Language::Zh,
            detail: true,
            turf: true,
            close_tray: false,
            show_taskbar: true,
            auto: true,
        }
    }
}
mod analysis;
use analysis::ClipFilter;
mod circles;
mod coaching;
mod dialogs;
mod freezes;
use matchframe::coaching::*;
mod dock;
mod follow;
use follow::Length;
mod duration;
mod icons;
mod shell;
use dock::Rail;
mod stage;
mod workflow;
use anyhow::{ensure, Context as AnyCtx, Result};
use crossbeam_channel as ch;
use egui::{self as eg, Color32 as C, *};
use matchframe::circles::{CircleGroup, CircleSelection, MAX_PLAYERS};
use matchframe::{domain::*, draw::*, geo::*, media::*, sport::*, storage::*, vision::*};
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use theme::*;
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Video,
    Board,
    Review,
}
#[derive(Clone, PartialEq, Eq)]
enum Sheet {
    None,
    Open,
    Support,
    Out,
    Keys,
    Edit,
    NewTag,
    NewGroup,
    Comment,
    Settings,
    Text,
    Player,
    Tools,
    Quit,
}
#[derive(Clone, Copy)]
enum Pick {
    Line(usize),
    Man(usize),
}
#[derive(Clone)]
enum Drag {
    New(Shape),
    Edit(usize, usize, Shape),
    Man(usize),
    Pan(Vec2),
    Anchor(usize, usize),
}
struct Export {
    label: &'static str,
    cancel: Arc<AtomicBool>,
    percent: Arc<AtomicU32>,
    done: ch::Receiver<Result<PathBuf>>,
}
struct Calibration {
    pairs: Vec<(P, P)>,
    pending: Option<P>,
}
struct Load {
    db: Store,
    p: Project,
    frame: Option<Frame>,
    unlinked: bool,
}
struct Revision {
    change: Change,
    time: Tick,
    circles: CircleSelection,
}
type StillPair = Result<(Tick, Vec<u8>, Vec<u8>)>;
struct Coach {
    p: Project,
    db: Option<Store>,
    recent: Vec<Recent>,
    load: Option<ch::Receiver<Result<Load>>>,
    load_stop: Option<Arc<AtomicBool>>,
    follow: Option<follow::Job>,
    binding: Option<circles::Binding>,
    circles: CircleSelection,
    motion: bool,
    play_after_follow: bool,
    link_preview: Option<bool>,
    layer: Option<usize>,
    relinking: Option<ch::Receiver<Result<(PathBuf, Frame)>>>,
    length: Length,
    adjusting: Option<duration::Adjustment>,
    decoder: Option<Decoder>,
    sound: Option<Sound>,
    frame: Option<Frame>,
    texture: Option<TextureHandle>,
    thumbs: BTreeMap<Tick, TextureHandle>,
    t: Tick,
    run: Option<Run>,
    replay_until: Option<Tick>,
    rate: f64,
    mute: bool,
    focus: bool,
    zoom: f32,
    pan: Vec2,
    short: bool,
    mode: Mode,
    sheet: Sheet,
    tool: Tool,
    col: usize,
    hide: bool,
    active: Option<u64>,
    filter: String,
    search: bool,
    clips: analysis::Clips,
    marked: HashSet<u64>,
    undo: Vec<Revision>,
    redo: Vec<Revision>,
    dirty: bool,
    save_after: Instant,
    last_bookmark: Instant,
    range: [Option<Tick>; 2],
    hold_seconds: Tick,
    freezes: freezes::Freezes,
    coach: coaching::Panel,
    edit: Event,
    draft: Project,
    text: String,
    text_pt: P,
    player: Option<(usize, Token)>,
    plan: bool,
    anime: Option<Instant>,
    cal: Option<Calibration>,
    selected: Option<Pick>,
    drag: Option<Drag>,
    drag_start: Pos2,
    poly: Vec<P>,
    copy: Option<Shape>,
    vision: Vision,
    candidates: Vec<Candidate>,
    raw: Vec<Candidate>,
    vision_id: u64,
    thinking: bool,
    detect: bool,
    turf: bool,
    detail: bool,
    exporter: Option<Export>,
    message: Option<(String, Instant)>,
    last_file: Option<PathBuf>,
    unlinked: bool,
    tray: bool,
    settings_tab: usize,
    prefs: Prefs,
    prefs_draft: Prefs,
    updates: crate::update::Updater,
    quitting: bool,
    qa: Option<Qa>,
    ink: ink::InkCache,
    last_view: Rect,
    edited_stills: HashSet<Tick>,
    writing: Option<ch::Receiver<StillPair>>,
    pending: Vec<Frame>,
}
struct Qa {
    probe: Option<latency::Probe>,
    probe_follow: bool,
    dir: PathBuf,
    step: usize,
    since: Instant,
    waiting: bool,
    actions: std::collections::VecDeque<Vec<eg::Event>>,
    report: Vec<String>,
    test: usize,
    original: Option<Project>,
}
impl Coach {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        theme::setup(ctx);
        let p = Project::new(
            &Football,
            PathBuf::new(),
            Info {
                w: 1920,
                h: 1080,
                dur: 45 * 60 * SEC,
                num: 25,
                den: 1,
                ..Default::default()
            },
            String::new(),
        );
        let pref: Prefs = std::fs::read(root().join("settings.json"))
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        let mut s = Self {
            tray: tray::init(cc, pref.show_taskbar),
            settings_tab: 0,
            prefs: pref.clone(),
            updates: crate::update::Updater::new(
                pref.updates,
                std::env::args_os()
                    .nth(1)
                    .is_some_and(|s| s == "--verify-ui"),
            ),
            prefs_draft: pref.clone(),
            quitting: false,
            draft: p.clone(),
            p,
            db: None,
            recent: history(),
            load: None,
            load_stop: None,
            follow: None,
            binding: None,
            circles: CircleSelection::default(),
            motion: false,
            play_after_follow: false,
            link_preview: None,
            layer: None,
            relinking: None,
            length: Length::Auto,
            adjusting: None,
            decoder: None,
            sound: None,
            frame: None,
            texture: None,
            thumbs: BTreeMap::new(),
            t: 0,
            run: None,
            replay_until: None,
            rate: 1.,
            mute: false,
            focus: false,
            zoom: 1.,
            pan: Vec2::ZERO,
            short: false,
            mode: Mode::Video,
            sheet: Sheet::None,
            tool: Tool::Pass,
            col: 0,
            hide: false,
            active: None,
            filter: String::new(),
            search: false,
            clips: Default::default(),
            marked: HashSet::new(),
            undo: vec![],
            redo: vec![],
            dirty: false,
            save_after: Instant::now(),
            last_bookmark: Instant::now(),
            range: [None, None],
            hold_seconds: 2,
            freezes: Default::default(),
            coach: Default::default(),
            edit: Event::default(),
            text: String::new(),
            text_pt: [0., 0.],
            player: None,
            plan: true,
            anime: None,
            cal: None,
            selected: None,
            drag: None,
            drag_start: Pos2::ZERO,
            poly: vec![],
            copy: None,
            vision: Vision::spawn(ctx.clone()),
            candidates: vec![],
            raw: vec![],
            vision_id: 0,
            thinking: false,
            detect: false,
            turf: pref.turf,
            detail: pref.detail,
            exporter: None,
            message: None,
            last_file: None,
            unlinked: false,
            qa: None,
            ink: Default::default(),
            last_view: Rect::NOTHING,
            edited_stills: HashSet::new(),
            writing: None,
            pending: vec![],
        };
        let mut arg = std::env::args_os().skip(1);
        let mut target = arg.next();
        if std::env::var_os("MATCHFRAME_HOME").is_some()
            && target.as_deref() == Some(std::ffi::OsStr::new("--verify-ui"))
        {
            if let Some(dir) = arg.next() {
                s.qa = Some(Qa {
                    probe_follow: std::env::var("MATCHFRAME_FOLLOW_PROBE").is_ok_and(|v| v == "1"),
                    probe: Path::new(&dir)
                        .join("bench-ink")
                        .is_file()
                        .then(latency::Probe::default),
                    dir: dir.into(),
                    step: 0,
                    since: Instant::now(),
                    waiting: false,
                    actions: Default::default(),
                    report: vec![],
                    test: 0,
                    original: None,
                });
            }
            target = arg.next();
        }
        let target = target.map(PathBuf::from);
        let demo = resource("fixtures/coach.mfcase");
        if let Some(name) = target {
            if name == Path::new("--demo") {
                s.demo(ctx)
            } else {
                s.open(ctx, name)
            }
        } else if s.recent.is_empty() && demo.is_file() {
            s.demo(ctx)
        } else if let Some(r) = s.recent.first().filter(|r| pref.auto && r.path.is_file()) {
            s.open(ctx, r.path.clone())
        }
        s
    }
    fn board(&self) -> bool {
        self.mode == Mode::Board
    }
    fn empty(&self) -> bool {
        self.db.is_none()
    }
    fn page(&self) -> Option<&Page> {
        self.p.pages.get(&self.t)
    }
    fn page_mut(&mut self) -> &mut Page {
        self.p.pages.entry(self.t).or_default()
    }
    fn say(&mut self, m: impl Into<String>) {
        self.last_file = None;
        self.message = Some((m.into(), Instant::now()));
    }
    fn outcome<T>(&mut self, r: Result<T>) -> Option<T> {
        match r {
            Ok(v) => Some(v),
            Err(e) => {
                self.say(format!("{e:#}"));
                None
            }
        }
    }
    fn dialog(&mut self, s: Sheet) {
        self.pause();
        self.sheet = s
    }
    fn choose(&mut self, t: Tool) {
        self.drag = None;
        self.stop_follow();
        if !matches!(t, Tool::Ring | Tool::Select) || self.board() {
            self.circles.clear();
        }
        if !self.board() && !matches!(t, Tool::Ring | Tool::Select) {
            self.motion = false;
        }
        self.tool = t;
        self.poly.clear();
        self.vision_id += 1;
        self.thinking = false;
        self.detect = false;
        self.hide = false;
        self.selected = None;
        self.restore_last_circle();
        self.col = match t {
            Tool::Run | Tool::View => 1,
            Tool::Area | Tool::Ring | Tool::Poly => 2,
            _ => 0,
        }
    }
    fn current(&self) -> Option<&Event> {
        self.active.and_then(|i| self.p.event(i))
    }
    fn reset(&mut self) {
        self.stop_follow();
        self.circles.clear();
        self.adjusting = None;
        self.range = [None, None];
        self.pan = Vec2::ZERO;
        self.zoom = 1.;
        self.selected = None;
        self.cal = None;
        self.poly.clear();
        self.anime = None;
        self.detect = false;
        self.hide = false;
        self.drag = None;
    }
}
impl eframe::App for Coach {
    fn raw_input_hook(&mut self, _ctx: &eg::Context, raw: &mut eg::RawInput) {
        if let Some(q) = self.qa.as_mut() {
            if let Some(events) = q.actions.pop_front() {
                if let Some(eg::Event::Key { modifiers, .. }) = events.first() {
                    raw.modifiers = *modifiers;
                }
                raw.events.extend(events)
            }
        }
    }
    fn update(&mut self, ctx: &eg::Context, _frame: &mut eframe::Frame) {
        match tray::action() {
            1 => ctx.send_viewport_cmd(ViewportCommand::Visible(true)),
            2 => {
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                self.dialog(Sheet::Open)
            }
            3 => {
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                self.show_settings()
            }
            4 => {
                self.pause();
                ctx.send_viewport_cmd(ViewportCommand::Visible(false))
            }
            5 => {
                self.quitting = true;
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
            _ => {}
        }
        language::set_language(if self.sheet == Sheet::Settings {
            self.prefs_draft.language
        } else {
            self.prefs.language
        });
        self.tick(ctx);
        if !self.empty()
            && self.sheet == Sheet::None
            && self.load.is_none()
            && self.relinking.is_none()
        {
            self.keys(ctx)
        }
        if self.sheet == Sheet::None && self.load.is_none() && self.relinking.is_none() {
            if let Some(f) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
            {
                self.open(ctx, f)
            }
        }
        let started = self
            .qa
            .as_ref()
            .and_then(|q| q.probe.as_ref())
            .map(|_| Instant::now());
        self.workspace(ctx);
        if let Some(t) = started {
            self.measure_ink(ctx, t);
            return;
        }
        if self.qa.is_none() {
            self.updates.tick(ctx, self.prefs.updates);
        }
        self.update_reminder(ctx);
        self.dialogs(ctx);
        self.status(ctx);
        if ctx.input(|i| i.viewport().close_requested()) {
            if !self.quitting && self.prefs.close_tray && self.tray && tray::available() {
                self.pause();
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                return;
            }
            self.flush_stills();
            if let Err(e) = self.save() {
                self.say(format!("保存失败　{e}"))
            }
            if self.dirty || self.exporter.is_some() || self.clips.scanning() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.dialog(Sheet::Quit)
            }
        }
        self.qa_tick(ctx);
    }
    fn on_exit(&mut self) {
        let safe = self.qa.is_none()
            && self.exporter.is_none()
            && !self.clips.scanning()
            && self.sheet != Sheet::Quit;
        self.clips.stop();
        self.stop_follow();
        self.pause();
        self.flush_stills();
        if self.save().is_ok() && !self.dirty && safe {
            self.updates.exit();
        }
    }
}
pub fn run() -> eframe::Result<()> {
    let mut opt = eframe::NativeOptions::default();
    let mut vp = eg::ViewportBuilder::default()
        .with_title("MatchFrame · 足球复盘")
        .with_inner_size([1440., 900.])
        .with_min_inner_size([900., 560.])
        .with_drag_and_drop(true);
    if let Ok(img) = image::load_from_memory(include_bytes!("../../assets/icon.png")) {
        let img = img.to_rgba8();
        let (w, h) = img.dimensions();
        vp = vp.with_icon(eg::IconData {
            rgba: img.into_raw(),
            width: w,
            height: h,
        });
    }
    opt.viewport = vp;
    opt.renderer = eframe::Renderer::Wgpu;
    eframe::run_native(
        "MatchFrame",
        opt,
        Box::new(|cc| Ok(Box::new(Coach::new(cc)))),
    )
}
