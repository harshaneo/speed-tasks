//! Looks for programs that hide. Whoever hides from one list usually forgets another, so every list is held against a
//! second one. This is done from the outside, without a driver of our own: something that has taken over the core of
//! Windows itself can still lie to all of them.

use super::starts::expand;
use super::trust::{Seal, seal_of};
use super::{Handle, Hive, Open, ended, last_error, number, programs, setting, subkeys, text, values};
use crate::safety::Verdict;
use std::collections::HashSet;
use std::ffi::c_void;
use std::ptr::{null, null_mut};

/// One thing that was looked at.
#[derive(Clone, Debug, PartialEq)]
pub struct Find {
    pub id: &'static str,
    pub title: &'static str,
    /// How it was looked at, in one sentence.
    pub how: &'static str,
    pub is: String,
    /// What to do, empty if nothing.
    pub advice: &'static str,
    pub verdict: Verdict,
    /// What exactly, one by one, with a path behind it if there is one.
    pub names: Vec<(String, String)>,
}

/// The names of all looks, in order, for whoever waits.
pub const LOOKS: [&str; 9] = ["Hidden programs", "Hidden services", "Hidden tasks", "Drivers", "Changes to Windows in memory", "Protection of the core", "Places where malware settles in", "Who can read your encrypted traffic", "Who sits inside other programs"];

/// `far` hears the number of the look that starts now, and says whether to go on.
pub fn look(mut far: impl FnMut(usize) -> bool) -> Option<Vec<Find>> {
    let looks: [fn() -> Find; 9] = [hidden_programs, hidden_services, hidden_tasks, drivers, changed_code, core, settled_in, readers, guests];
    let mut all = Vec::new();
    for (n, look) in looks.iter().enumerate() {
        if !far(n) {
            return None;
        }
        all.push(look());
    }
    Some(all)
}

fn many(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(rights: u32, inherit: i32, pid: u32) -> Handle;
    fn GetProcessTimes(process: Handle, born: *mut u64, ended: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
    fn QueryFullProcessImageNameW(process: Handle, how: u32, into: *mut u16, long: *mut u32) -> i32;
    fn GetModuleHandleW(name: *const u16) -> *const u8;
    fn GetModuleHandleExW(flags: u32, at: *const c_void, into: *mut Handle) -> i32;
    fn GetModuleFileNameW(module: Handle, into: *mut u16, room: u32) -> u32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenSCManagerW(pc: *const u16, base: *const u16, rights: u32) -> Handle;
    fn OpenServiceW(all: Handle, name: *const u16, rights: u32) -> Handle;
    fn CloseServiceHandle(handle: Handle) -> i32;
}

late! { "ntdll.dll":
    fn NtQuerySystemInformation(what: u32, into: *mut c_void, room: u32, needs: *mut u32) -> i32, or -1;
}

// ---------- Programs ----------

/// Some(None): it runs, but we may not look at it. Some(Some(path)): it runs.
fn knock(pid: u32) -> Option<Option<String>> {
    // SAFETY: the handle is closed by `Open`, and what is written to is ours.
    unsafe {
        let Some(process) = Open::take(OpenProcess(0x1000, 0, pid)) else {
            return (last_error() == 5).then_some(None);
        };
        let mut times = [0u64; 4];
        let [a, b, c, d] = &mut times;
        // One that has ended stays there as long as somebody holds on to it.
        if GetProcessTimes(process.0, a, b, c, d) == 0 || times[1] != 0 {
            return None;
        }
        let (mut path, mut long) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(process.0, 0, path.as_mut_ptr(), &mut long);
        Some(Some(if ok != 0 { String::from_utf16_lossy(&path[..long as usize]) } else { String::new() }))
    }
}

pub fn hidden_programs() -> Find {
    let listed = || programs::all().iter().map(|p| p.pid).collect::<HashSet<u32>>();
    let before = listed();
    let top = before.iter().max().copied().unwrap_or(0).max(65_536) + 8192;
    let mut doors: Vec<u32> = (4..top).step_by(4).filter(|pid| !before.contains(pid) && knock(*pid).is_some()).collect();
    // Programs come and go while we look, so whoever is still not in the list has to be there each time.
    for _ in 0..3 {
        if doors.is_empty() {
            break;
        }
        let now = listed();
        doors.retain(|pid| !now.contains(pid) && knock(*pid).is_some());
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    let (mut names, mut closed) = (Vec::new(), 0);
    for pid in doors {
        match knock(pid) {
            Some(Some(path)) => names.push((format!("Number {pid}"), path)),
            Some(None) => closed += 1,
            None => (),
        }
    }
    let (verdict, is) = match (names.len(), closed) {
        (0, 0) => (Verdict::Good, format!("None. All {} programs that answered are in the list.", before.len())),
        (0, n) => (Verdict::Unknown, format!("{} did not say what they are. As administrator this can be looked at closer.", many(n, "door"))),
        (n, _) => (Verdict::Bad, format!("{} running that {} not in the list of Windows.", if n == 1 { "One program is".into() } else { format!("{n} programs are") }, if n == 1 { "is" } else { "are" })),
    };
    Find { id: "programs", title: LOOKS[0], how: "Knocks at every number a program can have, and compares that with the list.", is, advice: if verdict == Verdict::Bad { "Programs do not hide by accident. Let your antivirus scan before Windows starts." } else { "" }, verdict, names }
}

// ---------- Services ----------

pub fn hidden_services() -> Find {
    const KEY: &str = r"SYSTEM\CurrentControlSet\Services";
    const NOT_THERE: u32 = 1060;
    let listed: HashSet<String> = super::services::all().into_iter().map(|s| s.name.to_lowercase()).collect();
    let mut names = Vec::new();
    // SAFETY: handles are closed once, and texts end in 0.
    unsafe {
        let all = OpenSCManagerW(null(), null(), 1);
        for name in subkeys(Hive::Pc, KEY) {
            let key = format!(r"{KEY}\{name}");
            // Only programs, no drivers. 0x40 is the pattern that Windows makes a new one from for each person.
            if !number(Hive::Pc, &key, "Type").is_some_and(|t| t & 0x30 != 0 && t & 0x40 == 0) || listed.contains(&name.to_lowercase()) || all.is_null() {
                continue;
            }
            let service = OpenServiceW(all, ended(&name).as_ptr(), 4);
            let error = if service.is_null() { last_error() } else { 0 };
            if !service.is_null() {
                CloseServiceHandle(service);
            }
            if error != NOT_THERE {
                let title = text(Hive::Pc, &key, "DisplayName").filter(|t| !t.starts_with('@')).unwrap_or(name);
                names.push((title, super::starts::program_in(&expand(&text(Hive::Pc, &key, "ImagePath").unwrap_or_default()))));
            }
        }
        if !all.is_null() {
            CloseServiceHandle(all);
        }
    }
    // Some of Windows' own are closed to everybody but itself. They are signed, a stranger is not.
    names.retain(|(_, path)| !matches!(seal_of(path), Seal::Good(_)));
    let (verdict, is, advice) = match names.len() {
        0 => (Verdict::Good, format!("None. {} were compared.", many(listed.len(), "service")), ""),
        n => (Verdict::Bad, format!("{} written down in Windows, but missing in its list.", if n == 1 { "One is".into() } else { format!("{n} are") }), "Look at where the file lies. If you do not know the maker, let your antivirus look at it."),
    };
    Find { id: "services", title: LOOKS[1], how: "Compares the list of services with what is written in the registry.", is, advice, verdict, names }
}

// ---------- Tasks ----------

pub fn hidden_tasks() -> Find {
    const TREE: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\TaskCache\Tree";
    fn walk(at: &str, seen: &mut usize, hidden: &mut Vec<(String, String)>) {
        for name in subkeys(Hive::Pc, at) {
            let key = format!(r"{at}\{name}");
            if setting(Hive::Pc, &key, "Id").is_some() {
                *seen += 1;
                // Without this Windows neither shows the task nor lets anybody ask for it, but still runs it.
                if setting(Hive::Pc, &key, "SD").is_none() {
                    hidden.push((key[TREE.len()..].to_string(), String::new()));
                }
            }
            walk(&key, seen, hidden);
        }
    }
    let (mut seen, mut names) = (0, Vec::new());
    walk(TREE, &mut seen, &mut names);
    let (verdict, is, advice) = match (seen, names.len()) {
        (0, _) => (Verdict::Unknown, "Windows does not let this be read without administrator rights.".into(), ""),
        (_, 0) => (Verdict::Good, format!("None. {} were looked at.", many(seen, "task")), ""),
        (_, n) => (Verdict::Bad, format!("{} without the entry that makes it visible.", many(n, "task")), "This is a known trick to stay after a break-in. Let your antivirus scan the whole PC."),
    };
    Find { id: "tasks", title: LOOKS[2], how: "Looks for tasks that run but were made invisible in the Task Scheduler.", is, advice, verdict, names }
}

// ---------- Drivers ----------

/// Drivers with a hole that attackers like to use, because they are signed and let anybody write into the memory of
/// Windows. Tools for tuning and cheating bring them along.
const DOORS: [&str; 22] = [
    "rtcore64.sys", "rtcore32.sys", "winring0x64.sys", "winring0.sys", "gdrv.sys", "gdrv2.sys", "dbutil_2_3.sys", "dbutildrv2.sys", "asrdrv103.sys", "asrdrv104.sys", "iqvw64e.sys", "mhyprot2.sys", "mhyprot3.sys", "capcom.sys", "cpuz141.sys", "atillk64.sys", "ene.sys", "glckio2.sys", "msio64.sys", "inpoutx64.sys", "kprocesshacker.sys", "zamguard64.sys",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Driver {
    pub name: String,
    pub path: String,
}

/// Every driver that is loaded now.
pub fn loaded_drivers() -> Vec<Driver> {
    const MODULES: u32 = 11;
    const ONE: usize = 296;
    let mut space = vec![0u64; 1 << 16];
    let mut needs = 0;
    // SAFETY: the space is passed with its true size.
    if unsafe { NtQuerySystemInformation(MODULES, space.as_mut_ptr().cast(), (space.len() * 8) as u32, &mut needs) } != 0 {
        return Vec::new();
    }
    let bytes: Vec<u8> = space.iter().flat_map(|n| n.to_le_bytes()).collect();
    let count = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    bytes[8..].chunks_exact(ONE).take(count).map(|one| {
        let text = &one[40..];
        let text = String::from_utf8_lossy(&text[..text.iter().position(|&b| b == 0).unwrap_or(text.len())]).to_string();
        let path = if let Some(rest) = text.strip_prefix(r"\SystemRoot\") { format!(r"{windows}\{rest}") } else if let Some(rest) = text.strip_prefix(r"\??\") { rest.into() } else if text.starts_with(r"\Windows\") { format!("{}{text}", &windows[..2]) } else if !text.contains('\\') { format!(r"{windows}\System32\drivers\{text}") } else { text };
        Driver { name: path.rsplit('\\').next().unwrap_or_default().to_string(), path }
    }).collect()
}

pub fn drivers() -> Find {
    let all = loaded_drivers();
    let (mut bad, mut weak) = (Vec::new(), Vec::new());
    // Reading them all takes a while, so all cores help.
    let next = std::sync::atomic::AtomicUsize::new(0);
    let found = std::sync::Mutex::new((&mut bad, &mut weak));
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()).min(8) {
            scope.spawn(|| while let Some(d) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let file = d.name.to_lowercase();
                // Windows makes copies of these in memory to write down a crash. They never lie on the drive.
                if file.starts_with("dump_") {
                    continue;
                }
                let (is_bad, why) = if DOORS.contains(&file.as_str()) {
                    (false, "has a known hole that attackers use")
                } else if !std::path::Path::new(&d.path).exists() {
                    (true, "its file is gone or hidden")
                } else {
                    match seal_of(&d.path) {
                        Seal::None => (true, "nobody signed it"),
                        Seal::Broken => (true, "was changed after it was signed"),
                        // Old drivers whose paper has run out are still what they were.
                        Seal::Doubtful(_) | Seal::Good(_) => continue,
                    }
                };
                let mut found = found.lock().unwrap_or_else(|e| e.into_inner());
                if is_bad { &mut found.0 } else { &mut found.1 }.push((format!("{}: {why}", d.name), d.path.clone()));
            });
        }
    });
    let (verdict, is, advice) = match (all.len(), bad.len(), weak.len()) {
        (0, ..) => (Verdict::Unknown, "Windows does not say which ones are loaded.".into(), ""),
        (n, 0, 0) => (Verdict::Good, format!("All {n} are signed and lie where they should."), ""),
        (n, 0, w) => (Verdict::Weak, format!("All {n} are signed, but {} a known hole.", if w == 1 { "one has".into() } else { format!("{w} have") }), "It came with a tool for tuning, lights or fans. Update that tool or remove it."),
        (_, b, _) => (Verdict::Bad, format!("{} should not be like this.", many(b, "driver")), "A driver may do anything. If you do not know it, ask VirusTotal about the file."),
    };
    bad.append(&mut weak);
    bad.sort();
    Find { id: "drivers", title: LOOKS[3], how: "Goes through every driver that is loaded: is its file there, who signed it, does it have a known hole.", is, advice, verdict, names: bad }
}

// ---------- Windows in memory ----------

fn at<const N: usize>(all: &[u8], from: usize) -> Option<[u8; N]> {
    all.get(from..from + N)?.try_into().ok()
}
fn number_at(all: &[u8], from: usize) -> Option<usize> {
    Some(u32::from_le_bytes(at(all, from)?) as usize)
}

/// The functions of a library: their names and where they start, from the file as it lies on the drive.
fn functions(file: &[u8]) -> Option<Vec<(String, usize, usize)>> {
    let head = number_at(file, 0x3C)?;
    let sections = usize::from(u16::from_le_bytes(at(file, head + 6)?));
    let first = head + 24 + usize::from(u16::from_le_bytes(at(file, head + 20)?));
    let lies = |place: usize| (0..sections).find_map(|n| {
        let s = first + n * 40;
        let (size, start, from) = (number_at(file, s + 8)?, number_at(file, s + 12)?, number_at(file, s + 20)?);
        (start..start + size).contains(&place).then_some(place - start + from)
    });
    let out = lies(number_at(file, head + 24 + 112)?)?;
    let count = number_at(file, out + 24)?.min(20_000);
    let [places, names, order] = [28, 32, 36].map(|n| number_at(file, out + n).and_then(lies));
    let (places, names, order) = (places?, names?, order?);
    Some((0..count).filter_map(|n| {
        let name = file.get(lies(number_at(file, names + n * 4)?)?..)?;
        let name = String::from_utf8_lossy(&name[..name.iter().position(|&b| b == 0)?]).to_string();
        let which = usize::from(u16::from_le_bytes(at(file, order + n * 2)?));
        let place = number_at(file, places + which * 4)?;
        Some((name, place, lies(place)?))
    }).collect())
}

/// The first word of each antivirus here. What it does to watch looks the same as what a spy does.
fn guard_words() -> Vec<String> {
    super::trust::guards().unwrap_or_default().iter().filter_map(|g| g.name.split(' ').next()).filter(|w| w.len() > 2 && *w != "Windows").map(str::to_lowercase).collect()
}

fn is_guard(name: &str, words: &[String]) -> bool {
    let name = name.to_lowercase();
    words.iter().any(|w| name.starts_with(w.as_str()))
}

pub fn changed_code() -> Find {
    const HOW: &str = "Compares the doors into Windows, as they are in memory, with the file on the drive.";
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let not = |is: &str| Find { id: "code", title: LOOKS[4], how: HOW, is: is.into(), advice: "", verdict: Verdict::Unknown, names: Vec::new() };
    let Ok(file) = std::fs::read(format!(r"{windows}\System32\ntdll.dll")) else { return not("The file of Windows could not be read.") };
    let Some(all) = functions(&file) else { return not("The file of Windows could not be read.") };
    let mut names = Vec::new();
    let mut looked = 0;
    // SAFETY: the library is loaded in every program and never goes. The places come from its own file, are inside it,
    // and are only read.
    unsafe {
        let base = GetModuleHandleW(ended("ntdll.dll").as_ptr());
        if base.is_null() {
            return not("Windows does not say where it is.");
        }
        for (name, place, lies) in all.iter().filter(|f| f.0.starts_with("Nt") && !f.0.starts_with("Ntdll")) {
            let (Some(real), here) = (at::<16>(&file, *lies), *base.add(*place).cast::<[u8; 16]>()) else { continue };
            // Data also has names here, and it may change. Every door starts with this.
            if real[..4] != [0x4C, 0x8B, 0xD1, 0xB8] {
                continue;
            }
            looked += 1;
            if here != real {
                let target = if here[0] == 0xE9 { base.add(*place + 5).offset(i32::from_le_bytes([here[1], here[2], here[3], here[4]]) as isize) } else { null() };
                let (mut module, mut path) = (null_mut(), [0u16; 512]);
                let who = if !target.is_null() && GetModuleHandleExW(6, target.cast(), &mut module) != 0 {
                    let long = GetModuleFileNameW(module, path.as_mut_ptr(), 512) as usize;
                    String::from_utf16_lossy(&path[..long])
                } else { String::new() };
                names.push((name.clone(), who));
            }
        }
    }
    if looked == 0 {
        return not("The doors into Windows look different here than this program knows them.");
    }
    // One line for each file they lead to, instead of one for each door.
    let doors = names.len();
    let mut leads: Vec<(usize, String)> = Vec::new();
    for (_, who) in &names {
        match leads.iter_mut().find(|l| l.1 == *who) {
            Some(lead) => lead.0 += 1,
            None => leads.push((1, who.clone())),
        }
    }
    let ours = guard_words();
    let strangers = leads.iter().any(|l| !matches!(seal_of(&l.1), Seal::Good(who) if is_guard(&who, &ours)));
    let names = leads.into_iter().map(|(n, who)| {
        let file = who.rsplit('\\').next().unwrap_or_default();
        (format!("{} to {}", many(n, "door"), if file.is_empty() { "an unknown place" } else { file }), who)
    }).collect();
    let (verdict, is, advice) = match doors {
        n if n > 0 && !strangers => (Verdict::Good, format!("{n} of {looked} doors lead to your antivirus, which watches there. The rest are as Microsoft made them."), ""),
        0 => (Verdict::Good, format!("All {looked} doors are as Microsoft made them."), ""),
        n => (Verdict::Weak, format!("{n} of {looked} doors lead somewhere else."), "Good tools do this to watch, and so do programs that hide. Ask VirusTotal about the file."),
    };
    Find { id: "code", title: LOOKS[4], how: HOW, is, advice, verdict, names }
}

// ---------- The core ----------

pub fn core() -> Find {
    const INTEGRITY: u32 = 103;
    let (mut about, mut needs) = ([8u32, 0], 0);
    // SAFETY: eight bytes, as is said.
    let known = unsafe { NtQuerySystemInformation(INTEGRITY, about.as_mut_ptr().cast(), 8, &mut needs) } == 0;
    let mut names = Vec::new();
    let mut add = |bad: bool, what: &str| if bad { names.push((what.to_string(), String::new())) };
    add(known && about[1] & 1 == 0, "Windows does not check who signed a driver");
    add(about[1] & 2 != 0, "Windows takes drivers that are only meant for tests");
    add(about[1] & 0x80 != 0, "A tool for looking into the core may be connected");
    add(number(Hive::Pc, r"SYSTEM\CurrentControlSet\Control\CI\Config", "VulnerableDriverBlocklistEnable") == Some(0), "The list of forbidden drivers was switched off");
    add(number(Hive::Pc, r"SOFTWARE\Policies\Microsoft\Windows Defender", "DisableAntiSpyware") == Some(1), "Windows' own antivirus was switched off by a rule");
    let (verdict, is, advice) = match (known, names.len()) {
        (false, 0) => (Verdict::Unknown, "Windows does not say.".into(), ""),
        (_, 0) => (Verdict::Good, "Only signed drivers may load.".into(), ""),
        (_, n) => (Verdict::Bad, format!("{} switched off that should be on.", if n == 1 { "One thing is".into() } else { format!("{n} things are") }), "If you did not do this yourself, something else did."),
    };
    Find { id: "core", title: LOOKS[5], how: "Asks Windows whether it still checks what gets into its core.", is, advice, verdict, names }
}

// ---------- Places to settle in ----------

pub fn settled_in() -> Find {
    const NT: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let mut names: Vec<(String, String)> = Vec::new();
    let mut looked = 0;
    let mut add = |bad: bool, what: String, path: String| {
        looked += 1;
        if bad {
            names.push((what, path));
        }
    };
    let logon = format!(r"{NT}\Winlogon");
    let shell = text(Hive::Pc, &logon, "Shell").unwrap_or_default();
    add(!shell.is_empty() && !shell.eq_ignore_ascii_case("explorer.exe"), "Runs in place of the desktop".into(), shell);
    let own = text(Hive::Me, &logon, "Shell").unwrap_or_default();
    add(!own.is_empty() && !own.eq_ignore_ascii_case("explorer.exe"), "Runs in place of your desktop".into(), own);
    let start = text(Hive::Pc, &logon, "Userinit").unwrap_or_default();
    let real = start.split(',').map(str::trim).filter(|p| !p.is_empty()).all(|p| p.to_lowercase().ends_with(r"\system32\userinit.exe") || p.eq_ignore_ascii_case("userinit.exe"));
    add(!real, "Runs at every sign-in, before the desktop".into(), start);
    for key in [format!(r"{NT}\Windows"), r"SOFTWARE\WOW6432Node\Microsoft\Windows NT\CurrentVersion\Windows".to_string()] {
        let dlls = text(Hive::Pc, &key, "AppInit_DLLs").unwrap_or_default();
        add(!dlls.trim().is_empty() && number(Hive::Pc, &key, "LoadAppInit_DLLs") == Some(1), "Is put into every program with a window".into(), dlls);
    }
    let certain = r"SYSTEM\CurrentControlSet\Control\Session Manager\AppCertDlls";
    add(!values(Hive::Pc, certain).is_empty(), "Is put into every program that starts another".into(), values(Hive::Pc, certain).join(", "));
    let boot = match setting(Hive::Pc, r"SYSTEM\CurrentControlSet\Control\Session Manager", "BootExecute") {
        Some(super::Value::Raw(_, bytes)) => String::from_utf16_lossy(&bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).split('\0').filter(|l| !l.is_empty()).map(str::to_string).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    boot.iter().filter(|l| !l.to_lowercase().starts_with("autocheck autochk")).for_each(|l| add(true, "Runs before Windows starts".into(), l.clone()));
    // "When this program starts, start that one instead."
    let instead = format!(r"{NT}\Image File Execution Options");
    for name in subkeys(Hive::Pc, &instead) {
        let other = text(Hive::Pc, &format!(r"{instead}\{name}"), "Debugger").unwrap_or_default();
        add(!other.trim().is_empty(), format!("Starts in place of {name}"), other);
    }
    let quiet = format!(r"{NT}\SilentProcessExit");
    for name in subkeys(Hive::Pc, &quiet) {
        let other = text(Hive::Pc, &format!(r"{quiet}\{name}"), "MonitorProcess").unwrap_or_default();
        add(!other.trim().is_empty(), format!("Starts when {name} ends"), other);
    }
    // The file that says which name belongs to which PC, before anybody else is asked.
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let hosts = std::fs::read_to_string(format!(r"{windows}\System32\drivers\etc\hosts")).unwrap_or_default();
    let turned: Vec<&str> = hosts.lines().map(|l| l.split('#').next().unwrap_or("").trim()).filter(|l| {
        let mut parts = l.split_whitespace();
        let to = parts.next().unwrap_or("");
        // Leading a name to nowhere only blocks it. Leading it to another PC can be a trap.
        !l.is_empty() && !["127.0.0.1", "0.0.0.0", "::1", "::"].contains(&to)
    }).collect();
    if !turned.is_empty() {
        add(true, format!("{} lead to another PC in the hosts file", many(turned.len(), "name")), turned.iter().take(3).copied().collect::<Vec<_>>().join("; "));
    }
    let (verdict, is, advice) = match names.len() {
        0 => (Verdict::Good, format!("Empty or as Microsoft made them. {} places were looked at.", looked), ""),
        n => (Verdict::Weak, format!("{} in use.", if n == 1 { "One is".into() } else { format!("{n} are") }), "Good tools use these places too. Ask yourself whether you know the program."),
    };
    Find { id: "places", title: LOOKS[6], how: "Looks at the corners of the registry where a program can start or slip into others without being in any list.", is, advice, verdict, names }
}

// ---------- Who can read along ----------

late! { "crypt32.dll":
    fn CertCreateCertificateContext(kind: u32, from: *const u8, bytes: u32) -> *const c_void, or null();
    fn CertFreeCertificateContext(paper: *const c_void) -> i32, or 0;
    fn CertGetNameStringW(paper: *const c_void, kind: u32, flags: u32, more: *const c_void, into: *mut u16, room: u32) -> u32, or 0;
}

/// The name in a paper as the registry keeps it: pieces, each with its kind, a one, its length and itself. 32 is the paper.
fn name_of(kept: &[u8]) -> Option<String> {
    let mut from = 0;
    while let Some(kind) = number_at(kept, from) {
        let long = number_at(kept, from + 8)?;
        let piece = kept.get(from + 12..from + 12 + long)?;
        if kind == 32 {
            // SAFETY: the piece is passed with its true length, and the paper is given back once.
            unsafe {
                let paper = CertCreateCertificateContext(1, piece.as_ptr(), long as u32);
                if paper.is_null() {
                    return None;
                }
                let mut name = [0u16; 256];
                let long = CertGetNameStringW(paper, 4, 0, null(), name.as_mut_ptr(), 256) as usize;
                CertFreeCertificateContext(paper);
                return Some(String::from_utf16_lossy(&name[..long.clamp(1, 256) - 1]));
            }
        }
        from += 12 + long;
    }
    None
}

pub fn readers() -> Find {
    const PAPERS: &str = r"SOFTWARE\Microsoft\SystemCertificates";
    let (mut names, mut known) = (Vec::new(), Vec::new());
    let guards = guard_words();
    // What Microsoft trusts lies in another drawer. In this one is what Windows was born with, and what programs added.
    for (hive, whose) in [(Hive::Pc, "for everybody"), (Hive::Me, "only for you")] {
        let key = format!(r"{PAPERS}\ROOT\Certificates");
        for thumb in subkeys(hive, &key) {
            let Some(super::Value::Raw(_, kept)) = setting(hive, &format!(r"{key}\{thumb}"), "Blob") else { continue };
            let Some(name) = name_of(&kept) else { continue };
            // The old and well-known makers, some of which Windows brings along here.
            let born_with = ["Microsoft", "Symantec", "Thawte", "VeriSign", "DigiCert", "GlobalSign", "Baltimore", "AddTrust", "USERTrust", "Sectigo", "COMODO", "GeoTrust", "Entrust", "Amazon Root CA", "Class 3 Public Primary", "Copyright (c)", "NO LIABILITY", "ISRG", "GTE CyberTrust", "Starfield", "Go Daddy", "AAA Certificate"].iter().any(|m| name.contains(m));
            if is_guard(&name, &guards) {
                known.push((format!("{name}: your antivirus, to look into encrypted pages"), String::new()));
            } else if !born_with {
                names.push((format!("{name}, {whose}"), String::new()));
            }
        }
    }
    let papers = names.len();
    const NET: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    if number(Hive::Me, NET, "ProxyEnable") == Some(1) {
        names.push(("All web pages go through another program or PC".into(), text(Hive::Me, NET, "ProxyServer").unwrap_or_default()));
    }
    if let Some(script) = text(Hive::Me, NET, "AutoConfigURL").filter(|s| !s.is_empty()) {
        names.push(("A script decides which way web pages take".into(), script));
    }
    let strangers = names.len();
    let antivirus = known.len();
    names.append(&mut known);
    let (verdict, is, advice) = match (strangers, papers) {
        (0, _) => (Verdict::Good, if antivirus > 0 { "Only your antivirus was added.".into() } else { "Nobody was added.".into() }, ""),
        (_, 0) => (Verdict::Weak, "Your web pages take a detour.".into(), "Fine if you use a proxy or an ad blocker. If not, somebody else set it."),
        (_, n) => (Verdict::Weak, format!("{} added that can pretend to be any website.", if n == 1 { "One paper was".into() } else { format!("{n} papers were") }), "Company PCs and tools for developers do this. So does spyware. You should know each name."),
    };
    Find { id: "readers", title: LOOKS[7], how: "Looks for papers (root certificates) and detours that were added after Windows was set up.", is, advice, verdict, names }
}

// ---------- Guests ----------

/// Whoever wants to hear every key or window message gets loaded into every program with a window, so also into this one.
pub fn guests() -> Find {
    let me = programs::all().into_iter().find(|p| p.pid == std::process::id());
    let parts = me.and_then(|p| programs::parts_of(p.pid, p.born).ok()).unwrap_or_default();
    let own = std::env::current_exe().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut names = Vec::new();
    for path in parts.iter().filter(|p| p.to_lowercase() != own) {
        let seal = seal_of(path);
        if !seal.is_microsoft() {
            let who = match seal { Seal::Good(who) => who, Seal::Broken => "changed after it was signed".into(), Seal::Doubtful(who) => format!("{who}, not trusted"), Seal::None => "nobody signed it".into() };
            names.push((format!("{}: {who}", path.rsplit('\\').next().unwrap_or_default()), path.clone()));
        }
    }
    let odd = names.iter().any(|n| n.0.ends_with("signed it") || n.0.ends_with("was signed") || n.0.ends_with("not trusted"));
    let (verdict, is, advice) = match (parts.len(), names.len()) {
        (0, _) => (Verdict::Unknown, "Windows does not say.".into(), ""),
        (n, 0) => (Verdict::Good, format!("Nobody. All {n} parts of this program are ours or Microsoft's."), ""),
        (_, n) => (if odd { Verdict::Weak } else { Verdict::Good }, format!("{} here that {} not ours.", if n == 1 { "One part is".into() } else { format!("{n} parts are") }, if n == 1 { "is" } else { "are" }), if odd { "A key logger would show up here. So do drivers of keyboards and graphics cards. Ask VirusTotal about what you do not know." } else { "" }),
    };
    Find { id: "guests", title: LOOKS[8], how: "Whoever listens to every key gets loaded into every program with a window. So this program looks at who came into itself.", is, advice, verdict, names }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn show(f: &Find) {
        println!("{:?} {}: {}", f.verdict, f.title, f.is);
        f.names.iter().take(12).for_each(|n| println!("    {} | {}", n.0, n.1));
    }

    #[test]
    fn programs_services_tasks() {
        for f in [hidden_programs(), hidden_services(), hidden_tasks()] {
            show(&f);
        }
        // We are not hidden, and nobody has the number 3.
        assert!(matches!(knock(std::process::id()), Some(Some(path)) if path.ends_with(".exe")) && knock(3).is_none_or(|k| k.is_none()));
    }

    #[test]
    fn the_core() {
        let all = loaded_drivers();
        assert!(all.len() > 50 && all.iter().any(|d| d.name.eq_ignore_ascii_case("ntoskrnl.exe")), "{}", all.len());
        for f in [drivers(), core()] {
            show(&f);
        }
    }

    #[test]
    fn code_places_readers_guests() {
        for f in [changed_code(), settled_in(), readers(), guests()] {
            show(&f);
        }
    }
}
