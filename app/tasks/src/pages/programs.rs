//! Every program that runs, together with others of the same name or as a family tree.

use super::{asked, fits, row, title};
use crate::draw::{PLAIN, SMALL, Scene, TALL};
use crate::drawings::{self, sign};
use crate::state::{State, group_of, one_of};
use crate::watch::Prog;
use crate::{Act, say};
use speed_pc::spies;
use speed_window::{Rect, rect};
use std::collections::{HashMap, HashSet};

struct Line<'a> {
    key: u64,
    progs: Vec<&'a Prog>,
    depth: usize,
    /// Whether what is inside is shown. None: nothing is inside.
    open: Option<bool>,
}

pub const TALL_ROW: f32 = 38.0;

fn is_asked(p: &Prog, words: &str) -> bool {
    fits(words, &[&p.name, &p.file, &p.company, &p.path, &p.pid.to_string(), &p.services.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(" ")])
}

fn groups<'a>(state: &'a State, words: &str) -> Vec<(u64, Vec<&'a Prog>)> {
    let mut all: HashMap<u64, Vec<&Prog>> = HashMap::new();
    for p in state.seen.snap.progs.iter().filter(|p| words.is_empty() || is_asked(p, words)) {
        all.entry(group_of(p)).or_default().push(p);
    }
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_by_key(|(key, progs)| (state.order.get(key).copied().unwrap_or(usize::MAX), progs[0].born));
    all
}

fn lines<'a>(state: &'a State, words: &str) -> Vec<Line<'a>> {
    let progs = &state.seen.snap.progs;
    if state.tree && words.is_empty() {
        let is_child = |p: &Prog| progs.iter().any(|o| o.pid == p.parent && o.born <= p.born && o.pid != p.pid);
        let mut children: HashMap<u32, Vec<&Prog>> = HashMap::new();
        let mut waiting: Vec<(&Prog, usize)> = Vec::new();
        let mut all: Vec<&Prog> = progs.iter().collect();
        all.sort_by_key(|p| p.born);
        for p in all {
            if is_child(p) { children.entry(p.parent).or_default().push(p) } else { waiting.push((p, 0)) }
        }
        waiting.reverse();
        let (mut lines, mut seen) = (Vec::new(), HashSet::new());
        while let Some((p, depth)) = waiting.pop() {
            if !seen.insert(p.pid) {
                continue;
            }
            let own = children.get(&p.pid);
            let key = one_of(p);
            // Here everything is open until it is closed.
            let open = own.map(|_| !state.open.contains(&key));
            lines.push(Line { key, progs: vec![p], depth, open });
            if open == Some(true) {
                waiting.extend(own.into_iter().flatten().rev().map(|c| (*c, depth + 1)));
            }
        }
        return lines;
    }
    let mut lines = Vec::new();
    for (key, progs) in groups(state, words) {
        let open = (progs.len() > 1).then(|| state.open.contains(&key));
        let inside: Vec<&Prog> = if open == Some(true) { progs.clone() } else { Vec::new() };
        lines.push(Line { key, progs, depth: 0, open });
        lines.extend(inside.into_iter().map(|p| Line { key: one_of(p), progs: vec![p], depth: 1, open: None }));
    }
    lines
}

/// The columns with numbers that fit, from the right.
fn columns(w: f32) -> usize {
    if w >= 560.0 { 4 } else if w >= 470.0 { 3 } else { 2 }
}
const EACH: f32 = 84.0;

fn draw_line(s: &mut Scene, state: &State, r: Rect, line: &Line) {
    let act = Act::Prog(line.key);
    let first = line.progs[0];
    let sum = |f: fn(&Prog) -> f64| line.progs.iter().map(|p| f(p)).sum::<f64>();
    let count = columns(r.w);
    let numbers = [
        (sum(|p| p.cpu as f64), 100.0, say::percent as fn(f32) -> String),
        (sum(|p| p.memory as f64), state.seen.snap.gauges.memory.total.max(1) as f64, |n| say::size(n as f64)),
        (sum(|p| p.disk), 50e6, |n| say::speed(n as f64)),
        (sum(|p| p.graphics as f64), 100.0, say::percent),
    ];
    let spoken = format!("{}{}, processor {}, memory {}", first.name, if line.progs.len() > 1 { format!(", {} of them", line.progs.len()) } else { String::new() }, numbers[0].2(numbers[0].0 as f32), numbers[1].2(numbers[1].0 as f32));
    row(s, r, act, state.prog == Some(line.key), spoken);
    let mut x = r.x + 10.0 + line.depth.min(9) as f32 * 20.0;
    if let Some(open) = line.open {
        let fold = Act::Open(line.key);
        let (cx, cy) = (x + 8.0, r.y + r.h / 2.0);
        let points = if open { [[cx - 6.0, cy - 3.0], [cx + 6.0, cy - 3.0], [cx, cy + 5.0]] } else { [[cx - 3.0, cy - 6.0], [cx + 5.0, cy], [cx - 3.0, cy + 6.0]] };
        s.p.patch(&points, if s.over == Some(fold) { s.c.hand } else { s.c.ink });
        let spot = rect(x - 8.0, r.y, 32.0, r.h);
        s.spot(spot, fold);
        s.hear_button(spot, fold, format!("{}, {}", first.name, if open { "close" } else { "open" }), false);
    }
    x += 22.0;
    s.program(&first.path, x, r.y + (r.h - 24.0) / 2.0, 24.0);
    x += 34.0;
    let end = r.right() - count as f32 * EACH;
    // What is wrong with it stands right behind its name.
    let mut marks = Vec::new();
    if line.progs.iter().any(|p| p.stuck) {
        marks.push(sign::ASK);
    }
    if line.progs.iter().all(|p| p.paused) {
        marks.push(sign::PAUSE);
    }
    if spies::far_hand(&first.file).is_some() {
        marks.push(sign::EYE);
    }
    if first.seal == Some(speed_pc::trust::Seal::Broken) {
        marks.push(drawings::verdict::BAD);
    }
    let name = if line.progs.len() > 1 { format!("{}  ({})", first.name, line.progs.len()) } else if line.depth > 0 && !state.tree { first.window.clone().filter(|w| !w.is_empty()).unwrap_or(format!("{}  ·  number {}", first.file, first.pid)) } else { first.name.clone() };
    let ink = if first.window.is_some() || line.progs.iter().any(|p| p.window.is_some()) { s.c.ink } else { s.c.soft };
    let wide_as = s.put(x, r.y + (r.h - 22.0) / 2.0, &name, PLAIN, ink, end - x - 10.0 - marks.len() as f32 * 24.0);
    for (n, mark) in marks.iter().enumerate() {
        s.sign(mark, x + wide_as + 8.0 + n as f32 * 24.0, r.y + (r.h - 18.0) / 2.0, 18.0, false);
    }
    for (n, (value, all, words)) in numbers.iter().enumerate().take(count) {
        let right = end + (n + 1) as f32 * EACH - 8.0;
        let none = *value < match n { 0 | 3 => 0.05, 1 => 1.0, _ => 1000.0 };
        let ink = if none { s.c.soft } else { s.c.ink };
        s.put_right(right, r.y + (r.h - 20.0) / 2.0 - 4.0, &if none { "–".to_string() } else { words(*value as f32) }, SMALL, ink);
        let part = if none { 0.0 } else { (value / all).min(1.0) as f32 };
        let colours = (if s.c.edges { s.c.ground } else { s.c.rest }, s.c.hand);
        if !s.c.edges {
            s.bar(rect(right - EACH + 18.0, r.bottom() - 9.0, EACH - 18.0, 5.0), if part > 0.01 { part } else { 0.0 }, colours);
        } else if part > 0.02 {
            s.stripe(rect(right - EACH + 18.0, r.bottom() - 8.0, (EACH - 18.0) * part, 4.0), s.c.ink);
        }
    }
}

fn header(s: &mut Scene, state: &State, r: Rect) {
    let count = columns(r.w);
    s.pen = s.c.ink;
    let names = [("Processor", 1u8), ("Memory", 2), ("Drives", 3), ("Graphics", 4)];
    let end = r.right() - count as f32 * EACH;
    s.button(r.x + 10.0, r.y, r.h, "Name", Act::Sort(0), state.sort == 0 && !state.tree, 100.0);
    s.button(r.x + 80.0, r.y, r.h, "Who started whom", Act::Tree, state.tree, 200.0);
    for (n, (name, by)) in names.into_iter().enumerate().take(count) {
        let right = end + (n + 1) as f32 * EACH - 8.0;
        let w = s.width(name);
        s.button(right - w, r.y, r.h, name, Act::Sort(by), state.sort == by && !state.tree, EACH);
    }
}

pub fn draw(s: &mut Scene, state: &State, r: Rect) -> f32 {
    let words = asked(state);
    let progs = &state.seen.snap.progs;
    let lines = lines(state, &words);
    let windows = progs.iter().filter(|p| p.window.is_some()).map(group_of).collect::<HashSet<_>>().len();
    let sentence = if progs.is_empty() {
        "Taking a first look.".to_string()
    } else if !words.is_empty() {
        format!("{} with “{words}” in it.", say::many(lines.iter().filter(|l| l.depth == 0).count(), "program"))
    } else {
        format!("{} run, and {} of them have a window. The paler ones work in the background.", say::many(progs.len(), "program"), say::count(windows))
    };
    let y = title(s, r, drawings::PROGRAMS, "Programs", &sentence);
    header(s, state, rect(r.x, y, r.w, TALL));
    let mut y = y + TALL + 4.0;
    let mut places = Vec::with_capacity(lines.len());
    let mut open = false;
    for line in &lines {
        places.push((line.key, rect(r.x, y, r.w, TALL_ROW)));
        y += TALL_ROW;
        if state.prog == Some(line.key) && !std::mem::replace(&mut open, true) {
            y = super::side::below(s, state, r, y);
        }
    }
    super::rows(s, &places, state.prog, Act::Prog, &|s, n, at| draw_line(s, state, at, &lines[n]));
    s.list = places;
    if lines.is_empty() && !words.is_empty() {
        y = super::nothing(s, r, y + 12.0, "No program is called that.");
    }
    y
}

/// The first few that fit to what was typed on another page.
pub fn found(s: &mut Scene, state: &State, r: Rect, y: f32) -> f32 {
    let all = groups(state, &asked(state));
    if all.is_empty() {
        return y;
    }
    let mut y = s.head(r.x, y, r.w, "Programs", &say::count(all.len()));
    for (key, progs) in all.into_iter().take(8) {
        draw_line(s, state, rect(r.x, y, r.w, TALL_ROW), &Line { key, progs, depth: 0, open: None });
        y += TALL_ROW;
    }
    y + 20.0
}
