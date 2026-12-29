//! The few things that need an administrator. This program starts itself once more with one of these, and that one does
//! only this and ends. Anything that is not on this list is refused, whoever asks.

use crate::windows::power::{self, Dial};
use crate::windows::programs::{self, Rank};
use crate::windows::services::{self, Start};
use crate::windows::starts::{self, From};
use crate::windows::{Done, Guid, Hive, Value, as_admin, is_admin};
use crate::tweaks;

#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    StartService(String),
    StopService(String),
    RestartService(String),
    ServiceStart(String, Start),
    /// Switches an entry that starts by itself.
    Switch(From, String, bool),
    RunTask(String),
    StopTask(String),
    /// Only the lines for the whole PC, each with what it becomes.
    Tweak(String, Vec<Option<Value>>),
    Plan(Guid),
    Turn(Dial, u32),
    End(Vec<(u32, u64)>),
    Pause(u32, u64, bool),
    Rank(u32, u64, Rank),
    HoldBack(u32, u64, bool),
    /// Several at once, so that Windows asks only once.
    All(Vec<Deed>),
}

const NOT_KNOWN: u32 = 87;

fn hide(text: &str) -> String {
    // So that no name can ever be taken for another word.
    format!("x{}", text.bytes().map(|b| format!("{b:02x}")).collect::<String>())
}

fn show(word: &str) -> Option<String> {
    let hex = word.strip_prefix('x').filter(|h| h.len() % 2 == 0 && h.is_ascii())?;
    let bytes = (0..hex.len() / 2).map(|n| u8::from_str_radix(&hex[n * 2..n * 2 + 2], 16).ok()).collect::<Option<Vec<_>>>()?;
    String::from_utf8(bytes).ok()
}

fn yes(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

fn on(word: &str) -> Option<bool> {
    match word { "on" => Some(true), "off" => Some(false), _ => None }
}

impl Deed {
    pub fn words(&self) -> String {
        let one = |name: &str, what: &str| format!("--deed {name} {}", hide(what));
        match self {
            Deed::StartService(n) => one("start", n),
            Deed::StopService(n) => one("stop", n),
            Deed::RestartService(n) => one("restart", n),
            Deed::ServiceStart(n, s) => format!("{} {}", one("when", n), s.word()),
            Deed::Switch(from, id, on) => {
                let from = match from { From::Line(Hive::Pc, false) => "line", From::Line(Hive::Pc, true) => "old-line", From::Folder(Hive::Pc) => "folder", From::Task => "task", _ => "mine" };
                format!("{} {from} {}", one("switch", id), yes(*on))
            }
            Deed::RunTask(id) => one("run-task", id),
            Deed::StopTask(id) => one("stop-task", id),
            Deed::Tweak(id, values) => format!("{} {}", one("tweak", id), values.iter().map(|v| v.as_ref().map_or("-".into(), Value::code)).collect::<Vec<_>>().join(" ")),
            Deed::Plan(id) => one("plan", &id.to_string()),
            Deed::Turn(dial, value) => format!("--deed turn {} {value}", dial.word()),
            Deed::End(all) => format!("--deed end {}", all.iter().map(|(p, b)| format!("{p}:{b}")).collect::<Vec<_>>().join(" ")),
            Deed::Pause(p, b, o) => format!("--deed pause {p}:{b} {}", yes(*o)),
            Deed::Rank(p, b, r) => format!("--deed rank {p}:{b} {}", Rank::ALL.iter().position(|x| x == r).unwrap_or(2)),
            Deed::HoldBack(p, b, o) => format!("--deed hold {p}:{b} {}", yes(*o)),
            Deed::All(all) => format!("--deed {}", all.iter().map(|d| d.words()["--deed ".len()..].to_string()).collect::<Vec<_>>().join(" + ")),
        }
    }

    /// From the words after `--deed`.
    pub fn read(words: &[String]) -> Option<Deed> {
        if words.iter().any(|w| w == "+") {
            return words.split(|w| w == "+").map(Deed::read).collect::<Option<_>>().map(Deed::All);
        }
        let word = |n: usize| words.get(n).map(String::as_str);
        let name = || word(1).and_then(show);
        let who = |n: usize| word(n)?.split_once(':').and_then(|(p, b)| Some((p.parse::<u32>().ok()?, b.parse::<u64>().ok()?)));
        Some(match (word(0)?, words.len()) {
            ("start", 2) => Deed::StartService(name()?),
            ("stop", 2) => Deed::StopService(name()?),
            ("restart", 2) => Deed::RestartService(name()?),
            ("when", 3) => Deed::ServiceStart(name()?, Start::from_word(word(2)?)?),
            ("switch", 4) => {
                let from = match word(2)? { "line" => From::Line(Hive::Pc, false), "old-line" => From::Line(Hive::Pc, true), "folder" => From::Folder(Hive::Pc), "task" => From::Task, _ => return None };
                Deed::Switch(from, name()?, on(word(3)?)?)
            }
            ("run-task", 2) => Deed::RunTask(name()?),
            ("stop-task", 2) => Deed::StopTask(name()?),
            ("tweak", 3..) => {
                let id = name()?;
                let values = words[2..].iter().map(|w| if w == "-" { Some(None) } else { Value::from_code(w).map(Some) }).collect::<Option<Vec<_>>>()?;
                (tweaks::find(&id)?.lines.len() == values.len()).then_some(Deed::Tweak(id, values))?
            }
            ("plan", 2) => {
                let id = name()?;
                let fits = id.len() == 36 && id.char_indices().all(|(n, c)| if [8, 13, 18, 23].contains(&n) { c == '-' } else { c.is_ascii_hexdigit() });
                fits.then(|| Deed::Plan(Guid::new(&id)))?
            }
            ("turn", 3) => Deed::Turn(Dial::from_word(word(1)?)?, word(2)?.parse().ok()?),
            ("end", 2..=200) => Deed::End((1..words.len()).map(who).collect::<Option<_>>()?),
            ("pause", 3) => who(1).and_then(|(p, b)| Some(Deed::Pause(p, b, on(word(2)?)?)))?,
            ("rank", 3) => who(1).and_then(|(p, b)| Some(Deed::Rank(p, b, *Rank::ALL.get(word(2)?.parse::<usize>().ok()?)?)))?,
            ("hold", 3) => who(1).and_then(|(p, b)| Some(Deed::HoldBack(p, b, on(word(2)?)?)))?,
            _ => return None,
        })
    }

    pub fn run(&self) -> Done {
        match self {
            Deed::StartService(n) => services::start(n),
            Deed::StopService(n) => services::stop(n),
            Deed::RestartService(n) => services::restart(n),
            Deed::ServiceStart(n, s) => services::set_start(n, *s),
            Deed::Switch(from, id, on) => starts::switch(from, id, *on),
            Deed::RunTask(id) => starts::run_task(id),
            Deed::StopTask(id) => starts::stop_task(id),
            Deed::Tweak(id, values) => tweaks::apply(tweaks::find(id).ok_or(NOT_KNOWN)?, Hive::Pc, values),
            Deed::Plan(id) => power::use_plan(*id),
            Deed::Turn(dial, value) => power::turn(*dial, *value),
            // One that has already ended is no reason to leave the others.
            Deed::End(all) => all.iter().map(|(p, b)| programs::end(*p, *b)).fold(Ok(()), |all, one| match one { Err(1168 | 87) => all, _ => all.and(one) }),
            Deed::Pause(p, b, on) => programs::pause(*p, *b, *on),
            Deed::Rank(p, b, r) => programs::set_rank(*p, *b, *r),
            Deed::HoldBack(p, b, on) => programs::hold_back(*p, *b, *on),
            // One that fails does not stop the others, but it is told.
            Deed::All(all) => all.iter().map(Deed::run).fold(Ok(()), |all, one| all.and(one)),
        }
    }

    /// Does it, and only if Windows says that an administrator is needed, once more as one.
    pub fn carry_out(&self) -> Done {
        const NOT_ALLOWED: u32 = 5;
        match self.run() {
            Err(NOT_ALLOWED) if !is_admin() && !self.is_hopeless() => as_admin(&self.words(), true),
            other => other,
        }
    }

    /// What Windows needs is refused by us, and an administrator would not change that.
    fn is_hopeless(&self) -> bool {
        match self {
            Deed::StopService(n) | Deed::RestartService(n) | Deed::ServiceStart(n, _) => services::is_needed(n) || !matches!(self, Deed::ServiceStart(..)) && services::leaning_on(n).iter().any(|n| services::is_needed(n)),
            Deed::End(all) => all.iter().any(|a| a.0 == std::process::id()),
            Deed::Pause(p, ..) => *p == std::process::id(),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_come_back() {
        let all = [
            Deed::StartService("a b\" --deed".into()), Deed::StopService("ä".into()), Deed::RestartService("x".into()), Deed::ServiceStart("s".into(), Start::Delayed),
            Deed::Switch(From::Line(Hive::Pc, true), "a \\ b".into(), false), Deed::Switch(From::Task, r"\x\y z".into(), true), Deed::RunTask(r"\a".into()), Deed::StopTask(r"\a".into()),
            Deed::Tweak("telemetry".into(), vec![Some(Value::Number(0)), None, Some(Value::Text("a b".into()))]), Deed::Plan(Guid::new("381b4222-f694-41f0-9685-ff5bb260df2e")),
            Deed::Turn(Dial::Awake, 100), Deed::End(vec![(1, 2), (3, 4)]), Deed::Pause(5, 6, true), Deed::Rank(7, 8, Rank::High), Deed::HoldBack(9, 10, false),
            Deed::All(vec![Deed::Turn(Dial::Boost, 0), Deed::StartService("+".into())]),
        ];
        for deed in all {
            let words: Vec<String> = deed.words().split(' ').skip(1).map(str::to_string).collect();
            assert_eq!(Deed::read(&words), Some(deed.clone()), "{words:?}");
        }
    }

    #[test]
    fn anything_else_is_refused() {
        for bad in ["", "format x41", "stop", "stop 41", "stop x4", "tweak x41 4:00", "turn awake", "turn all 3", "plan x41", "end 1", "rank 1:2 9", "switch x41 mine on", "tweak x74656c656d65747279 4:00000000"] {
            let words: Vec<String> = bad.split(' ').map(str::to_string).collect();
            assert_eq!(Deed::read(&words), None, "{bad}");
        }
    }

    #[test]
    fn what_windows_needs_is_not_even_asked_for() {
        assert_eq!(Deed::StopService("RpcSs".into()).carry_out(), Err(5));
        assert_eq!(Deed::Turn(Dial::Fastest, 1).carry_out(), Err(87));
    }
}
