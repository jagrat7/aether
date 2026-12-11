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

impl Desk {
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
    fn flip_turns_the_first_split() {
        let d = Desk { flip: true, ..Desk::default() };
        let t = d.tiles([0.0, 0.0, 1000.0, 600.0], 0.0);
        assert_eq!(t[0].1, [0.0, 0.0, 1000.0, 300.0]);
    }
}
