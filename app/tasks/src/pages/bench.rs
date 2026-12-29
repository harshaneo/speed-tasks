//! Tests of the processor and the graphics card: how fast they are, whether they slow down, and whether they ever get
//! something wrong.

use super::{facts, title};
use crate::draw::{BIG, PLAIN, SMALL, Scene};
use crate::drawings::{self, sign, verdict};
use crate::state::State;
use crate::{Act, say};
use speed_pc::bench::slowed;
use speed_window::{Rect, rect};

const LASTS: f32 = 15.0;

fn running(s: &mut Scene, state: &State, r: Rect, y: f32) -> f32 {
    let Some(bench) = &state.bench else { return y };
    let top = bench.seconds.iter().copied().fold(1.0, f64::max) as f32 * 1.15;
    let y = y + s.say(r.x, y, &format!("{}.", bench.at.trim_end_matches('.')), PLAIN, s.c.ink, Some((r.w, 1))).1 + 8.0;
    s.hills(rect(r.x, y, r.w, 90.0), bench.seconds.iter().map(|n| *n as f32), LASTS as usize + 1, top, s.c.panel, 0xF07800);
    let heat = state.seen.snap.card.and_then(|c| c.heat).filter(|_| bench.what == "gpu").map(|h| format!(", the card is {h:.0} °C hot")).unwrap_or_default();
    let past = bench.since.map_or(0, |t| t.elapsed().as_secs());
    s.say(r.x, y + 96.0, &format!("{past} seconds{heat}. The PC may feel slow until it is over."), SMALL, s.c.soft, Some((r.w, 2)));
    s.flow(&[("Stop the test".into(), Some(sign::STOP), Act::TestStop, false)], r.x, y + 124.0, r.right()) + 24.0
}

/// The answers, the heat and what it means.
fn verdicts(s: &mut Scene, r: Rect, mut y: f32, wrong: u64, checked: u64, seconds: &[f64], what: &str) -> f32 {
    let (mark, words) = if wrong == 0 { (verdict::GOOD, format!("All {} answers were right.", say::count(checked as usize))) } else { (verdict::BAD, format!("{} of {} answers were wrong. {what}", say::count(wrong as usize), say::count(checked as usize))) };
    s.sign(mark, r.x, y + 1.0, 20.0, false);
    y += s.say(r.x + 30.0, y, &words, PLAIN, s.c.ink, Some((r.w - 30.0, 3))).1 + 6.0;
    if let Some(slower) = slowed(seconds) {
        let (mark, words) = if slower < 0.05 { (verdict::GOOD, "It kept its speed to the end.".to_string()) } else { (verdict::WEAK, format!("It got {:.0} % slower towards the end. Usually that is heat, or a power limit.", slower * 100.0)) };
        s.sign(mark, r.x, y + 1.0, 20.0, false);
        y += s.say(r.x + 30.0, y, &words, PLAIN, s.c.ink, Some((r.w - 30.0, 3))).1 + 6.0;
    }
    y + 6.0
}

/// The runs so far, each as a bar, so that a change shows.
fn runs(s: &mut Scene, state: &State, r: Rect, mut y: f32, of: &str, which: usize, unit: &str) -> f32 {
    let all: Vec<_> = state.runs.iter().filter(|run| run.of == of && run.numbers.len() > which).collect();
    if all.len() < 2 {
        return y;
    }
    let best = all.iter().map(|run| run.numbers[which]).fold(0.0, f64::max).max(1e-9);
    y += s.say(r.x, y, "Your runs so far, the newest first", SMALL, s.c.soft, Some((r.w, 1))).1 + 4.0;
    let now = speed_pc::now();
    for run in all.iter().rev().take(6) {
        let value = run.numbers[which];
        s.put(r.x, y, &say::when(run.at, now), SMALL, s.c.ink, 130.0);
        let (rest, fill) = (s.c.panel, s.c.hand);
        let long = (r.w - 140.0 - 120.0).max(40.0);
        s.bar(rect(r.x + 140.0, y + 5.0, long, 10.0), (value / best) as f32, (rest, fill));
        s.put_right(r.right(), y, &format!("{value:.0} {unit}"), SMALL, s.c.ink);
        y += 24.0;
    }
    y + 8.0
}

fn big(s: &mut Scene, r: Rect, y: f32, number: String, unit: &str) -> f32 {
    let (w, tall) = s.say(r.x, y, &number, BIG, s.c.ink, None);
    s.put(r.x + w + 8.0, y + tall - 27.0, unit, SMALL, s.c.soft, r.w - w - 8.0);
    y + tall + 4.0
}

pub fn draw(s: &mut Scene, state: &State, r: Rect) -> f32 {
    let last = |of: &str| state.runs.iter().rev().find(|run| run.of == of);
    let sentence = match (&state.bench, last("cpu"), last("gpu")) {
        (Some(b), ..) if b.what == "cpu" => "The processor is working as hard as it can.",
        (Some(_), ..) => "The graphics card is working as hard as it can.",
        (None, None, None) => "Fifteen seconds of hard work show how fast this PC is, and whether it makes mistakes.",
        _ => "Test again after you changed something, and compare.",
    };
    let mut y = title(s, r, drawings::BENCH, "Test bench", sentence);
    let is = |what: &str| state.bench.as_ref().is_some_and(|b| b.what == what);
    let free = state.bench.is_none();

    y = s.head_with(Some(sign::CHIP), r.x, y, r.w, "Processor", state.seen.power.as_ref().and_then(|p| p.processor.as_ref()).map(|p| p.name.as_str()).unwrap_or_default());
    if is("cpu") {
        y = running(s, state, r, y);
    } else {
        if let Some(t) = &state.cpu {
            y = big(s, r, y, format!("{:.0}", t.whole_all), "MB a second with all cores, checked while it counts");
            y = facts(s, r.x, y, r.w, &[
                ("One core", format!("{:.0} MB/s", t.whole_one)), ("Sums, one core", format!("{:.2} GFLOPS", t.sums_one)), ("Sums, all cores", format!("{:.2} GFLOPS", t.sums_all)), ("Memory copies", format!("{:.1} GB/s", t.memory)),
                ("All against one", format!("{:.1} times", t.whole_all / t.whole_one.max(0.001))),
            ]) + 8.0;
            y = verdicts(s, r, y, t.wrong, t.checked, &t.seconds, "A healthy processor never does that. Go back to the normal clock and voltage, and test the memory.");
        } else if let Some(run) = last("cpu").filter(|run| run.numbers.len() > 1) {
            y = big(s, r, y, format!("{:.0}", run.numbers[1]), &format!("MB a second with all cores, {}", say::when(run.at, speed_pc::now())));
        }
        y = runs(s, state, r, y, "cpu", 1, "MB/s");
        if free {
            y = s.flow(&[("Test the processor".into(), Some(sign::START), Act::TestCpu, true)], r.x, y + 4.0, r.right());
        }
        y += 28.0;
    }

    let name = state.gpu.as_ref().map(|g| g.card.clone()).or_else(|| state.seen.cards.last().map(|c| c.name.clone())).unwrap_or_default();
    y = s.head_with(Some(sign::CARD), r.x, y, r.w, "Graphics card", &name);
    if is("gpu") {
        return running(s, state, r, y);
    }
    if let Some(g) = &state.gpu {
        y = big(s, r, y, format!("{:.0}", g.sums), "GFLOPS, billions of sums a second");
        y = facts(s, r.x, y, r.w, &[("Copies in its memory", format!("{:.0} GB/s", g.memory))]) + 8.0;
        if g.lost {
            s.sign(verdict::BAD, r.x, y + 1.0, 20.0, false);
            y += s.say(r.x + 30.0, y, "The card stopped answering and Windows had to start it again. Go back to its normal clock and voltage.", PLAIN, s.c.ink, Some((r.w - 30.0, 3))).1 + 8.0;
        }
        y = verdicts(s, r, y, g.wrong, g.checked, &g.seconds, "Its clock is too high, or its voltage too low.");
    } else if let Some(run) = last("gpu").filter(|run| !run.numbers.is_empty()) {
        y = big(s, r, y, format!("{:.0}", run.numbers[0]), &format!("GFLOPS, {}", say::when(run.at, speed_pc::now())));
    }
    y = runs(s, state, r, y, "gpu", 0, "GFLOPS");
    if free {
        y = s.flow(&[("Test the graphics card".into(), Some(sign::START), Act::TestGpu, true)], r.x, y + 4.0, r.right());
    }
    y + 10.0
}
