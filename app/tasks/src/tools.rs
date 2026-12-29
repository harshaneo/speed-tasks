//! The top of the window: the band with the name of the page, and below it the signposts and the field for finding.

use crate::draw::{CROSS, PLAIN, Scene, TALL};
use crate::drawings::sign;
use crate::state::State;
use crate::{Act, NARROW, finds_here};
use speed_window::{Rect, Role, Thing, rect, wide};

const KEY: &str = "M84 32L428 32A52 52 0 0 1 480 84L480 428A52 52 0 0 1 428 480L180 480A52 52 0 0 1 128 428L128 288A32 32 0 0 0 96 256L84 256A52 52 0 0 1 32 204L32 84A52 52 0 0 1 84 32Z";
/// What beats on our key.
const PULSE: &str = "M176 232L252 232L292 128L348 352L380 280L436 280L436 326L410 326L342 440L286 256L280 278L176 278Z";
const GLASS: &str = "M1 9.5a8.5 8.5 0 1 1 17 0a8.5 8.5 0 1 1-17 0zM4.6 9.5a4.9 4.9 0 1 0 9.8 0a4.9 4.9 0 1 0-9.8 0zM14 16.6L16.6 14L23.2 20.6L20.6 23.2z";

pub const BAND: f32 = 48.0;
const AIR: f32 = 10.0;
const SIDE: f32 = 16.0;

/// Draws all of it, and gives how tall it is.
pub fn draw(s: &mut Scene, state: &State, w: f32, maximised: bool) -> f32 {
    let narrow = w <= NARROW;
    let tall = BAND + AIR * 2.0 + TALL;
    s.p.fill(rect(0.0, 0.0, w, BAND), s.c.band);
    s.p.fill(rect(0.0, BAND, w, tall - BAND), s.c.dim);
    s.pen = s.c.on_band;
    band(s, state, w, maximised);
    let y = BAND + AIR;
    let mut x = SIDE;
    for (act, name, wide, on) in [(Act::Back, "Back", 92.0, !state.back.is_empty()), (Act::Forward, "Forward", 112.0, !state.ahead.is_empty())] {
        if narrow && act == Act::Forward {
            continue;
        }
        signpost(s, rect(x, y, wide, TALL), act, name, on);
        x += wide + 8.0;
    }
    x += 12.0;
    let right = w - SIDE;
    let most = if narrow { right - x } else { 420f32.min(right - x) };
    find(s, state, rect(right - most, y, most, TALL));
    // One sentence between them says what the PC is doing.
    let room = right - most - 24.0 - x;
    if room > 160.0 && state.page != crate::Page::Now {
        let words = s.p.words(&wide(&crate::pages::now::sentence(state)), PLAIN, Some((room, 1)));
        s.p.write(&words, x, y + (TALL - words.h) / 2.0, s.c.on_band);
    }
    tall
}

fn band(s: &mut Scene, state: &State, w: f32, maximised: bool) {
    let (key, view) = (rect(SIDE, (BAND - 26.0) / 2.0, 26.0, 26.0), rect(0.0, 0.0, 512.0, 512.0));
    s.p.shape(KEY, view, key, false, if s.c.edges { s.c.ink } else { s.c.sign });
    s.p.shape(PULSE, view, key, false, if s.c.edges { s.c.band } else { s.c.hand });
    for (i, act) in [Act::Close, Act::Maximise, Act::Minimise].into_iter().enumerate() {
        let spot = rect(w - 6.0 - 44.0 * (i + 1) as f32, 0.0, 44.0, BAND);
        let (x, y) = (spot.x + 13.0, (BAND - 18.0) / 2.0);
        let ink = if s.over == Some(act) {
            s.p.fill(rect(spot.x, 0.0, 44.0, BAND), s.c.on_band);
            s.c.band
        } else {
            s.c.on_band
        };
        match act {
            Act::Close => s.p.shape(CROSS, rect(0.0, 0.0, 20.0, 20.0), rect(x, y, 18.0, 18.0), false, ink),
            Act::Maximise => s.p.frame(rect(x + 3.0, y + 3.0, 12.0, 12.0), 2.0, ink),
            _ => s.p.line(x + 3.0, y + 10.0, 12.0, 2.0, ink),
        }
        let r = if act == Act::Close { Rect { w: 50.0, ..spot } } else { spot };
        s.spot(r, act);
        s.hear_button(r, act, match act { Act::Close => "Close", Act::Maximise if maximised => "Smaller", Act::Maximise => "Maximise", _ => "Minimise" }.into(), false);
    }
    let mut right = w - 6.0 - 44.0 * 3.0 - 12.0;
    if !s.c.edges {
        right -= s.width("Look");
        s.button(right, 0.0, BAND, "Look", Act::Looks, false, 200.0);
        right -= 27.0;
        s.sign(sign::LOOKS, right, (BAND - 20.0) / 2.0, 20.0, false);
        s.spot(rect(right, 0.0, 27.0, BAND), Act::Looks);
        right -= 20.0;
    }
    // Where you are stands on the row below, as an open tab does.
    let from = SIDE + 26.0 + 20.0;
    let name = state.page.name();
    let words = s.p.words(&wide(name), PLAIN, Some(((right - from - 60.0).max(40.0), 1)));
    let r = rect(from, BAND - TALL, words.w + 62.0, TALL);
    s.p.fill(r, s.c.dim);
    if s.c.edges {
        s.p.frame(r, 2.0, s.c.ink);
    }
    s.shape64(state.page.drawing(), r.x + 12.0, r.y + 10.0, 24.0);
    s.p.write(&words, r.x + 45.0, r.y + (TALL - words.h) / 2.0, s.c.on_band);
}

/// Its shape already says which way it goes. Yellow if it leads anywhere.
fn signpost(s: &mut Scene, r: Rect, act: Act, name: &str, on: bool) {
    const POINT: f32 = 20.0;
    let by = if !on || s.over != Some(act) { 0.0 } else if s.is_pressed(act) { 1.0 } else { 3.0 };
    let back = act == Act::Back;
    let (x, y) = (if back { r.x - by } else { r.x + by }, r.y);
    let (right, bottom, middle) = (x + r.w, y + r.h, y + r.h / 2.0);
    let (points, left) = if back { ([[x, middle], [x + POINT, y], [right, y], [right, bottom], [x + POINT, bottom]], SIDE) } else { ([[x, y], [right - POINT, y], [right, middle], [right - POINT, bottom], [x, bottom]], -SIDE) };
    let ink = if on { s.c.sign_ink } else { s.c.on_band };
    s.p.patch(&points, if on { s.c.sign } else { s.c.band });
    let words = s.p.words(&wide(name), PLAIN, None);
    let at = (x + (r.w + left - words.w) / 2.0, y + (r.h - words.h) / 2.0);
    s.p.write(&words, at.0, at.1, ink);
    if s.focus == Some(act) {
        s.p.line(at.0, at.1 + words.baseline + 7.0, words.w, 3.0, ink);
    }
    s.spot(r, act);
    s.hear_button(r, act, if on { name.into() } else { format!("{name}, nothing there") }, false);
}

fn find(s: &mut Scene, state: &State, r: Rect) {
    s.p.fill(r, s.c.paper);
    let paper = s.c.on_paper();
    let page = std::mem::replace(&mut s.c, paper);
    if s.c.edges {
        s.p.frame(r, 2.0, s.c.ink);
    }
    s.p.shape(GLASS, rect(0.0, 0.0, 24.0, 24.0), rect(r.x + 13.0, r.y + 12.0, 20.0, 20.0), true, s.c.hand);
    let (x, empty) = (r.x + 44.0, state.find.is_empty());
    let room = r.w - 44.0 - if empty { 10.0 } else { TALL };
    s.pen = s.c.ink;
    s.spot(r, Act::Find);
    let text = String::from_utf16_lossy(state.find.text());
    s.hear(r, Some(Act::Find), crate::draw::number(Act::Find), Thing { role: Role::Field, name: finds_here(state.page).into(), value: text, ..Thing::default() });
    if empty {
        let words = s.p.words(&wide(finds_here(state.page)), PLAIN, Some((room, 1)));
        s.p.write(&words, x, r.y + (r.h - words.h) / 2.0, s.c.soft);
    }
    let words = s.p.words(state.find.text(), PLAIN, None);
    let top = r.y + (r.h - s.p.words(&wide("A"), PLAIN, None).h) / 2.0;
    let slide = (words.caret(state.find.caret()).0 - room + 4.0).max(0.0);
    let field = rect(x - 2.0, r.y, room + 4.0, r.h);
    s.p.clip(field);
    s.typing_if(&words, &state.find, x - slide, top, Act::Find);
    s.p.unclip();
    if !empty {
        let cross = rect(r.right() - TALL, r.y, TALL, TALL);
        s.p.shape(CROSS, rect(0.0, 0.0, 20.0, 20.0), rect(cross.x + 15.0, cross.y + 15.0, 14.0, 14.0), false, if s.over == Some(Act::Wipe) { s.c.hand } else { s.c.ink });
        s.spot(cross, Act::Wipe);
        s.hear_button(cross, Act::Wipe, "Empty the field".into(), false);
    }
    s.c = page;
    s.p.line(r.x, r.bottom() + 4.0, r.w, 3.0, s.c.glow);
}
