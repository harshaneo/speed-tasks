//! How much of the PC is in use, with the exact numbers: processor, memory, drives, network and graphics card.

use super::programs::NtQuerySystemInformation;
use super::{Handle, ended, text_at};
use std::sync::mpsc::{Receiver, channel};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;

late! { "pdh.dll":
    fn PdhOpenQueryW(from: *const u16, user: usize, into: *mut Handle) -> u32, or 1;
    fn PdhAddEnglishCounterW(query: Handle, path: *const u16, user: usize, into: *mut Handle) -> u32, or 1;
    fn PdhCollectQueryData(query: Handle) -> u32, or 1;
    fn PdhGetFormattedCounterArrayW(counter: Handle, format: u32, bytes: *mut u32, count: *mut u32, into: *mut c_void) -> u32, or 1;
    fn PdhCloseQuery(query: Handle) -> u32, or 1;
}

#[link(name = "psapi")]
unsafe extern "system" {
    fn GetPerformanceInfo(into: *mut Performance, bytes: u32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetTickCount64() -> u64;
}

#[repr(C)]
#[derive(Default)]
struct Performance {
    bytes: u32,
    committed: usize,
    commit_limit: usize,
    commit_peak: usize,
    total: usize,
    free: usize,
    cache: usize,
    kernel: usize,
    kernel_paged: usize,
    kernel_fixed: usize,
    page: usize,
    handles: u32,
    processes: u32,
    threads: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory {
    pub total: u64,
    pub free: u64,
    pub committed: u64,
    pub commit_limit: u64,
    pub commit_peak: u64,
    /// Kept in case it is needed again. Windows gives it away at once when a program asks for room.
    pub standby: u64,
    pub modified: u64,
    pub untouched: u64,
    pub kernel_paged: u64,
    pub kernel_fixed: u64,
    pub handles: u32,
    pub processes: u32,
    pub threads: u32,
    /// Pages a second that had to be fetched from a drive.
    pub page_reads: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Disk {
    pub name: String,
    /// The part of the time it had something to do, from 0 to 1.
    pub busy: f32,
    pub read: f64,
    pub written: f64,
    /// Seconds one job takes.
    pub wait: f64,
    pub queue: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Net {
    pub name: String,
    pub down: f64,
    pub up: f64,
    /// Bits a second it could do.
    pub speed: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Core {
    pub busy: f32,
    /// Windows put it to sleep.
    pub parked: bool,
}

/// All of it at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gauges {
    pub busy: f32,
    /// The part spent on calls from devices. High numbers here mean a bad driver.
    pub devices: f32,
    pub cores: Vec<Core>,
    /// How fast it runs compared with its own normal speed: 1 is that speed.
    pub speed: Option<f64>,
    pub memory: Memory,
    pub disks: Vec<Disk>,
    pub nets: Vec<Net>,
    /// Graphics card: how busy, and by which kind of work.
    pub graphics: Option<f32>,
    pub engines: Vec<(String, f32)>,
    pub graphics_memory: Option<u64>,
    pub graphics_shared: Option<u64>,
    /// The same for each process.
    pub graphics_by: HashMap<u32, (f32, u64)>,
    /// Milliseconds since Windows started.
    pub up: u64,
}

struct Counters {
    query: Handle,
    all: Vec<Handle>,
}

const PATHS: [&str; 20] = [
    r"\Processor Information(_Total)\% Processor Performance",
    r"\Processor Information(*)\Parking Status",
    r"\PhysicalDisk(*)\% Idle Time",
    r"\PhysicalDisk(*)\Disk Read Bytes/sec",
    r"\PhysicalDisk(*)\Disk Write Bytes/sec",
    r"\PhysicalDisk(*)\Avg. Disk sec/Transfer",
    r"\PhysicalDisk(*)\Current Disk Queue Length",
    r"\Network Interface(*)\Bytes Received/sec",
    r"\Network Interface(*)\Bytes Sent/sec",
    r"\Network Interface(*)\Current Bandwidth",
    r"\GPU Engine(*)\Utilization Percentage",
    r"\GPU Process Memory(*)\Dedicated Usage",
    r"\GPU Adapter Memory(*)\Dedicated Usage",
    r"\GPU Adapter Memory(*)\Shared Usage",
    r"\Memory\Standby Cache Normal Priority Bytes",
    r"\Memory\Standby Cache Reserve Bytes",
    r"\Memory\Standby Cache Core Bytes",
    r"\Memory\Modified Page List Bytes",
    r"\Memory\Free & Zero Page List Bytes",
    r"\Memory\Page Reads/sec",
];

impl Counters {
    fn new() -> Option<Counters> {
        let mut query = null_mut();
        // SAFETY: the place is ours. A counter that this Windows does not have stays empty and is never asked.
        unsafe {
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                return None;
            }
            let all = PATHS.map(|path| {
                let mut counter = null_mut();
                if PdhAddEnglishCounterW(query, ended(path).as_ptr(), 0, &mut counter) == 0 { counter } else { null_mut() }
            }).to_vec();
            PdhCollectQueryData(query);
            Some(Counters { query, all })
        }
    }

    /// Every one of its kind, with its name.
    fn read(&self, n: usize) -> Vec<(String, f64)> {
        #[repr(C)]
        struct Item(*const u16, u32, f64);
        const AS_NUMBER: u32 = 0x200 | 0x8000;
        const MORE: u32 = 0x8000_07D2;
        if self.all[n].is_null() {
            return Vec::new();
        }
        let (mut bytes, mut count) = (0, 0);
        // SAFETY: asked twice, first how much room it needs. The names point into the same space, which starts on eight bytes.
        unsafe {
            if PdhGetFormattedCounterArrayW(self.all[n], AS_NUMBER, &mut bytes, &mut count, null_mut()) != MORE {
                return Vec::new();
            }
            let mut space = vec![0u64; bytes as usize / 8 + 1];
            if PdhGetFormattedCounterArrayW(self.all[n], AS_NUMBER, &mut bytes, &mut count, space.as_mut_ptr().cast()) != 0 {
                return Vec::new();
            }
            std::slice::from_raw_parts(space.as_ptr().cast::<Item>(), count as usize).iter().filter(|i| i.1 <= 1).map(|i| (text_at(i.0), i.2)).collect()
        }
    }

    fn one(&self, n: usize) -> Option<f64> {
        self.read(n).first().map(|v| v.1)
    }
}

impl Drop for Counters {
    fn drop(&mut self) {
        // SAFETY: opened once and closed once, with all counters in it.
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// Reads all gauges again and again. Each answer is about the time since the last one.
pub struct Reader {
    counters: Option<Counters>,
    /// Windows takes more than a second to get them ready. Until then the rest is told without them.
    coming: Option<Receiver<Option<Counters>>>,
    before: Vec<[u64; 5]>,
}

/// Its handles are only used by whoever holds it.
unsafe impl Send for Counters {}

/// For each core: idle, kernel with idle, user, devices.
fn core_times() -> Vec<[u64; 5]> {
    let (mut space, mut needs) = (vec![[0u64; 6]; 256], 0);
    // SAFETY: each core fills 48 bytes, and the space is passed with its true size.
    let result = unsafe { NtQuerySystemInformation(8, space.as_mut_ptr().cast(), (space.len() * 48) as u32, &mut needs) };
    space.truncate(if result >= 0 { needs as usize / 48 } else { 0 });
    space.iter().map(|c| [c[0], c[1], c[2], c[3], c[4]]).collect()
}

/// `pid_1234_luid_0x0_0xD5AB_phys_0_eng_0_engtype_3D`
fn pid_in(name: &str) -> Option<u32> {
    name.strip_prefix("pid_")?.split('_').next()?.parse().ok()
}

/// Everything about which card and which part of it. The kind comes at the end.
fn engine_in(name: &str) -> Option<(&str, &str)> {
    let from = name.find("luid_")?;
    let kind = name.rsplit_once("engtype_").map_or("Other", |k| k.1);
    Some((&name[from..], kind))
}

impl Reader {
    pub fn new() -> Reader {
        let (tell, coming) = channel();
        std::thread::spawn(move || tell.send(Counters::new()));
        Reader { counters: None, coming: Some(coming), before: core_times() }
    }

    /// Waits until everything can be told.
    pub fn ready(mut self) -> Reader {
        self.counters = self.coming.take().and_then(|c| c.recv().ok()).flatten();
        self
    }

    pub fn read(&mut self) -> Gauges {
        if let Some(all) = self.coming.as_ref().and_then(|c| c.try_recv().ok()) {
            (self.counters, self.coming) = (all, None);
        }
        let mut g = Gauges::default();
        let now = core_times();
        let mut sum = [0u64; 3];
        for (a, b) in self.before.iter().zip(&now) {
            let d = |n: usize| b[n].saturating_sub(a[n]);
            let (idle, all, devices) = (d(0), d(1) + d(2), d(3) + d(4));
            let busy = if all == 0 { 0.0 } else { 1.0 - idle.min(all) as f32 / all as f32 };
            g.cores.push(Core { busy, parked: false });
            sum = [sum[0] + idle, sum[1] + all, sum[2] + devices];
        }
        if sum[1] > 0 {
            g.busy = 1.0 - sum[0].min(sum[1]) as f32 / sum[1] as f32;
            g.devices = sum[2].min(sum[1]) as f32 / sum[1] as f32;
        }
        self.before = now;

        let mut p = Performance { bytes: size_of::<Performance>() as u32, ..Performance::default() };
        // SAFETY: the struct has the documented form, and the other call takes nothing.
        unsafe {
            GetPerformanceInfo(&mut p, p.bytes);
            g.up = GetTickCount64();
        }
        let pages = |n: usize| (n * p.page) as u64;
        g.memory = Memory {
            total: pages(p.total), free: pages(p.free), committed: pages(p.committed), commit_limit: pages(p.commit_limit), commit_peak: pages(p.commit_peak),
            kernel_paged: pages(p.kernel_paged), kernel_fixed: pages(p.kernel_fixed), handles: p.handles, processes: p.processes, threads: p.threads, ..Memory::default()
        };
        let Some(c) = &self.counters else { return g };
        // SAFETY: the query is open.
        if unsafe { PdhCollectQueryData(c.query) } != 0 {
            return g;
        }
        g.speed = c.one(0).map(|n| n / 100.0).filter(|n| *n > 0.0);
        // "0,3" is a core of a group of cores; "0,_Total" is a sum.
        let parked = c.read(1).into_iter().filter(|n| !n.0.contains("_Total"));
        for (core, (_, on)) in g.cores.iter_mut().zip(parked) {
            core.parked = on != 0.0;
        }
        let bytes = |n: usize| c.one(n).unwrap_or(0.0) as u64;
        g.memory.standby = bytes(14) + bytes(15) + bytes(16);
        (g.memory.modified, g.memory.untouched, g.memory.page_reads) = (bytes(17), bytes(18), c.one(19).unwrap_or(0.0));

        let table = |n: usize| c.read(n).into_iter().collect::<HashMap<_, _>>();
        let (reads, writes, waits, queues) = (table(3), table(4), table(5), table(6));
        let of = |t: &HashMap<String, f64>, name: &str| t.get(name).copied().unwrap_or(0.0).max(0.0);
        for (name, idle) in c.read(2) {
            if name != "_Total" {
                g.disks.push(Disk { busy: (1.0 - idle / 100.0).clamp(0.0, 1.0) as f32, read: of(&reads, &name), written: of(&writes, &name), wait: of(&waits, &name), queue: of(&queues, &name), name });
            }
        }
        g.disks.sort_by(|a, b| a.name.cmp(&b.name));
        let (up, speed) = (table(8), table(9));
        for (name, down) in c.read(7) {
            g.nets.push(Net { down, up: of(&up, &name), speed: of(&speed, &name), name });
        }
        g.nets.sort_by(|a, b| a.name.cmp(&b.name));

        // Each part of a card works by itself, so the card is as busy as its busiest part.
        let mut parts: HashMap<String, (String, f64)> = HashMap::new();
        let engines = c.read(10);
        g.graphics = (!engines.is_empty()).then_some(0.0);
        let mut by: HashMap<(u32, &str), f64> = HashMap::new();
        for (name, part) in &engines {
            let (Some(pid), Some((engine, kind))) = (pid_in(name), engine_in(name)) else { continue };
            parts.entry(engine.to_string()).or_insert((kind.to_string(), 0.0)).1 += part;
            *by.entry((pid, engine)).or_default() += part;
        }
        for ((pid, _), part) in by {
            let one = g.graphics_by.entry(pid).or_default();
            one.0 = one.0.max((part / 100.0).min(1.0) as f32);
        }
        let mut kinds: HashMap<String, f32> = HashMap::new();
        for (kind, part) in parts.into_values() {
            let part = (part / 100.0).min(1.0) as f32;
            let most = kinds.entry(kind).or_default();
            *most = most.max(part);
            g.graphics = g.graphics.map(|g| g.max(part));
        }
        g.engines = kinds.into_iter().collect();
        g.engines.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, bytes) in c.read(11) {
            if let Some(pid) = pid_in(&name) {
                g.graphics_by.entry(pid).or_default().1 += bytes as u64;
            }
        }
        // The first card is the one with the most in use: Windows lists a made-up one as well.
        let most = |n: usize| c.read(n).into_iter().map(|v| v.1 as u64).max();
        (g.graphics_memory, g.graphics_shared) = (most(12), most(13));
        g
    }
}

impl Default for Reader {
    fn default() -> Self {
        Reader::new().ready()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_engines() {
        let name = "pid_1234_luid_0x00000000_0x0000D5AB_phys_0_eng_0_engtype_3D";
        assert_eq!((pid_in(name), engine_in(name)), (Some(1234), Some(("luid_0x00000000_0x0000D5AB_phys_0_eng_0_engtype_3D", "3D"))));
        assert_eq!((pid_in("_Total"), engine_in("x")), (None, None));
    }

    #[test]
    fn the_numbers_make_sense() {
        let mut reader = Reader::new().ready();
        std::thread::sleep(std::time::Duration::from_millis(400));
        let since = std::time::Instant::now();
        let g = reader.read();
        println!("read in {:?}: {g:#?}", since.elapsed());
        assert_eq!(g.cores.len(), std::thread::available_parallelism().unwrap().get());
        assert!((0.0..=1.0).contains(&g.busy) && g.memory.total > 1 << 30 && g.memory.free < g.memory.total && g.memory.processes > 20);
        assert!(g.memory.committed <= g.memory.commit_limit && g.up > 1000);
    }
}
