//! Draws [`crate::backdrop::Backdrop`]: the still, the slanted cut opening a new still over the
//! old one, and an intro or loop clip with the outgoing background covering it until its first
//! frame.

use rune::{El, SurfaceFit, el};

use crate::{
    backdrop::{Kind, Phase, cut_span},
    motion,
};

use super::V;

fn full() -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

/// A still filling its box, or the theme's darkest surface while it decodes.
fn picture(v: &V, path: &str, e: El) -> El {
    let s = v.s;
    match s.images.walls.get(path) {
        Some(px) => e.pixels_fit(px, SurfaceFit::Fill),
        None => e.live_fill(s.bus.app_key("darker_background").smooth(motion::COLOR)),
    }
}

/// The still the desktop shows or is opening onto, softened by `blur` (the lock screen's).
pub fn still(v: &V, blur: f32) -> El {
    let e = picture(v, &v.s.backdrop.shown, full());
    if blur > 0.0 { e.blur(blur) } else { e }
}

pub fn backdrop(v: &V, [w, h]: [f32; 2]) -> El {
    let b = &v.s.backdrop;
    let base = el().key("desk/backdrop").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).clip_rounded(0.0);
    match &b.phase {
        Phase::Still => base.child(still(v, 0.0)),
        // A few milliseconds while the clips are looked up: keep showing what was there.
        Phase::Finding { from } if !from.is_empty() => base.child(picture(v, from, full())),
        Phase::Finding { .. } => base.child(still(v, 0.0)),
        Phase::Cut { from, .. } => base.child(picture(v, from, full())).child(cut(v, &b.shown, b.progress, w, h)),
        Phase::Clip { kind, cover, playing } => {
            let mut e = base.child(still(v, 0.0));
            if *playing {
                e = e.child(
                    full()
                        .key(match kind {
                            Kind::Intro => "desk/backdrop/intro",
                            Kind::Loop => "desk/backdrop/loop",
                        })
                        .pixels_fit(&b.frames, SurfaceFit::Fill)
                        .transition(rune::Transition::opacity())
                        .motion(motion::COVER),
                );
            }
            match cover {
                Some(from) if !*playing => e.child(
                    picture(v, from, full().key("desk/backdrop/cover")).transition(rune::Transition::opacity()).motion(motion::COVER),
                ),
                _ => e,
            }
        }
    }
}

/// `Background.qml`'s reveal mask, drawn as thin rows of the incoming still, each clipped to the
/// band the slanted cut has opened across it.
fn cut(v: &V, path: &str, progress: f32, w: f32, h: f32) -> El {
    let rows = (h / 3.0).ceil().clamp(8.0, 320.0) as usize;
    let sh = h / rows as f32;
    let mut out = full().key("desk/backdrop/cut");
    for i in 0..rows {
        let y = i as f32 * sh;
        let [l, r] = cut_span(progress, w, h, y + sh / 2.0);
        if r - l < 0.5 {
            continue;
        }
        out = out.child(
            el().absolute(l, y)
                .size(r - l, sh + 0.5)
                .clip_rounded(0.0)
                .child(picture(v, path, el().absolute(-l, -y).size(w, h))),
        );
    }
    out
}
