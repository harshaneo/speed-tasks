//! What the right mouse button offers. Only what works on the thing that was pressed; nothing in it is grey.

use super::network;
use crate::drawings::{Drawing, sign};
use crate::panel::{self, Job};
use crate::state::{Item, State, Todo, group_of, service_id};
use crate::{Act, Page};
use speed_pc::services::{self, State as Runs};

fn item(sign: Drawing, words: &str, todo: Todo) -> Item {
    Item { words: words.into(), sign: Some(sign), on: false, apart: false, todo }
}

/// A line above it: from here on nothing is changed any more, only looked at or copied.
fn apart(item: Item) -> Item {
    Item { apart: true, ..item }
}

fn act(sign: Drawing, words: &str, act: Act) -> Item {
    item(sign, words, Todo::Act(act))
}

fn copy(words: &str, what: &str) -> Item {
    item(sign::COPY, words, Todo::Copy(what.into()))
}

/// Looks for it on the web, in the browser of the user.
fn web(what: &str) -> Item {
    let mut asked = String::from("https://www.google.com/search?q=");
    for b in what.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { asked.push(b as char) } else { asked += &format!("%{b:02X}") }
    }
    item(sign::GLOBE, "Look it up on Google", Todo::Open(asked))
}

/// Where a file lies, and who knows it.
fn file(all: &mut Vec<Item>, path: &str) {
    if path.contains('\\') {
        all.push(apart(item(sign::FOLDER, "Show its file", Todo::File(path.into()))));
        all.push(item(sign::SHIELD, "Ask VirusTotal", Todo::Virus(path.into())));
    }
}

/// What can be done with it. It is picked as well, so that everything else speaks about the same thing.
pub fn items(state: &mut State, on: Option<Act>) -> Vec<Item> {
    match on {
        Some(Act::Prog(key) | Act::Open(key) | Act::OddOne(key)) => program(state, key),
        Some(Act::Line(key, there)) => {
            let line = network::line_of(state, key, there);
            let mut all = program(state, key);
            if let Some((address, site, company)) = line {
                let mut own = vec![copy("Copy the address", &address)];
                if !site.is_empty() {
                    own.push(copy("Copy the name of the site", &site));
                }
                own.push(web(if site.is_empty() { &address } else { &company }));
                if let Some(first) = all.first_mut() {
                    first.apart = true;
                }
                // What is about the connection stands first, and only one of the two is needed to look it up.
                all.retain(|i| !matches!(i.todo, Todo::Open(_)));
                own.append(&mut all);
                return own;
            }
            all
        }
        Some(Act::Service(key) | Act::ServiceSwitch(key) | Act::ServiceStart(key) | Act::ServiceAgain(key)) => service(state, key),
        Some(Act::Start(key) | Act::StartSwitch(key)) => start(state, key),
        Some(Act::Tweak(n) | Act::TweakSwitch(n)) => {
            let on = state.seen.tweaks.get(n) == Some(&speed_pc::tweaks::State::On);
            let mut all = vec![act(if on { sign::STOP } else { sign::START }, if on { "Switch it off" } else { "Switch it on" }, Act::TweakSwitch(n))];
            if state.tweak != Some(n) {
                all.push(act(sign::EYE, "What you get and lose", Act::Tweak(n)));
            }
            all.push(apart(copy("Copy its name", speed_pc::tweaks::ALL[n].title)));
            all
        }
        Some(Act::Knot(column, key)) => {
            let Some(name) = network::knot_name(state, column, key) else { return Vec::new() };
            let only = state.knot == Some((column, key));
            let mut all = vec![act(sign::EYE, if only { "Show everything" } else { "Show only this" }, Act::Knot(column, key))];
            if column == 0 {
                all.extend(program(state, key));
            } else {
                all.push(apart(copy("Copy the name", &name)));
                all.push(web(&name));
            }
            all
        }
        Some(Act::Sort(_) | Act::Tree) => order(state),
        None => {
            let mut all = if state.page == Page::Programs { order(state) } else { Vec::new() };
            let jobs = panel::jobs(state).into_iter().filter(|j| !matches!(state.page, Page::Programs | Page::Services | Page::Starts) && j.act != Some(Act::Again));
            all.extend(jobs.filter_map(|Job { sign, words, act: job }| Some(act(sign, &words, job?))));
            let again = act(sign::REPEAT, "Look again", Act::Again);
            // Its own way to look again is there already.
            if state.page != Page::Hidden {
                all.push(if all.is_empty() { again } else { apart(again) });
            }
            all
        }
        _ => Vec::new(),
    }
}

fn order(state: &State) -> Vec<Item> {
    let mut all: Vec<Item> = [(sign::LIST, "By name", 0u8), (sign::CHIP, "Most processor first", 1), (sign::MEMORY, "Most memory first", 2), (sign::DRIVE, "Most drives first", 3), (sign::CARD, "Most graphics first", 4)]
        .into_iter()
        .map(|(sign, words, by)| Item { on: state.sort == by && !state.tree, ..act(sign, words, Act::Sort(by)) })
        .collect();
    all.push(Item { on: state.tree, ..act(sign::SHARE, "Who started whom", Act::Tree) });
    all
}

fn program(state: &mut State, key: u64) -> Vec<Item> {
    if state.progs_of(key).is_empty() {
        return Vec::new();
    }
    state.prog = Some(key);
    let mut all = Vec::new();
    if state.page != Page::Programs {
        all.push(act(sign::APPS, "Show it in the programs", Act::Prog(key)));
    }
    let picked = state.picked();
    let free = picked.iter().any(|p| !State::is_needed(p));
    if free && picked.iter().any(|p| p.window.is_some()) {
        all.push(act(sign::CLOSE_KIND, "Close it", Act::CloseIt));
    }
    if free {
        all.push(act(sign::STOP, "Stop it", Act::StopIt));
        all.push(if picked.iter().all(|p| p.paused) { act(sign::START, "Let it go on", Act::PauseIt) } else { act(sign::PAUSE, "Pause it", Act::PauseIt) });
        all.push(item(sign::BIG, "How important it is", Todo::More(state.rank_menu())));
    }
    let hosted: Vec<Item> = picked.iter().flat_map(|p| &p.services).filter(|(name, _)| !services::is_needed(name) && state.service_of(service_id(name)).is_some_and(|v| v.can_stop)).map(|(name, title)| act(sign::STOP, &format!("Stop {title}"), Act::ServiceSwitch(service_id(name)))).collect();
    if !hosted.is_empty() {
        all.push(item(sign::GEAR, "Stop a service in it", Todo::More(hosted)));
    }
    let first = picked[0];
    file(&mut all, &first.path);
    all.push(if first.path.is_empty() { apart(copy("Copy its name", &first.file)) } else { copy("Copy where it lies", &first.path) });
    all.push(web(&first.file));
    all
}

fn service(state: &mut State, key: u64) -> Vec<Item> {
    let Some(v) = state.service_of(key).cloned() else { return Vec::new() };
    state.service = Some(key);
    let mut all = Vec::new();
    match v.state {
        Runs::Running if v.can_stop && !services::is_needed(&v.name) => {
            all.push(act(sign::STOP, "Stop it", Act::ServiceSwitch(key)));
            all.push(act(sign::REPEAT, "Stop and start again", Act::ServiceAgain(key)));
        }
        Runs::Stopped if v.start != services::Start::Disabled => all.push(act(sign::START, "Start it", Act::ServiceSwitch(key))),
        _ => (),
    }
    all.push(item(sign::CLOCK, "When it starts", Todo::More(state.start_menu(key))));
    if let Some(p) = state.seen.snap.progs.iter().find(|p| p.pid == v.pid && v.pid != 0) {
        all.push(act(sign::APPS, "Show its program", Act::Prog(group_of(p))));
    }
    file(&mut all, &v.path);
    all.push(copy("Copy its short name", &v.name));
    all.push(web(&format!("{} service {}", v.title, v.name)));
    all
}

fn start(state: &mut State, key: u64) -> Vec<Item> {
    let Some(e) = state.entry_of(key).cloned() else { return Vec::new() };
    state.start = Some(key);
    let mut all = vec![act(if e.on { sign::STOP } else { sign::START }, if e.on { "Switch it off" } else { "Switch it on" }, Act::StartSwitch(key))];
    if e.from == speed_pc::starts::From::Task {
        all.push(if e.runs_now { act(sign::PAUSE, "Stop it now", Act::RunNow) } else { act(sign::ONCE, "Run it now", Act::RunNow) });
    }
    file(&mut all, &e.program);
    if !e.command.is_empty() {
        all.push(copy("Copy its command", &e.command));
    }
    all.push(web(&e.name));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_the_web_with_safe_letters() {
        let Todo::Open(asked) = web("a b&c.exe ä").todo else { panic!() };
        assert_eq!(asked, "https://www.google.com/search?q=a%20b%26c.exe%20%C3%A4");
    }
}
