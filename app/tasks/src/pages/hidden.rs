//! What hides from the list of programs, who can watch or listen, and what VirusTotal thinks of it all.

use super::{title, verdict_sign, visible};
use crate::draw::{PLAIN, SMALL, Scene, TALL, number};
use crate::drawings::{self, sign, verdict};
use crate::state::{State, group_of};
use crate::{Act, say};
use speed_pc::hidden::{Find, LOOKS};
use speed_pc::safety::Verdict;
use speed_pc::spies::{self, Sense};
use speed_pc::virus::Answer;
use speed_window::{Rect, Role, Thing, rect, wide};

fn find(s: &mut Scene, r: Rect, y: f32, n: usize, f: &Find) -> f32 {
    const MOST: usize = 6;
    const NAME: f32 = 38.0;
    let x = r.x + 36.0;
    let room = r.right() - x;
    let is = s.p.words(&wide(&f.is), SMALL, Some((room, 3)));
    let how = s.p.words(&wide(&f.how), SMALL, Some((room, 3)));
    let help = s.p.words(&wide(&f.advice), SMALL, Some((room, 4)));
    let bad = matches!(f.verdict, Verdict::Bad | Verdict::Weak);
    let names = if bad { f.names.len().min(MOST) } else { 0 };
    let tall = 34.0 + is.h + how.h + if f.advice.is_empty() { 0.0 } else { help.h } + names as f32 * NAME + if bad && f.names.len() > MOST { 22.0 } else { 0.0 } + 12.0;
    if !visible(s, y, tall) {
        return tall;
    }
    s.sign(verdict_sign(f.verdict), r.x + 4.0, y + 8.0, 22.0, false);
    s.put(x, y + 7.0, &f.title, PLAIN, s.c.ink, room);
    let mut at = y + 31.0;
    s.p.write(&is, x, at, s.c.ink);
    s.hear_words(rect(x, at, is.w, is.h), &format!("{} {}", f.is, f.advice));
    at += is.h;
    if !f.advice.is_empty() {
        s.p.write(&help, x, at, s.c.ink);
        at += help.h;
    }
    s.p.write(&how, x, at, s.c.soft);
    at += how.h + 2.0;
    for (m, (name, path)) in f.names.iter().take(names).enumerate() {
        let file = path.contains('\\');
        let mut right = r.right();
        if file {
            for (words, act) in [("VirusTotal", Act::VirusFind(n, m)), ("Show its file", Act::ShowFind(n, m))] {
                let w = s.plate_width(words, None);
                right -= w;
                s.plate(right, at + 2.0, NAME - 4.0, words, None, act, false, w);
                right -= 8.0;
            }
        }
        s.put(x, at + 9.0, name, SMALL, s.c.ink, right - x);
        at += NAME;
    }
    if bad && f.names.len() > MOST {
        s.put(x, at, &format!("and {} more", f.names.len() - MOST), SMALL, s.c.soft, room);
    }
    tall
}

fn senses(s: &mut Scene, state: &State, r: Rect, mut y: f32) -> f32 {
    let now = speed_pc::now();
    for (n, sense) in Sense::ALL.into_iter().enumerate() {
        let mut uses: Vec<_> = state.uses.iter().filter(|u| u.sense == sense).collect();
        uses.sort_by_key(|u| (u.to.is_some(), std::cmp::Reverse(u.from)));
        let live = uses.iter().filter(|u| u.to.is_none()).count();
        let tall = 40.0 + uses.len().min(4) as f32 * 28.0 + if uses.is_empty() { 0.0 } else { 6.0 };
        if visible(s, y, tall) {
            s.sign(if live > 0 { verdict::WEAK } else { sign::EYE }, r.x + 4.0, y + 8.0, 22.0, false);
            let words = "Who is allowed";
            let w = s.width(words);
            s.pen = s.c.ink;
            s.button(r.right() - w - 4.0, y, 38.0, words, Act::Sense(n), false, 200.0);
            let what = if uses.is_empty() { "nobody so far".to_string() } else if live > 0 { "used right now".into() } else { "not used right now".into() };
            let long = s.put(r.x + 36.0, y + 8.0, sense.name(), PLAIN, s.c.ink, r.w - w - 60.0);
            s.put(r.x + 46.0 + long, y + 10.0, &what, SMALL, s.c.soft, (r.w - w - 60.0 - long).max(1.0));
            for (m, u) in uses.iter().take(4).enumerate() {
                let at = y + 38.0 + m as f32 * 28.0;
                s.program(&u.path, r.x + 38.0, at + 1.0, 20.0);
                let when = if u.to.is_none() { "right now".into() } else { say::when(u.from, now) };
                let when = if u.allowed { when } else { format!("{when}, forbidden since") };
                let long = s.put_right(r.right() - 4.0, at, &when, SMALL, if u.to.is_none() { s.c.ink } else { s.c.soft });
                s.put(r.x + 66.0, at, &u.name, SMALL, s.c.ink, r.w - 80.0 - long);
            }
        }
        y += tall;
    }
    y
}

fn virus(s: &mut Scene, state: &State, r: Rect, mut y: f32) -> f32 {
    y += s.say(r.x, y, "About 70 virus scanners look at one file. Only the number of a file is asked for, never the file itself.", PLAIN, s.c.ink, Some((r.w, 3))).1 + 10.0;
    if state.has_key {
        let left = state.to_ask().len();
        if let Some((done, of)) = state.virus_left {
            let (rest, fill) = (s.c.rest, s.c.hand);
            s.bar(rect(r.x, y, r.w.min(420.0), 10.0), done as f32 / of.max(1) as f32, (rest, fill));
            y += 16.0 + s.say(r.x, y + 16.0, &format!("{done} of {of} asked. Free keys may ask four a minute."), SMALL, s.c.soft, Some((r.w, 1))).1 + 8.0;
            y = s.flow(&[("Stop asking".into(), Some(sign::STOP), Act::VirusStop, false)], r.x, y, r.right());
        } else {
            y = s.flow(&[(if left == 0 { "All were asked".into() } else { format!("Ask about {}", say::many(left, "file")) }, Some(sign::SHIELD), Act::VirusAll, left > 0), ("Forget the key".into(), Some(sign::DELETE), Act::ForgetKey, false)], r.x, y, r.right());
        }
        y += 14.0;
        let mut answers: Vec<_> = state.answers.iter().filter_map(|(path, a)| Some((path, a.as_ref().ok()?))).collect();
        answers.sort_by_key(|(path, a)| (std::cmp::Reverse(match a { Answer::Known { bad, .. } => *bad as i64, Answer::Unknown => -1 }), path.to_string()));
        for (path, a) in answers {
            const LINE: f32 = 34.0;
            if visible(s, y, LINE) {
                let (mark, words) = match a {
                    Answer::Unknown => (verdict::UNKNOWN, "never seen there".to_string()),
                    Answer::Known { bad: 0, of } => (verdict::GOOD, format!("0 of {of}")),
                    Answer::Known { bad, of } => (if *bad > 3 { verdict::BAD } else { verdict::WEAK }, format!("{bad} of {of} say it is bad")),
                };
                s.sign(mark, r.x + 4.0, y + 6.0, 20.0, false);
                s.program(path, r.x + 36.0, y + 5.0, 22.0);
                let long = s.put_right(r.right(), y + 7.0, &words, SMALL, s.c.ink);
                s.put(r.x + 66.0, y + 6.0, path.rsplit('\\').next().unwrap_or(path), PLAIN, s.c.ink, r.w - 80.0 - long);
            }
            y += LINE;
        }
        return y;
    }
    y += s.say(r.x, y, "Without a key you can open the answer about one program in your browser, from its page. With your own free key from virustotal.com this window asks about all of them. A free key is for private use only.", SMALL, s.c.soft, Some((r.w, 4))).1 + 10.0;
    // The field is never read out, and shows dots.
    let w = r.w.min(460.0);
    let field = rect(r.x, y, w - 118.0, TALL);
    s.p.round(field, TALL / 2.0, s.c.paper);
    s.p.ring(field, TALL / 2.0, 2.0, if s.typing_in == Some(Act::Key) { s.c.hand } else { s.c.rest });
    let paper = s.c.on_paper();
    let page = std::mem::replace(&mut s.c, paper);
    s.pen = s.c.ink;
    s.p.clip(field);
    let shown = state.key.dots();
    let dots = s.p.words(shown.text(), PLAIN, None);
    let top = y + (TALL - s.p.words(&wide("A"), PLAIN, None).h) / 2.0;
    if state.key.is_empty() {
        s.put(field.x + 14.0, top, "Your key", PLAIN, s.c.soft, field.w - 20.0);
    }
    let slide = (dots.caret(shown.caret()).0 - field.w + 34.0).max(0.0);
    s.typing_if(&dots, &shown, field.x + 14.0 - slide, top, Act::Key);
    s.p.unclip();
    s.c = page;
    s.pen = s.c.ink;
    s.spot(field, Act::Key);
    s.hear(field, Some(Act::Key), number(Act::Key), Thing { role: Role::Field, name: "Your key of VirusTotal, hidden".into(), ..Thing::default() });
    s.plate(field.right() + 8.0, y, TALL, "Keep it", None, Act::KeepKey, !state.key.is_empty(), 110.0);
    y + TALL
}

pub fn draw(s: &mut Scene, state: &State, r: Rect) -> f32 {
    let odd = state.odd_ones();
    let far: Vec<_> = state.seen.snap.progs.iter().filter_map(|p| Some((p, spies::far_hand(&p.file)?))).collect();
    let live = state.uses.iter().filter(|u| u.to.is_none()).count();
    let sentence = match (&state.finds, state.looking) {
        (_, Some(n)) => format!("Looking at {} of {}: {}.", n + 1, LOOKS.len(), LOOKS.get(n).copied().unwrap_or("the rest").to_lowercase()),
        (Some(f), _) if f.iter().any(|f| f.verdict == Verdict::Bad) => "Something here hides or was changed. Look at the red one first.".into(),
        (Some(_), _) if live > 0 => "Nothing hides, but somebody watches or listens right now.".into(),
        (Some(_), _) if !far.is_empty() => "Nothing hides. A program that lets others control this PC is running.".into(),
        (Some(_), _) => "Nothing hides here, as far as can be seen from inside Windows.".into(),
        _ => "Not looked yet.".to_string(),
    };
    let mut y = title(s, r, drawings::MASK, "Hidden & spies", &sentence);
    if let Some(n) = state.looking {
        let (rest, fill) = (s.c.rest, s.c.hand);
        s.bar(rect(r.x, y, r.w, 10.0), (n as f32 + 0.5) / LOOKS.len() as f32, (rest, fill));
        y += 26.0;
    }
    if let Some(finds) = &state.finds {
        let good = finds.iter().filter(|f| f.verdict == Verdict::Good).count();
        y = s.head(r.x, y, r.w, "Hidden programs and rootkits", &format!("{good} of {} are clean", finds.len()));
        for (n, f) in finds.iter().enumerate() {
            y += find(s, r, y, n, f);
        }
        if !state.admin && finds.iter().any(|f| f.verdict == Verdict::Unknown) {
            y = s.flow(&[("Look again as administrator".into(), Some(sign::ADMIN), Act::Admin, false)], r.x, y + 4.0, r.right()) + 8.0;
        }
        y += s.say(r.x, y + 6.0, "This looks from inside Windows, without a driver of its own. A very good rootkit could still fool it; then only a scan from a USB stick, before Windows starts, is sure.", SMALL, s.c.soft, Some((r.w, 3))).1 + 26.0;
    }
    y = s.head(r.x, y, r.w, "Who watches and listens", "as Windows wrote it down");
    y = senses(s, state, r, y) + 6.0;
    for (p, what) in &far {
        s.sign(verdict::WEAK, r.x + 4.0, y + 8.0, 22.0, false);
        let act = Act::Prog(group_of(p));
        let line = rect(r.x + 36.0, y, r.w - 36.0, 38.0);
        let long = s.put(line.x, y + 8.0, &format!("{what} is running. It lets somebody else see and control this PC."), PLAIN, s.c.ink, line.w);
        if s.over == Some(act) {
            s.stripe(rect(line.x, y + 32.0, long, 2.0), s.c.ink);
        }
        s.spot(line, act);
        s.hear_button(line, act, format!("{what} is running"), false);
        y += 38.0;
    }
    y += 18.0;
    y = s.head(r.x, y, r.w, "Worth a closer look", "running programs that are odd in more than one way");
    if odd.is_empty() {
        y += s.say(r.x, y, "None.", PLAIN, s.c.soft, None).1;
    }
    for (p, points, why) in odd.iter().take(12) {
        let words = s.p.words(&wide(&format!("{}.", why.join(", "))), SMALL, Some((r.w - 36.0, 2)));
        let tall = 38.0 + words.h + 8.0;
        if visible(s, y, tall) {
            s.sign(if *points >= 10 { verdict::BAD } else { verdict::WEAK }, r.x + 4.0, y + 8.0, 22.0, false);
            let w = s.plate_width("VirusTotal", None);
            s.plate(r.right() - w, y + 2.0, 34.0, "VirusTotal", None, Act::OddOne(group_of(p)), false, w);
            s.program(&p.path, r.x + 36.0, y + 7.0, 24.0);
            let act = Act::Prog(group_of(p));
            let long = s.put(r.x + 68.0, y + 8.0, &p.name, PLAIN, s.c.ink, r.w - 80.0 - w);
            if s.over == Some(act) {
                s.stripe(rect(r.x + 68.0, y + 32.0, long, 2.0), s.c.ink);
            }
            let at = rect(r.x + 36.0, y, long + 34.0, 38.0);
            s.show_focus(at, act, s.c.hand);
            s.spot(at, act);
            s.hear_button(at, act, format!("{}, {}", p.name, why.join(", ")), false);
            s.p.write(&words, r.x + 36.0, y + 36.0, s.c.soft);
        }
        y += tall;
    }
    y = s.head(r.x, y + 24.0, r.w, "VirusTotal", "");
    virus(s, state, r, y)
}
