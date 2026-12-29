//! Services: programs that Windows runs in the background, without a window.

use super::{Done, Handle, done, ended, last_error, text_at};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenSCManagerW(pc: *const u16, base: *const u16, rights: u32) -> Handle;
    fn OpenServiceW(all: Handle, name: *const u16, rights: u32) -> Handle;
    fn CloseServiceHandle(handle: Handle) -> i32;
    fn EnumServicesStatusExW(all: Handle, level: u32, kind: u32, state: u32, into: *mut c_void, room: u32, needs: *mut u32, count: *mut u32, from: *mut u32, group: *const u16) -> i32;
    fn QueryServiceConfigW(service: Handle, into: *mut c_void, room: u32, needs: *mut u32) -> i32;
    fn QueryServiceConfig2W(service: Handle, what: u32, into: *mut c_void, room: u32, needs: *mut u32) -> i32;
    fn QueryServiceStatusEx(service: Handle, level: u32, into: *mut c_void, room: u32, needs: *mut u32) -> i32;
    fn EnumDependentServicesW(service: Handle, state: u32, into: *mut c_void, room: u32, needs: *mut u32, count: *mut u32) -> i32;
    fn StartServiceW(service: Handle, count: u32, words: *const *const u16) -> i32;
    fn ControlService(service: Handle, what: u32, status: *mut [u32; 7]) -> i32;
    fn ChangeServiceConfigW(service: Handle, kind: u32, start: u32, error: u32, path: *const u16, group: *const u16, tag: *mut u32, needs: *const u16, user: *const u16, password: *const u16, name: *const u16) -> i32;
    fn ChangeServiceConfig2W(service: Handle, what: u32, about: *const c_void) -> i32;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Stopped,
    Running,
    Paused,
    /// On its way to the one or the other.
    Changing,
}

/// When it starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Start {
    Automatic,
    /// A moment after the others, so that Windows is ready sooner.
    Delayed,
    #[default]
    Manual,
    Disabled,
}

impl Start {
    pub const ALL: [Start; 4] = [Start::Automatic, Start::Delayed, Start::Manual, Start::Disabled];

    pub fn name(self) -> &'static str {
        match self { Start::Automatic => "Automatic", Start::Delayed => "Automatic, later", Start::Manual => "When needed", Start::Disabled => "Never" }
    }
    pub fn word(self) -> &'static str {
        match self { Start::Automatic => "auto", Start::Delayed => "later", Start::Manual => "needed", Start::Disabled => "never" }
    }
    pub fn from_word(word: &str) -> Option<Start> {
        Start::ALL.into_iter().find(|s| s.word() == word)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Service {
    pub name: String,
    pub title: String,
    pub about: String,
    pub state: State,
    pub start: Start,
    pub pid: u32,
    pub path: String,
    pub user: String,
    pub can_stop: bool,
}

struct Line(Handle);

impl Drop for Line {
    fn drop(&mut self) {
        // SAFETY: opened by us and closed once.
        unsafe { CloseServiceHandle(self.0) };
    }
}

fn line(handle: Handle) -> Result<Line, u32> {
    if handle.is_null() { Err(last_error()) } else { Ok(Line(handle)) }
}

fn manager(rights: u32) -> Result<Line, u32> {
    // SAFETY: nothing means this PC and its usual list.
    line(unsafe { OpenSCManagerW(null(), null(), rights) })
}

fn service(name: &str, rights: u32) -> Result<Line, u32> {
    let all = manager(1)?;
    // SAFETY: the text ends in 0.
    line(unsafe { OpenServiceW(all.0, ended(name).as_ptr(), rights) })
}

fn state(n: u32) -> State {
    match n { 1 => State::Stopped, 4 => State::Running, 7 => State::Paused, _ => State::Changing }
}

#[repr(C)]
struct Row {
    name: *const u16,
    title: *const u16,
    /// Kind, state, what it accepts, two errors, how far, how long, pid, flags.
    status: [u32; 9],
}

#[repr(C)]
struct Config {
    kind: u32,
    start: u32,
    error: u32,
    path: *const u16,
    group: *const u16,
    tag: u32,
    needs: *const u16,
    user: *const u16,
    title: *const u16,
}

/// All services with everything known about them. `known` gives those that were read before, because asking takes a while.
pub fn all() -> Vec<Service> {
    again(&[])
}

/// The same, but asks only for what changes by itself: whether they run. The rest is taken from `before`, except for new ones,
/// because Windows needs a moment for each.
pub fn again(before: &[Service]) -> Vec<Service> {
    let old: std::collections::HashMap<&str, &Service> = before.iter().map(|s| (s.name.as_str(), s)).collect();
    let Ok(manager) = manager(4) else { return Vec::new() };
    let (mut needs, mut count, mut from) = (0, 0, 0);
    let mut space = vec![0u64; 32 << 10];
    // SAFETY: every space is ours, starts on eight bytes and is passed with its true size. Texts point into the same space
    // and end in 0.
    unsafe {
        if EnumServicesStatusExW(manager.0, 0, 0x30, 3, space.as_mut_ptr().cast(), (space.len() * 8) as u32, &mut needs, &mut count, &mut from, null()) == 0 {
            // 256 KB is the most that it can give, so there is more. Ask for the rest as well.
            if last_error() != 234 {
                return Vec::new();
            }
        }
        let mut found = Vec::new();
        loop {
            for row in std::slice::from_raw_parts(space.as_ptr().cast::<Row>(), count as usize) {
                let name = text_at(row.name);
                let mut one = Service { title: text_at(row.title), state: state(row.status[1]), can_stop: row.status[2] & 1 != 0, pid: row.status[7], ..Service::default() };
                if let Some(old) = old.get(name.as_str()) {
                    (one.path, one.user, one.start, one.about) = (old.path.clone(), old.user.clone(), old.start, old.about.clone());
                } else if let Ok(line) = line(OpenServiceW(manager.0, row.name, 1)) {
                    let mut room = vec![0u64; 1024];
                    let mut needs = 0;
                    if QueryServiceConfigW(line.0, room.as_mut_ptr().cast(), 8192, &mut needs) != 0 {
                        let config = &*room.as_ptr().cast::<Config>();
                        (one.path, one.user) = (text_at(config.path), text_at(config.user));
                        one.start = match config.start { 0..=2 => Start::Automatic, 3 => Start::Manual, _ => Start::Disabled };
                    }
                    let mut later = 0u32;
                    if one.start == Start::Automatic && QueryServiceConfig2W(line.0, 3, (&raw mut later).cast(), 4, &mut needs) != 0 && later != 0 {
                        one.start = Start::Delayed;
                    }
                    if QueryServiceConfig2W(line.0, 1, room.as_mut_ptr().cast(), 8192, &mut needs) != 0 {
                        one.about = text_at(room[0] as *const u16);
                    }
                }
                one.name = name;
                found.push(one);
            }
            if from == 0 || EnumServicesStatusExW(manager.0, 0, 0x30, 3, space.as_mut_ptr().cast(), (space.len() * 8) as u32, &mut needs, &mut count, &mut from, null()) == 0 && last_error() != 234 {
                break;
            }
        }
        found.sort_by_key(|s| s.title.to_lowercase());
        found
    }
}

/// Services that Windows cannot do without. Stopping one ends the session or takes away what is needed to start it again.
pub fn is_needed(name: &str) -> bool {
    const NEEDED: [&str; 16] = ["rpcss", "rpceptmapper", "dcomlaunch", "plugplay", "power", "lsm", "samss", "brokerinfrastructure", "systemeventsbroker", "profsvc", "usermanager", "coremessagingregistrar", "gpsvc", "schedule", "eventlog", "staterepository"];
    NEEDED.contains(&name.to_lowercase().as_str())
}

fn status(service: &Line) -> Option<[u32; 9]> {
    let (mut status, mut needs) = ([0u32; 9], 0);
    // SAFETY: 36 bytes are ours, and that is what is said.
    (unsafe { QueryServiceStatusEx(service.0, 0, status.as_mut_ptr().cast(), 36, &mut needs) } != 0).then_some(status)
}

fn wait_for(service: &Line, want: u32) -> Done {
    const TOO_LONG: u32 = 1053;
    let since = Instant::now();
    while since.elapsed() < Duration::from_secs(25) {
        let Some(now) = status(service) else { return Err(last_error()) };
        if now[1] == want {
            return Ok(());
        }
        if want == 4 && now[1] == 1 {
            // It stopped by itself again, and says why.
            return if now[3] == 0 { Ok(()) } else { Err(now[3]) };
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(TOO_LONG)
}

pub fn start(name: &str) -> Done {
    const RUNS_ALREADY: u32 = 1056;
    let service = service(name, 0x14)?;
    // SAFETY: the handle is open, and there are no words to pass.
    match done(unsafe { StartServiceW(service.0, 0, null()) } != 0) {
        Err(error) if error != RUNS_ALREADY => Err(error),
        _ => wait_for(&service, 4),
    }
}

/// Those that run now and cannot do without this one.
pub fn leaning_on(name: &str) -> Vec<String> {
    let Ok(service) = service(name, 8) else { return Vec::new() };
    #[repr(C)]
    struct Row(*const u16, *const u16, [u32; 7]);
    let (mut space, mut needs, mut count) = (vec![0u64; 8192], 0, 0);
    // SAFETY: as in `all`. 1 is "those that run".
    unsafe {
        if EnumDependentServicesW(service.0, 1, space.as_mut_ptr().cast(), 65536, &mut needs, &mut count) == 0 {
            return Vec::new();
        }
        std::slice::from_raw_parts(space.as_ptr().cast::<Row>(), count as usize).iter().map(|r| text_at(r.0)).collect()
    }
}

/// Stops it, and before it everything that leans on it.
pub fn stop(name: &str) -> Done {
    const NOT_STARTED: u32 = 1062;
    const PROTECTED: u32 = 5;
    if is_needed(name) {
        return Err(PROTECTED);
    }
    let first = leaning_on(name);
    if first.iter().any(|n| is_needed(n)) {
        return Err(PROTECTED);
    }
    for name in first.iter().map(String::as_str).chain([name]) {
        let service = service(name, 0x24)?;
        let mut said = [0; 7];
        // SAFETY: the handle is open and the answer has room.
        match done(unsafe { ControlService(service.0, 1, &mut said) } != 0) {
            Err(error) if error != NOT_STARTED => return Err(error),
            _ => wait_for(&service, 1)?,
        }
    }
    Ok(())
}

pub fn restart(name: &str) -> Done {
    // Those that had to stop as well come back too, in the other order.
    let also = leaning_on(name);
    stop(name)?;
    start(name)?;
    also.iter().rev().try_for_each(|n| start(n))
}

pub fn set_start(name: &str, how: Start) -> Done {
    if is_needed(name) {
        return Err(5);
    }
    let service = service(name, 2)?;
    const SAME: u32 = u32::MAX;
    let number = match how { Start::Automatic | Start::Delayed => 2, Start::Manual => 3, Start::Disabled => 4 };
    // SAFETY: nothing means "leave it as it is", for all that is passed as nothing.
    unsafe {
        done(ChangeServiceConfigW(service.0, SAME, number, SAME, null(), null(), null_mut(), null(), null(), null(), null()) != 0)?;
        if number == 2 {
            let later = u32::from(how == Start::Delayed);
            done(ChangeServiceConfig2W(service.0, 3, (&raw const later).cast()) != 0)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list() {
        let since = Instant::now();
        let all = all();
        println!("{} services in {:?}", all.len(), since.elapsed());
        assert!(all.len() > 50);
        let one = all.iter().find(|s| s.name.eq_ignore_ascii_case("RpcSs")).unwrap();
        assert!(one.state == State::Running && one.start == Start::Automatic && one.pid > 0 && !one.path.is_empty() && !one.title.is_empty(), "{one:?}");
        assert!(all.iter().any(|s| s.about.len() > 10));
        let mut names: Vec<_> = all.iter().map(|s| &s.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), all.len(), "one is there twice");
    }

    /// Only what is refused before Windows is even asked, so nothing on this PC changes.
    #[test]
    fn what_windows_needs_stays() {
        assert_eq!(stop("RpcSs"), Err(5));
        assert_eq!(set_start("Power", Start::Disabled), Err(5));
        assert!(start("there is no such service 7c1").is_err());
        assert!(Start::ALL.iter().all(|s| Start::from_word(s.word()) == Some(*s)));
    }
}
