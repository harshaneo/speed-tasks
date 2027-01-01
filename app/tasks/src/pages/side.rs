//! Everything about the one that was picked: in the yellow frame on the right, or below its line in a smaller window.

use crate::draw::{HEAD, PLAIN, SMALL, Scene};
use crate::drawings::{self, sign, verdict};
use crate::state::State;
use crate::watch::PAST;
use crate::{Act, Page, WITH_SIDE, say};
use speed_pc::services::{self, State as Runs};
use speed_pc::spies;
use speed_pc::trust::Seal;
use speed_pc::virus::Answer;
use speed_window::{Rect, rect};

/// The same below the line itself, where the frame has no room. Gives where the list goes on.
pub fn below(s: &mut Scene, state: &State, r: Rect, y: f32) -> f32 {
    if s.p.width() >= WITH_SIDE {
        return y;
    }
    details(s, state, r.x + 32.0, y + 12.0, (r.w - 48.0).min(520.0)).map_or(y, |end| end + 14.0)
}

/// What is known of it, on a plate of thin glass below the reel. `turn` is how far the reel still has to go: the words
/// come from where the thing comes from. Gives how tall all of it is.
pub fn draw(s: &mut Scene, state: &State, r: Rect, scroll: f32, turn: f32) -> f32 {
    let page = s.c;
    s.pane(r, 20.0, page.thin);
    s.c = page.on_sky();
    (s.pen, s.on_sky) = (s.c.ink, true);
    let (turn, room) = (turn.clamp(-1.0, 1.0), s.room);
    s.room = r.within(room);
    s.p.clip(rect(r.x, r.y + 2.0, r.w, r.h - 4.0));
    let was = s.fade(1.0 - turn.abs() * 0.85);
    let (x, top, w) = (r.x + 16.0, r.y + 16.0 - scroll + turn * 22.0, r.w - 32.0);
    let end = details(s, state, x, top, w).unwrap_or_else(|| {
        let words = match state.page { Page::Programs => "Press a program to see everything about it.", Page::Services => "Press a service to see what it is for.", _ => "Press a line to see what it starts." };
        top + s.say(x, top, words, PLAIN, s.c.ink, Some((w, 3))).1
    });
    s.p.faint(was);
    s.p.unclip();
    (s.c, s.pen, s.on_sky, s.room) = (page, page.ink, false, room);
    end + 12.0 - top + 16.0
}

/// Gives where it ends, or None if nothing is picked.
pub fn details(s: &mut Scene, state: &State, x: f32, y: f32, w: f32) -> Option<f32> {
    match state.page {
        Page::Programs => program(s, state, x, y, w),
        Page::Services => service(s, state, x, y, w),
        Page::Starts => start(s, state, x, y, w),
        _ => None,
    }
}

fn top(s: &mut Scene, path: Option<&str>, name: &str, under: &str, x: f32, y: f32, w: f32) -> f32 {
    match path { Some(path) => s.program(path, x, y, 48.0), None => s.shape64(drawings::SERVICES, x, y, 48.0) }
    let (_, tall) = s.say(x + 60.0, y - 2.0, name, HEAD, s.c.ink, Some((w - 60.0, 2)));
    let (_, more) = s.say(x + 60.0, y - 2.0 + tall, under, SMALL, s.c.soft, Some((w - 60.0, 2)));
    (y + tall + more).max(y + 48.0) + 10.0
}

/// A sign with a sentence beside it.
fn note(s: &mut Scene, drawing: drawings::Drawing, words: &str, x: f32, y: f32, w: f32) -> f32 {
    s.sign(drawing, x, y + 1.0, 18.0, false);
    y + s.say(x + 26.0, y, words, SMALL, s.c.ink, Some((w - 26.0, 4))).1 + 5.0
}

fn seal(s: &mut Scene, state: &State, seal: Option<&Seal>, path: &str, x: f32, mut y: f32, w: f32) -> f32 {
    y = match seal {
        Some(Seal::Good(who)) => note(s, verdict::GOOD, &format!("Signed by {who}, and not changed since."), x, y, w),
        Some(Seal::None) => note(s, verdict::WEAK, "Nobody signed it, so its maker cannot be checked.", x, y, w),
        Some(Seal::Broken) => note(s, verdict::BAD, "Its file was changed after it was signed.", x, y, w),
        Some(Seal::Doubtful(who)) => note(s, verdict::WEAK, &format!("Signed as {who}, but Windows does not trust that signature."), x, y, w),
        None => y,
    };
    match state.answers.get(path) {
        Some(Ok(Answer::Unknown)) => note(s, verdict::UNKNOWN, "VirusTotal never saw this file.", x, y, w),
        Some(Ok(Answer::Known { bad: 0, of })) => note(s, verdict::GOOD, &format!("VirusTotal: none of {of} scanners finds anything."), x, y, w),
        Some(Ok(Answer::Known { bad, of })) => note(s, if *bad > 3 { verdict::BAD } else { verdict::WEAK }, &format!("VirusTotal: {bad} of {of} scanners say it is bad."), x, y, w),
        _ => y,
    }
}

fn facts(s: &mut Scene, x: f32, mut y: f32, w: f32, all: &[(&str, String)]) -> f32 {
    for (name, value) in all.iter().filter(|f| !f.1.is_empty()) {
        let long = s.put(x, y, name, SMALL, s.c.soft, w * 0.5);
        let words = s.p.words(&speed_window::wide(value), SMALL, Some((w - long - 14.0, 1)));
        s.p.write(&words, x + w - words.w, y, s.c.ink);
        s.hear_words(rect(x, y, w, 23.0), &format!("{name}: {value}"));
        y += 23.0;
    }
    y + 6.0
}

fn program(s: &mut Scene, state: &State, x: f32, y: f32, w: f32) -> Option<f32> {
    let all = state.picked();
    let first = *all.first()?;
    let sum = |f: fn(&crate::watch::Prog) -> f64| all.iter().map(|p| f(p)).sum::<f64>();
    let under = if first.company.is_empty() { first.file.clone() } else { first.company.clone() };
    let mut y = top(s, Some(&first.path), &first.name, &under, x, y, w);
    if all.iter().any(|p| p.stuck) {
        y = note(s, verdict::WEAK, "Its window does not answer.", x, y, w);
    }
    if let Some(what) = spies::far_hand(&first.file) {
        y = note(s, sign::EYE, &format!("{what} lets somebody else see and control this PC. Fine if you use it yourself."), x, y, w);
    }
    y = seal(s, state, first.seal.as_ref(), &first.path, x, y, w);
    // The services in it can be stopped right here.
    let hosted: Vec<_> = all.iter().flat_map(|p| &p.services).collect();
    if !hosted.is_empty() {
        y = s.head(x, y + 6.0, w, "Services in it", "");
        for (name, title) in hosted.iter().take(8) {
            let key = crate::state::service_id(name);
            let can = state.service_of(key).is_some_and(|v| v.can_stop) && !services::is_needed(name);
            const BUTTON: f32 = 86.0;
            let long = s.put(x, y + 9.0, title, SMALL, s.c.ink, w - BUTTON - 8.0);
            let act = Act::Service(key);
            s.spot(rect(x, y, long, 38.0), act);
            s.hear_button(rect(x, y, long, 38.0), act, title.clone(), false);
            if s.over == Some(act) {
                s.stripe(rect(x, y + 30.0, long, 2.0), s.c.ink);
            }
            if can {
                s.plate(x + w - BUTTON, y, 38.0, "Stop", None, Act::ServiceSwitch(key), false, BUTTON);
            } else {
                s.put_right(x + w - 6.0, y + 9.0, "Needed", SMALL, s.c.soft);
            }
            y += 40.0;
        }
        if hosted.len() > 8 {
            y += s.say(x, y, &format!("And {} more, on the page Services.", hosted.len() - 8), SMALL, s.c.soft, Some((w, 2))).1;
        }
        y += 10.0;
    }
    // Beside the page the curve is in the reel already.
    if !s.on_sky {
        let past = state.watch.past_of(&all.iter().map(|p| p.who()).collect::<Vec<_>>());
        let cpu = past.iter().map(|p| p.0).fold(5.0, f32::max);
        s.hills(rect(x, y, w, 50.0), past.iter().map(|p| p.0), PAST, cpu * 1.15, s.c.panel, s.c.hand);
        y += 52.0;
        y += s.say(x, y, &format!("Processor in the last 90 seconds, at most {}", say::percent(past.iter().map(|p| p.0).fold(0.0, f32::max))), SMALL, s.c.soft, Some((w, 2))).1 + 8.0;
    }
    let now = speed_pc::now();
    let lines = state.seen.snap.lines.iter().filter(|l| l.there.is_some() && all.iter().any(|p| p.pid == l.pid)).count();
    y = facts(s, x, y, w, &[
        ("Processor", say::percent(sum(|p| p.cpu as f64) as f32)), ("Memory", say::size(sum(|p| p.memory as f64))), ("Drives", say::speed(sum(|p| p.disk))), ("Graphics", say::percent(sum(|p| p.graphics as f64) as f32)), ("Card memory", say::size(sum(|p| p.graphics_memory as f64))),
        ("Connections", say::count(lines)), ("Threads", say::count(all.iter().map(|p| p.threads as usize).sum())), ("Handles", say::count(all.iter().map(|p| p.handles as usize).sum())), ("Runs since", say::when(first.born, now)),
        ("Runs as", if first.admin { format!("{}, administrator", first.user) } else { first.user.clone() }), ("Number", if all.len() == 1 { first.pid.to_string() } else { format!("{} of them", all.len()) }),
    ]);
    let command = if first.command.is_empty() { &first.path } else { &first.command };
    if !command.is_empty() {
        y += s.say(x, y, command, SMALL, s.c.soft, Some((w, 5))).1 + 8.0;
    }
    Some(y)
}

fn service(s: &mut Scene, state: &State, x: f32, y: f32, w: f32) -> Option<f32> {
    let key = state.service?;
    let v = state.service_of(key)?;
    let how = match v.state { Runs::Running => "It is running.", Runs::Stopped => "It is stopped.", Runs::Paused => "It is paused.", Runs::Changing => "It is starting or stopping." };
    let mut y = top(s, None, &v.title, how, x, y, w);
    if !v.about.is_empty() {
        y += s.say(x, y, &v.about, SMALL, s.c.ink, Some((w, 8))).1 + 10.0;
    }
    if services::is_needed(&v.name) {
        y = note(s, sign::LOCK, "Windows cannot do without it.", x, y, w);
    }
    if let Some(known) = state.seen.known.get(&v.path) {
        y = seal(s, state, known.1.as_ref(), &v.path, x, y, w);
    }
    let host = state.seen.snap.progs.iter().find(|p| p.pid == v.pid && v.pid != 0);
    y = facts(s, x, y + 4.0, w, &[("Its short name", v.name.clone()), ("Starts", v.start.name().into()), ("Runs as", v.user.clone()), ("Runs in", host.map(|p| p.file.clone()).unwrap_or_default()), ("Memory of that", host.map(|p| say::size(p.memory as f64)).unwrap_or_default())]);
    if let Some(p) = host {
        s.plate(x, y, 38.0, "Show its program", None, Act::Prog(crate::state::group_of(p)), false, w);
        y += 48.0;
    }
    let leaning = if v.state == Runs::Running { services::leaning_on(&v.name) } else { Vec::new() };
    if !leaning.is_empty() {
        y += s.say(x, y, &format!("These need it: {}.", leaning.join(", ")), SMALL, s.c.ink, Some((w, 5))).1 + 8.0;
    }
    if !v.path.is_empty() {
        y += s.say(x, y, &v.path, SMALL, s.c.soft, Some((w, 4))).1 + 8.0;
    }
    Some(y)
}

fn start(s: &mut Scene, state: &State, x: f32, y: f32, w: f32) -> Option<f32> {
    let e = state.entry_of(state.start?)?;
    let known = state.seen.known.get(&e.program);
    let maker = known.map(|k| k.0.company.clone()).filter(|c| !c.is_empty()).unwrap_or(e.author.clone());
    let mut y = top(s, Some(&e.program), &e.name, &maker, x, y, w);
    if !e.about.is_empty() {
        y += s.say(x, y, &e.about, SMALL, s.c.ink, Some((w, 8))).1 + 10.0;
    }
    if let Some(known) = known {
        y = seal(s, state, known.1.as_ref(), &e.program, x, y, w);
    }
    if e.hidden {
        y = note(s, sign::EYE, "It hides itself in the Task Scheduler of Windows.", x, y, w);
    }
    let now = speed_pc::now();
    let time = |t: u64| if t == 0 { String::new() } else { say::when(t, now) };
    y = facts(s, x, y + 4.0, w, &[("Now", if e.on { "on" } else { "off" }.into()), ("Last time", time(e.last)), ("Next time", time(e.next)), ("Ended with", if e.last != 0 && e.result != 0 { format!("0x{:X}", e.result) } else { String::new() })]);
    y += s.say(x, y, &format!("Starts {}.", lower(&e.when)), SMALL, s.c.ink, Some((w, 4))).1 + 8.0;
    if !e.command.is_empty() {
        y += s.say(x, y, &e.command, SMALL, s.c.soft, Some((w, 6))).1 + 8.0;
    }
    Some(y)
}

fn lower(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|c| c.to_lowercase().chain(letters).collect()).unwrap_or_default()
}
