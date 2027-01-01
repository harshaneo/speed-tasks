//! How the PC is doing, with the exact numbers of each part.

use super::{facts, table, title, visible};
use crate::draw::{BIG, SMALL, Scene};
use crate::drawings;
use crate::say;
use crate::state::{State, group_of};
use crate::watch::{PAST, Prog, Second};
use crate::Act;
use speed_window::{Colour, Rect, rect};
use std::collections::HashMap;

/// The groups that use the most of something, the biggest first.
fn most(state: &State, of: impl Fn(&Prog) -> f64) -> Vec<(u64, &Prog, f64)> {
    let mut all: HashMap<u64, (u64, &Prog, f64)> = HashMap::new();
    for p in &state.seen.snap.progs {
        let one = all.entry(group_of(p)).or_insert((group_of(p), p, 0.0));
        one.2 += of(p);
    }
    let mut all: Vec<_> = all.into_values().collect();
    all.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.1.name.cmp(&b.1.name)));
    all
}

/// What is so right now, in one sentence.
pub fn sentence(state: &State) -> String {
    let (snap, g) = (&state.seen.snap, &state.seen.snap.gauges);
    if snap.past.is_empty() {
        return "Taking a first look at this PC.".into();
    }
    if let Some(p) = snap.progs.iter().find(|p| p.stuck) {
        return format!("{} does not answer.", p.name);
    }
    // The last three seconds together, so that one jump does not change the sentence.
    let last = &snap.past[snap.past.len().saturating_sub(3)..];
    let mean = |f: fn(&Second) -> f32| last.iter().map(f).sum::<f32>() / last.len() as f32;
    let used = (g.memory.total - g.memory.free) as f32 / g.memory.total.max(1) as f32 * 100.0;
    if mean(|s| s.cpu) >= 75.0
        && let Some((_, p, n)) = most(state, |p| p.cpu as f64).first()
    {
        return format!("The processor works hard. {} takes {} of it.", p.name, say::percent(*n as f32));
    }
    if used >= 88.0
        && let Some((_, p, n)) = most(state, |p| p.memory as f64).first()
    {
        return format!("Memory is almost full. {} has {} of it.", p.name, say::size(*n));
    }
    if mean(|s| s.disk) >= 85.0
        && let Some((_, p, _)) = most(state, |p| p.disk).first()
    {
        return format!("The drive is busy, most of all with {}.", p.name);
    }
    if mean(|s| s.graphics) >= 85.0
        && let Some((_, p, _)) = most(state, |p| p.graphics as f64).first()
    {
        return format!("The graphics card works hard for {}.", p.name);
    }
    "All is calm. Nothing is short of room or time.".into()
}

struct Part<'a> {
    name: &'static str,
    now: String,
    more: String,
    values: Vec<f32>,
    top: f32,
    ink: Colour,
    facts: Vec<(&'a str, String)>,
    /// For parts of which there are several: the heads and a line for each.
    lines: (&'a [&'a str], Vec<Vec<String>>),
}

fn icon(name: &str) -> crate::drawings::Drawing {
    use crate::drawings::sign::*;
    match name { "Processor" => CHIP, "Memory" => MEMORY, "Drives" => DRIVE, "Graphics" => CARD, _ => GLOBE }
}

fn part(s: &mut Scene, r: Rect, y: f32, part: Part) -> f32 {
    const TALL: f32 = 116.0;
    let wide = r.w >= 620.0;
    let graph = if wide { (r.w * 0.42).min(400.0) } else { r.w };
    let y = s.head_with(Some(icon(part.name)), r.x, y, r.w, part.name, &part.more);
    if visible(s, y, TALL) {
        s.hills(rect(r.x, y, graph, TALL), part.values.iter().copied(), PAST, part.top, s.c.panel, if s.c.edges { s.c.ink } else { part.ink });
        // The number stands on the pale part, above the hills, as long as there is room above them.
        let last = part.values.iter().take(30).copied().fold(0.0, f32::max) / part.top;
        let words = s.p.words(&speed_window::wide(&part.now), BIG, None);
        if last > 0.6 {
            s.p.round(rect(r.x + 6.0, y + 6.0, words.w + 12.0, words.h), 12.0, s.c.ground);
        }
        s.p.write(&words, r.x + 12.0, y + 5.0, s.c.ink);
        s.hear_words(rect(r.x, y, graph, TALL), &format!("{} now: {}", part.name, part.now));
    }
    let (x, top, w) = if wide { (r.x + graph + 26.0, y, r.w - graph - 26.0) } else { (r.x, y + TALL + 10.0, r.w) };
    let end = if part.lines.0.is_empty() { facts(s, x, top, w, &part.facts) } else { table(s, x, top, w, part.lines.0, &part.lines.1) }.max(y + TALL);
    end + 24.0
}

pub fn draw(s: &mut Scene, state: &State, r: Rect) -> f32 {
    let (snap, g) = (&state.seen.snap, &state.seen.snap.gauges);
    let mut y = title(s, r, drawings::NOW, "Right now", &sentence(state));
    if snap.past.is_empty() {
        return y;
    }
    // Who uses the most of each, because that is the first question.
    let columns = if r.w >= 700.0 { 4 } else { 2 };
    let each = (r.w + 18.0) / columns as f32 - 18.0;
    let tops: [(&str, Vec<(u64, &Prog, f64)>, fn(f64) -> String); 4] = [
        ("Processor", most(state, |p| p.cpu as f64), |n| say::percent(n as f32)),
        ("Memory", most(state, |p| p.memory as f64), say::size),
        ("Drives", most(state, |p| p.disk), say::speed),
        ("Graphics", most(state, |p| p.graphics as f64), |n| say::percent(n as f32)),
    ];
    let start = y;
    for (n, (name, list, words)) in tops.iter().enumerate() {
        let (x, top) = (r.x + (n % columns) as f32 * (each + 18.0), start + (n / columns) as f32 * 176.0);
        let mut at = s.head_with(Some(icon(name)), x, top, each, &format!("Most {}", name.to_lowercase()), "");
        for (key, p, amount) in list.iter().take(4) {
            if *amount < 0.05 {
                break;
            }
            let act = Act::Prog(*key);
            let line = rect(x, at, each, 32.0);
            if s.over == Some(act) {
                s.p.round(line, super::round_of(line), s.c.hover);
            }
            s.program(&p.path, x + 2.0, at + 5.0, 22.0);
            let value = words(*amount);
            let long = s.put_right(x + each - 2.0, at + 7.0, &value, SMALL, s.c.ink);
            s.put(x + 32.0, at + 7.0, &p.name, SMALL, s.c.ink, each - 40.0 - long);
            s.show_focus(line, act, s.c.hand);
            s.spot(line, act);
            s.hear_button(line, act, format!("{}, {value}", p.name), false);
            at += 32.0;
        }
        if at < top + 50.0 {
            s.say(x, at + 6.0, "Nobody.", SMALL, s.c.soft, None);
        }
        y = y.max(top + 192.0);
    }

    let past = |f: fn(&Second) -> f32| snap.past.iter().map(f).collect::<Vec<_>>();
    let blue = s.c.hand;
    let power = state.seen.power.as_ref().and_then(|p| p.processor.as_ref());
    let mut cpu = vec![("Programs", say::percent((g.busy - g.devices).max(0.0))), ("Devices", say::percent(g.devices))];
    if let Some(speed) = g.speed.filter(|_| power.is_some()) {
        cpu.push(("Speed", format!("{:.2} GHz", speed * power.map_or(0.0, |p| p.normal as f64) / 1000.0)));
    }
    if let Some(p) = power {
        cpu.push(("Normal speed", format!("{:.2} GHz", p.normal as f64 / 1000.0)));
    }
    for (n, core) in g.cores.iter().enumerate().take(64) {
        cpu.push((CORES.get(n).copied().unwrap_or("Core"), if core.parked { "parked".into() } else { say::percent(core.busy) }));
    }
    cpu.extend([("Programs running", say::count(g.memory.processes as usize)), ("Threads", say::count(g.memory.threads as usize)), ("Handles", say::count(g.memory.handles as usize)), ("On for", say::long(g.up / 1000))]);
    y = part(s, r, y, Part { name: "Processor", now: say::percent(g.busy), more: power.map(|p| p.name.clone()).unwrap_or_default(), values: past(|s| s.cpu), top: 100.0, ink: blue, facts: cpu, lines: (&[], Vec::new()) });

    let m = &g.memory;
    let used = m.total - m.free;
    y = part(s, r, y, Part {
        name: "Memory", now: say::percent(used as f32 / m.total.max(1) as f32 * 100.0), more: format!("{} of {} used", say::size(used as f64), say::size(m.total as f64)), values: past(|s| s.memory), top: 100.0, ink: 0x5B2BE0,
        facts: vec![
            ("Free or quickly free", say::size(m.free as f64)), ("Kept for later", say::size(m.standby as f64)), ("Not yet written", say::size(m.modified as f64)), ("Never used", say::size(m.untouched as f64)), ("Promised", say::size(m.committed as f64)),
            ("Can be promised", say::size(m.commit_limit as f64)), ("Most so far", say::size(m.commit_peak as f64)), ("Windows, movable", say::size(m.kernel_paged as f64)), ("Windows, fixed", say::size(m.kernel_fixed as f64)), ("Read back from drive", format!("{:.0} pages/s", m.page_reads)),
        ],
        lines: (&[], Vec::new()),
    });

    let disks = g.disks.iter().map(|d| {
        // Windows says "1 D: G:", its number of the drive and the letters on it.
        let (number, letters) = d.name.split_once(' ').unwrap_or((&d.name, ""));
        vec![if letters.is_empty() { format!("No. {number}") } else { letters.to_string() }, say::percent(d.busy), say::speed(d.read), say::speed(d.written), format!("{:.1} ms", d.wait * 1000.0), format!("{:.2}", d.queue)]
    }).collect();
    let busiest = g.disks.iter().map(|d| d.busy).fold(0.0, f32::max);
    y = part(s, r, y, Part { name: "Drives", now: say::percent(busiest), more: format!("{} read, {} written", say::speed(g.disks.iter().map(|d| d.read).sum()), say::speed(g.disks.iter().map(|d| d.written).sum())), values: past(|s| s.disk), top: 100.0, ink: 0x12A150, facts: Vec::new(), lines: (&["Drive", "Busy", "Reads", "Writes", "Each wait", "In line"], disks) });

    let mut graphics: Vec<(&str, String)> = Vec::new();
    for (name, busy) in &g.engines {
        graphics.push((name.as_str(), say::percent(*busy)));
    }
    if let Some(own) = g.graphics_memory {
        graphics.push(("Its own memory", say::size(own as f64)));
    }
    if let Some(shared) = g.graphics_shared {
        graphics.push(("Shared memory", say::size(shared as f64)));
    }
    if let Some(card) = &snap.card {
        graphics.extend(card.heat.map(|h| ("Heat", format!("{h:.0} °C"))));
        graphics.extend(card.engine.map(|h| ("Engine", format!("{h:.0} MHz"))));
        graphics.extend(card.memory.map(|h| ("Memory speed", format!("{h:.0} MHz"))));
        graphics.extend(card.fan_percent.map(|h| ("Fan", format!("{h} %"))));
    }
    if g.graphics.is_some() {
        let name = state.seen.cards.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(" and ");
        y = part(s, r, y, Part { name: "Graphics", now: say::percent(g.graphics.unwrap_or(0.0)), more: name, values: past(|s| s.graphics), top: 100.0, ink: 0xD4148A, facts: graphics, lines: (&[], Vec::new()) });
    }

    let nets = g.nets.iter().map(|n| vec![n.name.clone(), say::speed(n.down), say::speed(n.up), if n.speed > 0.0 { format!("{:.0} Mbit/s", n.speed / 1e6) } else { "no link".into() }]).collect();
    let top = snap.past.iter().map(|p| p.down + p.up).fold(100_000.0, f32::max);
    let (down, up) = (g.nets.iter().map(|n| n.down).sum::<f64>(), g.nets.iter().map(|n| n.up).sum::<f64>());
    y = part(s, r, y, Part { name: "Network", now: say::speed(down), more: format!("{} goes out", say::speed(up)), values: past(|s| s.down + s.up), top, ink: 0xF07800, facts: Vec::new(), lines: (&["Adapter", "Comes in", "Goes out", "At most"], nets) });
    y
}

const CORES: [&str; 32] = [
    "Core 1", "Core 2", "Core 3", "Core 4", "Core 5", "Core 6", "Core 7", "Core 8", "Core 9", "Core 10", "Core 11", "Core 12", "Core 13", "Core 14", "Core 15", "Core 16", "Core 17", "Core 18", "Core 19", "Core 20", "Core 21", "Core 22", "Core 23", "Core 24",
    "Core 25", "Core 26", "Core 27", "Core 28", "Core 29", "Core 30", "Core 31", "Core 32",
];
