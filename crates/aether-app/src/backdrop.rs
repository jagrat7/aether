//! The stage desktop's background as Omarchy changes it. A new still opens from the middle along
//! `Background.qml`'s slanted cut (840 ms, out-cubic). A still that ships an intro
//! (`backgrounds/intros/<stem>.mp4`) plays it over the outgoing background instead, the way
//! `omarchy-theme-set` hands it to OWE, and a still that ships a loop
//! (`backgrounds/loops/<stem>.mp4`) keeps playing it while the desktop is on stage.
//!
//! Clips are decoded by `ffmpeg` on their own thread and streamed into one [`Pixels`], paced to
//! the clip's frame rate. Finding a clip and reading Omarchy's intros toggle happen on that thread
//! too, never on the UI thread.

use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use rune::{Pixels, Tx};

use crate::{motion, state::State};

/// `Background.qml`'s `revealAnimation`.
pub const CUT_SECS: f64 = 0.84;
/// `slant` in `Background.qml`'s `revealMask`: the cut leans this far across per unit of height.
pub const SLANT: f32 = -0.18;
/// `omarchy-theme-bg-boot-intro`'s `video_extensions`.
const VIDEO: [&str; 6] = ["mp4", "m4v", "mov", "webm", "mkv", "avi"];
/// Clips are decoded no wider than this, a little over the stage at its largest, which keeps a
/// playing loop near a third of a core.
const MAX_W: u32 = 1280;
const MAX_FPS: f64 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Intro,
    Loop,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    /// The still at [`Backdrop::shown`], nothing moving.
    Still,
    /// Looking for the new still's intro and loop.
    Finding { from: String },
    /// The new still opening over `from`; `t0` waits for the still to decode.
    Cut { from: String, t0: Option<f64> },
    /// A clip streaming into [`Backdrop::frames`]. Until its first frame lands, `cover` (the
    /// outgoing background) stays on top; then it fades away.
    Clip { kind: Kind, cover: Option<String>, playing: bool },
}

/// What a background change found on disk.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clips {
    pub intro: Option<PathBuf>,
    pub looped: Option<PathBuf>,
}

pub struct Backdrop {
    /// The still the desktop is showing or opening onto.
    pub shown: String,
    pub phase: Phase,
    /// How far the cut has opened, eased.
    pub progress: f32,
    /// The clip's current frame.
    pub frames: Pixels,
    /// The shown still's loop, played while the desktop is on stage.
    pub looped: Option<PathBuf>,
    /// Bumped by every change; a clip thread or lookup whose number is stale stops.
    attempt: Arc<AtomicU64>,
}

impl Default for Backdrop {
    fn default() -> Self {
        Backdrop { shown: String::new(), phase: Phase::Still, progress: 1.0, frames: Pixels::new(), looped: None, attempt: Arc::default() }
    }
}

impl Backdrop {
    fn next(&self) -> u64 {
        self.attempt.fetch_add(1, Ordering::AcqRel) + 1
    }

    fn current(&self) -> u64 {
        self.attempt.load(Ordering::Acquire)
    }
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// The cut's opening across row `y` of a `w`×`h` desktop at `progress`, as `[left, right]`:
/// a band around the slanted centre line that reaches both edges when `progress` is 1.
pub fn cut_span(progress: f32, w: f32, h: f32, y: f32) -> [f32; 2] {
    let centre_top = w / 2.0 - SLANT * h / 2.0;
    let centre_bottom = w / 2.0 + SLANT * h / 2.0;
    let reach = w / 2.0 + SLANT.abs() * h / 2.0 + 4.0;
    let centre = centre_top + (centre_bottom - centre_top) * (y / h.max(1.0));
    let spread = reach * progress;
    [(centre - spread).max(0.0), (centre + spread).min(w)]
}

/// `<dir>/intros/<stem>.<video>` and `<dir>/loops/<stem>.<video>` beside a still, as
/// `omarchy-theme-bg-boot-intro` looks for them. Videos and stills without a folder have none.
pub fn find_clips(still: &Path, intros_on: bool) -> Clips {
    let is_still = still.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(e.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png" | "bmp" | "webp")
    });
    let (Some(dir), Some(stem)) = (still.parent(), still.file_stem().and_then(|s| s.to_str())) else { return Clips::default() };
    if !is_still {
        return Clips::default();
    }
    let find = |sub: &str| VIDEO.iter().map(|ext| dir.join(sub).join(format!("{stem}.{ext}"))).find(|p| p.is_file());
    Clips { intro: if intros_on { find("intros") } else { None }, looped: find("loops") }
}

/// Omarchy's `omarchy-theme-bg-intro` toggle: intros stay off while this file exists.
fn intros_on() -> bool {
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")));
    !state.is_some_and(|d| d.join("omarchy/toggles/background-intros-off").exists())
}

/// Whether the whole desktop is on stage, where a loop is worth decoding.
fn desktop_shown(s: &State) -> bool {
    s.ui.stage_app.is_none()
}

/// Follows `active_wallpaper`, steps the cut, and starts or stops the loop. Returns whether
/// anything the view draws changed.
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    let wall = s.snap.active_wallpaper.clone();
    if wall != s.backdrop.shown {
        change(s, wall);
        changed = true;
    }
    let decoded = s.images.walls.contains_key(&s.backdrop.shown);
    if let Phase::Cut { t0, .. } = &mut s.backdrop.phase {
        // The cut waits for the still it opens onto.
        if t0.is_none() && decoded {
            *t0 = Some(now);
        }
        let raw = (((now - t0.unwrap_or(now)) / CUT_SECS) as f32).max(0.0);
        s.backdrop.progress = ease_out_cubic(raw);
        if raw >= 1.0 {
            s.backdrop.phase = Phase::Still;
            s.backdrop.progress = 1.0;
        } else {
            tx.wake_after(Duration::ZERO);
        }
        changed = true;
    }
    match (&s.backdrop.phase, desktop_shown(s)) {
        (Phase::Still, true) if s.backdrop.looped.is_some() && !s.scene => {
            let path = s.backdrop.looped.clone().unwrap_or_default();
            s.backdrop.phase = Phase::Clip { kind: Kind::Loop, cover: None, playing: false };
            start(s, path, Kind::Loop);
            changed = true;
        }
        (Phase::Clip { kind: Kind::Loop, .. }, false) => {
            s.backdrop.next();
            s.backdrop.phase = Phase::Still;
            changed = true;
        }
        _ => {}
    }
    changed
}

fn change(s: &mut State, wall: String) {
    let from = std::mem::replace(&mut s.backdrop.shown, wall.clone());
    let attempt = s.backdrop.next();
    s.backdrop.looped = None;
    match s.handle.clone() {
        Some(handle) if !s.scene => {
            s.backdrop.phase = Phase::Finding { from };
            let path = PathBuf::from(wall);
            let _ = rune::task::spawn("aether background clips", move || {
                let clips = find_clips(&path, intros_on());
                handle.update(move |s: &mut State, tx: &mut Tx| found(s, tx, attempt, clips));
            });
        }
        _ => {
            s.backdrop.phase = Phase::Still;
            s.backdrop.progress = 1.0;
        }
    }
}

fn found(s: &mut State, tx: &mut Tx, attempt: u64, clips: Clips) {
    if s.backdrop.current() != attempt {
        return;
    }
    let Phase::Finding { from } = std::mem::replace(&mut s.backdrop.phase, Phase::Still) else { return };
    s.backdrop.looped = clips.looped;
    let cover = (!from.is_empty() && from != s.backdrop.shown).then_some(from);
    if let Some(intro) = clips.intro {
        s.backdrop.phase = Phase::Clip { kind: Kind::Intro, cover, playing: false };
        start(s, intro, Kind::Intro);
    } else if let Some(from) = cover {
        s.backdrop.progress = 0.0;
        s.backdrop.phase = Phase::Cut { from, t0: None };
        tx.wake_after(Duration::ZERO);
    }
}

fn start(s: &mut State, path: PathBuf, kind: Kind) {
    let Some(handle) = s.handle.clone() else { return };
    let attempt = s.backdrop.next();
    let current = s.backdrop.attempt.clone();
    let frames = s.backdrop.frames.clone();
    let spawned = std::thread::Builder::new().name("aether clip".into()).spawn(move || {
        let live = || current.load(Ordering::Acquire) == attempt;
        let first = handle.clone();
        let ok = stream(&path, kind == Kind::Loop, &frames, &live, move || {
            first.update(move |s: &mut State, tx: &mut Tx| first_frame(s, tx, attempt));
        });
        handle.update(move |s: &mut State, tx: &mut Tx| ended(s, tx, attempt, ok));
    });
    if spawned.is_err() {
        s.backdrop.phase = Phase::Still;
        s.backdrop.looped = None;
    }
}

/// The clip's first frame is up: the cover fades as `BackgroundIntro.qml`'s does (420 ms).
fn first_frame(s: &mut State, tx: &mut Tx, attempt: u64) {
    if s.backdrop.current() != attempt {
        return;
    }
    if let Phase::Clip { playing, .. } = &mut s.backdrop.phase {
        tx.animated();
        tx.motion(motion::COVER);
        *playing = true;
    }
}

fn ended(s: &mut State, tx: &mut Tx, attempt: u64, ok: bool) {
    if s.backdrop.current() != attempt {
        return;
    }
    let Phase::Clip { kind, cover, playing } = std::mem::replace(&mut s.backdrop.phase, Phase::Still) else { return };
    // The clip hands back to its still with the cover's fade.
    tx.animated();
    tx.motion(motion::COVER);
    match (kind, cover) {
        // An intro that never showed a frame falls back to the ordinary cut.
        (Kind::Intro, Some(from)) if !playing => {
            s.backdrop.progress = 0.0;
            s.backdrop.phase = Phase::Cut { from, t0: None };
            tx.wake_after(Duration::ZERO);
        }
        // A loop that fails once isn't retried until the background changes.
        (Kind::Loop, _) if !ok => s.backdrop.looped = None,
        _ => {}
    }
}

/// Decodes `path` with `ffmpeg` into `frames` at the clip's own pace, until it ends (or, for a
/// loop, until `live` says the background moved on). Returns whether `ffmpeg` produced frames.
fn stream(path: &Path, looped: bool, frames: &Pixels, live: &dyn Fn() -> bool, first: impl FnOnce()) -> bool {
    let Some((sw, sh, fps)) = probe(path) else { return false };
    let w = sw.min(MAX_W) & !1;
    let h = ((u64::from(sh) * u64::from(w) / u64::from(sw.max(1))) as u32).max(2) & !1;
    let fps = fps.min(MAX_FPS);
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-nostdin", "-v", "error", "-threads", "2"]);
    if looped {
        cmd.args(["-stream_loop", "-1"]);
    }
    cmd.arg("-i")
        .arg(path)
        .args(["-an", "-vf", &format!("fps={fps},scale={w}:{h}:flags=bilinear"), "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(mut child) = cmd.spawn() else { return false };
    let Some(mut out) = child.stdout.take() else { return false };
    let size = (w * h * 4) as usize;
    let period = Duration::from_secs_f64(1.0 / fps);
    let mut first = Some(first);
    let mut start = Instant::now();
    let mut n: u32 = 0;
    let mut buf = vec![0u8; size];
    while live() && out.read_exact(&mut buf).is_ok() {
        if let Some(due) = (start + period * n).checked_duration_since(Instant::now()) {
            std::thread::sleep(due);
        }
        let next = vec![0u8; size];
        frames.set(w, h, std::mem::replace(&mut buf, next));
        if let Some(f) = first.take() {
            f();
            start = Instant::now();
            n = 0;
        }
        n += 1;
    }
    let _ = child.kill();
    let _ = child.wait();
    first.is_none()
}

/// The clip's size and frame rate, from `ffprobe`.
fn probe(path: &Path) -> Option<(u32, u32, f64)> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height,r_frame_rate", "-of", "csv=p=0"])
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    parse_probe(std::str::from_utf8(&out.stdout).ok()?)
}

fn parse_probe(line: &str) -> Option<(u32, u32, f64)> {
    let mut parts = line.trim().split(',');
    let w = parts.next()?.parse().ok()?;
    let h = parts.next()?.parse().ok()?;
    let fps = match parts.next()?.split_once('/') {
        Some((a, b)) => a.parse::<f64>().ok()? / b.parse::<f64>().ok().filter(|b| *b > 0.0)?,
        None => line.parse().ok()?,
    };
    (w > 0 && h > 0 && fps > 0.0).then_some((w, h, fps))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cut_opens_from_a_slanted_centre_line_to_both_edges() {
        let [l, r] = cut_span(0.0, 1000.0, 600.0, 0.0);
        assert!((l - 554.0).abs() < 0.01 && (r - 554.0).abs() < 0.01, "top of the line leans right: {l} {r}");
        let [l, r] = cut_span(0.0, 1000.0, 600.0, 600.0);
        assert!((l - 446.0).abs() < 0.01 && (r - 446.0).abs() < 0.01);
        assert_eq!(cut_span(1.0, 1000.0, 600.0, 0.0), [0.0, 1000.0]);
        assert_eq!(cut_span(1.0, 1000.0, 600.0, 600.0), [0.0, 1000.0]);
        assert!((ease_out_cubic(0.5) - 0.875).abs() < 1e-6);
    }

    #[test]
    fn clips_sit_beside_the_still_by_stem() {
        let dir = std::env::temp_dir().join(format!("aether-clips-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("intros")).unwrap();
        std::fs::create_dir_all(dir.join("loops")).unwrap();
        std::fs::write(dir.join("intros/01-pines.mp4"), b"").unwrap();
        std::fs::write(dir.join("loops/01-pines.webm"), b"").unwrap();
        let still = dir.join("01-pines.png");
        let clips = find_clips(&still, true);
        assert_eq!(clips.intro, Some(dir.join("intros/01-pines.mp4")));
        assert_eq!(clips.looped, Some(dir.join("loops/01-pines.webm")));
        assert_eq!(find_clips(&still, false).intro, None, "the intros toggle keeps intros off");
        assert_eq!(find_clips(&dir.join("02-other.jpg"), true), Clips::default());
        assert_eq!(find_clips(&dir.join("intros/01-pines.mp4"), true), Clips::default(), "videos have no intro");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn probe_lines_parse_rates() {
        assert_eq!(parse_probe("3840,2160,60/1\n"), Some((3840, 2160, 60.0)));
        assert_eq!(parse_probe("2560,1440,24000/1001").map(|p| (p.2 * 1000.0).round()), Some(23976.0));
        assert_eq!(parse_probe("0,0,0/0"), None);
    }
}
