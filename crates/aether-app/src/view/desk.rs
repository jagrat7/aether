//! The stage desktop, as `desk::Desk` arranges it: Hyprland windows over the wallpaper, Omarchy's
//! Quattro bar with its menu and popups, and the lock screen. Every surface takes its colors from
//! the theme's `hyprland.lua` and `shell.toml`, and its palette from the live bus.

use aether_core::omarchy::{BarLook, ShellColor, SurfaceLook};
use rune::{Color, Cursor, Drag, El, Icon, Phase, Tx, col, el, row, text};

use crate::{
    actions,
    assets::{
        ICON_ACTIVITY, ICON_BLUETOOTH, ICON_BOOK, ICON_CHEVRON_LEFT, ICON_CHEVRON_RIGHT, ICON_CLOSE, ICON_CLOUD_SUN,
        ICON_DOWNLOAD, ICON_FILE, ICON_GLOBE, ICON_GRID, ICON_IMAGE, ICON_INFO, ICON_KEYBOARD, ICON_LOCK,
        ICON_LOGOUT, ICON_MAXIMIZE, ICON_MONITOR, ICON_MOON, ICON_MOVE, ICON_OMARCHY, ICON_PALETTE, ICON_POWER,
        ICON_REFRESH, ICON_ROTATE, ICON_SLIDERS, ICON_SUN, ICON_TERMINAL, ICON_TEXT, ICON_TRASH, ICON_VOLUME, ICON_WIFI,
        ICON_ZAP,
    },
    color_math::{color, get},
    desk::{App, Desk, MONTHS, Page, Popup, Win},
    motion,
    preview_data::{ABOUT_LOGO, DESKTOP_CODE_ROWS, DESKTOP_CURSOR_ROW, DESKTOP_TERMINAL_ROWS, Role},
    state::{Overlay, State},
    sync,
};

use super::{
    V, app_previews,
    previews::{self, Mock, block, link, run},
};

/// Desktop pixels to preview points, and the sizes Hyprland's settings come to at that scale.
struct Geo {
    w: f32,
    h: f32,
    /// The bar, gaps and borders, drawn large enough to read on the stage.
    px: f32,
    /// Quattro's cards (menu, popups, lock), drawn at the size of a real screen's.
    ui: f32,
    k: f32,
    bar_h: f32,
    outer: f32,
    inner: f32,
    border: f32,
    round: f32,
}

pub fn desktop(v: &V, [w, h]: [f32; 2]) -> El {
    let s = v.s;
    let look = &s.snap.desktop;
    let d = &s.ui.desk;
    let px = (w / 602.0).max(0.8);
    let k = w / 602.0;
    // Omarchy's no-gaps toggle drops gaps, borders and rounding together.
    let on = d.gaps;
    let g = Geo {
        w,
        h,
        px,
        ui: px * 0.62,
        k,
        bar_h: if d.bar { (look.bar.height * px).round() } else { 0.0 },
        outer: if on { look.gaps_out * px } else { 0.0 },
        inner: if on { 2.0 * look.gaps_in * px } else { 0.0 },
        border: if on && look.border_size > 0.0 { (look.border_size * px).round().max(1.0) } else { 0.0 },
        round: if on { look.rounding * px } else { 0.0 },
    };
    let m = Mock::tiny(8.5 * k.max(0.85), 11.5 * k.max(0.85));

    let mut out = el().key("stage/desktop/body").size(w, h).clip_rounded(0.0).child(super::backdrop::backdrop(v, [w, h]));
    if d.locked {
        return out.child(lock(v, &g));
    }
    let full = d.full.and_then(|id| d.win(id)).filter(|w| w.ws == d.ws);
    if let Some(win) = full {
        out = out.child(app_window(v, &g, &m, win, [0.0, 0.0, w, h], true));
    } else {
        let area = [g.outer, g.bar_h + g.outer, w - 2.0 * g.outer, h - g.bar_h - 2.0 * g.outer];
        for (id, r) in d.tiles(area, g.inner) {
            if let Some(win) = d.win(id) {
                out = out.child(app_window(v, &g, &m, win, r, false));
            }
        }
        // Floating windows stack over the tiles, the focused one on top.
        let mut floats: Vec<&Win> = d.shown().filter(|w| w.float.is_some()).collect();
        floats.sort_by_key(|w| d.focused() == Some(w.id));
        for win in floats {
            let [x, y, fw, fh] = win.float.unwrap_or_default();
            out = out.child(app_window(v, &g, &m, win, [x * w, y * h, fw * w, fh * h], false));
        }
        if d.bar {
            out = out.child(quattro_bar(v, &look.bar, &g));
        }
        if d.popup.is_none() && d.shown().count() > 0 {
            out = out.child(notification(v, &g));
        }
    }
    if let Some(p) = d.popup {
        out = out.child(scrim(v, p)).child(match p {
            Popup::Menu(page) => menu(v, &g, page),
            p => panel(v, &g, p),
        });
    }
    out
}

/// A shell color as it paints right now: literals as written, palette keys from the edited theme.
fn shell_static(v: &V, c: &ShellColor) -> Color {
    match c {
        ShellColor::Key(k) => color(get(&v.s.snap.colors, k)),
        ShellColor::Hex { hex, alpha } => color(hex).alpha(*alpha),
    }
}

fn shell_key(c: &ShellColor) -> Option<&'static str> {
    match c {
        ShellColor::Key(k) => Some(crate::bus::canonical(k).unwrap_or("foreground")),
        ShellColor::Hex { .. } => None,
    }
}

/// A full-size fill in `c`: palette keys ride the live bus, literals the theme wrote into its
/// `shell.toml` stay put while the palette changes, as they do on the desktop.
fn layer(v: &V, c: &ShellColor, alpha: f32) -> El {
    let e = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    match shell_key(c) {
        Some(key) => e.live_fill(v.s.bus.app_key(key).smooth(motion::COLOR)).opacity(alpha),
        None => {
            let c = shell_static(v, c);
            e.fill(c.alpha(c.a * alpha))
        }
    }
}

/// `layer`, clickable to edit its palette key like every other swatch on stage.
fn linked_layer(v: &V, c: &ShellColor, alpha: f32) -> El {
    let e = layer(v, c, alpha);
    match shell_key(c) {
        Some(key) => link(e, key),
        None => e,
    }
}

fn ink(v: &V, e: El, c: &ShellColor) -> El {
    match shell_key(c) {
        Some(key) => e.live_text_color(v.s.bus.app_key(key).smooth(motion::COLOR)),
        None => e.color(shell_static(v, c)),
    }
}

fn edge(v: &V, e: El, c: &ShellColor, alpha: f32, width: f32) -> El {
    if width <= 0.0 {
        return e;
    }
    match shell_key(c) {
        Some(key) if alpha >= 0.999 => e.border(width, Color::TRANSPARENT).live_border(v.s.bus.app_key(key).smooth(motion::COLOR)),
        _ => {
            let c = shell_static(v, c);
            e.border(width, c.alpha(c.a * alpha))
        }
    }
}

fn shadow(v: &V, g: &Geo, active: bool) -> Option<(f32, Color)> {
    v.s.snap.desktop.shadow.as_ref().map(|sh| {
        let c = if active { &sh.color } else { sh.color_inactive.as_ref().unwrap_or(&sh.color) };
        (sh.range * g.px * 2.0, shell_static(v, c))
    })
}

/// A Hyprland window: the border (solid or the active gradient), `rounding` corners and the
/// `decoration.shadow` glow when the theme turns it on. The active border fades over the inactive
/// one as focus moves, the way the reference desktop eases a window's focus (180 ms).
fn frame(v: &V, body: El, active: bool, frame_w: f32, round: f32, shadow: Option<(f32, Color)>) -> El {
    let fill = || el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    let (angle, stops) = sync::border_stops(v.s, &v.s.snap.colors);
    let lit = if stops.len() > 1 {
        let n = (stops.len() - 1) as f32;
        let grad: Vec<(f32, Color)> = stops.iter().enumerate().map(|(i, h)| (i as f32 / n, color(h))).collect();
        fill().linear_gradient((90.0 - angle).to_radians(), grad)
    } else {
        fill().live_fill(v.s.bus.border[0].smooth(motion::COLOR))
    };
    let frame = el()
        .radius(round)
        .clip_rounded(round)
        .child(fill().live_fill(v.s.bus.inactive_border.smooth(motion::COLOR)))
        .child(lit.opacity(if active { 1.0 } else { 0.0 }).opacity_motion(motion::SNAP));
    let frame = match shadow {
        Some((blur, c)) if c.a > 0.0 && blur > 0.0 => frame.box_shadow(rune::Shadow { blur, color: c, ..Default::default() }),
        _ => frame,
    };
    let inner = (round - frame_w).max(0.0);
    frame.child(el().pin(Some(frame_w), Some(frame_w), Some(frame_w), Some(frame_w)).radius(inner).clip_rounded(inner).child(body))
}

fn app_body(v: &V, app: App, m: &Mock, [w, h]: [f32; 2]) -> El {
    match app {
        App::Terminal => previews::terminal(v, DESKTOP_TERMINAL_ROWS, m, h),
        App::Editor => previews::neovim(v, DESKTOP_CODE_ROWS, DESKTOP_CURSOR_ROW, m, h),
        App::Activity => previews::btop(v, m, [w, h]),
        App::Browser => app_previews::chromium(v, m, [w, h]),
        App::About => about(v, m, [w, h]),
    }
}

fn app_window(v: &V, g: &Geo, m: &Mock, win: &Win, [x, y, ww, wh]: [f32; 4], full: bool) -> El {
    let d = &v.s.ui.desk;
    let id = win.id;
    let active = d.focused() == Some(id);
    let (b, r) = if full { (0.0, 0.0) } else { (g.border, g.round) };
    let body = app_body(v, win.app, m, [ww - 2.0 * b, wh - 2.0 * b]);
    let glow = if full { None } else { shadow(v, g, active) };
    let mut e = el()
        .key(format!("desk/win/{id}"))
        .absolute(x, y)
        .size(ww, wh)
        .role("group")
        .label(format!("{} window", win.app.label()))
        .child(frame(v, body, active, b, r, glow).size(ww, wh))
        // Omarchy focuses the window under the pointer (`follow_mouse = 1`).
        .on_hover_change(move |s: &mut State, on: bool, tx: &mut Tx| {
            let d = &mut s.ui.desk;
            if on {
                tx.motion(motion::SNAP);
                d.focus = Some(id);
                d.hover = Some(id);
            } else if d.hover == Some(id) {
                d.hover = None;
            }
        })
        .transition(rune::Transition::scale(0.9))
        .motion(motion::SETTLE);
    if win.clear {
        e = e.opacity(0.84);
    }
    if win.float.is_some() && !full {
        e = e.child(grab(g, id, ww));
    }
    if d.hover == Some(id) && d.grab.is_none() {
        e = e.child(controls(v, g, win.id, ww));
    }
    e
}

/// The top edge of a floating window moves it, as `Super+drag` does on the desktop.
fn grab(g: &Geo, id: u32, ww: f32) -> El {
    let (w, h) = (g.w, g.h);
    el().key(format!("desk/grab/{id}"))
        .absolute(0.0, 0.0)
        .size(ww, (14.0 * g.k).max(10.0))
        .hit()
        .cursor(Cursor::Move)
        .drag_threshold(2.0)
        .on_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| {
            let d = &mut s.ui.desk;
            match drag.phase {
                Phase::Down => {
                    if let Some([x, y, ..]) = d.win(id).and_then(|w| w.float) {
                        d.grab = Some((id, [x, y]));
                        d.focus = Some(id);
                    }
                }
                Phase::Move => {
                    if let Some((_, [x, y])) = d.grab.filter(|(gid, _)| *gid == id) {
                        tx.instant();
                        d.move_float(id, x + drag.dx / w, y + drag.dy / h);
                    }
                }
                Phase::Up => d.grab = None,
            }
        })
}

/// Float, fullscreen and close for pointer users, on the window under the pointer.
fn controls(v: &V, g: &Geo, id: u32, ww: f32) -> El {
    let sz = (15.0 * g.k.max(0.85)).round();
    let pad = (g.border + 4.0 * g.k).round();
    let btn = |name: &'static str, icon: &'static Icon, help: &'static str, act: fn(&mut Desk, u32)| {
        el().key(format!("desk/win/{id}/{name}"))
            .size(sz, sz)
            .radius(3.0)
            .center()
            .cursor(Cursor::Pointer)
            .role("button")
            .label(help)
            .help(help)
            .live_fill(v.s.bus.app_key("darker_background").smooth(motion::COLOR))
            .child(rune::icon(icon, sz * 0.62).live_text_color(v.s.bus.app_key("foreground").smooth(motion::COLOR)))
            .on_press_tx(move |s: &mut State, tx: &mut Tx| {
                tx.motion(motion::SETTLE);
                act(&mut s.ui.desk, id);
            })
    };
    row()
        .absolute(ww - pad - 3.0 * sz - 2.0 * 3.0, pad)
        .gap(3.0)
        .child(btn("float", &ICON_MOVE, "Float or tile (Alt+T)", Desk::toggle_float))
        .child(btn("full", &ICON_MAXIMIZE, "Fullscreen (Alt+F)", Desk::toggle_full))
        .child(btn("close", &ICON_CLOSE, "Close (Alt+W)", Desk::close))
}

fn notification(v: &V, g: &Geo) -> El {
    let s = v.s;
    let k = g.k;
    let bm = Mock::tiny(10.0 * k.max(0.85), g.bar_h.max(20.0));
    link(
        el().live_fill(s.bus.app_key("background").smooth(motion::COLOR))
            .border(2.0, Color::TRANSPARENT)
            .live_border(s.bus.app_key("accent").smooth(motion::COLOR))
            .absolute(g.w - g.outer - 10.0 * k - 210.0 * k, g.bar_h + g.outer + 10.0 * k)
            .size(210.0 * k, 36.0 * k)
            .radius(g.round)
            .px(10.0)
            .center_y()
            .child(run(v, "Theme applied", Some(Role::Fg), &bm, false, false)),
        "accent",
    )
    // Keyed by theme, so each theme switch pops a fresh toast in, as applying a theme does.
    .key(format!("desk/toast/{}", s.snap.theme_name))
    .transition(pop_in(g))
    .motion(motion::SNAP)
}

/// Omarchy 4's Quattro bar in its stock layout: the menu mark and workspaces on the left, the
/// clock and weather in the middle, status widgets on the right. Each one opens what it opens on
/// the desktop. Colors come from the theme's `shell.toml` `[bar]`, else from the palette.
fn quattro_bar(v: &V, bar: &BarLook, g: &Geo) -> El {
    let d = &v.s.ui.desk;
    let h = g.bar_h;
    let size = (h * 0.42).round().max(4.0);
    let m = Mock::tiny(size, h);
    let paint = |e: El| ink(v, e, &bar.text);
    let label = |t: &str| paint(text(t.to_owned()).font(m.font));
    let glyph = (size * 1.15).round();
    let open = |e: El, key: &'static str, help: &'static str, p: Popup| {
        let on = d.popup == Some(p);
        let e = e.key(key).h(h).px(m.cell * 0.9).center().cursor(Cursor::Pointer).role("button").label(help).help(help);
        let e = if on { e.child(layer(v, &bar.text, 0.12).radius(2.0)) } else { e };
        e.on_press_tx(move |s: &mut State, tx: &mut Tx| {
            tx.motion(motion::SETTLE);
            s.ui.desk.toggle_popup(p);
        })
    };
    let mark = open(row().child(paint(rune::icon(&ICON_OMARCHY, glyph))), "desk/bar/menu", "Omarchy menu (Alt+Space)", Popup::Menu(Page::Root));
    let slot = (20.0 * h / 26.0).round();
    let mut spaces = row().items_center();
    for i in 1..=crate::desk::WORKSPACES {
        // The shown workspace wears its layout glyph (dwindle's square) instead of its number.
        let face = if i == d.ws {
            layer(v, &bar.text, 1.0).size(size * 0.62, size * 0.62).radius(1.0).pin(None, None, None, None)
        } else {
            label(&i.to_string()).opacity(if d.occupied(i) { 1.0 } else { 0.5 })
        };
        spaces = spaces.child(
            el().key(format!("desk/bar/ws/{i}"))
                .w(slot)
                .h(h)
                .center()
                .cursor(Cursor::Pointer)
                .role("button")
                .label(format!("Workspace {i}"))
                .help(format!("Workspace {i} (Alt+{i})"))
                .child(face)
                .on_press_tx(move |s: &mut State, tx: &mut Tx| {
                    tx.motion(motion::SETTLE);
                    s.ui.desk.go(i);
                }),
        );
    }
    let left = row().gap(m.cell * 0.6).items_center().child(mark).child(spaces);
    let center = row()
        .items_center()
        .child(open(row().child(label(&d.today().label())), "desk/bar/clock", "Calendar", Popup::Clock))
        .child(open(
            row().gap(m.cell * 0.6).items_center().child(paint(rune::icon(&ICON_SUN, glyph))).child(label("16°")),
            "desk/bar/weather",
            "Weather",
            Popup::Weather,
        ));
    let mut status = row().items_center();
    for (key, icon, help, p) in [
        ("desk/bar/bluetooth", &ICON_BLUETOOTH, "Bluetooth", Popup::Bluetooth),
        ("desk/bar/audio", &ICON_VOLUME, "Audio", Popup::Audio),
        ("desk/bar/network", &ICON_WIFI, "Network", Popup::Network),
        ("desk/bar/monitor", &ICON_MONITOR, "Display", Popup::Monitor),
        ("desk/bar/power", &ICON_POWER, "System menu (Alt+Escape)", Popup::Menu(Page::System)),
    ] {
        status = status.child(open(row().child(paint(rune::icon(icon, glyph))), key, help, p));
    }
    el().key("desk/bar")
        .h(h)
        .w_full()
        .child(linked_layer(v, &bar.background, bar.background_alpha))
        .child(
            row()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .px(m.cell * 1.2)
                .items_center()
                .child(row().w(0.0).grow(1.0).child(left))
                .child(center)
                .child(row().w(0.0).grow(1.0).justify_end().child(status)),
        )
}

/// What a click outside an open menu or popup lands on: it closes it. The menu dims the desktop
/// with its `scrim` like Quattro's.
fn scrim(v: &V, p: Popup) -> El {
    let e = el().key("desk/scrim").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).hit();
    let e = match p {
        Popup::Menu(_) => e.live_fill(v.s.bus.app_key("background").smooth(motion::COLOR)).opacity(0.5),
        _ => e,
    };
    e.on_press_tx(|s: &mut State, tx: &mut Tx| {
        tx.motion(motion::SNAP);
        s.ui.desk.popup = None;
    })
}

/// A Quattro card: the surface's background (with its alpha), a `2px` border and the desktop's
/// corner radius.
fn card(v: &V, g: &Geo, sl: &SurfaceLook, w: f32) -> El {
    let r = v.s.snap.desktop.rounding * g.ui * if v.s.ui.desk.gaps { 1.0 } else { 0.0 };
    let e = el().w(w).radius(r).clip_rounded(r).child(layer(v, &sl.background, sl.background_alpha));
    edge(v, e, &sl.border, sl.border_alpha, (2.0 * g.ui).max(1.0))
        .on_press_tx(|_: &mut State, _: &mut Tx| {})
        .transition(pop_in(g))
        .motion(motion::POPUP)
}

/// Quattro's `popIn`: a card fades in while it drops the last 4 px into place.
fn pop_in(g: &Geo) -> rune::Transition {
    rune::Transition::opacity().combined(rune::Transition::offset(0.0, -4.0 * g.ui.max(0.5)))
}

#[derive(Clone, Copy)]
enum Act {
    Go(Page),
    Launch(App),
    Lock,
    Themes,
    Wallpaper,
    Keymap,
    Close,
}

fn rows(page: Page) -> Vec<(&'static Icon, &'static str, Act)> {
    match page {
        Page::Root => vec![
            (&ICON_GRID, "Apps", Act::Go(Page::Apps)),
            (&ICON_PALETTE, "Appearance", Act::Go(Page::Appearance)),
            (&ICON_ZAP, "Trigger", Act::Close),
            (&ICON_SLIDERS, "Setup", Act::Close),
            (&ICON_DOWNLOAD, "Install", Act::Close),
            (&ICON_TRASH, "Remove", Act::Close),
            (&ICON_REFRESH, "Update", Act::Close),
            (&ICON_BOOK, "Learn", Act::Go(Page::Learn)),
            (&ICON_POWER, "System", Act::Go(Page::System)),
        ],
        Page::Apps => App::ALL.iter().map(|a| (app_icon(*a), a.label(), Act::Launch(*a))).collect(),
        Page::Appearance => vec![
            (&ICON_PALETTE, "Theme", Act::Themes),
            (&ICON_IMAGE, "Background", Act::Wallpaper),
            (&ICON_TEXT, "Font", Act::Close),
        ],
        Page::Learn => vec![
            (&ICON_KEYBOARD, "Keybindings", Act::Keymap),
            (&ICON_BOOK, "Omarchy", Act::Close),
            (&ICON_GLOBE, "Hyprland", Act::Close),
        ],
        Page::System => vec![
            (&ICON_INFO, "About", Act::Launch(App::About)),
            (&ICON_MONITOR, "Screensaver", Act::Close),
            (&ICON_LOCK, "Lock", Act::Lock),
            (&ICON_MOON, "Suspend", Act::Close),
            (&ICON_LOGOUT, "Logout", Act::Close),
            (&ICON_ROTATE, "Reboot", Act::Close),
            (&ICON_POWER, "Shutdown", Act::Close),
        ],
    }
}

fn app_icon(app: App) -> &'static Icon {
    match app {
        App::Terminal => &ICON_TERMINAL,
        App::Editor => &ICON_FILE,
        App::Activity => &ICON_ACTIVITY,
        App::Browser => &ICON_GLOBE,
        App::About => &ICON_INFO,
    }
}

fn title(page: Page) -> &'static str {
    match page {
        Page::Root => "Go",
        Page::Apps => "Apps",
        Page::Appearance => "Appearance",
        Page::Learn => "Learn",
        Page::System => "System",
    }
}

fn act(s: &mut State, tx: &mut Tx, a: Act) {
    tx.motion(motion::SETTLE);
    let d = &mut s.ui.desk;
    match a {
        Act::Go(p) => {
            d.popup = Some(Popup::Menu(p));
            d.row = 0;
        }
        Act::Launch(app) => d.launch(app),
        Act::Lock => {
            d.popup = None;
            d.locked = true;
        }
        Act::Themes => {
            d.popup = None;
            actions::toggle_overlay(s, Overlay::Themes);
        }
        Act::Wallpaper => {
            d.popup = None;
            actions::step_wallpaper(s, tx, 1);
        }
        Act::Keymap => {
            d.popup = None;
            actions::toggle_overlay(s, Overlay::Keymap);
        }
        Act::Close => d.popup = None,
    }
}

/// Runs the menu row the arrow keys are on, as Enter does in Quattro's menu.
pub fn activate_row(s: &mut State, tx: &mut Tx) -> bool {
    let Some(Popup::Menu(page)) = s.ui.desk.popup else { return false };
    let list = rows(page);
    let Some(&(_, _, a)) = list.get(s.ui.desk.row.min(list.len().saturating_sub(1))) else { return false };
    act(s, tx, a);
    true
}

pub fn menu_len(page: Page) -> usize {
    rows(page).len()
}

/// Omarchy's menu (`Super+Space`): a centred card titled by its page, one row per entry, the row
/// under the pointer marked in `selected-text` over `selected-background`.
fn menu(v: &V, g: &Geo, page: Page) -> El {
    let look = &v.s.snap.desktop.menu;
    let d = &v.s.ui.desk;
    let u = g.ui;
    let pad = 14.0 * u;
    let head_h = 30.0 * u;
    let row_h = 36.0 * u;
    let gap = 4.0 * u;
    let body = Mock::tiny(12.0 * u * 1.1, row_h);
    let head = Mock::tiny(14.0 * u * 1.1, head_h);
    let cw = (300.0 * u).min(g.w - 2.0 * g.outer);
    let list = rows(page);
    let room = g.h - 2.0 * (g.bar_h + g.outer);
    let fit = (((room - 2.0 * pad - head_h - gap) / (row_h + gap)).floor().max(1.0)) as usize;
    let shown = list.len().min(fit);
    let ch = 2.0 * pad + head_h + gap + shown as f32 * (row_h + gap) - gap;
    let mut header = row().h(head_h).w_full().gap(8.0 * u).items_center();
    if page != Page::Root {
        header = header.child(
            ink(v, rune::icon(&ICON_CHEVRON_LEFT, 16.0 * u), &look.text)
                .key("desk/menu/back")
                .cursor(Cursor::Pointer)
                .role("button")
                .label("Back")
                .on_press_tx(|s: &mut State, tx: &mut Tx| act(s, tx, Act::Go(Page::Root))),
        );
    }
    header = header.child(ink(v, text(title(page)).font(head.font), &look.text).opacity(0.7));
    let mut items = col().w_full().gap(gap);
    for (i, (icon, name, a)) in list.into_iter().take(shown).enumerate() {
        let on = i == d.row.min(shown.saturating_sub(1));
        let paint = if on { &look.highlight } else { &look.text };
        let mut r = el().key(format!("desk/menu/{}", name.to_ascii_lowercase())).h(row_h).w_full().cursor(Cursor::Pointer).role("menuitem").label(name);
        if on {
            r = r.child(layer(v, &look.text, 0.08).radius(g.round.min(4.0 * u)));
            r = r.child(layer(v, &look.highlight, 1.0).pin(Some(0.0), Some(9.0 * u), None, Some(9.0 * u)).w(4.0 * u).radius(2.0 * u));
        }
        let mut line = row()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .px(14.0 * u)
            .gap(10.0 * u)
            .items_center()
            .child(ink(v, rune::icon(icon, 18.0 * u), paint))
            .child(ink(v, text(name).font(body.font), paint))
            .child(el().grow(1.0));
        if let Act::Launch(app) = a
            && !app.chord().is_empty()
        {
            line = line.child(ink(v, text(app.chord().join(" ")).font(Mock::tiny(10.0 * u * 1.1, row_h).font), &look.text).opacity(0.5));
        }
        if matches!(a, Act::Go(_)) {
            line = line.child(ink(v, rune::icon(&ICON_CHEVRON_RIGHT, 14.0 * u), paint).opacity(0.6));
        }
        r = r
            .child(line)
            .on_hover_change(move |s: &mut State, inside: bool, tx: &mut Tx| {
                if inside {
                    tx.motion(motion::SNAP);
                    s.ui.desk.row = i;
                }
            })
            .on_press_tx(move |s: &mut State, tx: &mut Tx| act(s, tx, a));
        items = items.child(r);
    }
    let y = ((g.h - ch) / 2.0).max(g.bar_h + g.outer);
    card(v, g, look, cw)
        .key(format!("desk/menu/{}", title(page).to_ascii_lowercase()))
        .absolute((g.w - cw) / 2.0, y)
        .h(ch)
        .role("menu")
        .label(format!("Omarchy menu: {}", title(page)))
        .child(col().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).padding(pad).gap(gap).child(header).child(items))
}

/// A bar widget's popup card, hanging under the bar: centred for the clock and weather, at the
/// right edge for the status widgets.
fn panel(v: &V, g: &Geo, p: Popup) -> El {
    let look = &v.s.snap.desktop.popups;
    let u = g.ui;
    let pad = 16.0 * u;
    let line = 22.0 * u;
    let body = Mock::tiny(12.0 * u * 1.1, line);
    let big = Mock::tiny(28.0 * u * 1.1, 36.0 * u);
    let cw = 280.0 * u;
    let txt = |t: &str| ink(v, text(t.to_owned()).font(body.font), &look.text);
    let dim = |t: &str| txt(t).opacity(0.6);
    let hi = |t: &str| ink(v, text(t.to_owned()).font(body.font), &look.highlight);
    let heading = |t: &str, note: &str| row().h(line).w_full().items_center().child(txt(t)).child(el().grow(1.0)).child(dim(note));
    let item = |name: &str, note: &str, on: bool| {
        let r = el().h(line * 1.3).w_full();
        let r = if on { r.child(layer(v, &look.text, 0.08).radius(3.0 * u)) } else { r };
        r.child(
            row()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .px(8.0 * u)
                .items_center()
                .child(if on { hi(name) } else { txt(name) })
                .child(el().grow(1.0))
                .child(dim(note)),
        )
    };
    let slider = |pct: f32| {
        let track_w = cw - 2.0 * pad;
        el().h(6.0 * u).w(track_w).radius(3.0 * u).child(layer(v, &look.text, 0.15).radius(3.0 * u)).child(
            layer(v, &look.highlight, 1.0).pin(Some(0.0), Some(0.0), None, Some(0.0)).w(track_w * pct).radius(3.0 * u),
        )
    };
    let (name, content) = match p {
        Popup::Clock => {
            let today = v.s.ui.desk.today();
            let month = MONTHS[today.month.clamp(1, 12) as usize - 1];
            let mut c = col()
                .w_full()
                .gap(4.0 * u)
                .child(heading(&format!("{month} {}", today.year), &format!("W{}", today.iso_week())));
            let mut head = row().w_full();
            for dname in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
                head = head.child(el().grow(1.0).w(0.0).h(line).center().child(dim(dname)));
            }
            c = c.child(head);
            let len = today.month_len() as i32;
            // The grid's first cell is the Monday on or before the 1st.
            let mut day = 1 - today.month_starts() as i32;
            while day <= len {
                let mut wk = row().w_full();
                for _ in 0..7 {
                    let cell = el().grow(1.0).w(0.0).h(line).center();
                    wk = wk.child(if (1..=len).contains(&day) {
                        if day == today.day as i32 {
                            cell.child(layer(v, &look.highlight, 1.0).radius(line / 2.0)).child(ink(v, text(day.to_string()).font(body.font), &ShellColor::Key("background".into())))
                        } else {
                            cell.child(txt(&day.to_string()))
                        }
                    } else {
                        cell
                    });
                    day += 1;
                }
                c = c.child(wk);
            }
            ("clock", c)
        }
        Popup::Weather => (
            "weather",
            col()
                .w_full()
                .gap(6.0 * u)
                .child(
                    row()
                        .gap(10.0 * u)
                        .items_center()
                        .child(ink(v, rune::icon(&ICON_CLOUD_SUN, 30.0 * u), &look.highlight))
                        .child(ink(v, text("16°").font(big.font), &look.text))
                        .child(col().child(txt("Partly cloudy")).child(dim("Feels like 14° · Wind 9 km/h"))),
                )
                .child(item("Friday", "18° / 9°", false))
                .child(item("Saturday", "15° / 7°", false))
                .child(item("Sunday", "12° / 6°", false)),
        ),
        Popup::Audio => (
            "audio",
            col()
                .w_full()
                .gap(6.0 * u)
                .child(heading("Output", "72%"))
                .child(slider(0.72))
                .child(item("Speakers", "Built-in", false))
                .child(item("Studio Headphones", "USB", true))
                .child(heading("Input", "64%"))
                .child(slider(0.64)),
        ),
        Popup::Network => (
            "network",
            col()
                .w_full()
                .gap(4.0 * u)
                .child(heading("Wi-Fi", "On"))
                .child(item("Studio-6GHz", "Connected", true))
                .child(item("Omarchy-Lab", "WPA3", false))
                .child(item("Guest", "Open", false)),
        ),
        Popup::Bluetooth => (
            "bluetooth",
            col()
                .w_full()
                .gap(4.0 * u)
                .child(heading("Bluetooth", "On"))
                .child(item("Studio Headphones", "88%", true))
                .child(item("Keyboard", "Connected", false))
                .child(item("Mouse", "Paired", false)),
        ),
        Popup::Monitor => (
            "monitor",
            col()
                .w_full()
                .gap(6.0 * u)
                .child(heading("Brightness", "80%"))
                .child(slider(0.8))
                .child(item("Night light", "Off", false))
                .child(item("eDP-1", "2880×1920 · 1.75×", true)),
        ),
        Popup::Menu(_) => ("menu", col()),
    };
    let x = match p {
        Popup::Clock | Popup::Weather => (g.w - cw) / 2.0,
        _ => g.w - g.outer.max(6.0 * u) - cw,
    };
    card(v, g, look, cw)
        .key(format!("desk/popup/{name}"))
        .absolute(x, g.bar_h + g.outer.max(4.0 * u))
        .role("dialog")
        .label(name)
        .child(col().w_full().padding(pad).child(content))
}

/// Omarchy's lock screen: the wallpaper blurred, one password field in the middle wearing the
/// `[lock]` colors. Any click, Enter or Escape lets you back in.
fn lock(v: &V, g: &Geo) -> El {
    let look = &v.s.snap.desktop.lock;
    let u = g.ui;
    let (fw, fh) = (381.0 * u, 67.0 * u);
    let r = v.s.snap.desktop.rounding * u;
    let m = Mock::tiny(16.0 * 1.125 * u * 1.1, fh);
    let field = el()
        .key("desk/lock/field")
        .size(fw, fh)
        .radius(r)
        .clip_rounded(r)
        .child(layer(v, &look.background, look.background_alpha))
        .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).center().child(ink(v, text("Enter Password").font(m.font), &look.text).opacity(0.66)));
    let field = edge(v, field, &look.border, look.border_alpha, (3.0 * u).max(1.5));
    el().key("desk/lock")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .role("dialog")
        .label("Lock screen")
        .child(super::backdrop::still(v, 28.0 * g.px))
        .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).center().child(field))
        .hit()
        .cursor(Cursor::Pointer)
        .on_press_tx(|s: &mut State, tx: &mut Tx| {
            tx.motion(motion::SETTLE);
            s.ui.desk.locked = false;
        })
        .transition(rune::Transition::opacity())
        .motion(motion::SETTLE)
}

const LOGO_COLS: f32 = 54.0;
/// The glint's width, in logo columns.
const GLINT_COLS: f32 = 5.0;
/// One column every 25 ms, then a 4 s rest: 270 columns of travel a period.
const GLINT_PERIOD: f64 = 6.75;

/// Omarchy's About glint: a white band five columns wide sweeping the logo at one column every
/// 25 ms, each row two columns behind the one above, then resting for four seconds.
fn glint(row_i: usize, cell: f32, line: f32) -> El {
    let from = (-GLINT_COLS - 2.0 * row_i as f32) / GLINT_COLS;
    let to = from + (GLINT_PERIOD * 40.0) as f32 / GLINT_COLS;
    el().absolute(0.0, 0.0).size(GLINT_COLS * cell, line).fill(Color::WHITE).looping(rune::LoopSpec {
        delay: 0.35,
        ..rune::LoopSpec::slide(GLINT_PERIOD, [from, 0.0], [to, 0.0]).easing(rune::Easing::LINEAR).fps(40.0)
    })
}

/// `omarchy-launch-about`: fastfetch with Omarchy's block logo in green beside its Hardware,
/// Software and Age boxes, keys in green, blue and magenta, frames in bright black.
fn about(v: &V, m: &Mock, [w, h]: [f32; 2]) -> El {
    const COLS: f32 = 2.0 + 54.0 + 6.0 + 54.0;
    const ROWS: f32 = 2.0 + 26.0 + 1.0;
    let pad = m.pad;
    let size = m.font.size.min((w - 2.0 * pad) / COLS / 0.6).min((h - 2.0 * pad) / ROWS / 1.12).max(2.0);
    let line = (size * 1.12).max(2.5);
    let a = Mock::tiny(size, line);
    let cell = a.cell;

    let mut logo = col().pt(2.0 * line).pl(2.0 * cell).pr(6.0 * cell);
    let gap_fill = || el().live_fill(v.s.bus.app_key("background").smooth(motion::COLOR));
    for (r, text_row) in ABOUT_LOGO.iter().enumerate() {
        // A stencil: the green under the whole row, the glint sliding across it, and the gaps
        // painted back in the window's background, so the glint lights only the blocks.
        let mut stencil = row()
            .h(line)
            .w(LOGO_COLS * cell)
            .clip_rounded(0.0)
            .child(block(v, "green").border(0.0, Color::TRANSPARENT).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)))
            .child(glint(r, cell, line));
        let mut chars = text_row.chars().peekable();
        while let Some(c) = chars.next() {
            let mut n = 1.0;
            while chars.peek() == Some(&c) {
                chars.next();
                n += 1.0;
            }
            stencil = stencil.child(if c == '█' { el().size(n * cell, line) } else { gap_fill().size(n * cell, line) });
        }
        logo = logo.child(stencil);
    }

    let frame = |t: &str| run(v, t, Some(Role::Muted), &a, false, false);
    let entry = |key: &str, role: Role, value: El| {
        row().h(line).child(el().w(13.0 * cell).child(run(v, key, Some(role), &a, false, false))).child(value)
    };
    let val = |t: &str| run(v, t, None, &a, false, false);
    let theme = v.s.snap.theme_name.clone();
    let mut dots = row().h(line).child(val(&format!("{theme} ")));
    for role in [Role::Fg, Role::Fg, Role::Cyan, Role::Magenta, Role::Blue, Role::Yellow, Role::Green, Role::Red] {
        dots = dots.child(run(v, "●", Some(role), &a, false, false));
    }
    let boxes = col()
        .pt(2.0 * line)
        .child(frame("┌──────────────────────Hardware──────────────────────┐"))
        .child(entry("PC", Role::Green, val("Framework Laptop 13")))
        .child(entry("│ ├ CPU", Role::Green, val("AMD Ryzen 7 7840U (16)")))
        .child(entry("│ ├ GPU", Role::Green, val("Radeon 780M")))
        .child(entry("│ ├ Display", Role::Green, val("2880x1920 @ 120 Hz")))
        .child(entry("│ ├ Disk", Role::Green, val("412 GiB / 1.0 TiB")))
        .child(entry("└ └ Memory", Role::Green, val("11.4 GiB / 32 GiB")))
        .child(frame("└────────────────────────────────────────────────────┘"))
        .child(el().h(line))
        .child(frame("┌──────────────────────Software──────────────────────┐"))
        .child(entry("OS", Role::Blue, val("Omarchy 4.6")))
        .child(entry("│ ├ Kernel", Role::Blue, val("Linux 6.18")))
        .child(entry("│ ├ WM", Role::Blue, val("Hyprland")))
        .child(entry("DE", Role::Blue, val("Quattro")))
        .child(entry("│ ├ Packages", Role::Blue, val("1204 (pacman)")))
        .child(entry("│ ├ Theme", Role::Blue, dots))
        .child(frame("└────────────────────────────────────────────────────┘"))
        .child(el().h(line))
        .child(frame("┌────────────────Age / Uptime / Update───────────────┐"))
        .child(entry("OS Age", Role::Magenta, val("214 days")))
        .child(entry("Uptime", Role::Magenta, val("3 hours, 12 mins")))
        .child(entry("Update", Role::Magenta, val("2 days ago")))
        .child(frame("└────────────────────────────────────────────────────┘"));
    previews::surface(v, "background").w_full().h_full().center().clip_rounded(0.0).child(row().child(logo).child(boxes))
}
