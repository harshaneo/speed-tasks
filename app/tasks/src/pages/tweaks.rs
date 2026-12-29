//! Settings that Windows hides: for privacy, and for games and speed.

use super::{asked, fits, row, switch, title, visible};
use crate::draw::{PLAIN, SMALL, Scene, TALL};
use crate::drawings::{self, sign};
use crate::state::State;
use crate::{Act, say};
use speed_pc::tweaks::{ALL, Fit, Kind, Needs, State as Is, Tweak};
use speed_window::{Rect, rect, wide};

/// What a setting is about, as a picture.
fn icon(id: &str) -> drawings::Drawing {
    match id {
        "telemetry" => sign::REPORT, "diagtrack" => sign::GEAR, "ads-id" => sign::LOUD, "offers" => sign::LABEL, "tailored" => sign::TALK, "web-search" => sign::FIND, "cortana" => sign::RING,
        "history" => sign::CLOCK, "started" => sign::BIG, "typing" | "sticky" => sign::KEYS, "speech" => sign::VOICE, "clipboard" => sign::PASTE, "language" => sign::GLOBE, "feedback" => sign::ASK,
        "inventory" => sign::LIST, "errors" => sign::CRASH, "sharing-updates" => sign::SHARE, "location" => sign::PLACE, "lock-camera" => sign::CAMERA, "sync" => sign::CLOUD, "widgets" => sign::NEWS, "copilot" => sign::SPARK,
        "game-mode" => sign::PAD, "recording" => sign::RECORD, "mouse" => sign::MOUSE, "gpu-schedule" => sign::CARD, "throttling" => sign::FAST, "background-apps" => sign::APPS, "startup-wait" => sign::SUN,
        "menus" => sign::MENU, "see-through" => sign::GLASS, "fast-startup" => sign::OFF, "media-share" => sign::CHIP, "game-rank" => sign::WINNER, "memory-integrity" => sign::UNLOCK,
        _ => sign::GEAR,
    }
}

fn draw_row(s: &mut Scene, state: &State, r: Rect, n: usize, t: &Tweak) -> f32 {
    let open = state.tweak == Some(n);
    let room = r.w - 142.0;
    let what = s.p.words(&wide(t.what), SMALL, Some((room, 3)));
    let more = format!("You get: {} You lose: {}{}", t.brings, t.costs, match t.needs { Needs::Nothing => "", Needs::SignOut => " Counts after you sign in again.", Needs::Restart => " Counts after a restart." });
    let more = s.p.words(&wide(&more), SMALL, Some((room, 6)));
    let tall = 38.0 + what.h + if open { more.h + 8.0 } else { 0.0 } + 8.0;
    if !visible(s, r.y, tall) {
        return tall;
    }
    let is = state.seen.tweaks.get(n).copied();
    let r = rect(r.x, r.y, r.w, tall);
    row(s, r, Act::Tweak(n), open, format!("{}. {}", t.title, t.what));
    s.sign(icon(t.id), r.x + 14.0, r.y + 14.0, 26.0, false);
    s.put(r.x + 56.0, r.y + 8.0, t.title, PLAIN, s.c.ink, room);
    s.p.write(&what, r.x + 56.0, r.y + 33.0, s.c.soft);
    if open {
        s.p.write(&more, r.x + 56.0, r.y + 33.0 + what.h + 6.0, s.c.ink);
        s.hear_words(rect(r.x + 56.0, r.y + 33.0 + what.h, more.w, more.h), &format!("You get: {} You lose: {}", t.brings, t.costs));
    }
    if let Some(is) = is {
        switch(s, r.right() - 8.0, r.y, TALL + 6.0, match is { Is::On => Some(true), Is::Off => Some(false), Is::Partly => None }, Act::TweakSwitch(n), t.title);
    }
    tall
}

pub fn list(s: &mut Scene, state: &State, r: Rect, mut y: f32, kind: Kind) -> f32 {
    let (words, build) = (asked(state), state.seen.facts.as_ref().map_or(0, |f| f.build));
    let mut any = false;
    for (fit, name, more) in [(Fit::Good, "Suits everybody", "nothing is lost"), (Fit::Depends, "Depends on you", "press a line to see what you lose"), (Fit::Risky, "Faster, but less safe", "only if you know why")] {
        let all: Vec<_> = ALL.iter().enumerate().filter(|(_, t)| t.kind == kind && t.fit == fit && t.since <= build && fits(&words, &[t.title, t.what])).collect();
        if all.is_empty() {
            continue;
        }
        any = true;
        let on = all.iter().filter(|(n, _)| state.seen.tweaks.get(*n) == Some(&Is::On)).count();
        y = s.head(r.x, y, r.w, name, &format!("{on} of {} on, {more}", all.len()));
        for (n, t) in all {
            y += draw_row(s, state, rect(r.x, y, r.w, 0.0), n, t);
        }
        y += 22.0;
    }
    if !any {
        y += s.say(r.x, y, "No setting is called that.", PLAIN, s.c.soft, None).1;
    }
    y
}

pub fn privacy(s: &mut Scene, state: &State, r: Rect) -> f32 {
    let left = state.good_ones(Kind::Privacy).len();
    let sentence = match left {
        _ if state.seen.tweaks.is_empty() || state.seen.facts.is_none() => "Looking at how Windows is set.".to_string(),
        0 => "Everything that suits everybody is switched on.".into(),
        n => format!("Windows tells Microsoft more than it has to. {} would end most of it, and you would miss nothing.", say::many(n, "switch").replace("switchs", "switches")),
    };
    let mut y = title(s, r, drawings::PRIVACY, "Privacy", &sentence);
    if left > 0 && state.seen.facts.is_some() {
        y = s.flow(&[(format!("Switch on the {left} that suit everybody"), Some(sign::PICK), Act::GoodOnes, true)], r.x, y - 6.0, r.right()) + 24.0;
    }
    list(s, state, r, y, Kind::Privacy)
}

pub fn found(s: &mut Scene, state: &State, r: Rect, y: f32) -> f32 {
    let words = asked(state);
    let all: Vec<_> = ALL.iter().enumerate().filter(|(_, t)| fits(&words, &[t.title])).collect();
    if all.is_empty() {
        return y;
    }
    let mut y = s.head(r.x, y, r.w, "Settings of Windows", &say::count(all.len()));
    for (n, t) in all.into_iter().take(6) {
        y += draw_row(s, state, rect(r.x, y, r.w, 0.0), n, t);
    }
    y + 20.0
}
