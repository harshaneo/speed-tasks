//! Power plans, core parking and how fast the processor may run.

use super::{facts, stepper, title};
use crate::draw::{PLAIN, SMALL, Scene, TALL};
use crate::drawings::{self, sign, verdict};
use crate::state::{Item, State, Todo};
use crate::{Act, say};
use speed_pc::power::Dial;
use speed_window::{Rect, rect, wide};

fn names(dial: Dial) -> (&'static str, &'static str) {
    match dial {
        Dial::Awake => ("Cores that stay awake", "All of them: nothing is parked, and games stutter less."),
        Dial::Slowest => ("Slowest speed", "Low saves power and heat while there is little to do."),
        Dial::Fastest => ("Fastest speed", "A little below 100 % makes a hot PC cooler and quieter."),
        Dial::Boost => ("Turbo", "Faster than normal as long as it stays cool enough."),
        Dial::Saving => ("Speed or saving", "How soon the processor speeds up."),
        Dial::Cooling => ("When it gets hot", "Turn the fan up first, or slow down first."),
        Dial::ScreenOff => ("Screen off after", "When nobody touches the PC."),
        Dial::Sleep => ("Sleep after", "When nobody touches the PC."),
        Dial::UsbSleep => ("USB may sleep", "Off helps when a mouse or headset drops out."),
        Dial::LinkSaving => ("Saving on the way to the cards", "Off gives the graphics card and fast drives no delay."),
    }
}

fn icon(dial: Dial) -> drawings::Drawing {
    match dial {
        Dial::Awake => sign::CHIP, Dial::Slowest => sign::SLOW, Dial::Fastest => sign::FAST, Dial::Boost => sign::ROCKET, Dial::Saving => sign::GREENER, Dial::Cooling => sign::HEAT,
        Dial::ScreenOff => sign::DARK, Dial::Sleep => sign::MOON, Dial::UsbSleep => sign::STICK, Dial::LinkSaving => sign::CARD,
    }
}

/// The plans that Windows brings are known by their number, whatever language they are named in.
fn plan_icon(plan: &speed_pc::power::Plan) -> drawings::Drawing {
    match plan.id.0 { 0x381B4222 => sign::SCALES, 0x8C5E7FDA => sign::BOLT, 0xA1841308 => sign::GREENER, _ if plan.name.contains("Ultimate") => sign::ROCKET, _ => sign::PLUG }
}

fn in_words(dial: Dial, value: u32) -> String {
    match (dial, value) {
        (Dial::Awake, 100) => "All of them".into(),
        (Dial::Boost, 0) => "Off".into(),
        (Dial::Boost, 1) => "On".into(),
        (Dial::Boost, 2) => "On, sooner".into(),
        (Dial::Boost, _) => format!("On, kind {value}"),
        (Dial::Saving, 0) => "All for speed".into(),
        (Dial::Saving, 100) => "All for saving".into(),
        (Dial::Cooling, 0) => "Slow down first".into(),
        (Dial::Cooling, _) => "Fan first".into(),
        (Dial::UsbSleep, 0) | (Dial::LinkSaving, 0) => "Off".into(),
        (Dial::UsbSleep, _) => "On".into(),
        (Dial::LinkSaving, 1) => "A little".into(),
        (Dial::LinkSaving, _) => "As much as possible".into(),
        (Dial::ScreenOff | Dial::Sleep, 0) => "Never".into(),
        (Dial::ScreenOff | Dial::Sleep, n) => say::long(n as u64),
        (_, n) => format!("{n} %"),
    }
}

/// What the menu of a dial offers.
pub fn choices(state: &State, n: usize) -> Vec<Item> {
    let dial = Dial::ALL[n];
    let now = state.seen.power.as_ref().and_then(|p| p.dial(dial));
    let all: &[u32] = match dial {
        Dial::Awake => &[100, 50, 10],
        Dial::Slowest | Dial::Fastest => &[],
        Dial::Boost => &[0, 1, 2],
        Dial::Saving => &[0, 25, 50, 75, 100],
        Dial::Cooling => &[1, 0],
        Dial::UsbSleep => &[0, 1],
        Dial::LinkSaving => &[0, 1, 2],
        Dial::ScreenOff | Dial::Sleep => &[300, 600, 900, 1800, 3600, 7200, 0],
    };
    all.iter().map(|&v| Item { words: in_words(dial, v), sign: None, on: now == Some(v), apart: false, todo: Todo::Dial(dial, v) }).collect()
}

fn row(s: &mut Scene, r: Rect, y: f32, n: usize, value: Option<u32>) -> f32 {
    const TALL_ROW: f32 = 58.0;
    const VALUE: f32 = 184.0;
    let dial = Dial::ALL[n];
    let (name, why) = names(dial);
    let room = r.w - VALUE - 58.0;
    s.sign(icon(dial), r.x + 4.0, y + 15.0, 26.0, false);
    s.put(r.x + 44.0, y + 7.0, name, PLAIN, s.c.ink, room);
    let words = s.p.words(&wide(why), SMALL, Some((room, 1)));
    s.p.write(&words, r.x + 44.0, y + 30.0, s.c.soft);
    let Some(value) = value else {
        s.put_right(r.right() - 8.0, y + 18.0, "Not on this PC", SMALL, s.c.soft);
        return y + TALL_ROW;
    };
    if matches!(dial, Dial::Slowest | Dial::Fastest) {
        let step = |v: i64| u32::try_from(v).ok().filter(|v| *v != value && dial.accepts(*v)).map(|v| Act::Step(n, v));
        let (less, more) = ((value as i64 - 5).max(if dial == Dial::Slowest { 0 } else { 30 }), (value as i64 + 5).min(100));
        stepper(s, r.right(), y, TALL_ROW, &in_words(dial, value), step(less), step(more), name);
        return y + TALL_ROW;
    }
    let act = Act::DialMenu(n);
    let at = rect(r.right() - VALUE, y + 10.0, VALUE, 38.0);
    s.p.round(at, 19.0, if s.over == Some(act) { crate::draw::mix(s.c.hand, s.c.panel, 0.16) } else { s.c.panel });
    if s.c.edges {
        s.p.ring(at, 19.0, 2.0, s.c.hand);
    }
    s.put(at.x + 12.0, at.y + 9.0, &in_words(dial, value), SMALL, s.c.ink, VALUE - 40.0);
    let (cx, cy) = (at.right() - 18.0, at.y + 19.0);
    s.p.patch(&[[cx - 6.0, cy - 3.0], [cx + 6.0, cy - 3.0], [cx, cy + 4.0]], s.c.ink);
    s.show_focus(at, act, s.c.ink);
    s.spot(at, act);
    s.hear_button(at, act, format!("{name}: {}", in_words(dial, value)), false);
    y + TALL_ROW
}

pub fn draw(s: &mut Scene, state: &State, r: Rect) -> f32 {
    let Some(power) = &state.seen.power else {
        return title(s, r, drawings::POWER, "Power & processor", "Asking Windows how it is set.");
    };
    let g = &state.seen.snap.gauges;
    let parked = g.cores.iter().filter(|c| c.parked).count();
    let sentence = match (power.dial(Dial::Awake), parked) {
        (_, n) if n > 0 => format!("{n} of {} cores are parked right now.", g.cores.len()),
        (Some(100), _) => format!("Core parking is off: all {} cores stay awake.", g.cores.len()),
        _ => "No core is parked right now, but Windows may park some when it is quiet.".into(),
    };
    let mut y = title(s, r, drawings::POWER, "Power & processor", &sentence);

    y = s.head(r.x, y, r.w, "Plan", "everything below belongs to the plan that is on");
    let mut plates: Vec<_> = power.plans.iter().enumerate().map(|(n, p)| (p.name.clone(), Some(plan_icon(p)), Act::Plan(n), p.on)).collect();
    if !power.plans.iter().any(|p| p.name.contains("Ultimate")) {
        plates.push(("Add the fastest plan".into(), Some(sign::PLUS), Act::FastPlan, false));
    }
    y = s.flow(&plates, r.x, y + 2.0, r.right()) + 24.0;

    let dial = |d: Dial| power.dial(d);
    y = s.head(r.x, y, r.w, "Processor", power.processor.as_ref().map(|p| p.name.as_str()).unwrap_or_default());
    for n in 0..6 {
        y = row(s, r, y, n, dial(Dial::ALL[n]));
    }
    y += 20.0;
    y = s.head(r.x, y, r.w, "When it rests", "");
    for n in 6..10 {
        y = row(s, r, y, n, dial(Dial::ALL[n]));
    }
    s.flow(&[("Put it back as it was".into(), Some(sign::UNDO), Act::PowerBack, false)], r.x, y + 10.0, r.right());
    y += TALL + 34.0;

    if let Some(p) = &power.processor {
        y = s.head(r.x, y, r.w, "Overclocking and undervolting", "");
        let (mark, words) = match p.unlocked {
            Some(false) => (verdict::UNKNOWN, format!("The {} is locked by its maker. Nobody can make it faster than its turbo, and it does not take another voltage from Windows.", p.name)),
            Some(true) => (verdict::GOOD, format!("The {} is unlocked. Its clock and voltage belong into the setup of the mainboard: there they are tested before Windows starts, and a wrong number is forgotten when the PC does not start.", p.name)),
            None => (verdict::UNKNOWN, "Whether this processor is unlocked cannot be read from its name.".into()),
        };
        s.sign(mark, r.x, y + 1.0, 20.0, false);
        y += s.say(r.x + 30.0, y, &words, PLAIN, s.c.ink, Some((r.w - 30.0, 5))).1 + 8.0;
        y += s.say(r.x + 30.0, y, "Doing it from Windows needs a driver that reaches into the core of the system. The known ones have been used to break into PCs, so there is none in here. The graphics card can be tuned safely, on its own page.", SMALL, s.c.soft, Some((r.w - 30.0, 5))).1 + 14.0;
        let mut all = vec![("Normal speed", format!("{:.2} GHz", p.normal as f64 / 1000.0)), ("Cores Windows sees", say::count(g.cores.len()))];
        if let Some(speed) = g.speed {
            all.push(("Speed now", format!("{:.2} GHz", speed * p.normal as f64 / 1000.0)));
        }
        if let Some(b) = power.battery {
            all.push(("Battery", format!("{b} %")));
        }
        y = facts(s, r.x, y, r.w, &all);
    }
    y
}
