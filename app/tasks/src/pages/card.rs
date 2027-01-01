//! The graphics card: how it is doing, and its clock, voltage, power and fan within what its driver allows.

use super::{facts, stepper, title};
use crate::draw::{PLAIN, SMALL, Scene};
use crate::drawings::{self, sign, verdict};
use crate::state::State;
use crate::{Act, say};
use speed_pc::amd::{Limits, Tune};
use speed_window::{Rect, rect};

/// The five things that can be moved, with how far each goes and how much one press moves it.
fn part(tune: &Tune, which: u8) -> i32 {
    match which { 0 => tune.top.engine, 1 => tune.top.memory, 2 => tune.top.volts, 3 => tune.power, _ => tune.fan.unwrap_or(0) }
}

fn limits(state: &State, which: u8) -> Option<(Limits, i32)> {
    let range = state.card()?.0.range?;
    let l = match which { 0 => Some(range.engine), 1 => Some(range.memory), 2 => Some(range.volts), 3 => range.power, _ => range.fan }.filter(|l| l.most > l.least)?;
    let press = match which { 0 | 1 => 1000, 2 => 10, 3 => 1, _ => 5 };
    Some((l, press.max(l.step)))
}

fn in_words(which: u8, n: i32) -> String {
    match which { 0 | 1 => format!("{} MHz", n / 100), 2 => format!("{:.3} V", n as f32 / 1000.0), 3 => format!("{n:+} %"), _ => format!("{n} %") }
}

pub fn press(state: &mut State, act: Act) {
    let Some((_, now, normal)) = state.card() else { return };
    let Some(mut tune) = state.tune.or(now).or(normal) else { return };
    match act {
        Act::Tune(which, by) => {
            let Some((l, _)) = limits(state, which) else { return };
            let value = (part(&tune, which) + by).clamp(l.least, l.most);
            match which { 0 => tune.top.engine = value, 1 => tune.top.memory = value, 2 => tune.top.volts = value, 3 => tune.power = value, _ => tune.fan = Some(value) }
        }
        _ => tune.fan = if tune.fan.is_some() { None } else { Some(state.seen.snap.card.and_then(|c| c.fan_percent).map_or(50, |f| (f as i32).max(30))) },
    }
    state.tune = if now.is_some_and(|n| n == tune) { None } else { Some(tune) };
}

pub fn draw(s: &mut Scene, state: &State, r: Rect) -> f32 {
    let now = state.seen.snap.card;
    let heat = now.and_then(|n| n.heat);
    let sentence = match heat {
        Some(h) if h >= 90.0 => format!("{h:.0} °C is hot. Dust in the fan is the usual reason."),
        Some(h) if h >= 75.0 => format!("{h:.0} °C, warm but fine."),
        Some(h) => format!("{h:.0} °C, nicely cool."),
        None if state.seen.cards.is_empty() => "Looking for the graphics card.".into(),
        None => "Its driver does not say how hot it is.".into(),
    };
    let mut y = title(s, r, drawings::CARD, "Graphics card", &sentence);
    for card in state.seen.cards.iter() {
        y = s.head(r.x, y, r.w, &card.name, "");
        let mut all = vec![("Memory", say::size(card.memory as f64)), ("Driver", card.driver.clone()), ("From", card.date.clone())];
        // The numbers belong to the card that the driver of AMD speaks for.
        if let (Some((own, ..)), Some(n)) = (state.card(), &now)
            && own.name == card.name
        {
            all.extend(n.heat.map(|v| ("Heat", format!("{v:.0} °C"))));
            all.extend(n.busy.map(|v| ("Busy", format!("{v:.0} %"))));
            all.extend(n.engine.map(|v| ("Engine", format!("{v:.0} MHz"))));
            all.extend(n.memory.map(|v| ("Memory speed", format!("{v:.0} MHz"))));
            all.extend(n.volts.map(|v| ("Voltage", format!("{v:.3} V"))));
            all.extend(n.fan_percent.map(|v| ("Fan", format!("{v:.0} %"))));
            all.extend(n.fan_turns.map(|v| ("Fan turns", format!("{v:.0} a minute"))));
        }
        all.retain(|a| !a.1.is_empty());
        y = facts(s, r.x, y, r.w, &all) + 22.0;
    }
    let Some((card, current, normal)) = state.card() else {
        if !state.seen.cards.is_empty() {
            y = s.head(r.x, y, r.w, "Clock and voltage", "");
            y += s.say(r.x, y, "These can be changed here on cards from AMD whose driver offers it. This one does not. For cards from NVIDIA that is still to come.", PLAIN, s.c.ink, Some((r.w, 4))).1;
        }
        return y;
    };
    let (Some(current), Some(normal)) = (current, normal) else {
        y = s.head(r.x, y, r.w, "Clock and voltage", &card.name);
        return y + s.say(r.x, y, "The driver of this card does not let anybody change them.", PLAIN, s.c.ink, Some((r.w, 3))).1;
    };
    y = s.head(r.x, y, r.w, "Clock and voltage", &format!("{}, at full speed", card.name));
    let tune = state.tune.unwrap_or(current);
    for (which, name) in [(0u8, "Engine"), (1, "Memory"), (2, "Voltage"), (3, "Power limit"), (4, "Fan")] {
        const ROW: f32 = 60.0;
        let Some((l, press)) = limits(state, which) else { continue };
        let (value, made) = (part(&tune, which), part(&normal, which));
        let more = if which == 4 { if tune.fan.is_some() { "set by you".into() } else { "the card decides itself".into() } } else if value == made { "as it was made".to_string() } else { format!("made for {}", in_words(which, made)) };
        s.sign([sign::CHIP, sign::MEMORY, sign::BOLT, sign::PLUG, sign::FAN][which as usize], r.x + 4.0, y + 15.0, 26.0, false);
        s.put(r.x + 44.0, y + 7.0, name, PLAIN, s.c.ink, 130.0);
        s.put(r.x + 44.0, y + 30.0, &more, SMALL, s.c.soft, 176.0);
        let automatic = which == 4 && tune.fan.is_none();
        let used = if automatic {
            let w = s.plate_width("Set it yourself", None);
            s.plate(r.right() - w, y + 11.0, 38.0, "Set it yourself", None, Act::Fan, false, w);
            w
        } else {
            let step = |by: i32| ((value + by).clamp(l.least, l.most) != value).then_some(Act::Tune(which, by));
            stepper(s, r.right(), y, ROW, &in_words(which, value), step(-press), step(press), name)
        };
        // Where it stands between the least and the most, with a line where it was when it was made.
        let (x0, x1) = (r.x + 232.0, r.right() - used - 24.0);
        if x1 - x0 > 60.0 && !automatic {
            let at = |v: i32| (v - l.least) as f32 / (l.most - l.least) as f32;
            let (rest, fill) = (s.c.rest, if value > made && which != 4 { 0xF07800 } else { s.c.hand });
            s.bar(rect(x0, y + 25.0, x1 - x0, 10.0), at(value), (rest, fill));
            if which != 4 {
                s.stripe_up(rect(x0 + (x1 - x0) * at(made).clamp(0.0, 1.0) - 1.5, y + 18.0, 3.0, 24.0), s.c.ink);
            }
        }
        if which == 4 && !automatic {
            s.button(r.x + 104.0, y + 1.0, 32.0, "Let the card decide", Act::Fan, false, 200.0);
        }
        y += ROW;
    }
    y = s.flow(&[("Try these numbers".into(), Some(sign::START), Act::Try, state.tune.is_some()), ("As it was made".into(), Some(sign::UNDO), Act::CardNormal, false)], r.x, y + 12.0, r.right()) + 22.0;
    y = s.head(r.x, y, r.w, "How to do it without harm", "");
    for (mark, words) in [
        (sign::NUMBER, "Cooler and quieter: take the voltage down by 0.010 V, try it, run the test bench. Go on until the test finds a wrong answer, then go two steps back up."),
        (sign::NUMBER, "Faster: take the engine up by 10 MHz at a time in the same way, and stop when it gets hotter than 85 °C."),
        (verdict::GOOD, "The driver allows no number outside its own limits. After 20 seconds the card goes back unless you say that all is well, at 95 °C it goes back while this window is open, and nothing is kept over a restart."),
    ] {
        s.sign(mark, r.x, y + 1.0, 20.0, false);
        y += s.say(r.x + 30.0, y, words, PLAIN, s.c.ink, Some((r.w - 30.0, 5))).1 + 9.0;
    }
    y
}
