//! Everything that starts by itself: with Windows, when somebody signs in, or at a time (the Task Scheduler).

use super::trust::{CoCreateInstance, CoInitializeEx, SysAllocStringLen, SysFreeString, take_text};
use super::{Done, Guid, Hive, Object, Shared, Value, now, set, setting, subkeys, values};
use std::ptr::null_mut;

/// Where it is written down that something starts.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum From {
    /// A line in the registry, and whether it is the one for older (32 bit) programs.
    Line(Hive, bool),
    /// A file in the Startup folder.
    Folder(Hive),
    /// An app from the Store: its family and the name of its entry.
    Store(String),
    Task,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// For a task its whole path, for the rest what Windows calls it.
    pub id: String,
    pub name: String,
    pub from: From,
    pub on: bool,
    pub command: String,
    /// The program in that command, if it could be found out.
    pub program: String,
    pub about: String,
    /// In words, such as "When you sign in".
    pub when: String,
    /// Starts with Windows or when somebody signs in, so it makes that slower.
    pub early: bool,
    pub author: String,
    pub hidden: bool,
    pub runs_now: bool,
    /// As Windows counts time, 0 if never.
    pub last: u64,
    pub next: u64,
    pub result: i32,
}

impl Entry {
    fn new(id: &str, from: From, command: &str) -> Entry {
        Entry {
            id: id.into(), name: id.into(), from, on: true, program: program_in(command), command: command.into(), about: String::new(), when: "When you sign in".into(), early: true,
            author: String::new(), hidden: false, runs_now: false, last: 0, next: 0, result: 0,
        }
    }
}

const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const RUN_OLD: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const STORE: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";

#[link(name = "kernel32")]
unsafe extern "system" {
    fn ExpandEnvironmentStringsW(from: *const u16, into: *mut u16, room: u32) -> u32;
}

/// Fills in names such as %windir%.
pub fn expand(text: &str) -> String {
    let (from, mut into) = (super::ended(text), vec![0u16; 4096]);
    // SAFETY: the text ends in 0 and the space is passed with its true length.
    let long = unsafe { ExpandEnvironmentStringsW(from.as_ptr(), into.as_mut_ptr(), 4096) } as usize;
    if (1..=4096).contains(&long) { super::text_in(&into) } else { text.into() }
}

/// The program in a command, with or without quotes, and with spaces in its path.
pub fn program_in(command: &str) -> String {
    let command = expand(command.trim());
    let command = command.strip_prefix(r"\??\").unwrap_or(&command).replace(r"\SystemRoot\", &format!(r"{}\", expand("%SystemRoot%")));
    if let Some(rest) = command.strip_prefix('"') {
        return rest.split('"').next().unwrap_or_default().to_string();
    }
    let lower = command.to_ascii_lowercase();
    let end = [".exe", ".com", ".bat", ".cmd", ".vbs", ".ps1", ".sys"].iter().filter_map(|e| lower.match_indices(e).map(|m| m.0 + e.len()).find(|&n| lower[n..].chars().next().is_none_or(|c| c == ' ' || c == ','))).min();
    let program = match end {
        Some(n) => &command[..n],
        None => command.split(' ').next().unwrap_or_default(),
    };
    let there = |p: &str| std::path::Path::new(p).is_file();
    if program.is_empty() || program.contains('\\') {
        let full = if program.is_empty() || there(program) || program.contains('.') { program.to_string() } else { format!("{program}.exe") };
        return full;
    }
    // Only a name: Windows looks in its own folders.
    let windows = expand("%SystemRoot%");
    [format!(r"{windows}\System32\{program}"), format!(r"{windows}\System32\{program}.exe"), format!(r"{windows}\{program}")].into_iter().find(|p| there(p)).unwrap_or(program.to_string())
}

fn approved(from: &From) -> Option<(Hive, String)> {
    match from {
        From::Line(hive, old) => Some((*hive, format!(r"{APPROVED}\{}", if *old { "Run32" } else { "Run" }))),
        From::Folder(hive) => Some((*hive, format!(r"{APPROVED}\StartupFolder"))),
        _ => None,
    }
}

/// Windows keeps twelve bytes for each entry that was ever switched. An odd first one means off.
fn is_on(from: &From, id: &str) -> bool {
    let Some((hive, key)) = approved(from) else { return true };
    match setting(hive, &key, id) { Some(Value::Raw(_, bytes)) => bytes.first().is_none_or(|b| b & 1 == 0), _ => true }
}

fn folder(hive: Hive) -> Option<String> {
    let base = std::env::var(if hive == Hive::Me { "APPDATA" } else { "ProgramData" }).ok()?;
    Some(format!(r"{base}\Microsoft\Windows\Start Menu\Programs\Startup"))
}

/// All that starts when somebody signs in, without the tasks.
pub fn at_sign_in() -> Vec<Entry> {
    let mut all = Vec::new();
    for (hive, key, old) in [(Hive::Me, RUN, false), (Hive::Pc, RUN, false), (Hive::Pc, RUN_OLD, true)] {
        for name in values(hive, key) {
            let command = setting(hive, key, &name).and_then(|v| v.text().map(str::to_string)).unwrap_or_default();
            if command.trim().is_empty() {
                continue;
            }
            let from = From::Line(hive, old);
            let on = is_on(&from, &name);
            all.push(Entry { on, ..Entry::new(&name, from, &command) });
        }
    }
    for hive in [Hive::Me, Hive::Pc] {
        let Some(folder) = folder(hive) else { continue };
        for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let id = file.file_name().to_string_lossy().into_owned();
            if id.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let from = From::Folder(hive);
            let (path, on) = (file.path().to_string_lossy().into_owned(), is_on(&from, &id));
            let name = id.rsplit_once('.').map_or(id.as_str(), |n| n.0).to_string();
            all.push(Entry { on, name, program: path.clone(), ..Entry::new(&id, from, &path) });
        }
    }
    for family in subkeys(Hive::Me, STORE) {
        for id in subkeys(Hive::Me, &format!(r"{STORE}\{family}")) {
            let Some(state) = super::number(Hive::Me, &format!(r"{STORE}\{family}\{id}"), "State") else { continue };
            let name = family.split('_').next().unwrap_or(&family).rsplit('.').next().unwrap_or(&family).to_string();
            all.push(Entry { on: matches!(state, 2 | 4), name, program: String::new(), about: "An app from the Microsoft Store.".into(), ..Entry::new(&id, From::Store(family.clone()), "") });
        }
    }
    all
}

/// Switches something on or off, the way the Task Manager of Windows does. Nothing is taken away, so it can always come back.
pub fn switch(from: &From, id: &str, on: bool) -> Done {
    match from {
        From::Task => switch_task(id, on),
        From::Store(family) => set(Hive::Me, &format!(r"{STORE}\{family}\{id}"), "State", Some(&Value::Number(if on { 2 } else { 1 }))),
        _ => {
            let Some((hive, key)) = approved(from) else { return Err(87) };
            let mut bytes = vec![if on { 2 } else { 3 }, 0, 0, 0];
            bytes.extend(if on { [0; 8] } else { now().to_le_bytes() });
            set(hive, &key, id, Some(&Value::Raw(3, bytes)))
        }
    }
}

// ---------- The Task Scheduler ----------

/// A text the way old Windows objects want it.
struct Text(*mut u16);

impl Text {
    fn new(text: &str) -> Text {
        let wide: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: as long as we say.
        Text(unsafe { SysAllocStringLen(wide.as_ptr(), wide.len() as u32) })
    }
}

impl Drop for Text {
    fn drop(&mut self) {
        // SAFETY: made by us and given back once.
        unsafe { SysFreeString(self.0) };
    }
}

/// "Any kind of value". Only nothing and whole numbers are used here.
#[repr(C, align(8))]
#[derive(Clone, Copy)]
struct Any {
    kind: u16,
    zero: [u16; 3],
    number: u64,
    more: u64,
}

const NOTHING: Any = Any { kind: 0, zero: [0; 3], number: 0, more: 0 };

fn whole(n: i32) -> Any {
    Any { kind: 3, number: n as u32 as u64, ..NOTHING }
}

/// Windows wraps its own errors in bigger numbers here.
fn error_of(result: i32) -> u32 {
    if result as u32 >> 16 == 0x8007 { result as u32 & 0xFFFF } else { result as u32 }
}

fn scheduler() -> Result<Shared, u32> {
    const SCHEDULER: Guid = Guid::new("0f87369f-a4e5-4cfc-bd3e-73e6154572dd");
    const I_SERVICE: Guid = Guid::new("2faba4c7-4da9-4013-9697-20cc3fd40f85");
    // SAFETY: slots and forms are as documented. Values of any kind are passed by their place, as 64 bit Windows does it.
    unsafe {
        CoInitializeEx(null_mut(), 0);
        let mut object = null_mut();
        let result = CoCreateInstance(&SCHEDULER, null_mut(), 1, &I_SERVICE, &mut object);
        let service = Shared::take(result, object).ok_or(error_of(result))?;
        let result = call!(service.0, 10, (*const Any, *const Any, *const Any, *const Any) -> i32, &NOTHING, &NOTHING, &NOTHING, &NOTHING);
        if result < 0 { Err(error_of(result)) } else { Ok(service) }
    }
}

fn folder_of(service: &Shared, path: &str) -> Result<Shared, u32> {
    let (path, mut object) = (Text::new(path), null_mut());
    // SAFETY: as above.
    let result = unsafe { call!(service.0, 7, (*mut u16, *mut Object) -> i32, path.0, &mut object) };
    Shared::take(result, object).ok_or(error_of(result))
}

/// All that a list has. Folders and tasks have the same kind of list.
fn items(list: &Shared) -> Vec<Shared> {
    let mut count = 0i32;
    // SAFETY: as above.
    unsafe {
        call!(list.0, 7, (*mut i32) -> i32, &mut count);
        (1..=count).filter_map(|n| {
            let mut one = null_mut();
            let result = call!(list.0, 8, (*const Any, *mut Object) -> i32, &whole(n), &mut one);
            Shared::take(result, one)
        }).collect()
    }
}

/// Days since the end of 1899, as numbers with a point, into the way the rest of Windows counts. That one is in the time
/// of the clock on the wall, so it is moved to the time of the world.
fn time_of(days: f64) -> u64 {
    // Windows gives 30 November 1999 for "never".
    if days < 36_500.0 {
        return 0;
    }
    let wall = ((days + 109_205.0) * 864_000_000_000.0) as u64;
    let off = {
        let now = now();
        let here = super::clock(now);
        let far_seconds = now / 10_000_000 % 86_400;
        let here_seconds = here[3] as u64 * 3600 + here[4] as u64 * 60 + here[5] as u64;
        let mut off = here_seconds as i64 - far_seconds as i64;
        if off > 43_200 + 3600 * 2 { off -= 86_400 } else if off < -43_200 { off += 86_400 }
        off
    };
    (wall as i64 - off * 10_000_000).max(0) as u64
}

/// The first text between a tag and its end.
fn between<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let from = xml.find(&format!("<{tag}>")).map(|n| n + tag.len() + 2)?;
    Some(&xml[from..from + xml[from..].find(&format!("</{tag}>"))?])
}

fn plain(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&").trim().to_string()
}

/// When a task runs, in words, and whether that is while Windows starts or somebody signs in.
fn when(xml: &str) -> (String, bool) {
    let triggers = between(xml, "Triggers").unwrap_or_default();
    let has = |name: &str| triggers.contains(&format!("<{name}"));
    let mut all = Vec::new();
    if has("BootTrigger") { all.push("When Windows starts".to_string()) }
    if has("LogonTrigger") { all.push("When you sign in".into()) }
    let early = !all.is_empty();
    if has("CalendarTrigger") {
        let at = between(triggers, "StartBoundary").and_then(|t| t.split('T').nth(1)).and_then(|t| t.get(..5)).map_or(String::new(), |t| format!(" at {t}"));
        let every = |tag: &str| between(triggers, tag).and_then(|n| n.trim().parse::<u32>().ok()).unwrap_or(1);
        all.push(if has("ScheduleByDay") {
            match every("DaysInterval") { 1 => format!("Every day{at}"), n => format!("Every {n} days{at}") }
        } else if has("ScheduleByWeek") {
            match every("WeeksInterval") { 1 => format!("Every week{at}"), n => format!("Every {n} weeks{at}") }
        } else { format!("Every month{at}") });
    }
    if has("TimeTrigger") {
        all.push(match between(triggers, "Interval") {
            Some(i) => format!("Every {}", span(i)),
            None => match between(triggers, "StartBoundary") { Some(t) => format!("Once, on {}", t.replace('T', " at ").chars().take(19).collect::<String>()), None => "Once".into() },
        });
    }
    if has("IdleTrigger") { all.push("When the PC has nothing to do".into()) }
    if has("EventTrigger") { all.push("When something happens in Windows".into()) }
    if has("SessionStateChangeTrigger") { all.push("When you lock or unlock".into()) }
    if has("RegistrationTrigger") { all.push("When it was set up".into()) }
    if has("WnfStateChangeTrigger") { all.push("When Windows calls it".into()) }
    (if all.is_empty() { "Only when something calls it".into() } else { all.join(", ") }, early)
}

/// "PT1H30M" as "1 hour 30 minutes".
fn span(code: &str) -> String {
    let (mut said, mut number, mut time) = (Vec::new(), String::new(), false);
    for c in code.trim().chars() {
        match c {
            'P' => (),
            'T' => time = true,
            '0'..='9' => number.push(c),
            _ => {
                let name = match (c, time) { ('D', _) => "day", ('H', _) => "hour", ('M', true) => "minute", ('M', false) => "month", ('S', _) => "second", ('Y', _) => "year", _ => "" };
                let n = std::mem::take(&mut number);
                if n != "0" && !name.is_empty() {
                    said.push(format!("{n} {name}{}", if n == "1" { "" } else { "s" }));
                }
            }
        }
    }
    match said.join(" ") { s if s.starts_with("1 ") && !s[2..].contains(' ') => s[2..].into(), s => s }
}

/// Every task that this person may see, with the hidden ones.
pub fn tasks() -> Vec<Entry> {
    let Ok(service) = scheduler() else { return Vec::new() };
    let mut all = Vec::new();
    let mut folders: Vec<Shared> = folder_of(&service, r"\").into_iter().collect();
    while let Some(folder) = folders.pop() {
        // SAFETY: slots and forms are as documented, and every text is taken once.
        unsafe {
            let mut list = null_mut();
            let result = call!(folder.0, 10, (i32, *mut Object) -> i32, 0, &mut list);
            if let Some(list) = Shared::take(result, list) {
                folders.extend(items(&list));
            }
            let mut list = null_mut();
            let result = call!(folder.0, 14, (i32, *mut Object) -> i32, 1, &mut list);
            let Some(list) = Shared::take(result, list) else { continue };
            for task in items(&list) {
                let text = |result: i32, text: *mut u16| if result >= 0 { take_text(text) } else { String::new() };
                let mut t = null_mut();
                let name = text(call!(task.0, 7, (*mut *mut u16) -> i32, &mut t), t);
                let mut t = null_mut();
                let path = text(call!(task.0, 8, (*mut *mut u16) -> i32, &mut t), t);
                let mut t = null_mut();
                let xml = text(call!(task.0, 20, (*mut *mut u16) -> i32, &mut t), t);
                let (mut state, mut on, mut last, mut next, mut result) = (0i32, 0i16, 0f64, 0f64, 0i32);
                call!(task.0, 9, (*mut i32) -> i32, &mut state);
                call!(task.0, 10, (*mut i16) -> i32, &mut on);
                call!(task.0, 15, (*mut f64) -> i32, &mut last);
                call!(task.0, 16, (*mut i32) -> i32, &mut result);
                call!(task.0, 18, (*mut f64) -> i32, &mut next);
                let get = |tag: &str| between(&xml, tag).map(plain).unwrap_or_default();
                let program = get("Command");
                let command = if program.is_empty() { if xml.contains("<ComHandler") { "A part of Windows or of a program, called by its number".into() } else { String::new() } } else { format!("{program} {}", get("Arguments")).trim().to_string() };
                let (when, early) = when(&xml);
                let about = Some(get("Description")).filter(|t| !t.starts_with("$(")).unwrap_or_default();
                let author = Some(get("Author")).filter(|t| !t.starts_with("$(")).unwrap_or_default();
                all.push(Entry {
                    name, on: on != 0, command, program: if program.is_empty() { String::new() } else { program_in(&format!("\"{}\"", expand(&program.replace('"', "")))) }, about, when, early, author,
                    hidden: get("Hidden") == "true", runs_now: state == 4, last: time_of(last), next: time_of(next), result, ..Entry::new(&path, From::Task, "")
                });
            }
        }
    }
    all.sort_by_key(|t| t.name.to_lowercase());
    all
}

fn with_task(path: &str, act: impl FnOnce(&Shared) -> i32) -> Done {
    let service = scheduler()?;
    let folder = folder_of(&service, r"\")?;
    let (path, mut task) = (Text::new(path), null_mut());
    // SAFETY: as above.
    let result = unsafe { call!(folder.0, 13, (*mut u16, *mut Object) -> i32, path.0, &mut task) };
    let task = Shared::take(result, task).ok_or(error_of(result))?;
    match act(&task) { 0.. => Ok(()), error => Err(error_of(error)) }
}

fn switch_task(path: &str, on: bool) -> Done {
    // SAFETY: -1 is "yes" for these objects.
    with_task(path, |task| unsafe { call!(task.0, 11, (i16) -> i32, if on { -1 } else { 0 }) })
}

pub fn run_task(path: &str) -> Done {
    with_task(path, |task| {
        let mut running = null_mut();
        // SAFETY: as above. What comes back is given back at once.
        let result = unsafe { call!(task.0, 12, (*const Any, *mut Object) -> i32, &NOTHING, &mut running) };
        drop(Shared::take(result, running));
        result
    })
}

pub fn stop_task(path: &str) -> Done {
    // SAFETY: as above.
    with_task(path, |task| unsafe { call!(task.0, 23, (i32) -> i32, 0) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_starts_here() {
        let since = std::time::Instant::now();
        let (first, tasks) = (at_sign_in(), tasks());
        println!("{} at sign-in, {} tasks in {:?}", first.len(), tasks.len(), since.elapsed());
        for e in first.iter().chain(tasks.iter().filter(|t| t.early || t.program.contains("Program")).take(12)) {
            println!("{} | {:?} | {} | {} | {} | last {:?}", e.name, e.from, e.on, e.when, e.program, super::super::clock(e.last));
        }
        assert!(tasks.len() > 10 && tasks.iter().all(|t| !t.name.is_empty() && t.id.starts_with('\\') && !t.when.is_empty()));
        assert!(switch(&From::Task, r"\there is no such task 7c1", false).is_err());
    }

    #[test]
    fn programs_in_commands() {
        assert_eq!(program_in(r#""C:\a b\c.exe" -x "y""#), r"C:\a b\c.exe");
        assert_eq!(program_in(r"C:\Program Files\a b\c.exe -x"), r"C:\Program Files\a b\c.exe");
        assert!(program_in("rundll32 a.dll,b").to_lowercase().ends_with(r"system32\rundll32.exe"));
        assert_eq!(program_in(r"%SystemRoot%\system32\cmd.exe /c"), format!(r"{}\system32\cmd.exe", expand("%SystemRoot%")));
        assert_eq!(program_in(""), "");
    }

    #[test]
    fn times_in_words() {
        assert_eq!((span("PT1H"), span("PT1H30M"), span("P2D"), span("PT15M")), ("hour".into(), "1 hour 30 minutes".into(), "2 days".into(), "15 minutes".into()));
        let xml = "<Triggers><LogonTrigger/><CalendarTrigger><StartBoundary>2026-01-01T03:30:00</StartBoundary><ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay></CalendarTrigger></Triggers>";
        assert_eq!(when(xml), ("When you sign in, Every day at 03:30".into(), true));
        assert_eq!(when(""), ("Only when something calls it".into(), false));
        // 29 December 2026, 12:00 on the clock on the wall.
        assert_eq!(super::super::clock(time_of(46_385.5)), [2026, 12, 29, 12, 0, 0]);
        assert_eq!(time_of(0.0), 0);
    }
}
