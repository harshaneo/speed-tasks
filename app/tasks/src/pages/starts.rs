//! Everything that starts without being asked: at sign-in, at a time, or when something happens.

use super::{asked, fits, row, switch, tabs, title};
use crate::draw::{PLAIN, SMALL, Scene};
use crate::drawings::{self, sign};
use crate::state::{State, id_of};
use crate::{Act, say};
use speed_pc::starts::{Entry, From};
use speed_pc::trust::Seal;
use speed_window::{Rect, rect};

pub const ROW: f32 = 56.0;

pub fn draw_row(s: &mut Scene, state: &State, r: Rect, e: &Entry) {
    let key = id_of(e);
    row(s, r, Act::Start(key), state.start == Some(key), format!("{}, {}, {}", e.name, e.when, if e.on { "on" } else { "off" }));
    switch(s, r.right() - 8.0, r.y, r.h, Some(e.on), Act::StartSwitch(key), &e.name);
    let right = r.right() - 84.0;
    if e.program.contains('\\') { s.program(&e.program, r.x + 14.0, r.y + 14.0, 28.0) } else { s.shape64(drawings::STARTS, r.x + 14.0, r.y + 14.0, 28.0) }
    let x = r.x + 56.0;
    let bad = matches!(state.seen.known.get(&e.program).and_then(|k| k.1.as_ref()), Some(Seal::None | Seal::Broken));
    let long = s.put(x, r.y + 7.0, &e.name, PLAIN, if e.on { s.c.ink } else { s.c.soft }, right - x - 60.0);
    let mut at = x + long + 8.0;
    if bad {
        s.sign(sign::ASK, at, r.y + 9.0, 18.0, false);
        at += 24.0;
    }
    if e.runs_now {
        s.sign(sign::START, at, r.y + 9.0, 16.0, false);
    }
    let who = state.seen.known.get(&e.program).map(|k| k.0.company.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| e.author.clone());
    let who = if who.is_empty() { "Maker unknown".into() } else { who };
    s.put(x, r.y + 30.0, &format!("{who}  ·  {}", e.when), SMALL, s.c.soft, right - x);
}

pub fn draw(s: &mut Scene, state: &State, r: Rect) -> f32 {
    let Some(all) = &state.seen.starts else {
        return title(s, r, drawings::STARTS, "Starts by itself", "Looking at the startup list and every planned task.");
    };
    let words = asked(state);
    let y = title(s, r, drawings::STARTS, "Starts by itself", &match state.early() {
        0 => "Nothing but Windows itself starts when you sign in.".to_string(),
        n => format!("{} when you sign in, besides Windows. Each one makes the start a little longer.", if n == 1 { "One program starts".into() } else { format!("{n} programs start") }),
    });
    let own = all.iter().filter(|e| !state.from_microsoft(e)).count();
    let which = state.which[1];
    let mut y = tabs(s, r.x, y - 8.0, &[(format!("Not from Microsoft {own}"), Act::Which(0), which == 0), (format!("All {}", all.len()), Act::Which(1), which == 1)]) + 6.0;
    let parts: [(&str, &str, fn(&Entry) -> bool); 3] = [("When you sign in", "in the startup list", |e| e.from != From::Task), ("Tasks with the start of Windows", "planned", |e| e.from == From::Task && e.early), ("Tasks at a time, or when something happens", "planned", |e| e.from == From::Task && !e.early)];
    let (mut places, mut shown) = (Vec::new(), Vec::new());
    for (name, more, is) in parts {
        let list: Vec<&Entry> = all.iter().filter(|e| is(e) && if words.is_empty() { which == 1 || !state.from_microsoft(e) } else { fits(&words, &[&e.name, &e.author, &e.command, &e.id]) }).collect();
        if list.is_empty() {
            continue;
        }
        y = s.head(r.x, y, r.w, name, &format!("{} {more}", list.len()));
        for e in list {
            places.push((id_of(e), rect(r.x, y, r.w, ROW)));
            shown.push(e);
            y += ROW;
            if state.start == Some(id_of(e)) {
                y = super::side::below(s, state, r, y);
            }
        }
        y += 22.0;
    }
    super::rows(s, &places, state.start, Act::Start, &|s, n, at| draw_row(s, state, at, shown[n]));
    s.list = places;
    if shown.is_empty() && !words.is_empty() {
        y = super::nothing(s, r, y + 12.0, "Nothing that starts is called that.");
    }
    y
}

pub fn found(s: &mut Scene, state: &State, r: Rect, y: f32) -> f32 {
    let words = asked(state);
    let all: Vec<&Entry> = state.seen.starts.iter().flat_map(|a| a.iter()).filter(|e| fits(&words, &[&e.name, &e.author])).collect();
    if all.is_empty() {
        return y;
    }
    let mut y = s.head(r.x, y, r.w, "Starts by itself", &say::count(all.len()));
    for e in all.into_iter().take(6) {
        draw_row(s, state, rect(r.x, y, r.w, ROW), e);
        y += ROW;
    }
    y + 20.0
}
