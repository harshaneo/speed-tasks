//! The panel on the left that talks: what you can do now, and where you can go. Everything on it keeps its place.

use crate::draw::{AIR, PLAIN, SMALL, Scene, mix};
use crate::drawings::{Drawing, sign};
use crate::state::State;
use crate::{Act, Page};
use speed_pc::safety::Verdict;
use speed_pc::services;
use speed_window::{Font, Outline, Rect, rect, wide};

/// How wide it is, up to the page. Its glass goes on a little under that.
pub const WIDE: f32 = 266.0;
pub const UNDER: f32 = 30.0;
const HEAD: f32 = 40.0;
const LINE: f32 = 33.0;
/// How round the place is that one is in, and the corners where it goes over into the page.
const ROUND: f32 = 16.5;
const FOOT: f32 = 15.0;
const FOLD: &str = "M10 5.2L17.6 12.8L15.2 15.2L10 10L4.8 15.2L2.4 12.8z";
const UNFOLD: &str = "M10 14.8L2.4 7.2L4.8 4.8L10 10L15.2 4.8L17.6 7.2z";
const NAMES: [&str; 2] = ["What do you want to do?", "Where to?"];

pub struct Job {
    pub sign: Drawing,
    pub words: String,
    /// None: not now.
    pub act: Option<Act>,
}

/// What can be done on this page, with what was picked.
pub fn jobs(state: &State) -> Vec<Job> {
    let job = |sign, words: &str, act: Act, can: bool| Job { sign, words: words.into(), act: can.then_some(act) };
    match state.page {
        Page::Programs => {
            let picked = state.picked();
            let (some, free) = (!picked.is_empty(), picked.iter().any(|p| !State::is_needed(p)));
            let file = picked.iter().any(|p| !p.path.is_empty());
            vec![
                job(sign::CLOSE_KIND, "Close it", Act::CloseIt, picked.iter().any(|p| p.window.is_some())),
                job(sign::STOP, "Stop it", Act::StopIt, free),
                if some && picked.iter().all(|p| p.paused) { job(sign::START, "Let it go on", Act::PauseIt, free) } else { job(sign::PAUSE, "Pause it", Act::PauseIt, free) },
                job(sign::BIG, "How important it is", Act::RankIt, free),
                job(sign::FOLDER, "Show its file", Act::ShowFile, file),
                job(sign::SHIELD, "Ask VirusTotal", Act::AskVirus, file),
            ]
        }
        Page::Services => {
            let service = state.service.and_then(|k| Some((k, state.service_of(k)?)));
            let runs = service.is_some_and(|s| s.1.state == services::State::Running);
            let key = service.map_or(0, |s| s.0);
            vec![
                if runs { job(sign::STOP, "Stop it", Act::ServiceSwitch(key), true) } else { job(sign::START, "Start it", Act::ServiceSwitch(key), service.is_some()) },
                job(sign::REPEAT, "Stop and start again", Act::ServiceAgain(key), runs),
                job(sign::HAPPENED, "When it starts", Act::ServiceStart(key), service.is_some()),
                job(sign::FOLDER, "Show its file", Act::ShowFile, service.is_some_and(|s| !s.1.path.is_empty())),
                job(sign::SHIELD, "Ask VirusTotal", Act::AskVirus, service.is_some_and(|s| !s.1.path.is_empty())),
            ]
        }
        Page::Starts => {
            let entry = state.start.and_then(|k| Some((k, state.entry_of(k)?)));
            let (key, on) = entry.map_or((0, false), |e| (e.0, e.1.on));
            let task = entry.filter(|e| e.1.from == speed_pc::starts::From::Task);
            let file = entry.is_some_and(|e| e.1.program.contains('\\'));
            vec![
                if on { job(sign::STOP, "Switch it off", Act::StartSwitch(key), true) } else { job(sign::START, "Switch it on", Act::StartSwitch(key), entry.is_some()) },
                if task.is_some_and(|t| t.1.runs_now) { job(sign::PAUSE, "Stop it now", Act::RunNow, true) } else { job(sign::ONCE, "Run it now", Act::RunNow, task.is_some()) },
                job(sign::FOLDER, "Show its file", Act::ShowFile, file),
                job(sign::SHIELD, "Ask VirusTotal", Act::AskVirus, file),
            ]
        }
        Page::Network => vec![job(sign::REPEAT, "Look again", Act::Again, true), job(sign::EYE, "Show everything", Act::Knot(9, 0), state.knot.is_some())],
        Page::Power => vec![job(sign::START, "Add the fastest plan", Act::FastPlan, true), job(sign::UNDO, "Put it back as it was", Act::PowerBack, true)],
        Page::Card => vec![job(sign::START, "Try these numbers", Act::Try, state.tune.is_some()), job(sign::UNDO, "As it was made", Act::CardNormal, state.card().is_some())],
        Page::Games => vec![
            job(if state.count.is_some() { sign::STOP } else { sign::START }, if state.count.is_some() { "Stop counting" } else { "Count the frames" }, Act::Count, true),
            job(sign::PICK, "Switch on what suits all", Act::GoodOnes, !state.good_ones(speed_pc::tweaks::Kind::Speed).is_empty()),
        ],
        Page::Privacy => vec![job(sign::PICK, "Switch on what suits all", Act::GoodOnes, !state.good_ones(speed_pc::tweaks::Kind::Privacy).is_empty())],
        Page::Bench => {
            let free = state.bench.is_none();
            vec![job(sign::START, "Test the processor", Act::TestCpu, free), job(sign::START, "Test the graphics card", Act::TestGpu, free), job(sign::STOP, "Stop the test", Act::TestStop, !free)]
        }
        Page::Safety => vec![job(sign::REPEAT, "Look again", Act::Again, true), job(sign::EYE, "Look for hidden programs", Act::Go(Page::Hidden), true)],
        Page::Hidden => vec![
            job(sign::REPEAT, "Look again", Act::LookHidden, state.looking.is_none()),
            if state.virus_left.is_some() { job(sign::STOP, "Stop asking VirusTotal", Act::VirusStop, true) } else { job(sign::SHIELD, "Ask VirusTotal about all", Act::VirusAll, state.has_key) },
        ],
        Page::Now => vec![job(sign::APPS, "See every program", Act::Go(Page::Programs), true), job(sign::EYE, "Look for hidden programs", Act::Go(Page::Hidden), true), job(sign::START, "Test this PC", Act::Go(Page::Bench), true)],
    }
}

/// `page` is how much of the page beside it is there: 0 while something is as big as the window.
pub fn draw(s: &mut Scene, state: &State, jobs: &[Job], r: Rect, folded: [bool; 2], (scroll, most): &mut (f32, f32), page: f32) {
    s.spot(r, Act::Panel);
    let tall = 6.0 + HEAD * 2.0 + if folded[0] { 0.0 } else { jobs.len() as f32 * LINE + 8.0 } + if folded[1] { 0.0 } else { Page::ALL.len() as f32 * LINE + 18.0 };
    *most = (tall - r.h).max(0.0);
    *scroll = scroll.clamp(0.0, *most);
    let mut y = r.y + 6.0 - *scroll;
    head(s, rect(r.x, y, r.w, HEAD), 0, folded[0]);
    y += HEAD;
    if !folded[0] {
        for job in jobs {
            line(s, rect(r.x, y, r.w, LINE), job, false);
            y += LINE;
        }
        y += 8.0;
    }
    head(s, rect(r.x, y, r.w, HEAD), 1, folded[1]);
    y += HEAD;
    if !folded[1] {
        let now = Page::ALL.into_iter().position(|p| p == state.page).unwrap_or(0);
        // It is one piece with the page, and goes over to where one is now. How much can be done above it does not count.
        let to = s.glide("place", 0, rect(r.x + 8.0, now as f32 * LINE, r.w - 8.0, LINE));
        here_is(s, rect(to.x, to.y + y, to.w, to.h), page);
        for page in Page::ALL {
            place(s, state, rect(r.x, y, r.w, LINE), page, false);
            y += LINE;
        }
    }
    if *most > 0.0 {
        let part = r.h / tall;
        let (top, end) = (r.y + 20.0, r.h - 40.0);
        s.stripe_up(rect(r.right() - 7.0, top + *scroll / tall * end, 4.0, end * part), if s.c.edges { s.c.ink } else { mix(s.c.hand, s.c.glass.0, 0.45) });
    }
}

/// The white shape behind the place one is in.
fn here_is(s: &mut Scene, r: Rect, page: f32) {
    let round = ROUND.min(r.h / 2.0);
    if s.c.edges {
        s.slab(r, round, s.c.ground);
        return s.p.ring(r, round, 3.0, s.c.hand);
    }
    let (right, bottom) = (r.right(), r.bottom());
    if page > 0.0 {
        let was = s.fade(page);
        let line = Outline::at(right, r.y - FOOT).round(right - FOOT, r.y, false).line(r.x + round, r.y).round(r.x, r.y + round, true);
        let line = line.line(r.x, bottom - round).round(r.x + round, bottom, false).line(right - FOOT, bottom).round(right, bottom + FOOT, true);
        // A little of it lies on the page, so there is never a line between them.
        s.p.outline(&line.line(right + 2.0, bottom + FOOT).line(right + 2.0, r.y - FOOT), s.c.ground);
        s.p.faint(was);
    }
    if page < 1.0 {
        let was = s.fade((1.0 - page) * 0.6);
        s.p.round(rect(r.x, r.y, r.w - 8.0, r.h), round, s.c.ground);
        s.p.faint(was);
    }
}

fn head(s: &mut Scene, r: Rect, n: usize, folded: bool) {
    let act = Act::Fold(n);
    let ink = s.c.ink;
    let words = s.p.words(&wide(NAMES[n]), Font { spacing: -0.01, ..PLAIN }, Some((r.w - 54.0, 1)));
    let top = r.y + (r.h - words.h) / 2.0;
    s.p.write(&words, r.x + 20.0, top, ink);
    s.p.shape(if folded { UNFOLD } else { FOLD }, rect(0.0, 0.0, 20.0, 20.0), rect(r.right() - 30.0, r.y + (r.h - 14.0) / 2.0, 14.0, 14.0), false, ink);
    if s.over == Some(act) {
        s.stripe(rect(r.x + 20.0, top + words.baseline + 5.0, words.w, 2.0), ink);
    }
    s.show_focus(rect(r.x + 8.0, r.y, r.w - 16.0, r.h), act, ink);
    s.spot(r, act);
    s.hear_button(r, act, format!("{}, {}", NAMES[n], if folded { "closed" } else { "open" }), false);
}

fn line(s: &mut Scene, r: Rect, job: &Job, narrow: bool) {
    let left = if narrow { 10.0 } else { 18.0 };
    if job.act.is_some() && s.over == job.act {
        let was = s.fade(if s.c.edges { 0.0 } else { 0.14 });
        s.p.round(rect(r.x + if narrow { 2.0 } else { 8.0 }, r.y + (r.h - LINE) / 2.0, r.w - if narrow { 4.0 } else { 16.0 }, LINE), LINE / 2.0, s.c.hand);
        s.p.faint(was);
    }
    let size = if job.act.is_some_and(|act| s.is_pressed(act)) { 17.0 } else { 20.0 };
    s.sign(job.sign, r.x + left + 13.0 - size / 2.0, r.y + (r.h - size) / 2.0, size, job.act.is_none());
    let x = r.x + left + 26.0 + if narrow { 8.0 } else { 12.0 };
    let words = s.p.words(&wide(&job.words), PLAIN, Some((r.right() - x - 8.0, 1)));
    let down = if job.act.is_some_and(|act| s.is_pressed(act)) { 1.5 } else { 0.0 };
    let top = r.y + (r.h - words.h) / 2.0 + down;
    let ink = match job.act {
        Some(_) => s.c.ink,
        None if s.c.edges => mix(s.c.ink, s.c.ground, 0.6),
        None => s.c.soft,
    };
    s.p.write(&words, x, top, ink);
    let Some(act) = job.act else { return s.hear_words(r, &format!("{}, not now", job.words)) };
    if s.over == Some(act) && s.c.edges {
        s.stripe(rect(x, top + words.baseline + 5.0, words.w, 2.0), ink);
    }
    s.show_focus(rect(r.x + 8.0, r.y, r.w - 16.0, r.h), act, ink);
    s.spot(r, act);
    s.hear_button(r, act, job.words.clone(), false);
}

/// Whether something there wants to be looked at.
fn calls(state: &State, page: Page) -> bool {
    match page {
        Page::Hidden => state.finds.as_ref().is_some_and(|f| f.iter().any(|f| f.verdict == Verdict::Bad)) || state.uses.iter().any(|u| u.to.is_none()),
        Page::Programs => state.seen.snap.progs.iter().any(|p| p.stuck),
        _ => false,
    }
}

fn place(s: &mut Scene, state: &State, r: Rect, page: Page, narrow: bool) {
    let (left, act, on) = (if narrow { 10.0 } else { 18.0 }, Act::Go(page), state.page == page);
    if on && narrow {
        s.slab(rect(r.x + 2.0, r.y + 4.0, r.w - 4.0, r.h - 8.0), ROUND, s.c.ground);
    }
    s.shape64(page.drawing(), r.x + left + 1.0, r.y + (r.h - 24.0) / 2.0, 24.0);
    let x = r.x + left + 26.0 + if narrow { 8.0 } else { 12.0 };
    let words = s.p.words(&wide(page.name()), PLAIN, Some((r.right() - x - 8.0, 1)));
    let top = r.y + (r.h - words.h) / 2.0;
    s.p.write(&words, x, top, s.c.ink);
    if s.over == Some(act) {
        s.stripe(rect(x, top + words.baseline + 5.0, words.w, 2.0), if s.c.edges { s.c.ink } else { s.c.hand });
    }
    let calls = calls(state, page);
    if calls && !narrow {
        s.shape_sign(crate::drawings::verdict::WEAK, r.right() - 40.0, r.y + (r.h - 18.0) / 2.0, 18.0);
    }
    s.show_focus(rect(r.x + 8.0, r.y, r.w - 16.0, r.h), act, s.c.ink);
    s.spot(r, act);
    s.hear_button(r, act, format!("{}{}", page.name(), if calls { ", look at this" } else { "" }), on);
}

/// In a narrow window it is two lines above the page: the places, and what can be done. Gives how tall they are.
pub fn rows(s: &mut Scene, state: &State, jobs: &[Job], r: Rect) -> f32 {
    const TALL: f32 = 42.0;
    let all = rect(r.x + AIR / 2.0, r.y, r.w - AIR, TALL * 2.0 + 6.0);
    s.pane(all, 20.0, s.c.glass);
    let r = rect(all.x + 6.0, all.y + 3.0, all.w - 12.0, TALL * 2.0);
    s.room = r;
    s.p.clip(r);
    // All places have to fit, so only the one you are in has its name.
    let each = 46f32;
    let name = s.width(state.page.name()) + 10.0 + 26.0 + 8.0 + 12.0;
    let step = ((r.w - name) / (Page::ALL.len() - 1) as f32).min(each);
    let mut x = r.x;
    for page in Page::ALL {
        let w = if page == state.page { name } else { step };
        if page == state.page {
            place(s, state, rect(x, r.y, w, TALL), page, true);
        } else {
            let (at, act) = (rect(x, r.y, w, TALL), Act::Go(page));
            s.shape64(page.drawing(), x + (w - 26.0) / 2.0, r.y + 8.0, 26.0);
            if s.over == Some(act) {
                s.stripe(rect(x + (w - 26.0) / 2.0, r.y + 37.0, 26.0, 2.0), s.c.ink);
            }
            s.show_focus(at, act, s.c.ink);
            s.spot(at, act);
            s.hear_button(at, act, page.name().into(), false);
        }
        x += w;
    }
    let mut x = r.x;
    for job in jobs.iter().filter(|j| j.act.is_some()) {
        let w = s.width(&job.words) + 10.0 + 26.0 + 8.0 + 11.0;
        if x + w > r.right() {
            break;
        }
        line(s, rect(x, r.y + TALL, w, TALL), job, true);
        x += w;
    }
    if jobs.iter().all(|j| j.act.is_none()) {
        s.put(r.x + 16.0, r.y + TALL + 13.0, "Press a line to see what you can do with it.", SMALL, s.c.soft, r.w - 32.0);
    }
    s.p.unclip();
    all.h + 8.0
}
