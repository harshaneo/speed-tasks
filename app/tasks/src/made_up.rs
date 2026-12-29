//! A PC that does not exist, for pictures of the app: nothing of the person who takes them is on it. Only in test builds,
//! with SPEED_TEST_MADE_UP set. Nothing real is read then.

use crate::watch::{PAST, Power, Prog, Second, Seen, Snap};
use speed_pc::gauges::{Core, Disk, Gauges, Memory, Net};
use speed_pc::power::{Dial, Maker, Plan, Processor};
use speed_pc::programs::Line;
use speed_pc::safety::Facts;
use speed_pc::services::{Service, Start, State as Runs};
use speed_pc::starts::{Entry, From};
use speed_pc::trust::{Guard, Seal};
use speed_pc::tweaks;
use speed_pc::{Guid, Hive};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

const GB: u64 = 1 << 30;
const MB: u64 = 1 << 20;
const HOUR: u64 = 36_000_000_000;

pub fn on() -> bool {
    std::env::var_os("SPEED_TEST_MADE_UP").is_some()
}

/// A calm wave with a few hills, always the same, from 0 to 1.
fn wave(at: usize, kind: usize) -> f32 {
    let x = at as f32 + kind as f32 * 17.0;
    let hill = |middle: f32, wide: f32| (-((at as f32 - middle) / wide).powi(2)).exp();
    (0.3 + 0.1 * (x * 0.31).sin() + 0.07 * (x * 0.83).sin() + 0.45 * hill(24.0 + kind as f32 * 9.0, 7.0) + 0.3 * hill(70.0, 9.0)).clamp(0.02, 1.0)
}

/// Name, file, maker, title of its window, how many of it, processor, memory in MB, KB a second, graphics.
type Row = (&'static str, &'static str, &'static str, Option<&'static str>, u32, f32, u64, f64, f32);

const ROWS: [Row; 16] = [
    ("Kiln", r"C:\Program Files\Kiln\kiln.exe", "Kiln Studio", Some("teapot.kiln - Kiln"), 1, 21.4, 1480, 2400.0, 6.0),
    ("Little Garden", r"C:\Games\Little Garden\garden.exe", "Slow Snail Games", Some("Little Garden"), 1, 9.8, 1910, 310.0, 31.0),
    ("Harbour", r"C:\Program Files\Harbour\harbour.exe", "Harbour Project", Some("How to repot a fern - Harbour"), 9, 4.6, 1320, 420.0, 3.5),
    ("Tin Drum", r"C:\Program Files\Tin Drum\tindrum.exe", "Tin Drum Audio", Some("Tin Drum"), 1, 1.3, 210, 36.0, 0.0),
    ("Letterbox", r"C:\Program Files\Letterbox\letterbox.exe", "Pigeon Post", Some("Inbox - Letterbox"), 1, 0.4, 265, 12.0, 0.0),
    ("Paper Boat", r"C:\Program Files\Paper Boat\paperboat.exe", "Paper Boat", Some("Shopping list - Paper Boat"), 1, 0.2, 94, 0.0, 0.0),
    ("Cloud Shed", r"C:\Program Files\Cloud Shed\shed.exe", "Cloud Shed", None, 1, 1.1, 142, 880.0, 0.0),
    ("Printer Helper", r"C:\Program Files\Printer Helper\helper.exe", "", None, 1, 0.6, 58, 0.0, 0.0),
    ("Windows Explorer", r"C:\Windows\explorer.exe", "Microsoft Corporation", Some("Pictures"), 1, 0.5, 128, 8.0, 0.4),
    ("Desktop Window Manager", r"C:\Windows\System32\dwm.exe", "Microsoft Corporation", None, 1, 1.6, 88, 0.0, 4.2),
    ("System", "", "Microsoft Corporation", None, 1, 0.7, 1, 64.0, 0.2),
    ("Windows Audio", r"C:\Windows\System32\audiodg.exe", "Microsoft Corporation", None, 1, 0.8, 19, 0.0, 0.0),
    ("Services", r"C:\Windows\System32\services.exe", "Microsoft Corporation", None, 1, 0.1, 11, 0.0, 0.0),
    ("Host for services", r"C:\Windows\System32\svchost.exe", "Microsoft Corporation", None, 22, 0.9, 410, 14.0, 0.0),
    ("Print Spooler", r"C:\Windows\System32\spoolsv.exe", "Microsoft Corporation", None, 1, 0.0, 14, 0.0, 0.0),
    ("Local Security", r"C:\Windows\System32\lsass.exe", "Microsoft Corporation", None, 1, 0.1, 17, 0.0, 0.0),
];

fn progs() -> Vec<Prog> {
    let (mut all, mut pid) = (Vec::new(), 620);
    for (name, path, company, window, count, cpu, memory, disk, graphics) in ROWS {
        for n in 0..count {
            // The first of many does the most.
            let part = if count == 1 { 1.0 } else if n == 0 { 0.4 } else { 0.6 / (count - 1) as f32 };
            pid += 148 + n * 12;
            let own = company != "Microsoft Corporation";
            all.push(Prog {
                pid: if path.is_empty() { 4 } else { pid }, born: speed_pc::now() - HOUR * 3 - u64::from(pid) * 9_000_000, parent: 0,
                file: path.rsplit('\\').next().filter(|f| !f.is_empty()).unwrap_or("System").into(), name: name.into(), company: company.into(), path: path.into(),
                command: if path.is_empty() { String::new() } else { format!("\"{path}\"") }, user: if own { r"MAPLE\Robin".into() } else { r"NT AUTHORITY\SYSTEM".into() },
                admin: !own, critical: path.is_empty() || path.contains("lsass"), cpu: cpu * part, memory: (memory as f32 * part) as u64 * MB, disk: disk * 1024.0 * f64::from(part),
                graphics: graphics * part, graphics_memory: if graphics > 1.0 { (graphics * part * 40.0) as u64 * MB } else { 0 }, threads: 8 + pid % 40, handles: 200 + pid % 900,
                paused: false, window: window.filter(|_| n == 0).map(Into::into), stuck: false,
                seal: Some(if company.is_empty() { Seal::None } else { Seal::Good(company.into()) }), services: Vec::new(),
            });
        }
    }
    all
}

/// Program, address, port and name of the site.
const TALKS: [(&str, &str, u16, &str); 14] = [
    ("Harbour", "185.15.59.224", 443, "plants.example"),
    ("Harbour", "151.101.1.140", 443, "pictures.example"),
    ("Harbour", "104.16.132.229", 443, "news.example"),
    ("Harbour", "129.132.19.216", 443, "library.example"),
    ("Harbour", "133.11.0.1", 443, "maps.example"),
    ("Letterbox", "88.198.24.10", 993, "mail.example"),
    ("Letterbox", "195.148.124.36", 587, "post.example"),
    ("Little Garden", "51.15.0.20", 443, "garden.example"),
    ("Little Garden", "104.16.133.229", 443, "scores.example"),
    ("Tin Drum", "193.0.6.139", 443, "radio.example"),
    ("Tin Drum", "151.101.65.140", 443, "covers.example"),
    ("Cloud Shed", "88.198.24.90", 443, "shed.example"),
    ("Cloud Shed", "51.15.0.77", 443, "copies.example"),
    ("Printer Helper", "88.198.24.77", 80, "ink.example"),
];

pub fn names() -> HashMap<IpAddr, String> {
    TALKS.iter().map(|t| (t.1.parse().unwrap(), t.3.to_string())).collect()
}

fn services() -> Vec<Service> {
    use Start::*;
    let mut all: Vec<Service> = [
        ("BITS", "Background Intelligent Transfer", "Loads files in the background while the network is quiet.", Delayed, false),
        ("BthServ", "Bluetooth Support", "Finds Bluetooth devices and connects to them.", Manual, true),
        ("CloudShed", "Cloud Shed Copies", "Keeps a copy of your folders in the Cloud Shed.", Automatic, true),
        ("Dnscache", "DNS Client", "Remembers the addresses of sites.", Automatic, true),
        ("Audiosrv", "Windows Audio", "Plays the sound of all programs.", Automatic, true),
        ("KilnUpdate", "Kiln Updates", "Looks for new versions of Kiln.", Delayed, true),
        ("MapsBroker", "Downloaded Maps Manager", "Lets apps use downloaded maps.", Delayed, false),
        ("PrinterHelper", "Printer Helper", "Tells you when the ink runs low.", Automatic, true),
        ("Spooler", "Print Spooler", "Sends pages to the printer, one after the other.", Automatic, true),
        ("RpcSs", "Remote Procedure Call (RPC)", "Lets the parts of Windows talk to each other.", Automatic, true),
        ("RemoteRegistry", "Remote Registry", "Lets other PCs change the settings of this one.", Disabled, false),
        ("WSearch", "Windows Search", "Keeps a list of your files so that they are found fast.", Delayed, true),
        ("WbioSrvc", "Windows Biometric", "Lets you sign in with your face or finger.", Manual, false),
        ("wuauserv", "Windows Update", "Finds and installs updates.", Manual, false),
    ].into_iter().enumerate().map(|(n, (name, title, about, start, runs))| Service {
        name: name.into(), title: title.into(), about: about.into(), state: if runs { Runs::Running } else { Runs::Stopped }, start, pid: if runs { 3000 + n as u32 * 60 } else { 0 },
        path: r"C:\Windows\System32\svchost.exe".into(), user: "LocalSystem".into(), can_stop: runs,
    }).collect();
    all.sort_by_key(|s| s.title.to_lowercase());
    all
}

fn starts() -> Vec<Entry> {
    let now = speed_pc::now();
    let me = |s: &str| (From::Line(Hive::Me, false), s.to_string());
    let task = |s: &str| (From::Task, s.to_string());
    [
        ("Harbour", me("Harbour"), true, r"C:\Program Files\Harbour\harbour.exe", "Harbour Project", "When you sign in", true),
        ("Tin Drum", me("Tin Drum"), true, r"C:\Program Files\Tin Drum\tindrum.exe", "Tin Drum Audio", "When you sign in", true),
        ("Cloud Shed", me("Cloud Shed"), true, r"C:\Program Files\Cloud Shed\shed.exe", "Cloud Shed", "When you sign in", true),
        ("Letterbox", me("Letterbox"), false, r"C:\Program Files\Letterbox\letterbox.exe", "Pigeon Post", "When you sign in", true),
        ("Printer Helper", (From::Folder(Hive::Pc), "helper.lnk".into()), true, r"C:\Program Files\Printer Helper\helper.exe", "", "When anybody signs in", true),
        ("Kiln Updates", task(r"\Kiln\Updates"), true, r"C:\Program Files\Kiln\update.exe", "Kiln Studio", "Every day at 11:00", false),
        ("Little Garden Watering", task(r"\Little Garden\Watering"), false, r"C:\Games\Little Garden\water.exe", "Slow Snail Games", "Every hour", false),
        ("Weekly Tidy", task(r"\Tidy\Weekly"), true, r"C:\Windows\System32\cleanmgr.exe", "Microsoft Corporation", "Every Sunday at 9:00", false),
    ].into_iter().map(|(name, (from, id), on, program, author, when, early)| Entry {
        id, name: name.into(), from, on, command: format!("\"{program}\""), program: program.into(), about: String::new(), when: when.into(), early, author: author.into(), hidden: false,
        runs_now: false, last: now - HOUR * 5, next: if early { 0 } else { now + HOUR * 19 }, result: 0,
    }).collect()
}

fn gauges() -> Gauges {
    let busy = [62.0, 48.0, 71.0, 39.0, 55.0, 33.0, 42.0, 28.0];
    Gauges {
        busy: 44.0, devices: 0.6, cores: busy.map(|busy| Core { busy, parked: false }).to_vec(), speed: Some(1.12),
        memory: Memory {
            total: 16 * GB, free: 9 * GB + 300 * MB, committed: 9 * GB, commit_limit: 19 * GB, commit_peak: 11 * GB, standby: 5 * GB, modified: 90 * MB, untouched: 4 * GB,
            kernel_paged: 420 * MB, kernel_fixed: 310 * MB, handles: 61_200, processes: 45, threads: 1_240, page_reads: 3.0,
        },
        disks: vec![Disk { name: "0 C:".into(), busy: 12.0, read: 2.9e6, written: 1.3e6, wait: 0.0004, queue: 0.0 }],
        nets: vec![Net { name: "Wi-Fi".into(), down: 1.9e6, up: 1.4e5, speed: 4.0e8 }],
        graphics: Some(41.0), engines: vec![("3D".into(), 41.0), ("VideoDecode".into(), 6.0)], graphics_memory: Some(2 * GB + 200 * MB), graphics_shared: Some(180 * MB),
        graphics_by: HashMap::new(), up: 3 * 3_600_000 + 24 * 60_000,
    }
}

pub fn seen() -> Seen {
    let progs = progs();
    let of = |name: &str| progs.iter().find(|p| p.name == name).unwrap().pid;
    let lines = TALKS.iter().enumerate().map(|(n, t)| Line {
        pid: of(t.0), udp: false, here: SocketAddr::new("192.0.2.10".parse().unwrap(), 50_000 + n as u16), there: Some(SocketAddr::new(t.1.parse().unwrap(), t.2)),
    }).collect();
    let past = (0..PAST).map(|n| Second {
        cpu: if n + 1 == PAST { 44.0 } else { wave(n, 0) * 100.0 }, memory: 41.0 + wave(n, 1) * 4.0, disk: wave(n, 2) * 40.0, down: wave(n, 3) * 4e6, up: wave(n, 4) * 4e5, graphics: if n + 1 == PAST { 41.0 } else { wave(n, 5) * 80.0 },
    }).collect();
    let plan = |n: u32, name: &str, on: bool| Plan { id: Guid(n, 0, 0, [0; 8]), name: name.into(), on };
    let dials = [(Dial::Awake, 100), (Dial::Slowest, 5), (Dial::Fastest, 100), (Dial::Boost, 2), (Dial::Saving, 50), (Dial::Cooling, 1), (Dial::ScreenOff, 600), (Dial::Sleep, 1800), (Dial::UsbSleep, 1), (Dial::LinkSaving, 1)];
    Seen {
        snap: Arc::new(Snap { gauges: gauges(), progs, services: services(), lines, past, card: None }),
        starts: Some(Arc::new(starts())),
        facts: Some(Arc::new(Facts {
            guards: Some(vec![Guard { name: "Microsoft Defender Antivirus".into(), on: true, fresh: true }]), walls: Some([true; 3]), build: 26_200, edition: "Core".into(), today: [2026, 12, 29],
            asks_first: Some(true), accounts_guarded: Some(true), smart_screen: Some(true), secure_boot: Some(true), remote: Some(false), old_sharing: Some(false), signs_in_alone: false,
            memory_guarded: Some(false), unsigned_starts: Some(vec!["Printer Helper".into()]), broken: Vec::new(), from_temp: Vec::new(),
        })),
        power: Some(Arc::new(Power {
            processor: Some(Processor { name: "Made-up Processor 8".into(), maker: Maker::Other, normal: 3600, unlocked: Some(true), avx2: true }),
            plans: vec![plan(1, "Balanced", true), plan(2, "High performance", false), plan(3, "Power saver", false)], dials: dials.map(|(d, v)| (d, Some(v))).to_vec(), battery: None,
        })),
        tweaks: Arc::new((0..tweaks::ALL.len()).map(|n| if n % 3 == 0 { tweaks::State::On } else { tweaks::State::Off }).collect()),
        ..Seen::default()
    }
}

/// A program's last seconds, around what it does now.
pub fn past_of(p: &Prog, n: usize) -> (f32, u64) {
    (p.cpu * (0.4 + 1.3 * wave(n, p.pid as usize % 5)), (p.memory as f32 * (0.93 + 0.12 * wave(n, 6))) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_real_is_in_it() {
        let me = std::env::var("USERNAME").unwrap_or_default().to_lowercase();
        let pc = std::env::var("COMPUTERNAME").unwrap_or_default().to_lowercase();
        let seen = seen();
        let all = format!("{:?}{:?}{:?}{:?}", seen.snap, seen.starts, seen.facts, names()).to_lowercase();
        assert!(all.contains("little garden"));
        assert!([me, pc].iter().all(|w| w.len() < 4 || !all.contains(w.as_str())));
    }
}
