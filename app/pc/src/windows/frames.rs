//! Counts frames: Windows itself says each time that a program hands a finished picture to the screen. Nothing is put into
//! the game, so games that look for cheats have nothing to find. Windows only tells this to administrators.

use super::{Guid, Handle, ended};
use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::ptr::null;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

const NAME: &str = "Speed Tasks frames";
static RUNS: AtomicBool = AtomicBool::new(false);
const DXGI: Guid = Guid::new("ca11c036-0102-4a2d-a6ad-f03cfed5d3c9");
#[cfg(debug_assertions)]
#[path = "tryout.rs"]
pub mod tryout;

/// Only in test builds: which events of our own came, and how many.
#[cfg(debug_assertions)]
static KINDS: Mutex<std::collections::BTreeMap<(&str, u16), u32>> = Mutex::new(std::collections::BTreeMap::new());

const D3D9: Guid = Guid::new("783aca0a-790e-4d7f-8451-aa850511c6b9");
const KERNEL: Guid = Guid::new("802ec45a-1e99-4b83-9920-87c98277ba9d");

#[repr(C)]
struct Session {
    bytes: u32,
    provider: u32,
    context: u64,
    time: i64,
    id: Guid,
    clock: u32,
    flags: u32,
    buffer: u32,
    least: u32,
    most: u32,
    file_size: u32,
    mode: u32,
    flush: u32,
    enable: u32,
    age: i32,
    rest: [u32; 6],
    thread: Handle,
    file_at: u32,
    name_at: u32,
    name: [u16; 64],
}

#[repr(C)]
struct Log {
    file: *const u16,
    name: *const u16,
    time: i64,
    read: u32,
    mode: u32,
    event: [u64; 11],
    header: [u64; 35],
    buffer_done: *const c_void,
    size: u32,
    filled: u32,
    lost: u32,
    each: unsafe extern "system" fn(*const Event),
    kernel: u32,
    context: *const c_void,
}

const _: () = assert!(size_of::<Log>() == 448 && size_of::<Event>() == 112 && std::mem::offset_of!(Session, name) == 120);

#[repr(C)]
struct Event {
    size: u16,
    kind: u16,
    flags: u16,
    property: u16,
    thread: u32,
    pid: u32,
    time: i64,
    provider: Guid,
    id: u16,
    version: u8,
    channel: u8,
    level: u8,
    opcode: u8,
    task: u16,
    keyword: u64,
    cost: u64,
    activity: Guid,
    processor: u32,
    extended: u16,
    long: u16,
    more: *const c_void,
    data: *const u8,
    context: *const c_void,
}

#[repr(C)]
struct Filter {
    at: u64,
    bytes: u32,
    kind: u32,
}

#[repr(C)]
struct Enable {
    version: u32,
    property: u32,
    control: u32,
    source: Guid,
    filter: *const Filter,
    count: u32,
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn StartTraceW(into: *mut u64, name: *const u16, about: *mut Session) -> u32;
    fn ControlTraceW(session: u64, name: *const u16, about: *mut Session, what: u32) -> u32;
    fn EnableTraceEx2(session: u64, provider: *const Guid, on: u32, level: u8, any: u64, all: u64, wait: u32, how: *const Enable) -> u32;
    fn OpenTraceW(log: *mut Log) -> u64;
    fn ProcessTrace(logs: *const u64, count: u32, from: *const u64, to: *const u64) -> u32;
    fn CloseTrace(log: u64) -> u32;
}

/// When each frame of each program came, in tenths of a microsecond.
#[derive(Default)]
struct Seen {
    /// What programs say themselves, and what the graphics part of Windows says about them.
    /// Each window of a program counts for itself: two that show 60 are not 120.
    own: HashMap<(u32, u64), VecDeque<i64>>,
    kernel: HashMap<(u32, u64), VecDeque<i64>>,
}

const KEEP: i64 = 60 * 10_000_000;

impl Seen {
    /// `place` is where the pictures go, or 0 if Windows did not say.
    fn add(&mut self, pid: u32, place: u64, time: i64, kernel: bool) {
        let all = if kernel { &mut self.kernel } else { &mut self.own }.entry((pid, place)).or_default();
        // Without a place, several swaps of one picture come within a moment of each other.
        if place == 0 && all.back().is_some_and(|last| time - last < 2_000) {
            return;
        }
        all.push_back(time);
        while all.front().is_some_and(|first| time - first > KEEP) {
            all.pop_front();
        }
    }
}

/// How smooth a game runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pace {
    pub pid: u32,
    /// Frames in the last second.
    pub now: f32,
    /// Over all that was seen, at most a minute.
    pub average: f32,
    /// The average of the slowest hundredth and thousandth. These are what people feel as stutter.
    pub low: Option<f32>,
    pub lowest: Option<f32>,
    /// Milliseconds between the last frames, the oldest first.
    pub times: Vec<f32>,
}

fn pace(pid: u32, all: &VecDeque<i64>, now: i64) -> Option<Pace> {
    const SECOND: i64 = 10_000_000;
    let last = *all.back()?;
    if now - last > 2 * SECOND || all.len() < 3 {
        return None;
    }
    // A long stop is a loading picture or a minimised window. Count only from there on.
    let mut from = 0;
    for n in 1..all.len() {
        if all[n] - all[n - 1] > SECOND {
            from = n;
        }
    }
    let gaps: Vec<f32> = (from + 1..all.len()).map(|n| (all[n] - all[n - 1]) as f32 / 10_000.0).collect();
    let sum: f32 = gaps.iter().sum();
    if gaps.len() < 2 || sum <= 0.0 {
        return None;
    }
    let mut slow = gaps.clone();
    slow.sort_by(|a, b| b.total_cmp(a));
    let worst = |part: usize| {
        let count = slow.len() / part;
        (count > 0).then(|| 1000.0 * count as f32 / slow[..count].iter().sum::<f32>())
    };
    // From the frames themselves, not from how many fell into a second, so that it does not jump by one.
    let (mut frames, mut time) = (0, 0.0);
    for gap in gaps.iter().rev() {
        frames += 1;
        time += gap;
        if time >= 1000.0 {
            break;
        }
    }
    Some(Pace { pid, now: 1000.0 * frames as f32 / time, average: 1000.0 * gaps.len() as f32 / sum, low: worst(100), lowest: worst(1000), times: gaps[gaps.len().saturating_sub(240)..].to_vec() })
}

/// The fastest window of each program.
fn fastest(all: &HashMap<(u32, u64), VecDeque<i64>>, now: i64) -> Vec<Pace> {
    let mut best: HashMap<u32, Pace> = HashMap::new();
    for one in all.iter().filter_map(|((pid, _), times)| pace(*pid, times, now)) {
        if best.get(&one.pid).is_none_or(|b| one.now > b.now) {
            best.insert(one.pid, one);
        }
    }
    best.into_values().collect()
}

/// Windows goes on counting for a program that is gone, until the PC starts again. So this has to be called before the end.
pub fn end() {
    if RUNS.swap(false, Relaxed) {
        // SAFETY: the name ends in 0, and there is room for the answer.
        unsafe { ControlTraceW(0, ended(NAME).as_ptr(), &mut session(), 1) };
    }
}

/// Runs until it is dropped.
pub struct Counter {
    session: u64,
    seen: Arc<Mutex<Seen>>,
    reader: Option<std::thread::JoinHandle<()>>,
    #[cfg(debug_assertions)]
    answers: [u32; 3],
}

fn session() -> Session {
    // SAFETY: numbers and one empty handle: all zeros are fine.
    let mut about: Session = unsafe { std::mem::zeroed() };
    about.bytes = size_of::<Session>() as u32;
    about.flags = 0x20000;
    about.clock = 1;
    about.name_at = std::mem::offset_of!(Session, name) as u32;
    about
}

unsafe extern "system" fn each(event: *const Event) {
    // SAFETY: Windows gives a living event. The context is what was passed when the log was opened, and it lives until the
    // reader has ended.
    unsafe {
        let event = &*event;
        let seen = &*event.context.cast::<Mutex<Seen>>();
        let kernel = event.provider == KERNEL;
        #[cfg(debug_assertions)]
        if event.pid == std::process::id() && let Ok(mut kinds) = KINDS.lock() {
            *kinds.entry((if kernel { "kernel" } else if event.provider == DXGI { "dxgi" } else { "d3d9" }, event.id)).or_default() += 1;
        }
        let is_frame = match event.id {
            42 if event.provider == DXGI => {
                // The second value says how. 1 is only a question whether anybody would see it.
                event.long < 12 || event.data.add(8).cast::<u32>().read_unaligned() & 1 == 0
            }
            1 => event.provider == D3D9,
            184 => kernel,
            _ => false,
        };
        if is_frame && event.pid > 4 && let Ok(mut seen) = seen.lock() {
            // The kernel tells the window after its first number, the others begin with what they draw into.
            let at = if kernel { 4 } else { 0 };
            let place = if event.long >= at + 8 && (!kernel || event.version == 1) { event.data.add(at as usize).cast::<u64>().read_unaligned() } else { 0 };
            seen.add(event.pid, place, event.time, kernel);
        }
    }
}

impl Counter {
    pub fn start() -> Result<Counter, u32> {
        Counter::begin(true)
    }

    fn begin(only_frames: bool) -> Result<Counter, u32> {
        const THERE_ALREADY: u32 = 183;
        const STOP: u32 = 1;
        let name = ended(NAME);
        let (mut number, seen) = (0, Arc::new(Mutex::new(Seen::default())));
        // SAFETY: all structs have the documented form (their sizes are checked above) and live as long as they are needed.
        unsafe {
            let begin = |number: &mut u64| {
                let mut about = session();
                about.mode = 0x100;
                about.flush = 1;
                (about.buffer, about.least, about.most) = (64, 8, 32);
                StartTraceW(number, name.as_ptr(), &mut about)
            };
            let mut result = begin(&mut number);
            if result == THERE_ALREADY {
                // Left behind by an earlier run that was ended from outside.
                ControlTraceW(0, name.as_ptr(), &mut session(), STOP);
                result = begin(&mut number);
            }
            if result != 0 {
                return Err(result);
            }
            RUNS.store(true, Relaxed);
            let answers = [(DXGI, 2u64, 42u16), (D3D9, 2, 1), (KERNEL, 0x800_0000, 184)].map(|(provider, keyword, id)| {
                // Only this one kind of event, so that counting costs next to nothing.
                let ids: [u16; 3] = [1, 1, id];
                let filter = Filter { at: ids.as_ptr() as u64, bytes: 6, kind: 0x8000_0200 };
                let how = Enable { version: 2, property: 0, control: 0, source: Guid::default(), filter: &filter, count: only_frames as u32 };
                EnableTraceEx2(number, &provider, 1, 4, keyword, 0, 0, &how)
            });
            // If all three say no, there is nothing to count.
            if answers.iter().all(|a| *a != 0) {
                ControlTraceW(number, null(), &mut session(), STOP);
                return Err(answers[0]);
            }
            let mut log: Log = Log { file: null(), name: name.as_ptr(), time: 0, read: 0, mode: 0x100 | 0x1000_0000, event: [0; 11], header: [0; 35], buffer_done: null(), size: 0, filled: 0, lost: 0, each, kernel: 0, context: Arc::as_ptr(&seen).cast() };
            let open = OpenTraceW(&mut log);
            if open == u64::MAX {
                let error = super::last_error();
                ControlTraceW(number, null(), &mut session(), STOP);
                return Err(error);
            }
            let held = seen.clone();
            let reader = std::thread::spawn(move || {
                // SAFETY: reads until the session is stopped. `held` keeps what `each` writes to.
                ProcessTrace(&open, 1, null(), null());
                CloseTrace(open);
                drop(held);
            });
            Ok(Counter {
                session: number,
                seen,
                reader: Some(reader),
                #[cfg(debug_assertions)]
                answers,
            })
        }
    }

    /// Every program that shows new pictures now, the fastest first.
    pub fn all(&self) -> Vec<Pace> {
        let now = super::now() as i64;
        let Ok(mut seen) = self.seen.lock() else { return Vec::new() };
        seen.own.retain(|_, times| times.back().is_some_and(|last| now - last < KEEP));
        seen.kernel.retain(|_, times| times.back().is_some_and(|last| now - last < KEEP));
        let mut paces = fastest(&seen.own, now);
        let mut more = fastest(&seen.kernel, now);
        more.retain(|m| !paces.iter().any(|p| p.pid == m.pid));
        paces.extend(more);
        paces.sort_by(|a, b| b.now.total_cmp(&a.now));
        paces
    }

    /// Forgets what came before, to measure one part of a game.
    pub fn again(&self) {
        if let Ok(mut seen) = self.seen.lock() {
            *seen = Seen::default();
        }
    }
}

impl Drop for Counter {
    fn drop(&mut self) {
        // SAFETY: stops the session that we started. After that the reader ends by itself.
        unsafe { ControlTraceW(self.session, null(), &mut session(), 1) };
        RUNS.store(false, Relaxed);
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(gaps: &[i64]) -> VecDeque<i64> {
        gaps.iter().scan(0, |t, g| { *t += g * 10_000; Some(*t) }).collect()
    }

    #[test]
    fn even_and_uneven() {
        let even = at(&[10; 500]);
        let p = pace(1, &even, *even.back().unwrap()).unwrap();
        assert!((p.now - 100.0).abs() < 0.1 && (p.average - 100.0).abs() < 0.1 && (p.low.unwrap() - 100.0).abs() < 0.1 && p.lowest.is_none());
        // Every hundredth frame takes ten times as long: the average hardly shows it, the low does.
        let gaps: Vec<i64> = (0..2000).map(|n| if n % 100 == 50 { 100 } else { 10 }).collect();
        let uneven = at(&gaps);
        let p = pace(1, &uneven, *uneven.back().unwrap()).unwrap();
        assert!(p.average > 90.0 && p.low.unwrap() < 12.0 && p.lowest.unwrap() < 11.0, "{p:?}");
    }

    #[test]
    fn stops_and_silence() {
        let mut gaps = vec![10; 100];
        gaps.push(5000);
        gaps.extend([20; 100]);
        let all = at(&gaps);
        let end = *all.back().unwrap();
        assert!((pace(1, &all, end).unwrap().average - 50.0).abs() < 0.1, "only what came after the stop counts");
        assert_eq!(pace(1, &all, end + 30_000_000), None);
        assert_eq!(pace(1, &at(&[1]), 0), None);
    }

    #[test]
    fn two_swaps_of_one_picture_are_one() {
        let mut seen = Seen::default();
        for n in 0..10 {
            seen.add(9, 0, n * 100_000, false);
            seen.add(9, 0, n * 100_000 + 500, false);
        }
        assert_eq!(seen.own[&(9, 0)].len(), 10);
    }

    #[test]
    fn two_windows_are_not_twice_as_fast() {
        let mut seen = Seen::default();
        for n in 0..400 {
            seen.add(9, 1, n * 100_000, false);
            seen.add(9, 2, n * 100_000 + 40_000, false);
            seen.add(8, 3, n * 1_000, false);
        }
        let of = |pid: u32, now: i64| fastest(&seen.own, now).into_iter().find(|p| p.pid == pid).unwrap().now;
        assert!((of(9, 399 * 100_000) - 100.0).abs() < 0.1);
        assert!((of(8, 399 * 1_000) - 10_000.0).abs() < 20.0, "very fast ones are counted too");
    }

    /// Without administrator rights Windows says no, and that has to come back as it is.
    #[test]
    fn asking_windows() {
        match Counter::start() {
            Ok(counter) => {
                std::thread::sleep(std::time::Duration::from_secs(3));
                println!("{:?}", counter.all().iter().map(|p| (p.pid, p.now, p.average)).collect::<Vec<_>>());
            }
            Err(error) => {
                println!("no: {error}");
                assert!(!super::super::is_admin() && error == 5);
            }
        }
    }
}
