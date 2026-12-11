use rune::{Key, KeyEvent, Tx};

use crate::{
    actions,
    desk::{App, Dir, Page, Popup},
    motion,
    state::{Overlay, Peek, PeekBy, State, Target, Tool},
    view::desk::{activate_row, menu_len},
};

fn open(s: &mut State, tx: &mut Tx, overlay: Overlay) {
    tx.motion(motion::SETTLE);
    actions::toggle_overlay(s, overlay);
}

fn zoom(s: &mut State, z: f32) {
    s.ui.zoom = ((z * 10.0).round() / 10.0).clamp(0.8, 1.5);
    let z = s.ui.zoom;
    s.editor.lock().update_session_meta(|m| m.zoom = Some(z));
}

fn command(s: &mut State, c: char, shift: bool, tx: &mut Tx) -> bool {
    let typing = tx.text_focused();
    match c {
        's' => actions::save(s, tx, false),
        'z' if !typing => {
            if shift {
                actions::redo(s, tx)
            } else {
                actions::undo(s, tx)
            }
        }
        'y' if !typing => actions::redo(s, tx),
        'r' if shift => actions::revert_to_disk(s, tx),
        'o' => open(s, tx, Overlay::Themes),
        'l' => {
            tx.motion(motion::SNAP);
            actions::toggle_live(s, tx)
        }
        'k' => open(s, tx, Overlay::Keymap),
        'c' if !typing => {
            let Target::Key(key) = s.ui.target else { return false };
            actions::copy_hex(s, tx, key);
        }
        '=' | '+' => zoom(s, s.ui.zoom + 0.1),
        '-' => zoom(s, s.ui.zoom - 0.1),
        '0' => zoom(s, 1.0),
        _ => return false,
    }
    true
}

pub fn on_key(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    if let Key::Command(c) = &e.key {
        return command(s, *c, e.mods.shift, tx);
    }
    if e.key == Key::Enter && e.mods.cmd {
        actions::save(s, tx, true);
        return true;
    }
    if desk_key(s, e, tx) {
        return true;
    }
    if e.key == Key::Escape {
        if s.ui.dragging.is_some() {
            return false;
        }
        if s.ui.open.is_some() {
            tx.motion(motion::SNAP);
            s.ui.open = None;
            return true;
        }
        return false;
    }
    if tx.text_focused() || e.mods.cmd || e.mods.alt {
        return false;
    }
    let Key::Text(t) = &e.key else { return false };
    match t.as_str() {
        " " => {
            if matches!(s.ui.peek, Peek::Idle) && s.ui.compare != s.snap.active_variant {
                let name = s.ui.compare.clone();
                actions::peek_show(s, tx, name, PeekBy::Space);
            }
        }
        "d" | "D" => {
            tx.motion(motion::SETTLE);
            actions::set_tool(s, Tool::Shift)
        }
        "c" | "C" => {
            tx.motion(motion::SETTLE);
            actions::set_tool(s, Tool::Color)
        }
        "l" | "L" => {
            let Target::Key(key) = s.ui.target else { return false };
            actions::toggle_lock(s, tx, key);
        }
        "w" | "W" => actions::open_wallpaper(s, tx),
        "[" => actions::step_wallpaper(s, tx, -1),
        "]" => actions::step_wallpaper(s, tx, 1),
        "a" | "A" => open(s, tx, Overlay::Audit),
        "?" => open(s, tx, Overlay::Keymap),
        _ => return false,
    }
    true
}

/// The stage desktop's keys, while it is on stage: Omarchy's Super bindings with Alt standing in
/// for Super (Hyprland keeps Super), arrows and Enter in an open menu, and any key at the lock.
fn desk_key(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    if s.ui.stage_app.is_some() || s.ui.open.is_some() || tx.text_focused() {
        return false;
    }
    let m = e.mods;
    if s.ui.desk.locked {
        if matches!(e.key, Key::Enter | Key::Escape) {
            tx.motion(motion::SETTLE);
            s.ui.desk.locked = false;
            return true;
        }
        return false;
    }
    if !m.alt || m.cmd {
        let d = &mut s.ui.desk;
        let Some(popup) = d.popup else { return false };
        tx.motion(motion::SNAP);
        match (&e.key, popup) {
            (Key::Escape, _) => {
                d.back();
            }
            (Key::Down, Popup::Menu(page)) => d.row = (d.row + 1).min(menu_len(page).saturating_sub(1)),
            (Key::Up, Popup::Menu(_)) => d.row = d.row.saturating_sub(1),
            (Key::Enter, Popup::Menu(_)) => return activate_row(s, tx),
            _ => return false,
        }
        return true;
    }
    let d = &mut s.ui.desk;
    let focused = d.focused();
    tx.motion(motion::SETTLE);
    match &e.key {
        Key::Enter => d.launch(if m.shift { App::Browser } else { App::Terminal }),
        Key::Escape => d.toggle_popup(Popup::Menu(Page::System)),
        Key::Backspace if m.shift => d.gaps = !d.gaps,
        Key::Backspace => focused.into_iter().for_each(|id| d.toggle_clear(id)),
        Key::Left => d.focus_toward(Dir::Left),
        Key::Right => d.focus_toward(Dir::Right),
        Key::Up => d.focus_toward(Dir::Up),
        Key::Down => d.focus_toward(Dir::Down),
        Key::Text(t) => {
            let Some(c) = t.chars().next().map(|c| c.to_ascii_lowercase()) else { return false };
            // Shift turns the number row into symbols on most layouts.
            let shifted_digit = "!@#$%".find(c).map(|i| i as u8 + 1);
            match (c, m.shift) {
                ('b', true) => d.launch(App::Browser),
                ('t', true) => d.launch(App::Activity),
                ('n', true) => d.launch(App::Editor),
                ('t', false) => focused.into_iter().for_each(|id| d.toggle_float(id)),
                ('f', false) => focused.into_iter().for_each(|id| d.toggle_full(id)),
                ('w' | 'q', false) => focused.into_iter().for_each(|id| d.close(id)),
                ('j', false) => d.flip = !d.flip,
                (' ', false) => d.toggle_popup(Popup::Menu(Page::Root)),
                (' ', true) => d.bar = !d.bar,
                ('1'..='5', false) => d.go(c as u8 - b'0'),
                ('1'..='5', true) => d.move_to(c as u8 - b'0'),
                _ => match shifted_digit {
                    Some(n) => d.move_to(n),
                    None => return false,
                },
            }
        }
        _ => return false,
    }
    true
}

pub fn on_key_up(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    if matches!(&e.key, Key::Text(t) if t == " ") && matches!(s.ui.peek, Peek::Showing { by: PeekBy::Space, .. }) {
        actions::peek_end(s, tx);
        return true;
    }
    false
}
