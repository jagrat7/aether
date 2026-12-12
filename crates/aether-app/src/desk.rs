//! The stage desktop as a small Hyprland: apps open into a dwindle layout on five workspaces, float,
//! go fullscreen and close; focus follows the mouse; the Quattro bar opens Omarchy's menu and its
//! popups, and the menu can lock the screen. Window geometry is computed here so the view only
//! paints rectangles.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Terminal,
    Editor,
    Activity,
    Browser,
    About,
}

impl App {
    pub const ALL: [App; 5] = [App::Terminal, App::Browser, App::Editor, App::Activity, App::About];

    /// The name Omarchy's keybindings give it.
    pub fn label(self) -> &'static str {
        match self {
            App::Terminal => "Terminal",
            App::Editor => "Editor",
            App::Activity => "Activity",
            App::Browser => "Browser",
            App::About => "About",
        }
    }

    /// The Omarchy binding with Alt standing in for Super, which Hyprland keeps for itself.
    pub fn chord(self) -> &'static [&'static str] {
        match self {
            App::Terminal => &["Alt", "Enter"],
            App::Editor => &["Alt", "Shift", "N"],
            App::Activity => &["Alt", "Shift", "T"],
            App::Browser => &["Alt", "Shift", "B"],
            App::About => &[],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub id: u32,
    pub app: App,
    pub ws: u8,
    /// Floating windows keep their own rectangle, as fractions of the screen.
    pub float: Option<[f32; 4]>,
    /// `Alt+Backspace` lets the wallpaper through, like Omarchy's transparency toggle.
    pub clear: bool,
}

/// The Omarchy menu's pages, as `omarchy-menu.jsonc` lays them out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Root,
    Apps,
    Appearance,
    Learn,
    System,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popup {
    Menu(Page),
    Clock,
    Weather,
    Bluetooth,
    Audio,
    Network,
    Monitor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

pub const WORKSPACES: u8 = 5;

#[derive(Clone, Debug, PartialEq)]
pub struct Desk {
    pub wins: Vec<Win>,
    next: u32,
    pub ws: u8,
    pub focus: Option<u32>,
    pub hover: Option<u32>,
    pub full: Option<u32>,
    pub popup: Option<Popup>,
    /// The menu row under the pointer or the arrow keys.
    pub row: usize,
    pub locked: bool,
    pub bar: bool,
    pub gaps: bool,
    /// `togglesplit` on the workspace's first split.
    pub flip: bool,
    /// A floating window being dragged: its id and where it started.
    pub grab: Option<(u32, [f32; 2])>,
    /// The window each workspace had focused when it was left, which Hyprland returns to.
    left_focus: [Option<u32>; WORKSPACES as usize + 1],
    /// btop samples taken since launch; each scrolls its graph one bar.
    pub tick: u32,
    tick_due: f64,
    /// The wall clock the bar and calendar read; `None` shows the sample day (headless scenes).
    pub now: Option<Day>,
    clock_due: f64,
}

/// A day and minute on the wall clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

/// The day the stage showed before it had a clock: Thursday 10 December 2026, 14:32.
pub const SAMPLE_DAY: Day = Day { year: 2026, month: 12, day: 10, hour: 14, minute: 32 };

pub const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
pub const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// Days since 1970-01-01 (Howard Hinnant's `days_from_civil`).
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

impl Day {
    /// 0 for Monday through 6 for Sunday.
    pub fn weekday(self) -> usize {
        (days_from_civil(self.year, self.month, self.day) + 3).rem_euclid(7) as usize
    }

    /// The weekday of this month's first day, 0 for Monday.
    pub fn month_starts(self) -> usize {
        Day { day: 1, ..self }.weekday()
    }

    pub fn month_len(self) -> u32 {
        let (y, m) = if self.month == 12 { (self.year + 1, 1) } else { (self.year, self.month + 1) };
        (days_from_civil(y, m, 1) - days_from_civil(self.year, self.month, 1)) as u32
    }

    /// The ISO 8601 week number, as Quattro's calendar heads it.
    pub fn iso_week(self) -> u32 {
        let wd = self.weekday() as i64;
        let thursday = days_from_civil(self.year, self.month, self.day) - wd + 3;
        let year = Day::from_days(thursday).year;
        ((thursday - days_from_civil(year, 1, 1)) / 7 + 1) as u32
    }

    fn from_days(days: i64) -> Day {
        let t = rune::LocalTime::at_offset(days * 86_400_000, 0);
        Day { year: t.year, month: t.month, day: t.day, hour: 0, minute: 0 }
    }

    /// The bar's clock: `Thursday 14:32`.
    pub fn label(self) -> String {
        format!("{} {:02}:{:02}", WEEKDAYS[self.weekday()], self.hour, self.minute)
    }
}

impl Default for Desk {
    /// What the stage has always shown: a terminal beside an editor over btop on workspace 1, a
    /// browser on 2 and the About screen floating on 3.
    fn default() -> Self {
        let mut d = Desk {
            wins: vec![],
            next: 1,
            ws: 1,
            focus: None,
            hover: None,
            full: None,
            popup: None,
            row: 0,
            locked: false,
            bar: true,
            gaps: true,
            flip: false,
            grab: None,
            left_focus: [None; WORKSPACES as usize + 1],
            tick: 0,
            tick_due: 0.0,
            now: None,
            clock_due: 0.0,
        };
        for (app, ws) in [(App::Browser, 2), (App::About, 3), (App::Terminal, 1), (App::Editor, 1), (App::Activity, 1)] {
            d.ws = ws;
            d.launch(app);
        }
        d.ws = 1;
        d.focus = d.wins.iter().find(|w| w.app == App::Terminal).map(|w| w.id);
        d.popup = None;
        d
    }
}

/// btop's sample interval on the reference desktop.
const TICK_SECS: f64 = 1.3;

/// Keeps the bar's clock on the wall clock and btop sampling while it's on stage. Headless scenes
/// keep the sample day and a still graph.
pub fn poll(s: &mut crate::state::State, now: f64, tx: &mut rune::Tx) -> bool {
    if s.scene {
        return false;
    }
    let mut changed = false;
    let btop = btop_shown(s);
    let d = &mut s.ui.desk;
    if now >= d.clock_due {
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_millis() as i64);
        let t = rune::LocalTime::at(ms);
        let day = Day { year: t.year, month: t.month, day: t.day, hour: t.hour, minute: t.minute };
        changed |= d.now != Some(day);
        d.now = Some(day);
        d.clock_due = now + f64::from(60 - t.second.min(59));
        tx.wake_at(d.clock_due);
    }
    if !btop {
        d.tick_due = 0.0;
    } else if d.tick_due == 0.0 {
        d.tick_due = now + TICK_SECS;
        tx.wake_at(d.tick_due);
    } else if now >= d.tick_due {
        d.tick = d.tick.wrapping_add(1);
        d.tick_due = now + TICK_SECS;
        tx.wake_at(d.tick_due);
        // A timer's change lands at once unless it asks to animate.
        tx.animated();
        tx.motion(crate::motion::METER);
        changed = true;
    }
    changed
}

/// btop is on screen: on stage by itself, or a window of the shown workspace that nothing covers.
fn btop_shown(s: &crate::state::State) -> bool {
    let d = &s.ui.desk;
    match s.ui.stage_app {
        Some(app) => app == "btop",
        None => {
            !d.locked
                && match d.full.and_then(|id| d.win(id)).filter(|w| w.ws == d.ws) {
                    Some(w) => w.app == App::Activity,
                    None => d.shown().any(|w| w.app == App::Activity),
                }
        }
    }
}

impl Desk {
    /// The day the bar and calendar show.
    pub fn today(&self) -> Day {
        self.now.unwrap_or(SAMPLE_DAY)
    }

    pub fn launch(&mut self, app: App) {
        let id = self.next;
        self.next += 1;
        let float = (app == App::About).then_some([0.12, 0.12, 0.76, 0.78]);
        self.wins.push(Win { id, app, ws: self.ws, float, clear: false });
        self.focus = Some(id);
        self.full = None;
        self.popup = None;
    }

    pub fn win(&self, id: u32) -> Option<&Win> {
        self.wins.iter().find(|w| w.id == id)
    }

    fn win_mut(&mut self, id: u32) -> Option<&mut Win> {
        self.wins.iter_mut().find(|w| w.id == id)
    }

    /// The focused window, when it is on the workspace shown.
    pub fn focused(&self) -> Option<u32> {
        self.focus.filter(|id| self.win(*id).is_some_and(|w| w.ws == self.ws))
    }

    pub fn shown(&self) -> impl Iterator<Item = &Win> {
        self.wins.iter().filter(move |w| w.ws == self.ws)
    }

    pub fn occupied(&self, ws: u8) -> bool {
        self.wins.iter().any(|w| w.ws == ws)
    }

    pub fn close(&mut self, id: u32) {
        self.wins.retain(|w| w.id != id);
        if self.full == Some(id) {
            self.full = None;
        }
        if self.hover == Some(id) {
            self.hover = None;
        }
        if self.focus == Some(id) {
            self.focus = self.shown().last().map(|w| w.id);
        }
    }

    pub fn toggle_float(&mut self, id: u32) {
        let n = self.wins.iter().filter(|w| w.float.is_some()).count() as f32;
        if let Some(w) = self.win_mut(id) {
            w.float = match w.float {
                Some(_) => None,
                None => Some([0.22 + 0.03 * n, 0.16 + 0.03 * n, 0.56, 0.62]),
            };
        }
        if self.full == Some(id) {
            self.full = None;
        }
    }

    pub fn toggle_full(&mut self, id: u32) {
        self.full = if self.full == Some(id) { None } else { Some(id) };
    }

    pub fn toggle_clear(&mut self, id: u32) {
        if let Some(w) = self.win_mut(id) {
            w.clear = !w.clear;
        }
    }

    pub fn go(&mut self, ws: u8) {
        if !(1..=WORKSPACES).contains(&ws) {
            return;
        }
        self.left_focus[self.ws as usize] = self.focused();
        self.ws = ws;
        self.popup = None;
        self.hover = None;
        self.focus = self.left_focus[ws as usize].filter(|id| self.win(*id).is_some_and(|w| w.ws == ws));
        if self.focused().is_none() {
            self.focus = self.shown().last().map(|w| w.id);
        }
    }

    /// `Super+Shift+N`: the focused window moves to workspace `ws` and the view follows it.
    pub fn move_to(&mut self, ws: u8) {
        let Some(id) = self.focused() else { return };
        if !(1..=WORKSPACES).contains(&ws) {
            return;
        }
        if let Some(w) = self.win_mut(id) {
            w.ws = ws;
        }
        if self.full == Some(id) {
            self.full = None;
        }
        self.go(ws);
        self.focus = Some(id);
    }

    pub fn toggle_popup(&mut self, p: Popup) {
        self.popup = if self.popup == Some(p) { None } else { Some(p) };
        self.row = 0;
    }

    /// Escape: a submenu goes back to the root, anything else closes.
    pub fn back(&mut self) -> bool {
        match self.popup {
            Some(Popup::Menu(Page::Root)) | Some(Popup::Clock | Popup::Weather | Popup::Bluetooth | Popup::Audio | Popup::Network | Popup::Monitor) => {
                self.popup = None;
                true
            }
            Some(Popup::Menu(_)) => {
                self.popup = Some(Popup::Menu(Page::Root));
                self.row = 0;
                true
            }
            None => false,
        }
    }

    /// The tiled windows of the shown workspace laid out by dwindle in `area` (`[x, y, w, h]`):
    /// each split halves the space along its longer side, the first window keeping the first half.
    pub fn tiles(&self, area: [f32; 4], gap: f32) -> Vec<(u32, [f32; 4])> {
        let ids: Vec<u32> = self.shown().filter(|w| w.float.is_none()).map(|w| w.id).collect();
        let mut out = Vec::with_capacity(ids.len());
        dwindle(&ids, area, gap, self.flip, &mut out);
        out
    }

    /// `Super+Arrow`: the window whose middle lies nearest in that direction.
    pub fn focus_toward(&mut self, dir: Dir) {
        let tiles = self.tiles([0.0, 0.0, 1000.0, 1000.0], 0.0);
        let Some(cur) = self.focused() else {
            self.focus = tiles.first().map(|t| t.0);
            return;
        };
        let mid = |r: [f32; 4]| [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0];
        let Some(from) = tiles.iter().find(|t| t.0 == cur).map(|t| mid(t.1)) else { return };
        let best = tiles
            .iter()
            .filter(|t| t.0 != cur)
            .filter_map(|t| {
                let [x, y] = mid(t.1);
                let (dx, dy) = (x - from[0], y - from[1]);
                let ahead = match dir {
                    Dir::Left => -dx,
                    Dir::Right => dx,
                    Dir::Up => -dy,
                    Dir::Down => dy,
                };
                (ahead > 1e-3).then_some((t.0, dx * dx + dy * dy))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((id, _)) = best {
            self.focus = Some(id);
        }
    }

    pub fn move_float(&mut self, id: u32, x: f32, y: f32) {
        if let Some(Win { float: Some(r), .. }) = self.win_mut(id) {
            r[0] = x.clamp(-r[2] * 0.5, 1.0 - r[2] * 0.5);
            r[1] = y.clamp(0.0, 1.0 - r[3] * 0.25);
        }
    }
}

fn dwindle(ids: &[u32], [x, y, w, h]: [f32; 4], gap: f32, flip: bool, out: &mut Vec<(u32, [f32; 4])>) {
    match ids {
        [] => {}
        [id] => out.push((*id, [x, y, w, h])),
        [first, rest @ ..] => {
            let side = (w >= h) != flip;
            let (a, b) = if side {
                let half = ((w - gap) / 2.0).floor();
                ([x, y, half, h], [x + half + gap, y, w - half - gap, h])
            } else {
                let half = ((h - gap) / 2.0).floor();
                ([x, y, w, half], [x, y + half + gap, w, h - half - gap])
            };
            out.push((*first, a));
            dwindle(rest, b, gap, false, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps(d: &Desk) -> Vec<App> {
        d.shown().map(|w| w.app).collect()
    }

    #[test]
    fn starts_as_the_stage_always_looked() {
        let d = Desk::default();
        assert_eq!(apps(&d), [App::Terminal, App::Editor, App::Activity]);
        assert_eq!(d.win(d.focused().unwrap()).unwrap().app, App::Terminal);
        assert!(d.occupied(2) && d.occupied(3) && !d.occupied(4));
        let t = d.tiles([0.0, 0.0, 1000.0, 600.0], 10.0);
        assert_eq!(t[0].1, [0.0, 0.0, 495.0, 600.0]);
        assert_eq!(t[1].1, [505.0, 0.0, 495.0, 295.0]);
        assert_eq!(t[2].1, [505.0, 305.0, 495.0, 295.0]);
    }

    #[test]
    fn launching_splits_and_focuses_the_new_window() {
        let mut d = Desk::default();
        d.launch(App::Browser);
        assert_eq!(d.shown().count(), 4);
        assert_eq!(d.win(d.focused().unwrap()).unwrap().app, App::Browser);
        let t = d.tiles([0.0, 0.0, 1000.0, 600.0], 0.0);
        assert_eq!(t[3].1, [750.0, 300.0, 250.0, 300.0]);
    }

    #[test]
    fn closing_hands_focus_to_a_window_still_shown() {
        let mut d = Desk::default();
        let term = d.focused().unwrap();
        d.close(term);
        assert_eq!(apps(&d), [App::Editor, App::Activity]);
        assert_eq!(d.win(d.focused().unwrap()).unwrap().app, App::Activity);
        let t = d.tiles([0.0, 0.0, 1000.0, 600.0], 0.0);
        assert_eq!(t[0].1, [0.0, 0.0, 500.0, 600.0]);
    }

    #[test]
    fn workspaces_switch_and_windows_move_with_the_view() {
        let mut d = Desk::default();
        d.go(4);
        assert_eq!(d.shown().count(), 0);
        assert_eq!(d.focused(), None);
        d.go(1);
        d.move_to(5);
        assert_eq!(d.ws, 5);
        assert_eq!(apps(&d), [App::Terminal]);
        d.go(9);
        assert_eq!(d.ws, 5);
    }

    #[test]
    fn floating_leaves_the_tiling_and_fullscreen_toggles() {
        let mut d = Desk::default();
        let term = d.focused().unwrap();
        d.toggle_float(term);
        assert_eq!(d.tiles([0.0, 0.0, 1.0, 1.0], 0.0).len(), 2);
        d.toggle_float(term);
        assert_eq!(d.tiles([0.0, 0.0, 1.0, 1.0], 0.0).len(), 3);
        d.toggle_full(term);
        assert_eq!(d.full, Some(term));
        d.toggle_full(term);
        assert_eq!(d.full, None);
    }

    #[test]
    fn focus_moves_by_direction() {
        let mut d = Desk::default();
        d.focus_toward(Dir::Right);
        assert_eq!(d.win(d.focused().unwrap()).unwrap().app, App::Editor);
        d.focus_toward(Dir::Down);
        assert_eq!(d.win(d.focused().unwrap()).unwrap().app, App::Activity);
        d.focus_toward(Dir::Left);
        assert_eq!(d.win(d.focused().unwrap()).unwrap().app, App::Terminal);
    }

    #[test]
    fn escape_backs_out_of_submenus_first() {
        let mut d = Desk::default();
        d.toggle_popup(Popup::Menu(Page::System));
        assert!(d.back());
        assert_eq!(d.popup, Some(Popup::Menu(Page::Root)));
        assert!(d.back());
        assert_eq!(d.popup, None);
        assert!(!d.back());
    }

    #[test]
    fn the_calendar_knows_its_weekdays_and_weeks() {
        assert_eq!(SAMPLE_DAY.label(), "Thursday 14:32");
        assert_eq!(SAMPLE_DAY.month_starts(), 1, "December 2026 starts on a Tuesday");
        assert_eq!(SAMPLE_DAY.month_len(), 31);
        assert_eq!(SAMPLE_DAY.iso_week(), 50);
        let feb = Day { year: 2028, month: 2, day: 29, hour: 0, minute: 0 };
        assert_eq!((feb.month_len(), feb.weekday()), (29, 1));
        let new_year = Day { year: 2027, month: 1, day: 1, hour: 0, minute: 0 };
        assert_eq!((new_year.weekday(), new_year.iso_week()), (4, 53), "1 January 2027 is a Friday in 2026's week 53");
    }

    #[test]
    fn flip_turns_the_first_split() {
        let d = Desk { flip: true, ..Desk::default() };
        let t = d.tiles([0.0, 0.0, 1000.0, 600.0], 0.0);
        assert_eq!(t[0].1, [0.0, 0.0, 1000.0, 300.0]);
    }
}
