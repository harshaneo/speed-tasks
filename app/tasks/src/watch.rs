//! Looks at the PC once a second, on threads of its own, so that the window never waits.

use crate::kept;
use speed_pc::amd::{self, Card, CardFacts};
use speed_pc::gauges::{Gauges, Reader};
use speed_pc::power::{self, Dial, Plan, Processor};
use speed_pc::programs::{self, About, Line};
use speed_pc::safety::{self, Facts};
use speed_pc::services::{self, Service};
use speed_pc::starts::{self, Entry};
use speed_pc::trust::{self, Says, Seal};
use speed_pc::tweaks;
use speed_window::Bell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// So many seconds are kept to be drawn.
pub const PAST: usize = 90;

pub type Who = (u32, u64);

#[derive(Clone, Debug, Default)]
pub struct Prog {
    pub pid: u32,
    pub born: u64,
    pub parent: u32,
    /// The name of its file, and what people call it.
    pub file: String,
    pub name: String,
    pub company: String,
    pub path: String,
    pub command: String,
    pub user: String,
    pub admin: bool,
    pub critical: bool,
    /// Percent of the whole processor.
    pub cpu: f32,
    pub memory: u64,
    /// Bytes a second, read and written.
    pub disk: f64,
    pub graphics: f32,
    pub graphics_memory: u64,
    pub threads: u32,
    pub handles: u32,
    pub paused: bool,
    pub window: Option<String>,
    pub stuck: bool,
    /// None: nobody looked yet.
    pub seal: Option<Seal>,
    /// The services in it, by name and title.
    pub services: Vec<(String, String)>,
}

impl Prog {
    pub fn who(&self) -> Who {
        (self.pid, self.born)
    }
}

/// One second of the whole PC.
#[derive(Clone, Copy, Debug, Default)]
pub struct Second {
    pub cpu: f32,
    pub memory: f32,
    /// The busiest drive, in percent.
    pub disk: f32,
    pub down: f32,
    pub up: f32,
    pub graphics: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Snap {
    pub gauges: Gauges,
    pub progs: Vec<Prog>,
    pub services: Vec<Service>,
    pub lines: Vec<Line>,
    pub past: Vec<Second>,
    pub card: Option<amd::Now>,
}

#[derive(Clone, Debug, Default)]
pub struct Power {
    pub processor: Option<Processor>,
    pub plans: Vec<Plan>,
    pub dials: Vec<(Dial, Option<u32>)>,
    pub battery: Option<u8>,
}

impl Power {
    pub fn dial(&self, dial: Dial) -> Option<u32> {
        self.dials.iter().find(|d| d.0 == dial)?.1
    }
}

#[derive(Clone, Default)]
pub struct Seen {
    pub snap: Arc<Snap>,
    pub starts: Option<Arc<Vec<Entry>>>,
    pub facts: Option<Arc<Facts>>,
    pub power: Option<Arc<Power>>,
    pub tweaks: Arc<Vec<tweaks::State>>,
    pub cards: Arc<Vec<CardFacts>>,
    pub card: Option<Arc<(Card, Option<amd::Tune>, Option<amd::Tune>)>>,
    /// Who made the programs that were looked at so far.
    pub known: Arc<HashMap<String, (Says, Option<Seal>)>>,
}

#[derive(Default)]
struct Inside {
    seen: Seen,
    /// Each program's processor and memory, a second each.
    past: HashMap<Who, VecDeque<(f32, u64)>>,
    known: HashMap<String, (Says, Option<Seal>)>,
    /// Programs that still have to be looked at.
    look: Vec<String>,
}

/// What can be asked to be looked at again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum What {
    Starts,
    Facts,
    Power,
    Tweaks,
    Cards,
}

pub struct Watch {
    inside: Mutex<Inside>,
    wake: Condvar,
    now: Condvar,
    hurry: AtomicBool,
    bell: Bell,
}

fn stem(file: &str) -> &str {
    file.strip_suffix(".exe").or_else(|| file.strip_suffix(".EXE")).unwrap_or(file)
}

impl Watch {
    pub fn start(bell: Bell) -> Arc<Watch> {
        let watch = Arc::new(Watch { inside: Mutex::default(), wake: Condvar::new(), now: Condvar::new(), hurry: AtomicBool::new(false), bell });
        #[cfg(debug_assertions)]
        if crate::made_up::on() {
            let mut inside = watch.lock();
            inside.seen = crate::made_up::seen();
            let progs = inside.seen.snap.clone();
            inside.past = progs.progs.iter().map(|p| (p.who(), (0..PAST).map(|n| crate::made_up::past_of(p, n)).collect())).collect();
            drop(inside);
            let bell = watch.bell.clone();
            std::thread::spawn(move || for _ in 0..4 {
                std::thread::sleep(Duration::from_millis(300));
                bell.ring();
            });
            return watch;
        }
        let one = watch.clone();
        std::thread::spawn(move || one.every_second());
        let one = watch.clone();
        std::thread::spawn(move || one.look_at_programs());
        for what in [What::Power, What::Tweaks, What::Facts, What::Cards, What::Starts] {
            watch.look(what);
        }
        watch
    }

    fn lock(&self) -> MutexGuard<'_, Inside> {
        self.inside.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    pub fn seen(&self) -> Seen {
        self.lock().seen.clone()
    }

    pub fn past_of(&self, who: &[Who]) -> Vec<(f32, u64)> {
        let inside = self.lock();
        let mut all = vec![(0.0, 0); PAST];
        for past in who.iter().filter_map(|w| inside.past.get(w)) {
            for (n, p) in past.iter().rev().enumerate() {
                let at = &mut all[PAST - 1 - n];
                *at = (at.0 + p.0, at.1 + p.1);
            }
        }
        all
    }

    /// Something was changed, so the next look comes right away.
    pub fn hurry(&self) {
        self.hurry.store(true, Relaxed);
        self.now.notify_all();
    }

    pub fn look(self: &Arc<Self>, what: What) {
        let me = self.clone();
        std::thread::spawn(move || {
            me.look_now(what);
            me.bell.ring();
        });
    }

    pub fn look_now(&self, what: What) {
        #[cfg(debug_assertions)]
        if crate::made_up::on() {
            return;
        }
        match what {
            What::Starts => {
                let mut all = starts::at_sign_in();
                all.extend(starts::tasks());
                let mut inside = self.lock();
                let new: Vec<String> = all.iter().map(|e| e.program.clone()).filter(|p| p.contains('\\') && !inside.known.contains_key(p)).collect();
                inside.look.splice(0..0, new);
                inside.seen.starts = Some(Arc::new(all));
                self.wake.notify_all();
            }
            What::Facts => {
                let facts = safety::look();
                self.lock().seen.facts = Some(Arc::new(facts));
            }
            What::Power => {
                let known = self.lock().seen.power.as_ref().and_then(|p| p.processor.clone());
                let power = Power { processor: known.or_else(|| Some(power::processor())), plans: power::plans(), dials: Dial::ALL.map(|d| (d, power::dial(d))).to_vec(), battery: power::battery() };
                self.lock().seen.power = Some(Arc::new(power));
            }
            What::Tweaks => {
                let all = tweaks::ALL.iter().map(tweaks::Tweak::state).collect();
                self.lock().seen.tweaks = Arc::new(all);
            }
            What::Cards => {
                let (cards, card) = (amd::cards(), Card::find());
                let card = card.map(|c| {
                    let (now, normal) = (c.tune(false), c.tune(true));
                    Arc::new((c, now, normal))
                });
                let mut inside = self.lock();
                (inside.seen.cards, inside.seen.card) = (Arc::new(cards), card);
            }
        }
    }

    fn every_second(&self) {
        let mut reader = Reader::new();
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        let mut last: HashMap<Who, (u64, u64)> = HashMap::new();
        let mut abouts: HashMap<Who, About> = HashMap::new();
        let (mut services, mut lines, mut past) = (Vec::new(), Vec::new(), VecDeque::<Second>::new());
        let (mut before, mut round) = (Instant::now(), 0u32);
        loop {
            let hurry = self.hurry.swap(false, Relaxed);
            let since = Instant::now();
            let mut gauges = reader.read();
            // From here on every part is in percent.
            for part in [&mut gauges.busy, &mut gauges.devices].into_iter().chain(gauges.cores.iter_mut().map(|c| &mut c.busy)).chain(gauges.disks.iter_mut().map(|d| &mut d.busy)).chain(gauges.engines.iter_mut().map(|e| &mut e.1)).chain(gauges.graphics.iter_mut()) {
                *part *= 100.0;
            }
            let all = programs::all();
            let apart = before.elapsed().as_secs_f64().max(0.05);
            before = since;
            let windows = programs::windows();
            if hurry || round.is_multiple_of(3) {
                services = if hurry || round.is_multiple_of(30) { services::all() } else { services::again(&services) };
                lines = programs::lines();
            }
            abouts.retain(|who, _| all.iter().any(|p| (p.pid, p.born) == *who));
            for p in &all {
                abouts.entry((p.pid, p.born)).or_insert_with(|| programs::about(p.pid, p.born));
            }
            let card = self.lock().seen.card.clone();
            let card = card.map(|c| c.0.now());

            let mut inside = self.lock();
            let mut progs = Vec::with_capacity(all.len());
            for p in all.iter().filter(|p| p.pid != 0) {
                let who = (p.pid, p.born);
                let (work, bytes) = (p.busy, p.read + p.written);
                let old = last.get(&who).copied().unwrap_or((work, bytes));
                let about = &abouts[&who];
                let known = inside.known.get(&about.path);
                let hosted: Vec<(String, String)> = services.iter().filter(|s| s.pid == p.pid).map(|s| (s.name.clone(), s.title.clone())).collect();
                let title = known.map(|k| k.0.title.as_str()).filter(|t| !t.is_empty());
                let name = match hosted.as_slice() {
                    [one] if p.name.eq_ignore_ascii_case("svchost.exe") => one.1.clone(),
                    [one, more @ ..] if p.name.eq_ignore_ascii_case("svchost.exe") => format!("{} and {} more", one.1, more.len()),
                    _ => title.unwrap_or(stem(&p.name)).to_string(),
                };
                let graphics = gauges.graphics_by.get(&p.pid).copied().unwrap_or_default();
                let window = windows.get(&p.pid);
                progs.push(Prog {
                    pid: p.pid, born: p.born, parent: p.parent, name, file: p.name.clone(), company: known.map(|k| k.0.company.clone()).unwrap_or_default(),
                    path: about.path.clone(), command: about.command.clone(), user: about.user.clone(), admin: about.admin, critical: about.critical,
                    cpu: (work.saturating_sub(old.0) as f64 / 1e7 / apart / cores * 100.0).min(100.0) as f32, memory: p.memory, disk: bytes.saturating_sub(old.1) as f64 / apart,
                    graphics: graphics.0 * 100.0, graphics_memory: graphics.1, threads: p.threads, handles: p.handles, paused: p.paused,
                    window: window.map(|w| w.title.clone()), stuck: window.is_some_and(|w| w.stuck), seal: known.and_then(|k| k.1.clone()), services: hosted,
                });
                if !about.path.is_empty() && known.is_none() && !inside.look.contains(&about.path) {
                    // What runs is more important than what might start one day.
                    inside.look.insert(0, about.path.clone());
                }
            }
            last = all.iter().map(|p| ((p.pid, p.born), (p.busy, p.read + p.written))).collect();
            let here: HashSet<Who> = progs.iter().map(Prog::who).collect();
            inside.past.retain(|who, _| here.contains(who));
            let used = gauges.memory.total.saturating_sub(gauges.memory.free) as f32 / gauges.memory.total.max(1) as f32 * 100.0;
            let now = Second {
                cpu: gauges.busy, memory: used, disk: gauges.disks.iter().map(|d| d.busy).fold(0.0, f32::max),
                down: gauges.nets.iter().map(|n| n.down).sum::<f64>() as f32, up: gauges.nets.iter().map(|n| n.up).sum::<f64>() as f32, graphics: gauges.graphics.unwrap_or(0.0),
            };
            // A look in between, after something was changed, is no second of its own.
            if round > 0 && !hurry {
                past.push_back(now);
                for p in &progs {
                    let own = inside.past.entry(p.who()).or_default();
                    own.push_back((p.cpu, p.memory));
                    if own.len() > PAST {
                        own.pop_front();
                    }
                }
                if past.len() > PAST {
                    past.pop_front();
                }
            }
            inside.seen.known = Arc::new(inside.known.clone());
            inside.seen.snap = Arc::new(Snap { gauges, progs, services: services.clone(), lines: lines.clone(), past: past.iter().copied().collect(), card });
            self.wake.notify_all();
            self.bell.ring();
            // The first real numbers come from two looks, so the second one does not wait.
            let wait = Duration::from_millis(if round == 0 { 250 } else { 1000 }).saturating_sub(since.elapsed()).max(Duration::from_millis(100));
            round += 1;
            if round.is_multiple_of(30) {
                drop(inside);
                self.look_now(What::Facts);
                inside = self.lock();
            }
            let _ = self.now.wait_timeout_while(inside, wait, |_| !self.hurry.load(Relaxed));
        }
    }

    /// Finds out who made each program. That takes a while, so each is looked at once.
    fn look_at_programs(&self) {
        trust::prepare(true);
        let mut proven = Proven::load();
        let mut sizes: HashMap<String, u64> = HashMap::new();
        loop {
            let path = {
                let mut inside = self.lock();
                loop {
                    let inner = &mut *inside;
                    inner.look.retain(|p| !matches!(inner.known.get(p), Some((_, Some(_)))));
                    // Names first, they are quick. Then the signatures.
                    if let Some(new) = inner.look.iter().find(|p| !inner.known.contains_key(*p)).or_else(|| inner.look.iter().min_by_key(|p| sizes.get(*p).copied().unwrap_or(0))) {
                        break new.clone();
                    }
                    inside = self.wake.wait(inside).unwrap_or_else(|broken| broken.into_inner());
                }
            };
            let named = self.lock().known.contains_key(&path);
            if named {
                let seal = proven.seal_of(&path, sizes.get(&path).copied().unwrap_or(0));
                if let Some(known) = self.lock().known.get_mut(&path) {
                    known.1 = Some(seal);
                }
            } else {
                // The small ones come first, so that nearly all are known at once.
                sizes.insert(path.clone(), std::fs::metadata(&path).map_or(0, |m| m.len()));
                let says = trust::says(&path);
                self.lock().known.insert(path, (says, None));
            }
        }
    }
}

/// Huge programs that were whole when they were read last. Reading them takes seconds, so it is not done at every start: only
/// if the file looks different from outside, or after a week. Whatever was not good is never kept.
struct Proven(HashMap<String, (String, u64, String)>);

const PROVEN: &str = "Speed Tasks proven.txt";
const HUGE: u64 = 8 << 20;
const WEEK: u64 = 7;

impl Proven {
    fn today() -> u64 {
        speed_pc::now() / 864_000_000_000
    }

    fn load() -> Proven {
        Proven::read(&kept::read(PROVEN).unwrap_or_default(), Proven::today())
    }

    fn read(text: &str, today: u64) -> Proven {
        Proven(text.lines().filter_map(|line| {
            let mut parts = line.split('\t');
            let (path, mark, day, who) = (parts.next()?, parts.next()?, parts.next()?.parse().ok()?, parts.next()?);
            (day <= today && today - day < WEEK && !who.is_empty()).then(|| (path.to_string(), (mark.to_string(), day, who.to_string())))
        }).collect())
    }

    fn text(&self) -> String {
        self.0.iter().map(|(path, (mark, day, who))| format!("{path}\t{mark}\t{day}\t{who}\n")).collect()
    }

    fn seal_of(&mut self, path: &str, size: u64) -> Seal {
        if size < HUGE {
            return trust::seal_of(path);
        }
        let mark = trust::mark_of(path);
        if let (Some(mark), Some((old, day, who))) = (&mark, self.0.get(path)) && old == mark && Proven::today().saturating_sub(*day) < WEEK {
            return Seal::Good(who.clone());
        }
        let seal = trust::seal_of(path);
        self.0.retain(|path, _| std::path::Path::new(path).exists());
        self.0.remove(path);
        // If it changed while it was read, nobody knows which of the two was good.
        if let (Seal::Good(who), Some(mark)) = (&seal, mark) && trust::mark_of(path).as_ref() == Some(&mark) {
            self.0.insert(path.to_string(), (mark, Proven::today(), who.clone()));
        }
        kept::write(PROVEN, &self.text());
        seal
    }
}

/// Facts about the programs, added to those about Windows.
pub fn whole(seen: &Seen) -> Option<Facts> {
    let mut facts = (**seen.facts.as_ref()?).clone();
    let mut unique = HashSet::new();
    for p in seen.snap.progs.iter().filter(|p| unique.insert(p.path.clone())) {
        let path = p.path.to_lowercase();
        match &p.seal {
            Some(Seal::Broken) => facts.broken.push(p.name.clone()),
            Some(Seal::None) if path.contains(r"\temp\") || path.contains(r"\tmp\") => facts.from_temp.push(p.name.clone()),
            _ => (),
        }
    }
    if let Some(starts) = &seen.starts {
        let real: Vec<&Entry> = starts.iter().filter(|e| e.on && e.program.contains('\\')).collect();
        let done = real.iter().all(|e| seen.known.get(&e.program).is_some_and(|k| k.1.is_some()));
        if done {
            let mut all: Vec<String> = real.iter().filter(|e| matches!(seen.known[&e.program].1, Some(Seal::None)) && std::path::Path::new(&e.program).exists()).map(|e| e.name.clone()).collect();
            all.sort();
            all.dedup();
            facts.unsigned_starts = Some(all);
        }
    }
    Some(facts)
}

/// Turns a dial, after writing down how it was.
pub fn remember_dial(dial: Dial, now: Option<u32>) -> bool {
    let (Some(plan), Some(now)) = (power::current(), now) else { return false };
    let (mut before, name) = (kept::power_before(), format!("{plan} {}", dial.word()));
    if before.0.contains_key(&name) {
        return true;
    }
    before.0.insert(name, now.to_string());
    kept::keep_power_before(&before)
}

/// What was turned here in this plan and is still different.
pub fn dials_before() -> Vec<(Dial, u32)> {
    let Some(plan) = power::current() else { return Vec::new() };
    let before = kept::power_before();
    Dial::ALL.into_iter().filter_map(|d| {
        let old = before.get(&format!("{plan} {}", d.word()))?.parse().ok()?;
        (power::dial(d) != Some(old)).then_some((d, old))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proven_ones_are_kept_for_a_week() {
        let text = "C:\\a.exe\tm1\t100\tSomebody, Inc.\nbroken\nC:\\b.exe\tm2\t200\tLater\nC:\\c.exe\tm3\t99\t\n";
        let at = |today| { let mut all: Vec<String> = Proven::read(text, today).0.into_keys().collect(); all.sort(); all };
        assert_eq!(at(106), [r"C:\a.exe"]);
        assert!(at(107).is_empty() && at(99).is_empty(), "a week is over, and nothing comes from tomorrow");
        assert_eq!(Proven::read(&Proven::read(text, 100).text(), 100).0, Proven::read(text, 100).0);
    }
}
