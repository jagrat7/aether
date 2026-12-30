use std::time::Duration;

use rune::{Color, Cursor, El, TextStyle, Tx, col, el, row, text};

use crate::{
    actions,
    bus::Bus,
    color_math::get,
    motion,
    preview_data::{BTOP_METERS, BTOP_PROCS, CodeRow, GitSign, Role, Seg, TermRow, cpu_bars},
    state::State,
    tokens::mock_mono,
};

use super::V;

#[derive(Clone, Copy)]
pub struct Mock {
    pub font: TextStyle,
    pub line: f32,
    pub pad: f32,
    pub cell: f32,
}

impl Mock {
    pub fn tiny(size: f32, line: f32) -> Mock {
        Mock { font: mock_mono(size, line), line, pad: 4.0, cell: size * 0.6 }
    }
}

fn ring_a(v: &V) -> Color {
    v.st.ring_a
}

pub fn link(e: El, key: &'static str) -> El {
    e.hover_group_shared(format!("key:{key}"))
        .hover_delays(Duration::from_millis(60), Duration::ZERO)
        .on_hover_change(move |s: &mut State, on: bool, tx: &mut Tx| {
            tx.motion(motion::SNAP);
            actions::hover_key(s, if on { Some(key) } else { None });
        })
        .on_press_tx(move |s: &mut State, tx: &mut Tx| actions::press_deck_key(s, tx, key))
        .cursor(Cursor::Pointer)
}

fn role_live(bus: &Bus, role: Role) -> &rune::Live<Color> {
    match role {
        Role::Punct => &bus.punct,
        r => bus.app_key(r.palette_key().unwrap_or("foreground")),
    }
}

pub fn run(v: &V, t: &str, role: Option<Role>, m: &Mock, bold: bool, italic: bool) -> El {
    let mut font = m.font;
    if bold {
        font.weight = 700.0;
    }
    if italic {
        font = font.italic();
    }
    let role = role.unwrap_or(Role::Fg);
    let e = text(t.to_owned())
        .font(font)
        .live_text_color(role_live(&v.s.bus, role).smooth(motion::COLOR))
        .border_sides([0.0, 0.0, 1.0, 0.0], Color::TRANSPARENT)
        .group_border(ring_a(v));
    match role.palette_key() {
        Some(k) => link(e, crate::bus::canonical(k).unwrap_or("foreground")),
        None => e,
    }
}

pub fn block(v: &V, key: &'static str) -> El {
    link(
        el().live_fill(v.s.bus.app_key(key).smooth(motion::COLOR)).border(1.0, Color::TRANSPARENT).group_border(ring_a(v)),
        key,
    )
}

pub fn segs(v: &V, segs: &[Seg], m: &Mock) -> El {
    let mut r = row().h(m.line).items_center();
    for s in segs {
        r = r.child(run(v, s.text, s.role, m, s.bold, s.italic));
    }
    r
}

fn prompt(v: &V, m: &Mock, dirty: bool) -> El {
    let mut r = row()
        .h(m.line)
        .items_center()
        .child(run(v, "~/aether", Some(Role::Blue), m, true, false))
        .child(run(v, " main", Some(Role::Magenta), m, false, false));
    if dirty {
        r = r.child(run(v, "*", Some(Role::Yellow), m, false, false));
    }
    r.child(run(v, " ❯ ", Some(Role::Green), m, true, false))
}

pub fn term_row(v: &V, r: &TermRow, m: &Mock) -> El {
    match r {
        TermRow::Blank => el().h(m.line),
        TermRow::Prompt { dirty, cmd } => prompt(v, m, *dirty).child(run(v, cmd, None, m, false, false)),
        TermRow::Cursor { dirty } => prompt(v, m, *dirty).child(block(v, "cursor").size(m.cell, m.line - 2.0)),
        TermRow::Text(s) => segs(v, s, m),
    }
}

pub fn surface(v: &V, key: &'static str) -> El {
    link(el().live_fill(v.s.bus.app_key(key).smooth(motion::COLOR)), key)
}

fn term_row_h(_: &TermRow, m: &Mock) -> f32 {
    m.line
}

pub fn terminal(v: &V, rows: &[TermRow], m: &Mock, h: f32) -> El {
    let mut body = col().padding(m.pad).w_full().h_full().clip_rounded(0.0);
    let mut room = h - 2.0 * m.pad;
    for r in rows {
        room -= term_row_h(r, m);
        if room < 0.0 {
            break;
        }
        body = body.child(term_row(v, r, m));
    }
    surface(v, "background").w_full().h_full().child(body)
}

pub fn code_row(v: &V, i: usize, r: &CodeRow, m: &Mock, cursor_row: usize, gutter: f32) -> El {
    let num_key = if i == cursor_row { Role::Yellow } else { Role::Muted };
    let sign = match r.sign {
        Some(GitSign::Add) => block(v, "green").size(2.0, m.line - 2.0),
        Some(GitSign::Change) => block(v, "blue").size(2.0, m.line - 2.0),
        None => el().size(2.0, m.line - 2.0),
    };
    let mut line = row()
        .h(m.line)
        .w_full()
        .items_center()
        .gap(4.0)
        .child(sign)
        .child(row().w(gutter).justify_end().child(run(v, &format!("{}", i + 1), Some(num_key), m, false, false)))
        .child(el().w(m.cell * 0.5));
    if i == cursor_row {
        line = line.live_fill(v.s.bus.cursorline.smooth(motion::COLOR));
        let mut code = row().items_center();
        let mut placed = false;
        for s in r.segs {
            if !placed && s.text.trim().is_empty() {
                code = code.child(run(v, s.text, s.role, m, s.bold, s.italic));
                continue;
            }
            if !placed {
                code = code.child(block(v, "cursor").size(m.cell, m.line - 2.0));
                placed = true;
                let rest: String = s.text.chars().skip(1).collect();
                code = code.child(run(v, &rest, s.role, m, s.bold, s.italic));
            } else {
                code = code.child(run(v, s.text, s.role, m, s.bold, s.italic));
            }
        }
        if !placed {
            code = code.child(block(v, "cursor").size(m.cell, m.line - 2.0));
        }
        line.child(code)
    } else {
        line.child(segs(v, r.segs, m))
    }
}

pub fn neovim(v: &V, rows: &[CodeRow], cursor_row: usize, m: &Mock, h: f32) -> El {
    let gutter = m.cell * 2.0;
    let fit = ((h - m.line - 2.0 - m.pad * 0.6) / m.line).floor().max(0.0) as usize;
    let mut buf = col().w_full().grow(1.0).min_h(0.0).pt(m.pad * 0.6).clip_rounded(0.0);
    for (i, r) in rows.iter().enumerate().take(fit) {
        buf = buf.child(code_row(v, i, r, m, cursor_row, gutter));
    }
    let status = surface(v, "dark_background")
        .h(m.line + 2.0)
        .w_full()
        .items_center()
        .gap(m.cell)
        .child(
            surface(v, "accent")
                .h_full()
                .px(m.cell)
                .items_center()
                .child(run(v, "NORMAL", Some(Role::Bg), m, true, false)),
        )
        .child(run(v, "init.lua", Some(Role::Fg), m, false, false))
        .child(el().grow(1.0))
        .child(run(v, "lua", Some(Role::Muted), m, false, false).mr(m.cell));
    surface(v, "background").w_full().h_full().child(col().w_full().h_full().child(buf).child(status))
}

/// The color an app gets for `key`: the stage app's own override, else the theme's.
pub fn app_hex(v: &V, key: &str) -> String {
    let s = v.s;
    s.ui.stage_app
        .and_then(|a| s.snap.app_overrides.get(a))
        .and_then(|o| o.get(key).cloned())
        .unwrap_or_else(|| get(&s.snap.colors, key).to_owned())
}

/// btop's CPU graph: `cpu_start` (cyan) at the floor through `cpu_mid` (blue) to `cpu_end`
/// (magenta) at the top, colored by height like btop's rows. The ramp is stacked bands of live
/// colors, each a blend of two stops by opacity, so it follows drags and peeks like every other
/// swatch; background-colored covers above each bar and in the gaps carve out the bars.
fn cpu_graph(v: &V, n: usize, h: f32) -> El {
    const BANDS: usize = 8;
    let live = |key: &'static str| v.s.bus.app_key(key).smooth(motion::COLOR);
    let mut ramp = col().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    for i in (0..BANDS).rev() {
        let t = (i as f32 + 0.5) / BANDS as f32;
        let (lo, hi, mix) = if t < 0.5 { ("cyan", "blue", t / 0.5) } else { ("blue", "magenta", (t - 0.5) / 0.5) };
        ramp = ramp.child(
            el().w_full().grow(1.0).live_fill(live(lo)).child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).live_fill(live(hi)).opacity(mix)),
        );
    }
    let cover = |e: El| e.live_fill(live("background"));
    let mut bars = row().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    for (i, pct) in cpu_bars(n, v.s.ui.desk.tick).into_iter().enumerate() {
        if i > 0 {
            bars = bars.child(cover(el().w(1.0).h_full()));
        }
        bars = bars.child(cover(el().w(3.0).h((h * (1.0 - pct)).min(h - 1.0))));
    }
    let width = n as f32 * 4.0 - 1.0;
    link(el().w(width).h(h).child(ramp).child(bars.child(cover(el().grow(1.0).h_full()))), "blue")
}

/// btop as Omarchy's `btop.theme` template dresses it: magenta, green and accent box outlines, a
/// cyan to blue to magenta CPU graph colored by height, meters over a selection track, and the
/// selected process in accent on selection.
pub fn btop(v: &V, m: &Mock, [w, h]: [f32; 2]) -> El {
    let outline = |e: El, key: &'static str| e.border(1.0, Color::TRANSPARENT).live_border(v.s.bus.app_key(key).smooth(motion::COLOR));
    let title = |t: &str| run(v, t, Some(Role::Fg), m, true, false);
    let bars_n = ((w - 16.0) / 4.0).max(4.0) as usize;
    let bar_h = (h * 0.42 - m.line - 10.0).max(8.0);
    let cpu = cpu_graph(v, bars_n.min(48), bar_h);
    let cpu = outline(col().padding(4.0).gap(2.0).w_full(), "magenta").child(title("cpu")).child(cpu);
    let mut mem = outline(col().padding(4.0).gap(2.0).w_full(), "green").child(title("mem"));
    for meter in BTOP_METERS {
        let track_w = (w * 0.5).max(20.0);
        // Memory drifts a point or two between samples, as it does on a live btop.
        let drift = (v.s.ui.desk.tick % 3) as f32 * 0.01;
        let mut seg = row().w(track_w * (meter.pct + drift).min(1.0)).h_full();
        for r in meter.roles {
            seg = seg.child(block(v, r.palette_key().unwrap_or("green")).grow(1.0).h_full());
        }
        let track = link(row().w(track_w).h(m.line * 0.45).live_fill(v.s.bus.app_key("selection").smooth(motion::COLOR)), "selection");
        mem = mem.child(
            row()
                .h(m.line)
                .gap(m.cell)
                .items_center()
                .child(run(v, meter.label, Some(Role::Muted), m, false, false))
                .child(track.child(seg)),
        );
    }
    let inner_h = h - 6.0;
    let cpu_h = 8.0 + m.line + 2.0 + bar_h;
    let mem_h = 8.0 + m.line + BTOP_METERS.len() as f32 * (m.line + 2.0);
    let proc_room = inner_h - cpu_h - mem_h - 6.0 - 8.0 - m.line;
    let proc_rows = (proc_room / m.line).floor().max(0.0) as usize;
    let body = col().w_full().h_full().padding(3.0).gap(3.0).clip_rounded(0.0).child(cpu).child(mem);
    if proc_rows < 2 {
        return surface(v, "background").w_full().h_full().child(body);
    }
    let mut procs = outline(col().padding(4.0).w_full().grow(1.0).min_h(0.0), "accent").child(title("proc"));
    for (pid, name, cpu, sel) in BTOP_PROCS.iter().take(proc_rows) {
        let r = row().h(m.line).w_full().gap(m.cell).items_center();
        let (r, ink) = if *sel {
            (link(r.live_fill(v.s.bus.app_key("selection").smooth(motion::COLOR)), "selection"), Role::Accent)
        } else {
            (r, Role::Fg)
        };
        procs = procs.child(
            r.child(run(v, pid, Some(ink), m, false, false))
                .child(run(v, name, Some(ink), m, false, false))
                .child(el().grow(1.0))
                .child(run(v, cpu, Some(ink), m, false, false)),
        );
    }
    surface(v, "background").w_full().h_full().child(body.child(procs))
}
