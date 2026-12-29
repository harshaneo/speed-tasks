//! Counting the pictures a game really shows, and the settings of Windows that matter for games.

use super::{switch, title, tweaks};
use crate::draw::{PLAIN, SMALL, Scene, TITLE};
use crate::drawings::{self, sign, verdict};
use crate::state::State;
use crate::{Act, say};
use speed_pc::frames::Pace;
use speed_pc::tweaks::Kind;
use speed_window::{Rect, rect};
use std::sync::atomic::Ordering::Relaxed;

fn name_of(state: &State, pid: u32) -> (String, String) {
    state.seen.snap.progs.iter().find(|p| p.pid == pid).map_or((format!("Program {pid}"), String::new()), |p| (p.name.clone(), p.path.clone()))
}

fn game(s: &mut Scene, state: &State, r: Rect, y: f32, p: &Pace) -> f32 {
    let (name, path) = name_of(state, p.pid);
    s.program(&path, r.x, y + 6.0, 32.0);
    s.put(r.x + 44.0, y + 10.0, &name, PLAIN, s.c.ink, r.w * 0.5);
    let y = y + 44.0;
    let (w, tall) = s.say(r.x, y - 6.0, &format!("{:.0}", p.now), TITLE, s.c.ink, None);
    s.put(r.x + w + 8.0, y + tall - 34.0, "pictures a second", SMALL, s.c.soft, 200.0);
    let some = |n: Option<f32>| n.map_or("not yet".to_string(), |n| format!("{n:.0}"));
    let mut end = y + tall;
    end = super::facts(s, r.x, end, r.w, &[("Average", format!("{:.0}", p.average)), ("The slowest 1 %", some(p.low)), ("The slowest 0.1 %", some(p.lowest))]) + 8.0;
    let top = p.times.iter().copied().fold(20.0, f32::max) * 1.1;
    s.hills(rect(r.x, end, r.w, 84.0), p.times.iter().copied(), p.times.len().max(120), top, s.c.panel, 0xF07800);
    // Below this line it is smooth on a usual screen.
    let line = end + 84.0 * (1.0 - 16.67 / top);
    s.p.fill(rect(r.x, line, r.w, 2.0), s.c.ink);
    s.say(r.x, end + 88.0, "How long each picture took. Below the line it is 60 a second or more; a peak is a stutter.", SMALL, s.c.soft, Some((r.w, 2)));
    end + 88.0 + 44.0
}

pub fn draw(s: &mut Scene, state: &State, r: Rect) -> f32 {
    let left = state.good_ones(Kind::Speed).len();
    let best = state.paces.iter().max_by(|a, b| a.now.total_cmp(&b.now));
    let sentence = match (best, left) {
        (Some(p), _) => format!("{} shows {:.0} pictures a second.", name_of(state, p.pid).0, p.now),
        (_, 0) => "Windows is set as well for games as it can be without losing anything.".to_string(),
        (_, n) => format!("{} would help games, and you would lose nothing.", say::many(n, "setting")),
    };
    let mut y = title(s, r, drawings::GAMES, "Gaming", &sentence);
    y = s.head(r.x, y, r.w, "Frames per second", "counted from what really reaches the screen");
    let counting = state.count.is_some();
    if counting {
        if state.paces.is_empty() {
            y += s.say(r.x, y, "Counting. Start a game or a video, and it shows up here.", PLAIN, s.c.ink, Some((r.w, 2))).1 + 14.0;
        }
        for p in state.paces.iter().take(3) {
            y = game(s, state, r, y, p);
        }
    } else if state.count_error == Some(5) || !state.admin {
        s.sign(sign::ADMIN, r.x, y + 1.0, 20.0, false);
        y += s.say(r.x + 30.0, y, "Windows only tells an administrator when a picture reaches the screen. Nothing is put into the game, so no protection against cheating minds.", PLAIN, s.c.ink, Some((r.w - 30.0, 4))).1 + 12.0;
    } else if let Some(error) = state.count_error {
        s.sign(verdict::BAD, r.x, y + 1.0, 20.0, false);
        y += s.say(r.x + 30.0, y, &format!("Counting did not start. {}", speed_pc::why(error)), PLAIN, s.c.ink, Some((r.w - 30.0, 3))).1 + 12.0;
    } else {
        y += s.say(r.x, y, "Average, and how slow the slowest ones are: that is what you feel as stutter.", PLAIN, s.c.ink, Some((r.w, 2))).1 + 12.0;
    }
    let buttons = if counting {
        vec![("Stop counting".into(), Some(sign::STOP), Act::Count, false), ("From the start".into(), Some(sign::REPEAT), Act::CountAgain, false)]
    } else if state.admin {
        vec![("Count the frames".into(), Some(sign::START), Act::Count, true)]
    } else {
        vec![("Restart as administrator".into(), Some(sign::ADMIN), Act::Admin, true)]
    };
    y = s.flow(&buttons, r.x, y, r.right()) + 8.0;
    if state.admin {
        s.put(r.x, y + 8.0, "Show it above the game", PLAIN, s.c.ink, r.w - 80.0);
        s.put(r.x, y + 31.0, "Works in a window and in borderless, not in exclusive fullscreen.", SMALL, s.c.soft, r.w - 80.0);
        switch(s, r.right() - 8.0, y, 56.0, Some(state.plate.load(Relaxed)), Act::Plate, "Show it above the game");
        y += 56.0;
    }
    y += 22.0;
    tweaks::list(s, state, r, y, Kind::Speed)
}
