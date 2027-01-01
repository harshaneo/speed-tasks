//! Who this PC talks to: from the programs over the companies to the countries, drawn as threads.

use super::{COLOURS, asked, fits, title, visible};
use crate::draw::{PLAIN, SMALL, Scene, mix, number};
use crate::drawings::{self, sign};
use crate::state::{Owners, State, group_of};
use crate::{Act, say};
use speed_pc::whose;
use speed_window::{Colour, Rect, rect, wide};
use std::collections::HashMap;
use std::net::SocketAddr;

struct Talk {
    prog: u64,
    name: String,
    path: String,
    company: String,
    /// Two letters, or nothing if nobody knows.
    country: String,
    there: SocketAddr,
    site: String,
}

struct Knot {
    key: u64,
    name: String,
    path: String,
    count: usize,
}

const OTHERS: u64 = 1;
const UNKNOWN: &str = "Not known yet";

fn talks(state: &State) -> (Vec<Talk>, usize) {
    let (mut all, mut near) = (Vec::new(), 0);
    let progs: HashMap<u32, &crate::watch::Prog> = state.seen.snap.progs.iter().map(|p| (p.pid, p)).collect();
    for l in &state.seen.snap.lines {
        let Some(there) = l.there else { continue };
        if whose::is_near(there.ip()) {
            near += usize::from(!there.ip().is_loopback());
            continue;
        }
        let site = state.names.get(&there.ip()).cloned().unwrap_or_default();
        let owner = state.list.of(there.ip());
        let company = if !site.is_empty() && owner.is_none() { whose::by_name(&site) } else { owner.map(|o| o.name.clone()).unwrap_or_else(|| there.ip().to_canonical().to_string()) };
        // Windows itself keeps connections of programs that are gone already.
        let (prog, name, path) = match progs.get(&l.pid) {
            Some(p) if l.pid != 0 => (group_of(p), p.name.clone(), p.path.clone()),
            _ => (number("closing"), "Just closed".into(), String::new()),
        };
        all.push(Talk { prog, name, path, company, country: owner.map(|o| o.country.clone()).unwrap_or_default(), there, site });
    }
    all.sort_by(|a, b| (&a.name, &a.company, a.there).cmp(&(&b.name, &b.company, b.there)));
    (all, near)
}

/// What goes through a door, as a picture: locked, open for everybody to read, mail and so on.
fn door_icon(port: u16, what: &str) -> drawings::Drawing {
    match port {
        _ if what.contains("not encrypted") => sign::UNLOCK,
        _ if what.contains("encrypted") => sign::LOCK,
        25 | 465 | 587 | 993 | 995 => sign::MAIL,
        5222 | 5223 | 5228 => sign::TALK,
        139 | 445 => sign::FOLDER,
        3389 | 5900..=5903 => sign::EYE,
        _ => sign::GLOBE,
    }
}

/// Address, name of the site and company of one connection.
pub fn line_of(state: &State, prog: u64, there: u64) -> Option<(String, String, String)> {
    talks(state).0.into_iter().find(|t| t.prog == prog && number(t.there) == there).map(|t| (t.there.ip().to_canonical().to_string(), t.site, t.company))
}

/// The name on a plate of the graph.
pub fn knot_name(state: &State, column: u8, key: u64) -> Option<String> {
    talks(state).0.into_iter().find(|t| key_of(t, column as usize) == key).map(|t| match column { 0 => t.name, 1 => t.company, _ => whose::country(&t.country).into() })
}

fn key_of(t: &Talk, column: usize) -> u64 {
    match column { 0 => t.prog, 1 => number(("company", &t.company)), _ => number(("country", &t.country)) }
}

/// The biggest ones of a column, and all others together.
fn knots(all: &[Talk], column: usize, most: usize) -> Vec<Knot> {
    let mut found: Vec<Knot> = Vec::new();
    for t in all {
        let key = key_of(t, column);
        match found.iter_mut().find(|k| k.key == key) {
            Some(k) => k.count += 1,
            None => found.push(Knot {
                key,
                name: match column { 0 => t.name.clone(), 1 => t.company.clone(), _ if t.country.is_empty() => UNKNOWN.into(), _ => whose::country(&t.country).into() },
                path: if column == 0 { t.path.clone() } else { String::new() },
                count: 1,
            }),
        }
    }
    found.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    if found.len() > most {
        let rest = found.split_off(most - 1);
        found.push(Knot { key: OTHERS, name: format!("{} more", rest.len()), path: String::new(), count: rest.iter().map(|k| k.count).sum() });
    }
    found
}

/// A band that leaves flat and arrives flat.
fn band(s: &mut Scene, (x0, y0): (f32, f32), (x1, y1): (f32, f32), thick: f32, ink: Colour) {
    const STEPS: usize = 18;
    let at = |n: usize| {
        let t = n as f32 / STEPS as f32;
        (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t * t * (3.0 - 2.0 * t))
    };
    let mut points: Vec<[f32; 2]> = (0..=STEPS).map(|n| { let (x, y) = at(n); [x, y] }).collect();
    points.extend((0..=STEPS).rev().map(|n| { let (x, y) = at(n); [x, y + thick] }));
    s.p.patch(&points, ink);
}

fn is_lit(t: &Talk, lit: Option<(u8, u64)>, columns: &[Vec<Knot>]) -> bool {
    lit.is_none_or(|(column, key)| {
        let own = key_of(t, column as usize);
        own == key || key == OTHERS && !columns[column as usize].iter().any(|k| k.key == own)
    })
}

fn graph(s: &mut Scene, state: &State, r: Rect, y: f32, all: &[Talk], columns: &[Vec<Knot>]) -> f32 {
    const LEAST: f32 = 34.0;
    const APART: f32 = 8.0;
    // A few connections make thick threads, many make thin ones.
    let most = columns.iter().map(|c| c.iter().map(|k| k.count).max().unwrap_or(1)).max().unwrap_or(1) as f32;
    let thick = (150.0 / most).clamp(2.0, 16.0);
    let tall_of = |k: &Knot| (k.count as f32 * thick).max(LEAST);
    let heights: Vec<f32> = columns.iter().map(|c| c.iter().map(|k| tall_of(k) + APART).sum::<f32>() - APART).collect();
    let tall = heights.iter().copied().fold(0.0, f32::max);
    let plate = (r.w * if columns.len() == 3 { 0.25 } else { 0.36 }).clamp(104.0, 280.0);
    let lefts = if columns.len() == 3 { [r.x, r.x + (r.w - plate) / 2.0, r.right() - plate] } else { [r.x, r.right() - plate, 0.0] };
    for (n, name) in ["Program", if columns.len() == 3 { "Company" } else { "Company or address" }, "Country"].into_iter().enumerate().take(columns.len()) {
        s.put(lefts[n], y, name, SMALL, s.c.soft, plate);
    }
    let y = y + 26.0;
    if !visible(s, y, tall) {
        return y + tall + 20.0;
    }
    // Where each knot stands, and how far its threads are used up on both sides.
    let mut places: [HashMap<u64, (f32, f32, f32)>; 3] = Default::default();
    for (column, knots) in columns.iter().enumerate() {
        let mut at = y + (tall - heights[column]) / 2.0;
        for k in knots {
            let h = tall_of(k);
            let free = (h - k.count as f32 * thick) / 2.0;
            places[column].insert(k.key, (at, at + free, at + free));
            at += h + APART;
        }
    }
    let pointed = match s.over { Some(Act::Knot(column, key)) => Some((column, key)), _ => None };
    let lit = pointed.or(state.knot).filter(|(c, key)| columns.get(*c as usize).is_some_and(|k| k.iter().any(|k| k.key == *key)));
    // Threads in the order of the knots do not cross more than they must.
    let place = |column: usize, t: &Talk| columns[column].iter().position(|k| k.key == key_of(t, column)).unwrap_or(columns[column].len() - 1);
    let mut flows: HashMap<(usize, usize, usize), (usize, bool)> = HashMap::new();
    for t in all {
        let one = flows.entry((place(0, t), place(1, t), if columns.len() == 3 { place(2, t) } else { 0 })).or_insert((0, false));
        one.0 += 1;
        one.1 |= is_lit(t, lit, columns);
    }
    let mut flows: Vec<_> = flows.into_iter().collect();
    flows.sort_unstable_by_key(|f| f.0);
    let mut ends = Vec::new();
    for ((a, b, c), (count, on)) in &flows {
        let long = *count as f32 * thick;
        let mut take = |column: usize, n: usize, right: bool| {
            let at = places[column].get_mut(&columns[column][n].key).expect("every knot has a place");
            let from = if right { at.2 } else { at.1 };
            if right { at.2 += long } else { at.1 += long }
            from
        };
        let (from, over) = (take(0, *a, true), take(1, *b, false));
        ends.push((*a, *b, *c, long, *on, from, over));
    }
    // On the way to the countries they leave the company in the order of the countries.
    let mut second: Vec<_> = flows.iter().map(|((a, b, c), (count, on))| (*b, *c, *a, *count as f32 * thick, *on)).collect();
    second.sort_unstable_by_key(|f| (f.0, f.1, f.2));
    let ink_of = |s: &Scene, a: usize, on: bool| {
        let ink = if s.c.edges { s.c.hand } else { COLOURS[a % COLOURS.len()] };
        if on { mix(ink, s.c.ground, if lit.is_some() { 0.85 } else { 0.62 }) } else { mix(ink, s.c.ground, 0.1) }
    };
    for pass in [false, true] {
        for (a, _, _, long, on, from, over) in ends.iter().filter(|e| e.4 == pass) {
            let ink = ink_of(s, *a, *on);
            band(s, (lefts[0] + plate, *from), (lefts[1], *over), *long, ink);
        }
    }
    let mut drawn = Vec::new();
    for (b, c, a, long, on) in second.into_iter().filter(|_| columns.len() == 3) {
        let from = places[1].get_mut(&columns[1][b].key).expect("every knot has a place");
        let start = from.2;
        from.2 += long;
        let to = places[2].get_mut(&columns[2][c].key).expect("every knot has a place");
        let end = to.1;
        to.1 += long;
        drawn.push((a, long, on, start, end));
    }
    for pass in [false, true] {
        for (a, long, on, start, end) in drawn.iter().filter(|e| e.2 == pass) {
            let ink = ink_of(s, *a, *on);
            band(s, (lefts[1] + plate, *start), (lefts[2], *end), *long, ink);
        }
    }
    for (column, knots) in columns.iter().enumerate() {
        for (n, k) in knots.iter().enumerate() {
            let at = rect(lefts[column], places[column][&k.key].0, plate, tall_of(k));
            let act = Act::Knot(column as u8, k.key);
            let on = lit.is_none() || all.iter().any(|t| is_lit(t, lit, columns) && place(column, t) == n);
            let own = if column == 0 && !s.c.edges { COLOURS[n % COLOURS.len()] } else { s.c.hand };
            let (ground, ink) = if s.c.edges { (s.c.ground, s.c.ink) } else if on { (own, if own == 0xE0A800 || own == 0xF07800 { 0x10131A } else if own == s.c.hand { s.c.on } else { 0xFFFFFF }) } else { (s.c.panel, s.c.soft) };
            s.p.round(at, 12.0, ground);
            if s.c.edges || state.knot == Some((column as u8, k.key)) {
                s.p.ring(at, 12.0, 3.0, s.c.ink);
            }
            let mut x = at.x + 10.0;
            if !k.path.is_empty() && plate > 130.0 {
                s.p.round(rect(at.x + 5.0, at.y + (at.h - 26.0) / 2.0, 26.0, 26.0), 8.0, s.c.ground);
                s.program(&k.path, at.x + 7.0, at.y + (at.h - 22.0) / 2.0, 22.0);
                x = at.x + 38.0;
            }
            let count = k.count.to_string();
            let words = s.p.words(&wide(&count), SMALL, None);
            s.p.write(&words, at.right() - 10.0 - words.w, at.y + (at.h - words.h) / 2.0, ink);
            let name = s.p.words(&wide(&k.name), SMALL, Some((at.right() - 18.0 - words.w - x, 1)));
            s.p.write(&name, x, at.y + (at.h - name.h) / 2.0, ink);
            s.show_focus(rect(at.x - 3.0, at.y - 3.0, at.w + 6.0, at.h + 6.0), act, s.c.ink);
            s.spot(at, act);
            s.hear_button(at, act, format!("{}, {}", k.name, say::many(k.count, "connection")), state.knot == Some((column as u8, k.key)));
        }
    }
    y + tall + 22.0
}

fn companies(s: &mut Scene, state: &State, r: Rect, y: f32) -> f32 {
    let end = match &state.owners {
        Owners::Here => {
            let words = "Countries are where the company is registered. Its computer can stand somewhere else.";
            y + s.say(r.x, y, words, SMALL, s.c.soft, Some((r.w, 2))).1
        }
        Owners::Reading => y + s.say(r.x, y, "Reading the list of companies.", SMALL, s.c.soft, Some((r.w, 2))).1,
        Owners::Fetching(far, of) => {
            let words = match of { Some(of) => format!("Getting the list: {} of {}", say::size(*far as f64), say::size(*of as f64)), None => format!("Getting the list: {}", say::size(*far as f64)) };
            let tall = s.say(r.x, y, &words, PLAIN, s.c.ink, Some((r.w, 1))).1;
            let (rest, fill) = (s.c.rest, s.c.hand);
            s.bar(rect(r.x, y + tall + 6.0, r.w.min(420.0), 10.0), of.map_or(0.0, |of| *far as f32 / of.max(1) as f32), (rest, fill));
            y + tall + 20.0
        }
        Owners::No | Owners::Failed(_) => {
            let words = match &state.owners { Owners::Failed(why) => format!("The list did not come. {why}"), _ => "Countries need a free list from iptoasn.com that says which company owns which address. Until then the companies are read from the names of the sites.".into() };
            let tall = s.say(r.x, y, &words, SMALL, s.c.ink, Some((r.w, 3))).1;
            s.flow(&[("Get the list".into(), Some(sign::GLOBE), Act::Fetch, true)], r.x, y + tall + 10.0, r.right())
        }
    };
    end + 22.0
}

pub fn draw(s: &mut Scene, state: &State, r: Rect) -> f32 {
    const LINE: f32 = 52.0;
    let (all, near) = talks(state);
    let most = if r.w < 560.0 { 7 } else { 10 };
    // Without the list nobody knows a country, so there is no column for it.
    let columns: Vec<Vec<Knot>> = (0..if state.list.is_empty() { 2 } else { 3 }).map(|n| knots(&all, n, most)).collect();
    let kinds = |column: usize| all.iter().map(|t| key_of(t, column)).collect::<std::collections::HashSet<_>>().len();
    let sentence = if all.is_empty() {
        "Nothing on this PC talks to the internet right now.".to_string()
    } else {
        let known = all.iter().filter(|t| !t.country.is_empty()).map(|t| &t.country).collect::<std::collections::HashSet<_>>().len();
        let companies = if state.list.is_empty() { say::many(all.iter().map(|t| t.there.ip()).collect::<std::collections::HashSet<_>>().len(), "place") } else { say::many(kinds(1), "company").replace("companys", "companies") };
        let countries = if known > 0 { format!(" in {}", if known == 1 { "one country".into() } else { format!("{known} countries") }) } else { String::new() };
        format!("{} {} with {companies}{countries}, over {}.", say::many(kinds(0), "program"), if kinds(0) == 1 { "talks" } else { "talk" }, say::many(all.len(), "connection"))
    };
    let mut y = title(s, r, drawings::WORLD, "Network", &sentence);
    if !all.is_empty() {
        y = graph(s, state, r, y, &all, &columns);
    }
    y = companies(s, state, r, y);

    let words = asked(state);
    let list: Vec<&Talk> = all.iter().filter(|t| is_lit(t, state.knot, &columns) && fits(&words, &[&t.name, &t.company, &t.site, whose::country(&t.country), &t.there.to_string()])).collect();
    let odd = |t: &Talk| matches!(t.there.port(), 21 | 23 | 1080 | 3128 | 9050 | 3333 | 4444 | 14444 | 6660..=6669 | 6697);
    y = s.head(r.x, y, r.w, "Connections", &match near { 0 => say::count(list.len()), n => format!("{}, and {n} more that stay in this house", list.len()) });
    for t in &list {
        if visible(s, y, LINE) {
            let act = Act::Line(t.prog, number(t.there));
            let line = rect(r.x, y, r.w, LINE);
            if s.over == Some(act) {
                s.p.round(line, super::round_of(line), s.c.hover);
            }
            s.program(&t.path, r.x + 6.0, y + 12.0, 26.0);
            let half = (r.w - 44.0) * 0.44;
            let x = r.x + 44.0;
            s.put(x, y + 5.0, &t.name, PLAIN, s.c.ink, half);
            let what = whose::door(t.there.port());
            s.sign(door_icon(t.there.port(), what), x, y + 31.0, 15.0, false);
            s.put(x + 22.0, y + 28.0, if what.is_empty() { "door not known" } else { what }, SMALL, s.c.soft, half - 22.0);
            if odd(t) {
                s.sign(drawings::verdict::WEAK, x + half + 2.0, y + 16.0, 18.0, false);
            }
            let x = x + half + 28.0;
            let who = if t.country.is_empty() { t.company.clone() } else { format!("{}  ·  {}", t.company, whose::country(&t.country)) };
            s.put(x, y + 5.0, &who, PLAIN, s.c.ink, r.right() - x);
            let place = if t.site.is_empty() { t.there.to_string() } else { format!("{}  ·  {}", t.site, t.there) };
            s.put(x, y + 28.0, &place, SMALL, s.c.soft, r.right() - x);
            if t.prog == number("closing") {
                s.hear_words(line, &format!("{}, {who}", t.name));
            } else {
                s.show_focus(line, act, s.c.hand);
                s.spot(line, act);
                s.hear_button(line, act, format!("{}, {who}, {place}", t.name), false);
            }
        }
        y += LINE;
    }
    if list.is_empty() {
        y += s.say(r.x, y, if all.is_empty() { "None." } else { "None of them fits." }, PLAIN, s.c.soft, None).1;
    }

    // Doors that wait for somebody from outside.
    let mut doors: Vec<(u16, u32)> = state.seen.snap.lines.iter().filter(|l| l.there.is_none() && !l.udp && !l.here.ip().is_loopback()).map(|l| (l.here.port(), l.pid)).collect();
    doors.sort_unstable();
    doors.dedup();
    y = s.head(r.x, y + 24.0, r.w, "Open doors", "other computers in your network could knock here, if the firewall lets them");
    const DOOR: f32 = 34.0;
    for (port, pid) in &doors {
        if visible(s, y, DOOR) {
            let prog = state.seen.snap.progs.iter().find(|p| p.pid == *pid);
            let path = prog.map(|p| p.path.as_str()).unwrap_or_default();
            if let Some(p) = prog {
                let (act, line) = (Act::Prog(group_of(p)), rect(r.x, y, r.w, DOOR));
                if s.over == Some(act) {
                    s.p.round(line, super::round_of(line), s.c.hover);
                }
                s.show_focus(line, act, s.c.hand);
                s.spot(line, act);
                s.hear_button(line, act, format!("{}, door {port}", p.name), false);
            }
            s.program(path, r.x + 6.0, y + 5.0, 24.0);
            s.put(r.x + 44.0, y + 6.0, prog.map_or("Windows", |p| &p.name), PLAIN, s.c.ink, r.w * 0.5 - 50.0);
            s.put(r.x + r.w * 0.5, y + 6.0, &format!("{port}"), PLAIN, s.c.ink, 70.0);
            s.put(r.x + r.w * 0.5 + 74.0, y + 7.0, whose::door(*port), SMALL, s.c.soft, r.w * 0.5 - 76.0);
        }
        y += DOOR;
    }
    if doors.is_empty() {
        y += s.say(r.x, y, "None.", PLAIN, s.c.soft, None).1;
    }
    y
}
