//! How well this PC is protected, as one number, and what to do about each part of it.

use super::{title, verdict_sign, visible};
use crate::draw::{PLAIN, SMALL, Scene, TITLE};
use crate::drawings::{self, sign};
use crate::state::State;
use crate::{Act, Page, say};
use speed_pc::safety::{self, Verdict};
use speed_pc::tweaks::Kind;
use speed_window::{Rect, rect, wide};

/// What else would do this PC good, from all the other pages.
fn advice(state: &State) -> Vec<(String, Page)> {
    let mut all = Vec::new();
    if let Some(finds) = &state.finds {
        let bad = finds.iter().filter(|f| f.verdict == Verdict::Bad).count();
        if bad > 0 {
            all.push((format!("The look for hidden programs found {}.", say::many(bad, "thing")), Page::Hidden));
        }
    } else {
        all.push(("Nobody looked for hidden programs yet since this window opened.".into(), Page::Hidden));
    }
    let odd = state.odd_ones().len();
    if odd > 0 {
        all.push((format!("{} worth a closer look.", if odd == 1 { "One program is".into() } else { format!("{odd} programs are") }), Page::Hidden));
    }
    if state.cpu.as_ref().is_some_and(|t| t.wrong > 0) || state.gpu.as_ref().is_some_and(|t| t.wrong > 0 || t.lost) {
        all.push(("The test bench found wrong answers. That can damage your files.".into(), Page::Bench));
    }
    if let Some(heat) = state.seen.snap.card.and_then(|c| c.heat).filter(|h| *h >= 85.0) {
        all.push((format!("The graphics card is {heat:.0} °C hot."), Page::Card));
    }
    let left = state.good_ones(Kind::Privacy).len();
    if left > 0 {
        all.push((format!("Windows sends more to Microsoft than it has to: {left} settings would end that."), Page::Privacy));
    }
    let starts = state.early();
    if starts > 5 {
        all.push((format!("{starts} programs start when you sign in. Fewer make the start quicker."), Page::Starts));
    }
    let memory = &state.seen.snap.gauges.memory;
    if memory.total > 0 && memory.free * 10 < memory.total {
        all.push(("Memory is almost full. Closing the biggest program helps at once.".into(), Page::Programs));
    }
    all
}

pub fn draw(s: &mut Scene, state: &State, r: Rect) -> f32 {
    let Some(facts) = crate::watch::whole(&state.seen) else {
        return title(s, r, drawings::SAFETY, "Safety", "Looking at how this PC is protected.");
    };
    let checks = safety::checks(&facts);
    let chosen: Vec<String> = checks.iter().filter(|c| state.wishes.get(&format!("on purpose {}", c.id)).is_some()).map(|c| c.id.to_string()).collect();
    let score = safety::score(&checks, &chosen);
    let open: Vec<_> = checks.iter().filter(|c| matches!(c.verdict, Verdict::Bad | Verdict::Weak) && !chosen.iter().any(|p| p == c.id)).collect();
    let sentence = match open.iter().max_by_key(|c| (c.weight * if c.verdict == Verdict::Bad { 2 } else { 1 }, c.title)) {
        Some(first) => format!("{} What helps most: {}", safety::in_words(score), first.advice),
        None => safety::in_words(score).to_string(),
    };
    let mut y = title(s, r, drawings::SAFETY, "Safety", &sentence);
    // The number stands on a line as long as the page, filled as far as it goes.
    let (w, tall) = s.say(r.x, y - 6.0, &score.to_string(), TITLE, s.c.ink, None);
    s.put(r.x + w + 10.0, y + tall - 36.0, "of 100", PLAIN, s.c.soft, 90.0);
    y += tall;
    let fill = match score { 75.. => 0x12A150, 50..75 => 0xF07800, _ => 0xE5261F };
    let (rest, fill) = (s.c.panel, if s.c.edges { s.c.hand } else { fill });
    s.bar(rect(r.x, y, r.w, 14.0), score as f32 / 100.0, (rest, fill));
    y += 38.0;

    // The worst first, and what is fine at the end.
    let mut order: Vec<usize> = (0..checks.len()).collect();
    let rank = |n: usize| {
        let c = &checks[n];
        let own = chosen.iter().any(|p| p == c.id);
        match c.verdict { Verdict::Bad if !own => 0, Verdict::Weak if !own => 1, Verdict::Unknown => 3, Verdict::Good => 4, _ => 2 }
    };
    order.sort_by_key(|&n| (rank(n), std::cmp::Reverse(checks[n].weight)));
    y = s.head(r.x, y, r.w, "What it is made of", &format!("{} of {} are fine", checks.iter().filter(|c| c.verdict == Verdict::Good).count(), checks.len()));
    for n in order {
        let c = &checks[n];
        let own = chosen.iter().any(|p| p == c.id);
        let x = r.x + 36.0;
        let room = r.right() - x;
        let is = s.p.words(&wide(&c.is), SMALL, Some((room, 3)));
        let help = s.p.words(&wide(if own { "You said that this is on purpose, so it does not count." } else { c.advice }), SMALL, Some((room, 3)));
        let open = matches!(c.verdict, Verdict::Bad | Verdict::Weak);
        let tall = 34.0 + is.h + if open { help.h + 46.0 } else { 0.0 } + 8.0;
        if visible(s, y, tall) {
            s.sign(if own { drawings::verdict::UNKNOWN } else { verdict_sign(c.verdict) }, r.x + 4.0, y + 8.0, 22.0, false);
            s.put(x, y + 7.0, c.title, PLAIN, s.c.ink, room);
            s.p.write(&is, x, y + 31.0, s.c.soft);
            s.hear_words(rect(x, y + 31.0, is.w, is.h), &format!("{} {}", c.is, c.advice));
            if open {
                s.p.write(&help, x, y + 31.0 + is.h, s.c.ink);
                let mut buttons = Vec::new();
                if c.way != safety::Way::None && !own {
                    buttons.push((c.way_name.to_string(), None, Act::Way(n), false));
                }
                buttons.push((if own { "It is not on purpose" } else { "I want it this way" }.into(), None, Act::Chosen(n), false));
                let mut at = x;
                for (words, mark, act, on) in buttons {
                    at += s.plate(at, y + 36.0 + is.h + help.h, 36.0, &words, mark, act, on, room) + 8.0;
                }
            }
        }
        y += tall;
    }
    y += 20.0;
    let more = advice(state);
    if !more.is_empty() {
        y = s.head(r.x, y, r.w, "Also worth doing", "from the other pages");
        for (words, page) in more {
            let act = Act::Go(page);
            let line = rect(r.x, y, r.w, 44.0);
            if s.over == Some(act) {
                s.p.round(line, super::round_of(line), s.c.hover);
            }
            s.shape64(page.drawing(), r.x + 2.0, y + 9.0, 26.0);
            s.put(r.x + 38.0, y + 11.0, &words, PLAIN, s.c.ink, r.w - 74.0);
            s.sign(sign::NEXT, r.right() - 26.0, y + 12.0, 20.0, false);
            s.show_focus(line, act, s.c.hand);
            s.spot(line, act);
            s.hear_button(line, act, words, false);
            y += 44.0;
        }
    }
    y
}
