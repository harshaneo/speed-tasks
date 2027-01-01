//! What works in the background for Windows and for programs, with a button on the right of each.

use super::{asked, fits, row, tabs, title};
use crate::draw::{PLAIN, SMALL, Scene};
use crate::drawings::{self, sign};
use crate::state::{State, service_id};
use crate::{Act, say};
use speed_pc::services::{Service, Start, State as Runs};
use speed_window::{Rect, rect};

pub const ROW: f32 = 56.0;

/// Whether the file belongs to Windows itself. Its folder says that sooner than its signature.
fn is_of_windows(service: &Service) -> bool {
    service.path.is_empty() || service.path.to_lowercase().contains(r"\windows\")
}

pub fn draw_row(s: &mut Scene, state: &State, r: Rect, service: &Service) {
    let key = service_id(&service.name);
    let act = Act::Service(key);
    let runs = service.state == Runs::Running;
    let how = match service.state { Runs::Running => "running", Runs::Stopped => "stopped", Runs::Paused => "paused", Runs::Changing => "changing" };
    row(s, r, act, state.service == Some(key), format!("{}, {how}, starts {}", service.title, service.start.name()));
    // The button on the right is always in the same place, whatever it says.
    let needed = speed_pc::services::is_needed(&service.name);
    let can = if runs { service.can_stop && !needed } else { service.start != Start::Disabled && service.state == Runs::Stopped };
    const BUTTON: f32 = 104.0;
    let mut right = r.right() - 4.0;
    if can {
        s.plate(right - BUTTON, r.y, r.h, if runs { "Stop" } else { "Start" }, Some(if runs { sign::STOP } else { sign::START }), Act::ServiceSwitch(key), false, BUTTON);
    } else {
        let words = if service.state == Runs::Changing { "Wait" } else if runs { "Needed" } else { "Off" };
        s.put(right - BUTTON + 14.0, r.y + (r.h - 20.0) / 2.0, words, SMALL, s.c.soft, BUTTON - 14.0);
    }
    right -= BUTTON + 12.0;
    if r.w >= 520.0 {
        let act = Act::ServiceStart(key);
        const START: f32 = 150.0;
        let at = rect(right - START, r.y + (r.h - 36.0) / 2.0, START, 36.0);
        let over = s.over == Some(act);
        if over || s.c.edges {
            s.p.ring(at, 18.0, 2.0, s.c.hand);
        }
        s.put(at.x + 12.0, at.y + 8.0, service.start.name(), SMALL, s.c.ink, START - 38.0);
        let (cx, cy) = (at.right() - 16.0, at.y + 18.0);
        s.p.patch(&[[cx - 6.0, cy - 3.0], [cx + 6.0, cy - 3.0], [cx, cy + 4.0]], s.c.ink);
        s.show_focus(at, act, s.c.ink);
        s.spot(rect(at.x, r.y, at.w, r.h), act);
        s.hear_button(at, act, format!("{} starts: {}", service.title, service.start.name()), false);
        right = at.x - 10.0;
    }
    if is_of_windows(service) { s.sign(sign::GEAR, r.x + 12.0, r.y + 14.0, 26.0, !runs) } else { s.program(&service.path, r.x + 12.0, r.y + 14.0, 26.0) }
    // A full dot runs, an open one does not.
    let dot = rect(r.x + 28.0, r.y + 30.0, 12.0, 12.0);
    let under = if s.in_rows && s.over == Some(act) && !s.mute && state.service != Some(key) { s.c.hover } else { s.c.ground };
    s.p.round(rect(dot.x - 2.0, dot.y - 2.0, 16.0, 16.0), 8.0, under);
    if runs { s.p.round(dot, 6.0, if s.mute { 0x5FE08E } else { 0x12A150 }) } else { s.p.ring(dot, 6.0, 2.0, s.c.soft) }
    let room = right - r.x - 52.0;
    s.put(r.x + 52.0, r.y + 7.0, &service.title, PLAIN, s.c.ink, room);
    s.put(r.x + 52.0, r.y + 30.0, if service.about.is_empty() { &service.name } else { &service.about }, SMALL, s.c.soft, room);
}

pub fn draw(s: &mut Scene, state: &State, r: Rect) -> f32 {
    let all = &state.seen.snap.services;
    let words = asked(state);
    let runs = all.iter().filter(|s| s.state == Runs::Running).count();
    let sentence = if all.is_empty() { "Windows is asked for them.".to_string() } else { format!("{} of {} run. Those Windows cannot live without have no button.", say::count(runs), say::many(all.len(), "service")) };
    let y = title(s, r, drawings::SERVICES, "Services", &sentence);
    let own = all.iter().filter(|s| !is_of_windows(s)).count();
    let which = state.which[0];
    let mut y = tabs(s, r.x, y - 8.0, &[(format!("Running {runs}"), Act::Which(0), which == 0), (format!("From other programs {own}"), Act::Which(1), which == 1), (format!("All {}", all.len()), Act::Which(2), which == 2)]);
    y += 4.0;
    let mut shown: Vec<&Service> = Vec::new();
    let mut places = Vec::new();
    for service in all {
        let fits_tab = match which { 0 => service.state != Runs::Stopped, 1 => !is_of_windows(service), _ => true };
        // Whoever types a name means all of them.
        if if words.is_empty() { !fits_tab } else { !fits(&words, &[&service.title, &service.name, &service.about]) } {
            continue;
        }
        shown.push(service);
        places.push((service_id(&service.name), rect(r.x, y, r.w, ROW)));
        y += ROW;
        if state.service == Some(service_id(&service.name)) {
            y = super::side::below(s, state, r, y);
        }
    }
    super::rows(s, &places, state.service, Act::Service, &|s, n, at| draw_row(s, state, at, shown[n]));
    s.list = places;
    if shown.is_empty() && !words.is_empty() {
        y = super::nothing(s, r, y + 12.0, "No service is called that.");
    }
    y
}

pub fn found(s: &mut Scene, state: &State, r: Rect, y: f32) -> f32 {
    let words = asked(state);
    let all: Vec<&Service> = state.seen.snap.services.iter().filter(|v| fits(&words, &[&v.title, &v.name])).collect();
    if all.is_empty() {
        return y;
    }
    let mut y = s.head(r.x, y, r.w, "Services", &say::count(all.len()));
    for service in all.into_iter().take(6) {
        draw_row(s, state, rect(r.x, y, r.w, ROW), service);
        y += ROW;
    }
    y + 20.0
}
