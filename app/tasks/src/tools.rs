//! The top of the window: the band with the name of the page, and below it the signposts and the field for finding.

use crate::draw::{AIR, CROSS, PLAIN, Scene};
use crate::drawings::sign;
use crate::state::State;
use crate::{Act, NARROW, finds_here};
use speed_window::{Outline, Rect, Role, Thing, rect, wide};

const KEY: &str = "M84 32L428 32A52 52 0 0 1 480 84L480 428A52 52 0 0 1 428 480L180 480A52 52 0 0 1 128 428L128 288A32 32 0 0 0 96 256L84 256A52 52 0 0 1 32 204L32 84A52 52 0 0 1 84 32Z";
/// What beats on our key.
const PULSE: &str = "M176 232L252 232L292 128L348 352L380 280L436 280L436 326L410 326L342 440L286 256L280 278L176 278Z";
const GLASS: &str = "M1 9.5a8.5 8.5 0 1 1 17 0a8.5 8.5 0 1 1-17 0zM4.6 9.5a4.9 4.9 0 1 0 9.8 0a4.9 4.9 0 1 0-9.8 0zM14 16.6L16.6 14L23.2 20.6L20.6 23.2z";

pub const BAND: f32 = 42.0;
const SIDE: f32 = 16.0;
/// How tall an open tab is, and how round it and its feet are.
const TAB: f32 = 34.0;
const ROUND: f32 = 16.0;
const FOOT: f32 = 14.0;
/// The bar below the tabs, how round it is, and how tall everything on it.
const BAR: f32 = 55.0;
const BAR_ROUND: f32 = 20.0;
const TALL: f32 = 36.0;
const LOW: f32 = 10.0;

/// Draws all of it, and gives how tall it is.
pub fn draw(s: &mut Scene, state: &State, w: f32, maximised: bool) -> f32 {
    let narrow = w <= NARROW;
    s.pen = s.c.on_band;
    band(s, state, w, maximised);
    let y = BAND + (BAR - TALL) / 2.0;
    let mut x = AIR + LOW;
    for (act, name, wide, on) in [(Act::Back, "Back", 74.0, !state.back.is_empty()), (Act::Forward, "Forward", 94.0, !state.ahead.is_empty())] {
        if narrow && act == Act::Forward {
            continue;
        }
        signpost(s, rect(x, y, wide, TALL), act, name, on);
        x += wide + 8.0;
    }
    x += 12.0;
    let right = w - AIR - LOW;
    let most = if narrow { right - x } else { 250f32.min(right - x) };
    find(s, state, rect(right - most, y, most, TALL));
    // One sentence between them says what the PC is doing.
    let room = right - most - 24.0 - x;
    if room > 160.0 && state.page != crate::Page::Now {
        let words = s.p.words(&wide(&crate::pages::now::sentence(state)), PLAIN, Some((room, 1)));
        s.p.write(&words, x, y + (TALL - words.h) / 2.0, s.c.on_band);
    }
    BAND + BAR + AIR
}

fn band(s: &mut Scene, state: &State, w: f32, maximised: bool) {
    let (key, view) = (rect(SIDE, (BAND - 26.0) / 2.0, 26.0, 26.0), rect(0.0, 0.0, 512.0, 512.0));
    s.p.shape(KEY, view, key, false, if s.c.edges { s.c.ink } else { s.c.sign });
    s.p.shape(PULSE, view, key, false, if s.c.edges { s.c.band } else { s.c.hand });
    for (i, act) in [Act::Close, Act::Maximise, Act::Minimise].into_iter().enumerate() {
        let spot = rect(w - 6.0 - 40.0 * (i + 1) as f32, 0.0, 40.0, BAND);
        let (x, y) = (spot.x + 11.0, (BAND - 18.0) / 2.0);
        let ink = if s.over == Some(act) {
            // The one pointed at turns around: the ground becomes the ink.
            s.p.round(rect(spot.x + 2.0, (BAND - 32.0) / 2.0, 36.0, 32.0), 16.0, s.c.on_band);
            if s.c.edges { s.c.ground } else { s.c.sky[1] }
        } else {
            s.c.on_band
        };
        match act {
            Act::Close => s.p.shape(CROSS, rect(0.0, 0.0, 20.0, 20.0), rect(x, y, 18.0, 18.0), false, ink),
            Act::Maximise => s.p.ring(rect(x + 2.5, y + 2.5, 13.0, 13.0), 4.0, 2.0, ink),
            _ => s.stripe(rect(x + 2.5, y + 8.0, 13.0, 2.0), ink),
        }
        let r = if act == Act::Close { Rect { w: 46.0, ..spot } } else { spot };
        s.spot(r, act);
        s.hear_button(r, act, match act { Act::Close => "Close", Act::Maximise if maximised => "Smaller", Act::Maximise => "Maximise", _ => "Minimise" }.into(), false);
    }
    let mut right = w - 6.0 - 40.0 * 3.0 - 12.0;
    if !s.c.edges {
        right -= s.width("Look");
        s.button(right, 0.0, BAND, "Look", Act::Looks, false, 200.0);
        right -= 27.0;
        s.sign(sign::LOOKS, right, (BAND - 20.0) / 2.0, 20.0, false);
        s.spot(rect(right, 0.0, 27.0, BAND), Act::Looks);
        right -= 20.0;
    }
    // Where you are is one piece with the bar, as an open tab is.
    let from = SIDE + 26.0 + 24.0;
    let name = state.page.name();
    let words = s.p.words(&wide(name), PLAIN, Some(((right - from - 60.0).max(40.0), 1)));
    let r = rect(from, BAND - TAB, words.w + 62.0, TAB);
    let tab = s.glide("tab", 0, r);
    let bar = rect(AIR, BAND, w - AIR * 2.0, BAR);
    if s.c.edges {
        s.slab(bar, BAR_ROUND, s.c.ground);
        s.slab(tab, ROUND, s.c.ground);
    } else {
        let was = s.fade(s.c.thin.1);
        s.p.outline(&piece(bar, tab), s.c.thin.0);
        s.p.faint(was);
    }
    s.shape64(state.page.drawing(), r.x + 14.0, r.y + (TAB - 20.0) / 2.0, 20.0);
    s.p.write(&words, r.x + 42.0, r.y + (TAB - words.h) / 2.0, s.c.on_band);
}

/// The bar and the open tab on it, as one outline: the tab goes over into the bar with round feet.
fn piece(bar: Rect, tab: Rect) -> Outline {
    let (right, bottom, r) = (bar.right(), bar.bottom(), BAR_ROUND);
    let mut line = Outline::at(bar.x + r, bar.y);
    let round = ROUND.min(tab.w / 2.0);
    line = line.line(tab.x - FOOT, bar.y).round(tab.x, bar.y - FOOT, true).line(tab.x, tab.y + round).round(tab.x + round, tab.y, false);
    line = line.line(tab.right() - round, tab.y).round(tab.right(), tab.y + round, true).line(tab.right(), bar.y - FOOT).round(tab.right() + FOOT, bar.y, false);
    line = line.line(right - r, bar.y).round(right, bar.y + r, true).line(right, bottom - r).round(right - r, bottom, false);
    line.line(bar.x + r, bottom).round(bar.x, bottom - r, true).line(bar.x, bar.y + r).round(bar.x + r, bar.y, false)
}

/// The ways to go.
fn signpost(s: &mut Scene, r: Rect, act: Act, name: &str, on: bool) {
    let over = on && s.over == Some(act);
    let (ground, part) = match () {
        _ if over => (s.c.cap.0, 0.92),
        _ => (s.c.cap.0, if on { s.c.cap.1 } else { s.c.cap.1 * 0.5 }),
    };
    let shown = if over && s.is_pressed(act) { rect(r.x + 2.0, r.y + 1.5, r.w - 4.0, r.h - 3.0) } else { r };
    if s.c.edges {
        s.slab(shown, TALL / 2.0, if on { s.c.sign } else { s.c.ground });
    } else {
        let was = s.fade(part);
        s.p.round(shown, TALL / 2.0, ground);
        s.p.faint(was);
    }
    let words = s.p.words(&wide(name), PLAIN, None);
    let at = (r.x + (r.w - words.w) / 2.0, r.y + (r.h - words.h) / 2.0);
    let ink = if s.c.edges && on { s.c.sign_ink } else { s.c.on_band };
    let was = s.fade(if on || s.c.edges { 1.0 } else { 0.66 });
    s.p.write(&words, at.0, at.1, ink);
    s.p.faint(was);
    if s.focus == Some(act) {
        s.p.ring(rect(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0), TALL / 2.0 + 3.0, 3.0, s.c.on_band);
    }
    s.spot(rect(r.x, r.y - 6.0, r.w, r.h + 12.0), act);
    s.hear_button(r, act, if on { name.into() } else { format!("{name}, nothing there") }, false);
}

fn find(s: &mut Scene, state: &State, r: Rect) {
    s.slab(r, TALL / 2.0, s.c.paper);
    let paper = s.c.on_paper();
    let page = std::mem::replace(&mut s.c, paper);
    s.p.shape(GLASS, rect(0.0, 0.0, 24.0, 24.0), rect(r.x + 14.0, r.y + 9.0, 18.0, 18.0), true, s.c.hand);
    let (x, empty) = (r.x + 40.0, state.find.is_empty());
    let room = r.w - 40.0 - if empty { 10.0 } else { TALL };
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
        s.p.shape(CROSS, rect(0.0, 0.0, 20.0, 20.0), rect(cross.x + 11.5, cross.y + 11.5, 13.0, 13.0), false, if s.over == Some(Act::Wipe) { s.c.hand } else { s.c.ink });
        s.spot(cross, Act::Wipe);
        s.hear_button(cross, Act::Wipe, "Empty the field".into(), false);
    }
    s.c = page;
    if s.typing_in == Some(Act::Find) {
        s.p.ring(rect(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0), TALL / 2.0 + 2.0, 3.5, s.c.glow);
    }
}
