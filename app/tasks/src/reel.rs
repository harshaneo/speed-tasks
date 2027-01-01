//! The reel: the frame for what was picked stands still, and the things of the list travel through it, on a drum. It can
//! be turned with the wheel and by hand, and pulled open until it is as big as the page.

use crate::draw::{BIG, GAP, PLAIN, Scene, TALL, mix, number};
use crate::state::State;
use crate::watch::PAST;
use crate::{Act, Page, Tasks, drawings, say};
use speed_pc::services::State as Runs;
use speed_window::{Cast, Colour, Drum, Font, Rect, Spring, rect, wide};
use std::time::Instant;

/// How wide it is, and the air between it and the page.
pub const WIDE: f32 = 250.0;
pub const BESIDE: f32 = 22.0;
/// How thick the frame is, and how round.
const THICK: f32 = 11.0;
const FRAME: f32 = 27.0;
/// From one thing to the next, when it is turned by hand.
const AIR: f32 = 11.0;
/// The names of the small screens the things are drawn on.
const ASIDE: u32 = 10;

/// The mouse holds it.
pub struct Grip {
    x: f32,
    y: f32,
    /// How it stood then.
    turned: f32,
    open: f32,
    /// It turns, or it opens. Nothing yet while the mouse has hardly moved.
    way: Option<Way>,
    /// Where it was last, when, and how fast.
    last: (f32, Instant),
    speed: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Turn,
    Open,
}

#[derive(Default)]
pub struct Reel {
    /// Where it stands. 0 is the first thing in the list, and -1 the page itself, with nothing picked.
    pub turned: Spring,
    /// How big it is: 0 at the side, 1 as big as the page.
    pub open: Spring,
    pub grip: Option<Grip>,
    page: u64,
    thing: Option<u64>,
    /// What is in the list, in its order, and where that is on the screen.
    pub list: Vec<(u64, Rect)>,
    lean: (Spring, Spring),
    pub area: Rect,
    /// Where it grows from if there is no room for it at the side.
    pub from: Option<Rect>,
    frame: Rect,
    wheel: f32,
    /// The cards on which a sign was still missing, so they are drawn again.
    waits: [bool; 5],
}

pub fn wanted(page: Page) -> bool {
    matches!(page, Page::Programs | Page::Services | Page::Starts)
}

pub fn picked(state: &State) -> Option<u64> {
    match state.page {
        Page::Programs => state.prog,
        Page::Services => state.service,
        Page::Starts => state.start,
        _ => None,
    }
}

/// Light that is added to what it falls on, so it never gets muddy.
fn added(light: Colour, under: Colour) -> Colour {
    [16, 8, 0].into_iter().fold(0, |all, shift| {
        let (light, under) = (((light >> shift) & 255) as f32 / 255.0, ((under >> shift) & 255) as f32);
        all | ((255.0 - (255.0 - under) * (1.0 - light * 0.76)).round() as u32) << shift
    })
}

/// The colour of a thing: that of its sign, or whether it runs.
fn colour(s: &Scene, state: &State, key: Option<u64>) -> Colour {
    const SKY: Colour = 0x5CC8FF;
    let of = |path: &str| s.glow(path).unwrap_or(s.c.hand);
    match (state.page, key) {
        (Page::Programs, Some(key)) => state.progs_of(key).first().map_or(SKY, |p| of(&p.path)),
        (Page::Services, Some(key)) => if state.service_of(key).is_some_and(|v| v.state == Runs::Running) { 0x12A150 } else { SKY },
        (Page::Starts, Some(key)) => state.entry_of(key).map_or(SKY, |e| if e.on { of(&e.program) } else { SKY }),
        _ => SKY,
    }
}

/// Colours that can be seen as a curve: a grey sign says nothing, and a pale one is lost on a pale ground.
fn strong(c: Colour, other: Colour) -> Colour {
    let [r, g, b] = [c >> 16 & 255, c >> 8 & 255, c & 255];
    if r.max(g).max(b) - r.min(g).min(b) < 50 || r + g + b > 620 { other } else { c }
}

/// Changes when the face of the thing does, so that it is not drawn again as long as it is the same.
fn looks(s: &Scene, state: &State, key: Option<u64>, big: bool) -> u64 {
    let c = s.c;
    let what = key.map(|key| match state.page {
        Page::Programs => {
            let all = state.progs_of(key);
            let past: Vec<u32> = state.watch.past_of(&all.iter().map(|p| p.who()).collect::<Vec<_>>()).iter().map(|p| p.0.to_bits()).collect();
            number((past, all.iter().map(|p| p.cpu).sum::<f32>().to_bits()))
        }
        Page::Services => number(state.service_of(key).map(|v| v.state as u8)),
        _ => number(state.entry_of(key).map(|e| e.on)),
    });
    number((state.page, key, what, big, colour(s, state, key), [c.ground, c.ink, c.soft, c.hand], c.edges))
}

/// What is to be seen of one thing, or of the page itself.
fn face(s: &mut Scene, state: &State, key: Option<u64>, r: Rect, big: bool) {
    let c = s.c;
    let ground = if c.edges { c.ground } else { mix(c.hand, c.ground, 0.13) };
    s.p.fill(r, ground);
    let font = if big { Font { size: 64.0, ..BIG } } else { BIG };
    let (left, top) = (r.x + if big { 30.0 } else { 14.0 }, r.y + if big { 18.0 } else { 8.0 });
    let line = Font { size: if big { 20.0 } else { PLAIN.size }, ..PLAIN };
    // A sign in the middle, and a few words below it.
    let sign = |s: &mut Scene, words: &str, draw: &dyn Fn(&mut Scene, f32, f32, f32)| {
        let words = s.p.words(&wide(words), line, Some((r.w - 32.0, 3)));
        let size = (r.h - words.h - 44.0).clamp(24.0, if big { 220.0 } else { 92.0 });
        let y = r.y + (r.h - size - words.h - 12.0) / 2.0;
        draw(s, r.x + (r.w - size) / 2.0, y, size);
        s.p.write(&words, r.x + (r.w - words.w) / 2.0, y + size + 12.0, c.soft);
    };
    match (state.page, key) {
        (Page::Programs, Some(key)) => {
            let all = state.progs_of(key);
            let past = state.watch.past_of(&all.iter().map(|p| p.who()).collect::<Vec<_>>());
            let most = past.iter().map(|p| p.0).fold(5.0, f32::max);
            let now = s.p.words(&wide(&say::percent(all.iter().map(|p| p.cpu).sum())), font, None);
            let room = now.h + if big { 30.0 } else { 14.0 };
            let ink = all.first().and_then(|p| s.glow(&p.path)).map_or(c.hand, |own| strong(own, c.hand));
            s.curve(rect(r.x, r.y + room, r.w, r.h - room), past.iter().map(|p| p.0), PAST, most * 1.05, if c.edges { c.ink } else { ink }, 0.5);
            s.p.write(&now, left, top, c.ink);
            if big {
                let words = s.p.words(&wide(&format!("Processor in the last 90 seconds, at most {}", say::percent(past.iter().map(|p| p.0).fold(0.0, f32::max)))), line, Some(((r.w - now.w - 90.0).max(60.0), 2)));
                s.p.write(&words, left + now.w + 28.0, top + now.baseline - words.baseline, c.soft);
            }
        }
        (Page::Services, Some(key)) => {
            let Some(v) = state.service_of(key) else { return };
            let runs = v.state == Runs::Running;
            let words = match v.state { Runs::Running => "It is running", Runs::Stopped => "It is stopped", Runs::Paused => "It is paused", Runs::Changing => "Just a moment" };
            sign(s, words, &|s, x, y, size| {
                s.shape64(drawings::SERVICES, x, y, size);
                let dot = size * 0.3;
                s.p.round(rect(x + size - dot, y + size - dot, dot, dot), dot / 2.0, ground);
                let inner = rect(x + size - dot + 4.0, y + size - dot + 4.0, dot - 8.0, dot - 8.0);
                if runs { s.p.round(inner, inner.h / 2.0, 0x12A150) } else { s.p.ring(inner, inner.h / 2.0, 3.0, c.soft) }
            });
        }
        (Page::Starts, Some(key)) => {
            let Some(e) = state.entry_of(key) else { return };
            sign(s, if e.on { "It starts by itself" } else { "It is switched off" }, &|s, x, y, size| {
                let was = s.fade(if e.on { 1.0 } else { 0.5 });
                if e.program.contains('\\') { s.program(&e.program, x, y, size) } else { s.shape64(drawings::STARTS, x, y, size) }
                s.p.faint(was);
            });
        }
        (page, _) => sign(s, match page { Page::Programs => "Turn the wheel here to go through them", Page::Services => "Press one to see what it is for", _ => "Press one to see what it starts" }, &|s, x, y, size| s.shape64(page.drawing(), x, y, size)),
    }
}

fn edge(s: &mut Scene, r: Rect) {
    if s.c.edges {
        s.p.ring(r, FRAME, THICK, s.c.ink);
        s.p.ring(rect(r.x + 4.0, r.y + 4.0, r.w - 8.0, r.h - 8.0), FRAME - 4.0, THICK - 4.0, s.c.ground);
    } else {
        s.p.ring(r, FRAME, THICK, s.c.sign);
    }
}

impl Reel {
    fn is_held(&self) -> bool {
        self.grip.as_ref().is_some_and(|g| g.way.is_some())
    }

    fn place_of(&self, key: Option<u64>) -> f32 {
        key.and_then(|key| self.list.iter().position(|l| l.0 == key)).map_or(-1.0, |n| n as f32)
    }

    /// Moves it on. `big` is whether it should fill the page.
    pub fn step(&mut self, s: &mut Scene, picked: Option<u64>, page: u64, big: bool, mouse: (f32, f32)) {
        let to = self.place_of(picked);
        let away = to - self.turned.at;
        if self.page != page {
            // The things of another page roll in. The very first ones are simply there.
            let first = self.page == 0;
            self.page = page;
            self.turned = Spring { at: if first || !s.motion { to } else { to + 0.9 }, speed: 0.0 };
        } else if self.is_held() {
        } else if self.thing == picked && picked.is_some() && away.fract() == 0.0 && away != 0.0 && self.turned.speed == 0.0 {
            self.turned.at = to; // the list has another order now, and the thing is still the same
        } else if away.abs() > 2.6 {
            // A long way is not shown thing by thing.
            self.turned.at = to - away.signum() * 1.6;
        }
        self.thing = picked;
        if self.grip.as_ref().is_none_or(|g| g.way != Some(Way::Turn)) {
            s.flows.turn(&mut self.turned, to, 0.0008);
        }
        if self.grip.as_ref().is_none_or(|g| g.way != Some(Way::Open)) {
            s.flows.turn(&mut self.open, big as u8 as f32, 0.001);
        }
        let f = self.frame;
        if f.w > 0.0 && !self.is_held() {
            let near = |v: f32, from: f32, long: f32| ((v - from - long / 2.0) / long).clamp(-1.0, 1.0);
            let lean = if mouse.0 < 0.0 || !s.motion { (0.0, 0.0) } else { (near(mouse.0, f.x, f.w) * 0.38, near(mouse.1, f.y, f.h) * 0.16) };
            s.flows.turn(&mut self.lean.0, lean.0, 0.002);
            s.flows.turn(&mut self.lean.1, lean.1, 0.002);
        }
    }

    fn rests(&self) -> bool {
        self.turned.speed == 0.0 && self.turned.at == self.turned.at.round()
    }

    fn seen(&self) -> std::ops::RangeInclusive<isize> {
        let near = self.turned.at.round() as isize;
        (near - 2).max(-1)..=(near + 2).min(self.list.len() as isize - 1)
    }

    fn key(&self, n: isize) -> Option<u64> {
        usize::try_from(n).ok().and_then(|n| self.list.get(n)).map(|l| l.0)
    }

    /// Where it is now: at the side, as big as `large`, or on its way.
    pub fn place(&mut self, small: Option<Rect>, large: Rect) {
        let m = self.open.at.clamp(0.0, 1.0);
        let a = small.or(self.from).unwrap_or(large);
        let on = |a: f32, b: f32| a + (b - a) * m;
        self.area = rect(on(a.x, large.x), on(a.y, large.y), on(a.w, large.w), on(a.h, large.h));
        let least = (self.area.h / 2.02).clamp(120.0, 222.0);
        let tall = (least + (self.area.h - 150.0 - least) * m).min(self.area.h);
        self.frame = rect(self.area.x, self.area.y + (self.area.h - tall) / 2.0, self.area.w, tall);
    }

    /// The light of the things, on what is behind everything.
    pub fn shine(&self, s: &mut Scene, state: &State) {
        if s.c.edges {
            return;
        }
        let (f, m) = (self.frame, self.open.at.clamp(0.0, 1.0));
        let (w, h) = (f.w * (2.1 - 0.75 * m), f.h * (2.5 - 1.1 * m));
        for n in self.seen() {
            let much = 1.0 - (n as f32 - self.turned.at).abs();
            if much > 0.0 {
                let c = added(colour(s, state, self.key(n)), s.c.sky[1]);
                s.p.light(rect(f.x + (f.w - w) / 2.0, f.y + (f.h - h) / 2.0, w, h), c, much);
            }
        }
    }

    pub fn draw(&mut self, s: &mut Scene, state: &State) {
        let (f, rests, big) = (self.frame, self.rests(), self.open.at > 0.5);
        let inner = rect(f.x + THICK, f.y + THICK, f.w - THICK * 2.0, f.h - THICK * 2.0);
        if inner.w < 20.0 || inner.h < 20.0 {
            return;
        }
        let drum = Drum { card: inner, lean: (self.lean.0.at, self.lean.1.at) };
        for n in self.seen() {
            let off = n as f32 - self.turned.at;
            if off.abs() >= 1.57 || (rests && off == 0.0) {
                continue;
            }
            let mute = std::mem::replace(&mut s.mute, true);
            let name = ASIDE + n.rem_euclid(5) as u32;
            let slot = n.rem_euclid(5) as usize;
            let shows = if self.waits[slot] { 0 } else { looks(s, state, self.key(n), big) };
            if s.p.aside_begin(name, shows, (inner.w, inner.h)) {
                let wants = s.wants.len();
                face(s, state, self.key(n), rect(0.0, 0.0, inner.w, inner.h), big);
                s.p.aside_end();
                self.waits[slot] = s.wants.len() > wants;
            }
            s.mute = mute;
            let was = s.fade(Drum::clear(off));
            let scale = s.p.scale();
            s.p.show_rows(name, &drum.rows(off, scale, 17.0));
            s.p.faint(was);
        }
        if !s.c.edges {
            let dark = s.c.cast;
            s.p.cast(f, FRAME, Cast { blur: 7.0, down: 3.5, colour: dark, part: 0.45, inside: false });
            s.p.cast(f, FRAME, Cast { blur: 42.0, down: 20.0, colour: dark, part: 0.62, inside: false });
        }
        if rests {
            s.p.clip(inner);
            face(s, state, self.key(self.turned.at as isize), inner, big);
            s.p.unclip();
        }
        if !s.c.edges {
            s.p.cast(inner, FRAME - THICK, Cast { blur: 13.0, down: 6.0, colour: 0x0B1F44, part: 0.4, inside: true });
        }
        edge(s, f);
        s.spot(f, Act::Big);
        s.show_focus(rect(f.x - 5.0, f.y - 5.0, f.w + 10.0, f.h + 10.0), Act::Big, if s.c.edges { s.c.ink } else { s.c.on_band });
        s.hear_button(f, Act::Big, if self.open.at > 0.5 { "Small again" } else { "See it big" }.into(), false);
        // What stands above and below it comes into the frame when it is pressed.
        let (a, now) = (self.area, self.turned.at.round() as isize);
        if now > -1 {
            s.spot(rect(a.x, a.y, a.w, f.y - a.y), Act::Next(false));
        }
        if now < self.list.len() as isize - 1 {
            s.spot(rect(a.x, f.bottom(), a.w, a.bottom() - f.bottom()), Act::Next(true));
        }
    }
}

/// What stands above it while it is as big as the page. Gives the room that is left for the thing itself.
pub fn above(s: &mut Scene, reel: &Reel, state: &State, area: Rect) -> Rect {
    let page = s.c;
    (s.c, s.on_sky) = (page.on_sky(), true);
    s.pen = s.c.ink;
    let key = picked(state);
    let name = match (state.page, key) {
        (Page::Programs, Some(key)) => state.progs_of(key).first().map(|p| p.name.clone()),
        (Page::Services, Some(key)) => state.service_of(key).map(|v| v.title.clone()),
        (Page::Starts, Some(key)) => state.entry_of(key).map(|e| e.name.clone()),
        _ => None,
    }.unwrap_or_else(|| state.page.name().into());
    let buttons = [("Previous", Act::Next(false)), ("Next", Act::Next(true)), ("Back", Act::Big)].map(|(words, act)| (words.to_string(), sign_of(act), act, false));
    let all: f32 = buttons.iter().map(|b| s.plate_width(&b.0, b.1) + GAP).sum::<f32>() - GAP;
    let (x, right) = (area.x + crate::draw::EDGE, area.right() - crate::draw::EDGE);
    let beside = right - x - all >= 260.0;
    let room = if beside { right - all - 24.0 - x } else { right - x };
    let at = format!("{} of {}", reel.place_of(key) as isize + 1, reel.list.len());
    let count = s.p.words(&wide(&at), crate::draw::SMALL, None);
    let title = s.p.words(&wide(&name), Font { size: 24.0, spacing: -0.015, line: 1.1 }, Some(((room - count.w - 18.0).max(40.0), 1)));
    s.p.write(&title, x, area.y + (TALL - title.h) / 2.0, s.c.ink);
    s.p.write(&count, x + title.w + 18.0, area.y + (TALL - count.h) / 2.0 + 3.0, s.c.soft);
    s.hear_words(rect(x, area.y, title.w, TALL), &format!("{name}, {at}"));
    let y = if beside { area.y } else { area.y + TALL };
    let end = s.flow(&buttons, if beside { right - all } else { x }, y, right + 1.0);
    (s.c, s.on_sky) = (page, false);
    rect(x, end + 4.0, right - x, area.bottom() - end - 4.0)
}

fn sign_of(act: Act) -> Option<drawings::Drawing> {
    use drawings::sign;
    match act {
        Act::Next(false) => Some(sign::PREVIOUS),
        Act::Next(true) => Some(sign::NEXT),
        _ => Some(sign::UNDO),
    }
}

impl Tasks {
    /// The mouse takes hold of it. Nothing happens yet, because it may only be a press.
    pub fn reel_down(&mut self, x: f32, y: f32) {
        if matches!(self.pressed, Some(Act::Big | Act::Next(_))) && self.reel.area.has(x, y) {
            self.reel.grip = Some(Grip { x, y, turned: self.reel.turned.at, open: self.reel.open.at, way: None, last: (0.0, Instant::now()), speed: 0.0 });
        }
    }

    /// True if the mouse moves the reel now.
    pub fn reel_move(&mut self, x: f32, y: f32) -> bool {
        let wide = (self.reel.area.w * 1.6).max(520.0);
        let (step, most) = (self.reel.frame.h + AIR, self.reel.list.len() as f32 - 1.0);
        let Some(grip) = &mut self.reel.grip else { return false };
        let (dx, dy) = (x - grip.x, y - grip.y);
        if grip.way.is_none() {
            if dx.abs().max(dy.abs()) < 6.0 {
                return true;
            }
            grip.way = Some(if dx.abs() > dy.abs() { Way::Open } else { Way::Turn });
            self.pressed = None;
        }
        let long = grip.last.1.elapsed().as_secs_f32().max(0.001);
        let now = if grip.way == Some(Way::Turn) {
            // At both ends it gives a little.
            let to = grip.turned - dy / step;
            if to < -1.0 { -1.0 + (to + 1.0) / 3.0 } else if to > most { most + (to - most) / 3.0 } else { to }
        } else {
            let to = grip.open - dx / wide;
            if to < 0.0 { to / 5.0 } else { to.min(1.0) }
        };
        let before = if grip.last.0 == 0.0 && grip.speed == 0.0 { now } else { grip.last.0 };
        grip.speed = grip.speed * 0.65 + (now - before) / long * 0.35;
        grip.last = (now, Instant::now());
        if grip.way == Some(Way::Turn) {
            self.reel.turned = Spring { at: now, speed: 0.0 };
            self.reel_holds(now.round().clamp(-1.0, most) as isize);
        } else if self.motion {
            self.reel.open = Spring { at: now, speed: 0.0 };
        }
        self.window.redraw();
        true
    }

    /// What stands in the frame is what was picked, and the list goes along.
    pub fn reel_holds(&mut self, n: isize) {
        let one = usize::try_from(n).ok().and_then(|n| self.reel.list.get(n)).copied();
        let key = one.map(|o| o.0);
        match self.state.page {
            Page::Programs => self.state.prog = key,
            Page::Services => self.state.service = key,
            Page::Starts => self.state.start = key,
            _ => return,
        }
        // The keys stay with the one that is picked.
        if matches!(self.focus, Some(Act::Prog(_) | Act::Service(_) | Act::Start(_))) {
            self.focus = key.map(|key| match self.state.page {
                Page::Programs => Act::Prog(key),
                Page::Services => Act::Service(key),
                _ => Act::Start(key),
            });
        }
        if let Some((_, r)) = one {
            // The list may still be on its way, so it is counted from where it is going.
            let y = r.y + self.scroll - self.scroll_to;
            let (top, end) = (self.room.y + r.h, self.room.bottom() - r.h * 1.5);
            if y < top {
                self.scroll_by(y - top);
            } else if y + r.h > end {
                self.scroll_by(y + r.h - end);
            }
        }
        self.window.redraw();
    }

    /// The next one. At both ends it stays.
    pub fn reel_step(&mut self, by: isize) {
        let now = self.reel.place_of(picked(&self.state)) as isize;
        let most = self.reel.list.len() as isize - 1;
        let least = if self.big { 0.min(most) } else { -1 };
        self.reel_holds((now + by).clamp(least, most));
    }

    /// As big as the page, or small again. Without anything picked it is the first one.
    pub fn turn_big(&mut self, on: bool) {
        self.big = on && wanted(self.state.page) && !self.reel.list.is_empty();
        if self.big && self.reel.place_of(picked(&self.state)) < 0.0 {
            self.reel_holds(0);
        }
        self.window.redraw();
    }

    /// The mouse lets go of it. True if it had moved it, so that this was not a press.
    pub fn reel_up(&mut self) -> bool {
        let Some(grip) = self.reel.grip.take() else { return false };
        let speed = if grip.last.1.elapsed().as_millis() > 90 { 0.0 } else { grip.speed };
        match grip.way {
            None => return false,
            Some(Way::Turn) => {
                let (speed, most) = (speed.clamp(-26.0, 26.0), self.reel.list.len() as f32 - 1.0);
                self.reel.turned.speed = speed;
                self.reel_holds((self.reel.turned.at + speed * 0.2).round().clamp(-1.0, most) as isize);
            }
            Some(Way::Open) => self.turn_big(self.reel.open.at + speed * 0.18 > if grip.open > 0.5 { 0.72 } else { 0.28 }),
        }
        self.window.redraw();
        true
    }

    /// One click of the wheel over it is one thing further. False if the mouse is not on it.
    pub fn reel_wheel(&mut self, by: f32) -> bool {
        if !matches!(self.over, Some(Act::Big | Act::Next(_))) || !self.reel.area.has(self.mouse.0, self.mouse.1) {
            return false;
        }
        let gone = if self.reel.wheel * by < 0.0 { by } else { self.reel.wheel + by };
        self.reel.wheel = gone.fract();
        if gone.abs() >= 1.0 {
            self.reel_step(gone.trunc() as isize);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_only_adds() {
        let lit = added(0xFFC61A, 0x0D50D4);
        assert!(lit >> 16 & 255 > 0xC0 && lit & 255 >= 0xD4);
        assert_eq!(added(0, 0x0D50D4), 0x0D50D4);
        assert_eq!((strong(0x808080, 1), strong(0x0FA050, 1)), (1, 0x0FA050));
    }

    #[test]
    fn it_finds_its_place() {
        let mut reel = Reel { list: vec![(7, Rect::default()), (9, Rect::default())], ..Reel::default() };
        assert_eq!((reel.place_of(None), reel.place_of(Some(9)), reel.place_of(Some(8))), (-1.0, 1.0, -1.0));
        let (small, large) = (rect(900.0, 100.0, 250.0, 460.0), rect(300.0, 160.0, 850.0, 600.0));
        reel.place(Some(small), large);
        assert_eq!((reel.area, reel.frame.h), (small, 222.0));
        reel.open.at = 1.0;
        reel.place(Some(small), large);
        assert_eq!((reel.area, reel.frame.h), (large, 450.0));
    }
}
