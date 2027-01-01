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

/// Names say that they are names, so that none of them can ever be taken for another word.
fn name_is(text: &str) -> String {
    format!("name={text}")
}

fn name_in(word: &str) -> Option<String> {
    word.strip_prefix("name=").map(str::to_string)
}

/// What a setting becomes, so that a person can read it.
fn value_is(value: &Option<Value>) -> String {
    match value {
        None => "remove".into(),
        Some(Value::Number(n)) => format!("number={n}"),
        Some(Value::Text(t)) => format!("text={t}"),
        Some(other) => format!("value={}", other.code()),
    }
}

fn value_in(word: &str) -> Option<Option<Value>> {
    if word == "remove" {
        return Some(None);
    }
    Some(Some(match word.split_once('=')? {
        ("number", n) => Value::Number(n.parse().ok()?),
        ("text", t) => Value::Text(t.into()),
        ("value", v) => Value::from_code(v)?,
        _ => return None,
    }))
}

/// One word as Windows wants it in a command: between quotes if it needs them, with what is inside marked.
fn quoted(word: &str) -> String {
    if !word.is_empty() && word.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_=:.+".contains(&b)) {
        return word.into();
    }
    let (mut out, mut slashes) = (String::from("\""), 0);
    for c in word.chars() {
        match c {
            '\\' => slashes += 1,
            // The ones before a quote count double, and the quote gets one of its own.
            '"' => { out.extend(std::iter::repeat_n('\\', slashes + 1)); slashes = 0 }
            _ => slashes = 0,
        }
        out.push(c);
    }
    out.extend(std::iter::repeat_n('\\', slashes));
    out.push('"');
    out
}

fn yes(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

fn on(word: &str) -> Option<bool> {
    match word { "on" => Some(true), "off" => Some(false), _ => None }
}

impl Deed {
    /// The whole command, in words that a person can read too.
    pub fn words(&self) -> String {
        std::iter::once("--deed".to_string()).chain(self.list().iter().map(|w| quoted(w))).collect::<Vec<_>>().join(" ")
    }

    fn list(&self) -> Vec<String> {
        let who = |(p, b): (u32, u64)| format!("{p}:{b}");
        match self {
            Deed::StartService(n) => vec!["start-service".into(), name_is(n)],
            Deed::StopService(n) => vec!["stop-service".into(), name_is(n)],
            Deed::RestartService(n) => vec!["restart-service".into(), name_is(n)],
            Deed::ServiceStart(n, s) => vec!["service-starts".into(), name_is(n), s.word().into()],
            Deed::Switch(from, id, on) => {
                let from = match from { From::Line(Hive::Pc, false) => "line", From::Line(Hive::Pc, true) => "old-line", From::Folder(Hive::Pc) => "folder", From::Task => "task", _ => "mine" };
                vec!["startup".into(), name_is(id), from.into(), yes(*on).into()]
            }
            Deed::RunTask(id) => vec!["run-task".into(), name_is(id)],
            Deed::StopTask(id) => vec!["stop-task".into(), name_is(id)],
            Deed::Tweak(id, values) => ["setting".into(), name_is(id)].into_iter().chain(values.iter().map(value_is)).collect(),
            Deed::Plan(id) => vec!["power-plan".into(), name_is(&id.to_string())],
            Deed::Turn(dial, value) => vec!["power".into(), dial.word().into(), value.to_string()],
            Deed::End(all) => std::iter::once("end-programs".into()).chain(all.iter().map(|a| who(*a))).collect(),
            Deed::Pause(p, b, o) => vec!["pause-program".into(), who((*p, *b)), yes(*o).into()],
            Deed::Rank(p, b, r) => vec!["priority".into(), who((*p, *b)), Rank::ALL.iter().position(|x| x == r).unwrap_or(2).to_string()],
            Deed::HoldBack(p, b, o) => vec!["hold-back".into(), who((*p, *b)), yes(*o).into()],
            Deed::All(all) => all.iter().map(Deed::list).collect::<Vec<_>>().join(&"+".to_string()),
        }
    }

    /// From the words after `--deed`.
    pub fn read(words: &[String]) -> Option<Deed> {
        if words.iter().any(|w| w == "+") {
            return words.split(|w| w == "+").map(Deed::read).collect::<Option<_>>().map(Deed::All);
        }
        let word = |n: usize| words.get(n).map(String::as_str);
        let name = || word(1).and_then(name_in);
        let who = |n: usize| word(n)?.split_once(':').and_then(|(p, b)| Some((p.parse::<u32>().ok()?, b.parse::<u64>().ok()?)));
        Some(match (word(0)?, words.len()) {
            ("start-service", 2) => Deed::StartService(name()?),
            ("stop-service", 2) => Deed::StopService(name()?),
            ("restart-service", 2) => Deed::RestartService(name()?),
            ("service-starts", 3) => Deed::ServiceStart(name()?, Start::from_word(word(2)?)?),
            ("startup", 4) => {
                let from = match word(2)? { "line" => From::Line(Hive::Pc, false), "old-line" => From::Line(Hive::Pc, true), "folder" => From::Folder(Hive::Pc), "task" => From::Task, _ => return None };
                Deed::Switch(from, name()?, on(word(3)?)?)
            }
            ("run-task", 2) => Deed::RunTask(name()?),
            ("stop-task", 2) => Deed::StopTask(name()?),
            ("setting", 3..) => {
                let id = name()?;
                let values = words[2..].iter().map(|w| value_in(w)).collect::<Option<Vec<_>>>()?;
                (tweaks::find(&id)?.lines.len() == values.len()).then_some(Deed::Tweak(id, values))?
            }
            ("power-plan", 2) => {
                let id = name()?;
                let fits = id.len() == 36 && id.char_indices().all(|(n, c)| if [8, 13, 18, 23].contains(&n) { c == '-' } else { c.is_ascii_hexdigit() });
                fits.then(|| Deed::Plan(Guid::new(&id)))?
            }
            ("power", 3) => Deed::Turn(Dial::from_word(word(1)?)?, word(2)?.parse().ok()?),
            ("end-programs", 2..=200) => Deed::End((1..words.len()).map(who).collect::<Option<_>>()?),
            ("pause-program", 3) => who(1).and_then(|(p, b)| Some(Deed::Pause(p, b, on(word(2)?)?)))?,
            ("priority", 3) => who(1).and_then(|(p, b)| Some(Deed::Rank(p, b, *Rank::ALL.get(word(2)?.parse::<usize>().ok()?)?)))?,
            ("hold-back", 3) => who(1).and_then(|(p, b)| Some(Deed::HoldBack(p, b, on(word(2)?)?)))?,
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
    use crate::windows::apart;

    #[test]
    fn words_come_back() {
        let all = [
            Deed::StartService("a b\" --deed".into()), Deed::StopService("ä".into()), Deed::RestartService("x".into()), Deed::ServiceStart("s".into(), Start::Delayed),
            Deed::Switch(From::Line(Hive::Pc, true), "a \\ b".into(), false), Deed::Switch(From::Task, r"\x\y z".into(), true), Deed::RunTask(r"\a".into()), Deed::StopTask(r"\a b\\".into()),
            Deed::StopService("\\\" + stop-service \\\\\"".into()), Deed::StopService(String::new()), Deed::StopService("a\tb\"\"".into()), Deed::StopService("&|<>^%PATH%'".into()),
            Deed::Tweak("telemetry".into(), vec![Some(Value::Number(0)), None, Some(Value::Text("a b".into()))]), Deed::Tweak("telemetry".into(), vec![Some(Value::Raw(3, vec![1, 255])), Some(Value::Text("remove".into())), Some(Value::Expand("%x% y".into()))]),
            Deed::Plan(Guid::new("381b4222-f694-41f0-9685-ff5bb260df2e")),
            Deed::Turn(Dial::Awake, 100), Deed::End(vec![(1, 2), (3, 4)]), Deed::Pause(5, 6, true), Deed::Rank(7, 8, Rank::High), Deed::HoldBack(9, 10, false),
            Deed::All(vec![Deed::Turn(Dial::Boost, 0), Deed::StartService("+".into()), Deed::StopService("b c".into())]),
        ];
        for deed in all {
            let words = apart(&deed.words());
            assert_eq!(words[0], "--deed");
            assert_eq!(Deed::read(&words[1..]), Some(deed.clone()), "{words:?}");
        }
    }

    #[test]
    fn a_person_can_read_it() {
        assert_eq!(Deed::StopService("Spooler".into()).words(), "--deed stop-service name=Spooler");
        assert_eq!(Deed::RunTask(r"\My task".into()).words(), r#"--deed run-task "name=\My task""#);
        assert_eq!(Deed::Tweak("telemetry".into(), vec![Some(Value::Number(1)), None]).words(), "--deed setting name=telemetry number=1 remove");
    }

    #[test]
    fn anything_else_is_refused() {
        for bad in ["", "format name=A", "stop-service", "stop-service A", "stop-service name=A more", "setting name=A number=0", "power awake", "power all 3", "power-plan name=A", "end-programs 1", "priority 1:2 9", "startup name=A mine on", "setting name=telemetry number=0", "setting name=telemetry other=0", "stop-service name=A +"] {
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
