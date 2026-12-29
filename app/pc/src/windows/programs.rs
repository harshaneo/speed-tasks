//! Everything that runs: what Windows says about it, and how to close, pause or slow it down.

use super::{Done, GetTokenInformation, Handle, Open, OpenProcessToken, done, function, last_error, text_in};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;

#[link(name = "ntdll")]
unsafe extern "system" {
    pub(super) fn NtQuerySystemInformation(what: u32, into: *mut c_void, room: u32, needs: *mut u32) -> i32;
    fn NtQueryInformationProcess(process: Handle, what: u32, into: *mut c_void, room: u32, needs: *mut u32) -> i32;
    fn NtSuspendProcess(process: Handle) -> i32;
    fn NtResumeProcess(process: Handle) -> i32;
    fn RtlNtStatusToDosError(status: i32) -> u32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(rights: u32, inherit: i32, pid: u32) -> Handle;
    fn TerminateProcess(process: Handle, code: u32) -> i32;
    fn QueryFullProcessImageNameW(process: Handle, flags: u32, into: *mut u16, long: *mut u32) -> i32;
    fn GetProcessTimes(process: Handle, born: *mut u64, died: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
    fn SetPriorityClass(process: Handle, class: u32) -> i32;
    fn GetPriorityClass(process: Handle) -> u32;
    fn IsProcessCritical(process: Handle, is: *mut i32) -> i32;
    fn K32EnumProcessModulesEx(process: Handle, into: *mut Handle, room: u32, needs: *mut u32, which: u32) -> i32;
    fn K32GetModuleFileNameExW(process: Handle, module: Handle, into: *mut u16, room: u32) -> u32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumWindows(each: unsafe extern "system" fn(Handle, isize) -> i32, more: isize) -> i32;
    fn GetWindowThreadProcessId(window: Handle, pid: *mut u32) -> u32;
    fn IsWindowVisible(window: Handle) -> i32;
    fn IsHungAppWindow(window: Handle) -> i32;
    fn GetWindowTextW(window: Handle, into: *mut u16, room: i32) -> i32;
    fn GetWindow(window: Handle, which: u32) -> Handle;
    fn PostMessageW(window: Handle, what: u32, a: usize, b: isize) -> i32;
    fn GetForegroundWindow() -> Handle;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn LookupAccountSidW(system: *const u16, sid: *const c_void, name: *mut u16, long: *mut u32, domain: *mut u16, domain_long: *mut u32, kind: *mut u32) -> i32;
}

/// One process, as it was at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Process {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    /// Its number and when it started belong together: Windows gives numbers again.
    pub born: u64,
    /// Time of the processor it used so far, in tenths of a microsecond.
    pub busy: u64,
    pub threads: u32,
    pub handles: u32,
    /// Memory that only it uses and that is really in there.
    pub memory: u64,
    pub working_set: u64,
    pub committed: u64,
    pub read: u64,
    pub written: u64,
    pub other: u64,
    pub session: u32,
    pub paused: bool,
}

/// Everything that runs right now.
pub fn all() -> Vec<Process> {
    const PROCESSES: u32 = 5;
    const TOO_SMALL: i32 = 0xC000_0004_u32 as i32;
    let mut space: Vec<u64> = vec![0; 64 << 10];
    loop {
        let mut needs = 0;
        // SAFETY: the space is ours, starts on eight bytes, and is passed with its true size.
        match unsafe { NtQuerySystemInformation(PROCESSES, space.as_mut_ptr().cast(), (space.len() * 8) as u32, &mut needs) } {
            TOO_SMALL => space.resize(needs as usize / 8 + (32 << 10), 0),
            0 => break,
            _ => return Vec::new(),
        }
    }
    let (start, end) = (space.as_ptr().cast::<u8>(), space.len() * 8);
    let (mut at, mut found) = (0usize, Vec::with_capacity(300));
    // SAFETY: Windows filled the space with a chain of records. Each is checked to lie inside it before it is read, and the
    // places in a record are those of 64 bit Windows. Names point into the same space.
    unsafe {
        while at + 256 <= end {
            let long = |n: usize| start.add(at + n).cast::<u64>().read_unaligned();
            let short = |n: usize| start.add(at + n).cast::<u32>().read_unaligned();
            let letters = start.add(at + 56).cast::<u16>().read_unaligned() as usize / 2;
            let name_at = long(64) as *const u16;
            let threads = short(4);
            let pid = long(80) as u32;
            let name = if name_at.is_null() { if pid == 0 { "Idle".into() } else { "System".into() } } else { String::from_utf16_lossy(std::slice::from_raw_parts(name_at, letters)) };
            const WAITS: u32 = 5;
            const PAUSED: u32 = 5;
            let fits = at + 256 + threads as usize * 80 <= end;
            let paused = fits && threads > 0 && (0..threads as usize).all(|t| short(256 + t * 80 + 68) == WAITS && short(256 + t * 80 + 72) == PAUSED);
            found.push(Process {
                pid, parent: long(88) as u32, name, born: long(32), busy: long(40) + long(48), threads, handles: short(96), memory: long(8), working_set: long(144),
                committed: long(200), read: long(232), written: long(240), other: long(248), session: short(100), paused,
            });
            match short(0) {
                0 => break,
                next => at += next as usize,
            }
        }
    }
    found.retain(|p| p.pid != 0);
    found
}

/// What does not change while a process lives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    pub path: String,
    pub command: String,
    pub user: String,
    pub admin: bool,
    /// Windows stops at once if this one ends.
    pub critical: bool,
}

const ASK: u32 = 0x1000;
const END: u32 = 0x1;
const PAUSE: u32 = 0x800;
const CHANGE: u32 = 0x200;
const READ: u32 = 0x410;

/// Opens a process only if it is still the same one.
fn same(pid: u32, born: u64, rights: u32) -> Result<Open, u32> {
    const GONE: u32 = 1168;
    // SAFETY: the handle is closed by `Open`, and the four times are ours.
    unsafe {
        let Some(process) = Open::take(OpenProcess(rights | ASK, 0, pid)) else { return Err(last_error()) };
        let mut times = [0u64; 4];
        let [a, b, c, d] = &mut times;
        if GetProcessTimes(process.0, a, b, c, d) == 0 || times[0] != born {
            return Err(GONE);
        }
        Ok(process)
    }
}

pub fn about(pid: u32, born: u64) -> About {
    let Ok(process) = same(pid, born, 0) else { return About::default() };
    let mut about = About::default();
    // SAFETY: every space is ours and passed with its true size, and the token is closed by `Open`.
    unsafe {
        let (mut path, mut long) = (vec![0u16; 32768], 32768);
        if QueryFullProcessImageNameW(process.0, 0, path.as_mut_ptr(), &mut long) != 0 {
            about.path = String::from_utf16_lossy(&path[..long as usize]);
        }
        const COMMAND: u32 = 60;
        let (mut space, mut needs) = (vec![0u64; 8200], 0);
        if NtQueryInformationProcess(process.0, COMMAND, space.as_mut_ptr().cast(), 65600, &mut needs) >= 0 {
            let bytes = space.as_ptr().cast::<u16>().read() as usize;
            if bytes <= 65600 - 16 {
                about.command = String::from_utf16_lossy(std::slice::from_raw_parts(space.as_ptr().add(2).cast::<u16>(), bytes / 2));
            }
        }
        let mut critical = 0;
        about.critical = IsProcessCritical(process.0, &mut critical) != 0 && critical != 0;
        let mut token = null_mut();
        if OpenProcessToken(process.0, 8, &mut token) != 0 {
            let token = Open(token);
            let (mut on, mut needs) = (0u32, 0);
            about.admin = GetTokenInformation(token.0, 20, (&raw mut on).cast(), 4, &mut needs) != 0 && on != 0;
            let mut who = [0u64; 32];
            if GetTokenInformation(token.0, 1, who.as_mut_ptr().cast(), 256, &mut needs) != 0 {
                let (mut name, mut domain, mut n, mut d, mut kind) = ([0u16; 256], [0u16; 256], 256, 256, 0);
                if LookupAccountSidW(std::ptr::null(), who[0] as *const c_void, name.as_mut_ptr(), &mut n, domain.as_mut_ptr(), &mut d, &mut kind) != 0 {
                    about.user = text_in(&name);
                }
            }
        }
    }
    about
}

/// The files of code that a program has loaded.
pub fn parts_of(pid: u32, born: u64) -> Result<Vec<String>, u32> {
    let process = same(pid, born, READ)?;
    let (mut all, mut needs) = (vec![null_mut(); 2048], 0);
    // SAFETY: room for so many handles, and that is what is said. The handles belong to the process and are not closed.
    unsafe {
        done(K32EnumProcessModulesEx(process.0, all.as_mut_ptr(), (all.len() * 8) as u32, &mut needs, 3) != 0)?;
        all.truncate(needs as usize / 8);
        Ok(all.into_iter().filter_map(|module| {
            let mut path = vec![0u16; 1024];
            let long = K32GetModuleFileNameExW(process.0, module, path.as_mut_ptr(), 1024);
            (long > 0).then(|| String::from_utf16_lossy(&path[..long as usize]))
        }).collect())
    }
}

/// A window that a person can see.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub title: String,
    /// It has not answered Windows for five seconds.
    pub stuck: bool,
}

unsafe fn each_window(mut each: impl FnMut(Handle, u32)) {
    type Each<'a> = &'a mut dyn FnMut(Handle, u32);
    unsafe extern "system" fn one(window: Handle, more: isize) -> i32 {
        // SAFETY: `more` is the closure below, which lives until EnumWindows is done.
        unsafe {
            let each = &mut *(more as *mut Each);
            let mut pid = 0;
            // 4 is the owner: a window that belongs to another one is a dialog or a tool.
            if IsWindowVisible(window) != 0 && GetWindow(window, 4).is_null() {
                GetWindowThreadProcessId(window, &mut pid);
                each(window, pid);
            }
        }
        1
    }
    let mut each: Each = &mut each;
    // SAFETY: as above.
    unsafe { EnumWindows(one, &raw mut each as isize) };
}

pub fn windows() -> HashMap<u32, Seen> {
    let mut all: HashMap<u32, Seen> = HashMap::new();
    // SAFETY: the space for the title is passed with its true size.
    unsafe {
        each_window(|window, pid| {
            let mut title = [0u16; 256];
            let long = GetWindowTextW(window, title.as_mut_ptr(), 256);
            if long > 0 {
                let stuck = IsHungAppWindow(window) != 0;
                let seen = all.entry(pid).or_insert(Seen { title: String::from_utf16_lossy(&title[..long as usize]), stuck });
                seen.stuck |= stuck;
            }
        });
    }
    all
}

/// Asks a program to close, as the cross in its window does. Gives how many windows were asked.
pub fn ask_to_close(pid: u32, born: u64) -> Result<usize, u32> {
    same(pid, born, 0)?;
    let mut asked = 0;
    // SAFETY: a message to a window that is gone does nothing.
    unsafe { each_window(|window, of| if of == pid && PostMessageW(window, 0x10, 0, 0) != 0 { asked += 1 }) };
    Ok(asked)
}

/// Whose window has the keyboard.
pub fn in_front() -> u32 {
    let mut pid = 0;
    // SAFETY: a missing window gives 0.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    pid
}

/// Windows' own parts that must never be ended, whatever their rights say.
pub fn is_needed(name: &str, pid: u32) -> bool {
    const NEEDED: [&str; 13] = ["system", "registry", "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe", "lsaiso.exe", "memory compression", "secure system", "dwm.exe", "fontdrvhost.exe"];
    pid <= 4 || NEEDED.contains(&name.to_lowercase().as_str())
}

/// Ends it at once. What was not saved is lost.
pub fn end(pid: u32, born: u64) -> Done {
    const PROTECTED: u32 = 5;
    let process = same(pid, born, END)?;
    let mut critical = 0;
    // SAFETY: the handle is open.
    unsafe {
        if pid == std::process::id() || IsProcessCritical(process.0, &mut critical) == 0 || critical != 0 {
            return Err(PROTECTED);
        }
        done(TerminateProcess(process.0, 1) != 0)
    }
}

pub fn pause(pid: u32, born: u64, on: bool) -> Done {
    let process = same(pid, born, PAUSE)?;
    let mut critical = 0;
    // SAFETY: the handle is open.
    unsafe {
        if on && (pid == std::process::id() || IsProcessCritical(process.0, &mut critical) == 0 || critical != 0) {
            return Err(5);
        }
        match if on { NtSuspendProcess(process.0) } else { NtResumeProcess(process.0) } {
            0.. => Ok(()),
            status => Err(RtlNtStatusToDosError(status)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rank {
    Idle,
    Below,
    Normal,
    Above,
    High,
}

impl Rank {
    pub const ALL: [Rank; 5] = [Rank::High, Rank::Above, Rank::Normal, Rank::Below, Rank::Idle];

    pub fn name(self) -> &'static str {
        match self { Rank::Idle => "Last", Rank::Below => "After others", Rank::Normal => "Normal", Rank::Above => "Before others", Rank::High => "First" }
    }

    fn class(self) -> u32 {
        match self { Rank::Idle => 0x40, Rank::Below => 0x4000, Rank::Normal => 0x20, Rank::Above => 0x8000, Rank::High => 0x80 }
    }
}

pub fn rank(pid: u32, born: u64) -> Option<Rank> {
    let process = same(pid, born, 0).ok()?;
    // SAFETY: the handle is open.
    let class = unsafe { GetPriorityClass(process.0) };
    Rank::ALL.into_iter().find(|r| r.class() == class)
}

pub fn set_rank(pid: u32, born: u64, rank: Rank) -> Done {
    let process = same(pid, born, CHANGE)?;
    // SAFETY: the handle is open.
    done(unsafe { SetPriorityClass(process.0, rank.class()) } != 0)
}

/// Lets others go first, and lets the processor run it slower to save power. It goes on working.
pub fn hold_back(pid: u32, born: u64, on: bool) -> Done {
    set_rank(pid, born, if on { Rank::Idle } else { Rank::Normal })?;
    let process = same(pid, born, CHANGE)?;
    // Windows before 10 (1709) does not have it. Then the rank alone has to do.
    if let Some(set) = function("kernel32.dll", c"SetProcessInformation") {
        const POWER: u32 = 4;
        let how = [1u32, 1, u32::from(on)];
        // SAFETY: the documented form, with a struct of three numbers.
        unsafe {
            let set: unsafe extern "system" fn(Handle, u32, *const c_void, u32) -> i32 = std::mem::transmute(set);
            set(process.0, POWER, how.as_ptr().cast(), 12);
        }
    }
    Ok(())
}

// ---------- Who talks to whom ----------

/// One line to another computer, or an open door that waits for one.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub pid: u32,
    pub udp: bool,
    pub here: std::net::SocketAddr,
    /// None while it only waits.
    pub there: Option<std::net::SocketAddr>,
}

#[link(name = "iphlpapi")]
unsafe extern "system" {
    fn GetExtendedTcpTable(into: *mut c_void, bytes: *mut u32, sort: i32, family: u32, what: u32, zero: u32) -> u32;
    fn GetExtendedUdpTable(into: *mut c_void, bytes: *mut u32, sort: i32, family: u32, what: u32, zero: u32) -> u32;
}

pub fn lines() -> Vec<Line> {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
    let table = |udp: bool, family: u32| -> Vec<u32> {
        let mut bytes = 64 << 10;
        for _ in 0..4 {
            let mut space = vec![0u32; bytes as usize / 4 + 1];
            // SAFETY: the space is at least as large as is said. 5 and 1 are "all, with who owns them".
            let result = unsafe { if udp { GetExtendedUdpTable(space.as_mut_ptr().cast(), &mut bytes, 0, family, 1, 0) } else { GetExtendedTcpTable(space.as_mut_ptr().cast(), &mut bytes, 0, family, 5, 0) } };
            match result {
                0 => return space,
                122 => bytes += 16 << 10,
                _ => break,
            }
        }
        Vec::new()
    };
    let port = |n: u32| u16::from_be(n as u16);
    let four = |n: u32| IpAddr::V4(Ipv4Addr::from(n.to_le_bytes()));
    let six = |n: &[u32]| {
        let mut all = [0u8; 16];
        n.iter().take(4).enumerate().for_each(|(i, n)| all[i * 4..i * 4 + 4].copy_from_slice(&n.to_le_bytes()));
        IpAddr::V6(Ipv6Addr::from(all))
    };
    const WAITS: u32 = 2;
    const TALKS: u32 = 5;
    let mut all = Vec::new();
    let rows = |table: Vec<u32>, wide: usize, each: &mut dyn FnMut(&[u32])| {
        let count = table.first().copied().unwrap_or(0) as usize;
        table.get(1..).unwrap_or_default().chunks_exact(wide).take(count).for_each(each);
    };
    rows(table(false, 2), 6, &mut |r| if matches!(r[0], WAITS | TALKS) {
        all.push(Line { pid: r[5], udp: false, here: SocketAddr::new(four(r[1]), port(r[2])), there: (r[0] == TALKS).then(|| SocketAddr::new(four(r[3]), port(r[4]))) });
    });
    rows(table(false, 23), 14, &mut |r| if matches!(r[12], WAITS | TALKS) {
        all.push(Line { pid: r[13], udp: false, here: SocketAddr::new(six(&r[0..]), port(r[5])), there: (r[12] == TALKS).then(|| SocketAddr::new(six(&r[6..]), port(r[11]))) });
    });
    rows(table(true, 2), 3, &mut |r| all.push(Line { pid: r[2], udp: true, here: SocketAddr::new(four(r[0]), port(r[1])), there: None }));
    rows(table(true, 23), 7, &mut |r| all.push(Line { pid: r[6], udp: true, here: SocketAddr::new(six(&r[0..]), port(r[5])), there: None }));
    all
}

/// Shows a file in the explorer.
pub fn show_file(path: &str) -> Done {
    super::open_words("explorer.exe", &format!("/select,\"{path}\""))
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command};

    /// Only ever our own: something small that waits.
    struct Helper(Child);

    impl Drop for Helper {
        /// Whatever a test did to it, it does not stay behind.
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn helper() -> (Helper, u32, u64) {
        let nothing = std::process::Stdio::null;
        let child = Command::new("ping").args(["-n", "30", "127.0.0.1"]).stdin(nothing()).stdout(nothing()).stderr(nothing()).spawn().unwrap();
        let pid = child.id();
        let born = all().into_iter().find(|p| p.pid == pid).unwrap().born;
        (Helper(child), pid, born)
    }

    #[test]
    fn we_are_in_the_list() {
        let all = all();
        let me = all.iter().find(|p| p.pid == std::process::id()).unwrap();
        assert!(all.len() > 20 && me.memory > 100_000 && me.threads > 0 && me.handles > 0 && !me.paused);
        let about = about(me.pid, me.born);
        assert!(about.path.to_lowercase().ends_with(".exe") && !about.user.is_empty() && !about.critical && !about.command.is_empty(), "{about:?}");
        assert!(parts_of(me.pid, me.born).unwrap().iter().any(|p| p.to_lowercase().ends_with("ntdll.dll")));
        assert!(all.iter().any(|p| p.name == "System" && p.pid == 4));
    }

    #[test]
    fn pausing_ranking_and_ending_our_own() {
        let (mut child, pid, born) = helper();
        let now = |pid: u32| all().into_iter().find(|p| p.pid == pid);
        // Windows does it a moment later.
        let becomes = |paused: bool| (0..100).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(20));
            now(pid).unwrap().paused == paused
        });
        pause(pid, born, true).unwrap();
        assert!(becomes(true));
        pause(pid, born, false).unwrap();
        assert!(becomes(false));
        hold_back(pid, born, true).unwrap();
        assert_eq!(rank(pid, born), Some(Rank::Idle));
        hold_back(pid, born, false).unwrap();
        assert_eq!(rank(pid, born), Some(Rank::Normal));
        // Another one that got the same number is never touched.
        assert!(end(pid, born + 1).is_err() && now(pid).is_some());
        end(pid, born).unwrap();
        child.0.wait().unwrap();
        // It may stand in the list of Windows for a moment longer.
        assert!((0..100).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(20));
            now(pid).is_none()
        }));
    }

    #[test]
    fn what_windows_needs_stays() {
        let me = all().into_iter().find(|p| p.pid == std::process::id()).unwrap();
        assert!(end(me.pid, me.born).is_err() && pause(me.pid, me.born, true).is_err());
        assert!(is_needed("csrss.exe", 700) && is_needed("Lsass.exe", 9) && is_needed("dwm.exe", 1244) && !is_needed("notepad.exe", 900));
    }

    #[test]
    fn an_open_door_is_seen() {
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = door.local_addr().unwrap();
        assert!(lines().iter().any(|l| l.pid == std::process::id() && l.here == at && l.there.is_none()));
        let far = std::net::TcpStream::connect(at).unwrap();
        assert!(lines().iter().any(|l| l.here == far.local_addr().unwrap() && l.there == Some(at)));
        let _six = std::net::TcpListener::bind("[::1]:0").map(|d| {
            let at = d.local_addr().unwrap();
            assert!(lines().iter().any(|l| l.here == at));
        });
    }
}
