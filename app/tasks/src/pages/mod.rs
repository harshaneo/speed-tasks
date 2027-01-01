//! The pages. All of them have the same frame: a big drawing, the title, one sentence that says what is so, and below it
//! what the page is for.

pub mod bench;
pub mod card;
pub mod games;
pub mod hidden;
pub mod network;
pub mod now;
pub mod power;
pub mod programs;
pub mod right;
pub mod safety;
pub mod services;
pub mod side;
pub mod starts;
pub mod tweaks;

use crate::draw::{PLAIN, SMALL, Scene, TALL, TITLE};
use crate::drawings::{Drawing, verdict};
use crate::state::{State, Todo};
use crate::watch::What;
use crate::{Act, Page};
use speed_pc::deeds::Deed;
use speed_pc::safety::Verdict;
use speed_window::{Cast, Colour, Rect, rect, wide};

/// Draws the page. `r` is where it starts, moved up by how far it was scrolled. Gives where it ends.
pub fn draw(s: &mut Scene, state: &State, r: Rect) -> f32 {
    s.pen = s.c.ink;
    // On a page without a list, what is typed looks through everything.
    if !state.find.is_blank() && !crate::state::has_list(state.page) {
        return found(s, state, r);
    }
    match state.page {
        Page::Now => now::draw(s, state, r),
        Page::Programs => programs::draw(s, state, r),
        Page::Services => services::draw(s, state, r),
        Page::Starts => starts::draw(s, state, r),
        Page::Network => network::draw(s, state, r),
        Page::Power => power::draw(s, state, r),
        Page::Card => card::draw(s, state, r),
        Page::Games => games::draw(s, state, r),
        Page::Privacy => tweaks::privacy(s, state, r),
        Page::Bench => bench::draw(s, state, r),
        Page::Safety => safety::draw(s, state, r),
        Page::Hidden => hidden::draw(s, state, r),
    }
}

fn found(s: &mut Scene, state: &State, r: Rect) -> f32 {
    let mut y = title(s, r, state.page.drawing(), "Everything found", &format!("All that has “{}” in its name, on every page.", asked(state)));
    let start = y;
    y = programs::found(s, state, r, y);
    y = services::found(s, state, r, y);
    y = starts::found(s, state, r, y);
    y = tweaks::found(s, state, r, y);
    if y == start {
        y = nothing(s, r, y, "Nothing here is called that.");
    }
    y
}

/// Nothing was found, and the way back to everything.
pub fn nothing(s: &mut Scene, r: Rect, y: f32, words: &str) -> f32 {
    let end = y + s.say(r.x, y, words, PLAIN, s.c.soft, Some((r.w, 2))).1 + 6.0;
    s.plate(r.x, end, TALL, "Show everything again", Some(crate::drawings::sign::UNDO), Act::Wipe, false, r.w);
    end + TALL
}

/// What was typed, without big letters.
pub fn asked(state: &State) -> String {
    String::from_utf16_lossy(state.find.text()).trim().to_lowercase()
}

pub fn fits(asked: &str, texts: &[&str]) -> bool {
    asked.split_whitespace().all(|word| texts.iter().any(|t| t.to_lowercase().contains(word)))
}

pub fn title(s: &mut Scene, r: Rect, drawing: Drawing, title: &str, sentence: &str) -> f32 {
    let small = r.w < 520.0;
    let size = if small { 44.0 } else { 52.0 };
    let font = if small { speed_window::Font { size: 26.0, ..TITLE } } else { TITLE };
    s.shape64(drawing, r.x, r.y, size);
    let x = r.x + size + 16.0;
    let (_, tall) = s.say(x, r.y - 4.0, title, font, s.c.ink, Some((r.right() - x, 1)));
    let (_, more) = s.say(x, r.y - 4.0 + tall, sentence, PLAIN, s.c.ink, Some((r.right() - x, 3)));
    (r.y - 4.0 + tall + more).max(r.y + size) + 20.0
}

/// Whether any of it is on the screen.
pub fn visible(s: &Scene, y: f32, h: f32) -> bool {
    y + h > s.room.y && y < s.room.bottom()
}

/// How round the shape behind a row is.
pub fn round_of(r: Rect) -> f32 {
    17f32.min(r.h / 2.0)
}

/// The lines of a list, each with its number and its place. One shape lies behind the one that was picked. It goes over to
/// the next one, and words are light exactly where it is.
pub fn rows(s: &mut Scene, lines: &[(u64, Rect)], picked: Option<u64>, act: fn(u64) -> Act, draw: &dyn Fn(&mut Scene, usize, Rect)) {
    let Some(first) = lines.first().map(|l| l.1) else { return };
    let (room, place) = (s.room, s.place);
    let base = (first.x, first.y);
    // Measured from the first line, so that it does not lag behind while the page is scrolled.
    let inside = |r: Rect| rect(r.x - base.0, r.y - base.1, r.w, r.h);
    let outside = |r: Rect| rect(r.x + base.0, r.y + base.1, r.w, r.h);
    let list = act(0);
    if let Some(&(_, r)) = s.over.and_then(|over| lines.iter().find(|l| act(l.0) == over)).filter(|l| Some(l.0) != picked) {
        let r = outside(s.glide(("over", list), place, inside(r)));
        s.p.round(r, round_of(r), s.c.hover);
        if s.c.edges {
            s.p.ring(r, round_of(r), 2.0, s.c.ink);
        }
    }
    s.in_rows = true;
    for (n, (_, r)) in lines.iter().enumerate().filter(|(_, l)| l.1.bottom() > room.y && l.1.y < room.bottom()) {
        draw(s, n, *r);
    }
    if let Some(&(_, goal)) = lines.iter().find(|l| Some(l.0) == picked) {
        let r = outside(s.glide(("picked", list), place, inside(goal)));
        if r.bottom() > room.y - 40.0 && r.y < room.bottom() + 40.0 {
            if !s.c.edges {
                s.p.cast(r, round_of(r), Cast { blur: 20.0, down: 8.0, colour: s.c.hand, part: 0.42, inside: false });
                s.p.cast(r, round_of(r), Cast { blur: 5.0, down: 2.5, colour: s.c.paper_ink, part: 0.25, inside: false });
            }
            s.p.round(r, round_of(r), s.c.hand);
            s.p.clip(r);
            let (mute, page, pen) = (std::mem::replace(&mut s.mute, true), s.c, s.pen);
            s.c = page.lit();
            s.pen = s.c.ink;
            for (n, (_, at)) in lines.iter().enumerate().filter(|(_, l)| l.1.y < r.bottom() && l.1.bottom() > r.y) {
                draw(s, n, *at);
            }
            (s.mute, s.c, s.pen) = (mute, page, pen);
            s.p.unclip();
        }
    }
    s.in_rows = false;
}

/// A row that can be pressed. Outside of a list it has a shape of its own behind it.
pub fn row(s: &mut Scene, r: Rect, act: Act, picked: bool, name: String) {
    if !s.in_rows && s.over == Some(act) {
        s.p.round(r, round_of(r), s.c.hover);
        if s.c.edges {
            s.p.ring(r, round_of(r), 2.0, s.c.ink);
        }
    }
    if !s.in_rows && picked {
        s.p.round(rect(r.x + 1.0, r.y + 8.0, 5.0, r.h - 16.0), 2.5, s.c.hand);
    }
    s.show_focus(r, act, if picked && s.in_rows { s.c.glow } else { s.c.hand });
    s.spot(r, act);
    s.hear_button(r, act, name, picked);
}

/// On or off, as a switch on a wall: the knob is where it is, and slides over when it is pressed.
pub fn switch(s: &mut Scene, right: f32, y: f32, h: f32, on: Option<bool>, act: Act, name: &str) -> f32 {
    const W: f32 = 52.0;
    const H: f32 = 28.0;
    let r = rect(right - W, y + (h - H) / 2.0, W, H);
    let place = s.place;
    let knob = s.glide(("knob", act, s.mute), place, rect(match on { Some(true) => W - 25.0, Some(false) => 3.0, None => (W - 22.0) / 2.0 }, 0.0, 22.0, 22.0));
    // The colour goes along with the knob.
    let part = if on.is_none() { 0.0 } else { ((knob.x - 3.0) / (W - 28.0)).clamp(0.0, 1.0) };
    s.p.round(r, H / 2.0, crate::draw::mix(s.c.hand, s.c.rest, part));
    let over = s.over == Some(act);
    if over || s.c.edges {
        s.p.ring(r, H / 2.0, 2.0, s.c.ink);
    }
    let knob = rect(r.x + knob.x, r.y + 3.0, knob.w, 22.0);
    s.p.round(knob, 11.0, crate::draw::mix(s.c.on, s.c.ground, part));
    if s.c.edges {
        s.p.ring(knob, 11.0, 2.0, if on == Some(true) { s.c.on } else { s.c.ink });
    }
    s.show_focus(rect(r.x - 4.0, r.y - 4.0, W + 8.0, H + 8.0), act, s.c.ink);
    s.spot(rect(r.x - 8.0, y, W + 16.0, h), act);
    s.hear_button(r, act, format!("{name}, {}", match on { Some(true) => "on", Some(false) => "off", None => "partly on" }), false);
    W
}

/// A number with a way down and a way up. Gives how wide it is; it ends at `right`.
#[expect(clippy::too_many_arguments)]
pub fn stepper(s: &mut Scene, right: f32, y: f32, h: f32, value: &str, less: Option<Act>, more: Option<Act>, name: &str) -> f32 {
    const EACH: f32 = 40.0;
    const VALUE: f32 = 104.0;
    let left = right - EACH * 2.0 - VALUE;
    for (x, act, up) in [(left, less, false), (right - EACH, more, true)] {
        let r = rect(x, y + (h - 36.0) / 2.0, EACH, 36.0);
        let over = act.is_some() && s.over == act;
        s.p.round(r, 18.0, if over { crate::draw::mix(s.c.hand, s.c.panel, 0.16) } else { s.c.panel });
        if s.c.edges {
            s.p.ring(r, 18.0, if over { 3.0 } else { 2.0 }, s.c.hand);
        }
        let ink = if act.is_some() { s.c.ink } else { crate::draw::mix(s.c.ink, s.c.panel, 0.3) };
        s.p.round(rect(x + 12.5, r.y + 16.5, 15.0, 3.0), 1.5, ink);
        if up {
            s.p.round(rect(x + 18.5, r.y + 10.5, 3.0, 15.0), 1.5, ink);
        }
        if let Some(act) = act {
            s.show_focus(rect(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0), act, s.c.ink);
            s.spot(rect(x, y, EACH, h), act);
            s.hear_button(r, act, format!("{name}, {}", if up { "more" } else { "less" }), false);
        }
    }
    let words = s.p.words(&wide(value), PLAIN, Some((VALUE - 8.0, 1)));
    let at = (left + EACH + (VALUE - words.w) / 2.0, y + (h - words.h) / 2.0);
    s.p.write(&words, at.0, at.1, s.c.ink);
    s.hear_words(rect(at.0, at.1, words.w, words.h), &format!("{name}: {value}"));
    right - left
}

/// What it is on the left, how it is on the right, in as many columns as fit. Gives where it ends.
pub fn facts(s: &mut Scene, x: f32, y: f32, w: f32, all: &[(&str, String)]) -> f32 {
    const LINE: f32 = 25.0;
    const APART: f32 = 28.0;
    let columns = ((w + APART) / 250.0).floor().clamp(1.0, 3.0) as usize;
    let each = (w + APART) / columns as f32 - APART;
    let lines = all.len().div_ceil(columns);
    for (n, (name, value)) in all.iter().enumerate() {
        let (cx, cy) = (x + (n / lines) as f32 * (each + APART), y + (n % lines) as f32 * LINE);
        if !visible(s, cy, LINE) {
            continue;
        }
        let words = s.p.words(&wide(value), SMALL, Some((each * 0.72, 1)));
        let long = s.put(cx, cy, name, SMALL, s.c.soft, each - words.w - 8.0);
        s.p.write(&words, cx + each - words.w, cy, s.c.ink);
        s.hear_words(rect(cx, cy, each.max(long), LINE), &format!("{name}: {value}"));
    }
    y + lines as f32 * LINE
}

/// Exact numbers of several things of one kind, one line for each.
pub fn table(s: &mut Scene, x: f32, y: f32, w: f32, heads: &[&str], lines: &[Vec<String>]) -> f32 {
    const LINE: f32 = 25.0;
    let rest = heads.len() - 1;
    let each = (w * 0.76 / rest as f32).min(96.0);
    for (n, line) in std::iter::once(None).chain(lines.iter().map(Some)).enumerate() {
        let cy = y + n as f32 * LINE;
        if !visible(s, cy, LINE) {
            continue;
        }
        for (i, head) in heads.iter().enumerate() {
            let (words, ink) = line.map_or((*head, s.c.soft), |l| (l[i].as_str(), s.c.ink));
            if i == 0 {
                s.put(x, cy, words, SMALL, ink, w - each * rest as f32 - 6.0);
            } else {
                s.put_right(x + w - (rest - i) as f32 * each, cy, words, SMALL, ink);
            }
        }
        if let Some(line) = line {
            let all: Vec<String> = heads.iter().zip(line).map(|(h, v)| format!("{h}: {v}")).collect();
            s.hear_words(rect(x, cy, w, LINE), &all.join(", "));
        }
    }
    y + (lines.len() + 1) as f32 * LINE
}

/// Words beside each other that narrow a list, the one that counts with a line under it.
pub fn tabs(s: &mut Scene, x: f32, y: f32, all: &[(String, Act, bool)]) -> f32 {
    let mut at = x;
    s.pen = s.c.ink;
    for (words, act, on) in all {
        at += s.button(at, y, TALL, words, *act, *on, 400.0) + 26.0;
    }
    y + TALL + 4.0
}

pub fn verdict_sign(v: Verdict) -> Drawing {
    match v {
        Verdict::Good => verdict::GOOD,
        Verdict::Weak => verdict::WEAK,
        Verdict::Bad => verdict::BAD,
        Verdict::Unknown => verdict::UNKNOWN,
    }
}

pub const COLOURS: [Colour; 8] = [0x1466F0, 0x12A150, 0xF07800, 0x5B2BE0, 0xD4148A, 0x00A7B5, 0xE5261F, 0xE0A800];

/// Does what was pressed. Gives a page if it leads to one.
pub fn press(state: &mut State, act: Act) -> Option<Page> {
    use std::sync::atomic::Ordering::Relaxed;
    match act {
        Act::Prog(key) => {
            state.prog = if state.prog == Some(key) && state.page == Page::Programs { None } else { Some(key) };
            return (state.page != Page::Programs).then_some(Page::Programs);
        }
        Act::Line(key, _) => return press(state, Act::Prog(key)),
        Act::Service(key) => {
            state.service = if state.service == Some(key) && state.page == Page::Services { None } else { Some(key) };
            return (state.page != Page::Services).then_some(Page::Services);
        }
        Act::Start(key) => {
            state.start = if state.start == Some(key) && state.page == Page::Starts { None } else { Some(key) };
            return (state.page != Page::Starts).then_some(Page::Starts);
        }
        Act::Tweak(n) => state.tweak = if state.tweak == Some(n) { None } else { Some(n) },
        Act::Open(key) => {
            if !state.open.remove(&key) {
                state.open.insert(key);
            }
        }
        Act::Tree => state.tree = !state.tree,
        Act::CloseIt => state.close_kindly(),
        Act::StopIt => state.ask_to_stop(),
        Act::PauseIt => state.pause(),
        Act::ShowFile | Act::AskVirus => {
            let path = match state.page {
                Page::Services => state.service.and_then(|k| state.service_of(k)).map(|s| s.path.clone()),
                Page::Starts => state.start.and_then(|k| state.entry_of(k)).map(|e| e.program.clone()),
                _ => state.picked().first().map(|p| p.path.clone()),
            }?;
            if act == Act::AskVirus {
                state.open_virus(path);
            } else if let Err(error) = speed_pc::programs::show_file(&path) {
                state.say(&speed_pc::why(error), false);
            }
        }
        Act::OddOne(key) => {
            let path = state.progs_of(key).first().map(|p| p.path.clone())?;
            state.open_virus(path);
        }
        Act::Which(n) => state.which[usize::from(state.page == Page::Starts)] = n,
        Act::ServiceSwitch(key) => {
            let runs = state.service_of(key).is_some_and(|s| s.state != speed_pc::services::State::Stopped);
            state.switch_service(key, !runs);
        }
        Act::ServiceAgain(key) => {
            let service = state.service_of(key).cloned()?;
            state.deed(Deed::RestartService(service.name), format!("{} was started again.", service.title));
        }
        Act::StartSwitch(key) => state.switch_start(key),
        Act::RunNow => {
            let entry = state.start.and_then(|k| state.entry_of(k)).cloned()?;
            if entry.runs_now {
                state.deed(Deed::StopTask(entry.id), format!("{} was stopped.", entry.name));
            } else {
                state.deed(Deed::RunTask(entry.id), format!("{} was started.", entry.name));
            }
        }
        Act::TweakSwitch(n) => {
            let on = state.seen.tweaks.get(n) != Some(&speed_pc::tweaks::State::On);
            let t = &speed_pc::tweaks::ALL[n];
            if on && t.fit == speed_pc::tweaks::Fit::Risky {
                state.tweak = Some(n);
            }
            state.turn_tweaks(&[n], on);
        }
        Act::GoodOnes => {
            let speed = state.page == Page::Games;
            let count = state.good_ones(if speed { speed_pc::tweaks::Kind::Speed } else { speed_pc::tweaks::Kind::Privacy }).len();
            state.question(format!("Switch on {}?", crate::say::many(count, "setting")), "These suit everybody, and nothing you use is lost. How it was is written down, so each one can go back. Windows may ask once for permission.".into(), vec![("Switch them on".into(), Todo::Kinds(speed)), ("Leave it".into(), Todo::Nothing)]);
        }
        Act::Plan(n) => {
            let plan = state.seen.power.as_ref()?.plans.get(n)?.clone();
            state.deed(Deed::Plan(plan.id), format!("{} is on.", plan.name));
        }
        Act::FastPlan => state.fastest_plan(),
        Act::Step(n, value) => state.turn_dial(speed_pc::power::Dial::ALL[n], value),
        Act::PowerBack => state.power_back(),
        Act::Tune(..) | Act::Fan => card::press(state, act),
        Act::Try => state.question("Try these numbers?".into(), "The picture may freeze for a moment. After 20 seconds the card goes back by itself, unless you say that all is well. If the PC hangs, restart it: then the card runs as it was made.".into(), vec![("Try it".into(), Todo::Try), ("Leave it".into(), Todo::Nothing)]),
        Act::CardNormal => state.card_normal(),
        Act::Count => state.count_frames(),
        Act::CountAgain => {
            state.count_frames();
            state.count_frames();
        }
        Act::Plate => {
            let on = !state.plate.load(Relaxed);
            state.plate.store(on, Relaxed);
        }
        Act::TestCpu if state.bench.is_none() => state.test_cpu(),
        Act::TestGpu if state.bench.is_none() => state.test_gpu(),
        Act::TestStop => {
            if let Some(bench) = &state.bench {
                bench.stop.store(true, Relaxed);
            }
        }
        Act::Way(n) => {
            let facts = crate::watch::whole(&state.seen)?;
            match speed_pc::safety::checks(&facts).get(n)?.way {
                speed_pc::safety::Way::Open(uri) => {
                    if let Err(error) = speed_pc::open(uri) {
                        state.say(&speed_pc::why(error), false);
                    }
                }
                speed_pc::safety::Way::Starts => return Some(Page::Starts),
                speed_pc::safety::Way::Programs => return Some(Page::Programs),
                speed_pc::safety::Way::None => (),
            }
        }
        Act::Chosen(n) => {
            let facts = crate::watch::whole(&state.seen)?;
            let id = speed_pc::safety::checks(&facts).get(n)?.id;
            let name = format!("on purpose {id}");
            if state.wishes.0.remove(&name).is_none() {
                state.wishes.0.insert(name, "yes".into());
            }
            crate::kept::keep_wishes(&state.wishes);
        }
        Act::LookHidden => state.look_for_hidden(),
        Act::ShowFind(a, b) => {
            let path = state.finds.as_ref()?.get(a)?.names.get(b)?.1.clone();
            if let Err(error) = speed_pc::programs::show_file(&path) {
                state.say(&speed_pc::why(error), false);
            }
        }
        Act::VirusFind(a, b) => {
            let path = state.finds.as_ref()?.get(a)?.names.get(b)?.1.clone();
            state.open_virus(path);
        }
        Act::Sense(n) => {
            if let Err(error) = speed_pc::open(speed_pc::spies::Sense::ALL[n].page()) {
                state.say(&speed_pc::why(error), false);
            }
        }
        Act::KeepKey => state.keep_key(),
        Act::ForgetKey => state.forget_key(),
        Act::VirusAll => {
            let count = state.to_ask().len();
            let minutes = count.div_ceil(4).max(1);
            state.question("Ask VirusTotal?".into(), format!("The numbers of {} go to virustotal.com, never the files. A free key allows four a minute, so this takes about {}. You can go on working.", crate::say::many(count, "file"), crate::say::many(minutes, "minute")), vec![("Ask".into(), Todo::VirusAll), ("Leave it".into(), Todo::Nothing)]);
        }
        Act::VirusStop => state.virus_stop.store(true, Relaxed),
        Act::Knot(column, key) => state.knot = if state.knot == Some((column, key)) || column > 2 { None } else { Some((column, key)) },
        Act::Fetch => state.question("Get the list of companies?".into(), "One file, ip2asn-combined.tsv.gz from iptoasn.com, a free public list that says which company owns which address. It is kept on this PC, and the addresses you talk to never leave it.".into(), vec![("Get it".into(), Todo::Fetch), ("Leave it".into(), Todo::Nothing)]),
        Act::Again => {
            state.watch.hurry();
            for what in [What::Starts, What::Facts, What::Power, What::Tweaks, What::Cards] {
                state.watch.look(what);
            }
            if state.page == Page::Network {
                state.look_up_names();
            }
            if state.page == Page::Hidden {
                state.look_for_hidden();
            }
            state.say("Looked again.", true);
        }
        _ => (),
    }
    None
}
