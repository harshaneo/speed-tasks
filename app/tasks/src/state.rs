//! What the window knows and what it can do. Nothing here waits: whatever takes time runs on a thread of its own, and
//! sends its news here.

use crate::draw::number;
use crate::field::Field;
use crate::kept::{self, Run};
use crate::watch::{self, Prog, Seen, Watch, What};
use crate::{Look, Page, say};
use speed_pc::amd::{Card, Tune};
use speed_pc::bench::{self, Tested};
use speed_pc::deeds::Deed;
use speed_pc::draws::{self, Drawn};
use speed_pc::frames::{Counter, Pace};
use speed_pc::hidden::{self, Find};
use speed_pc::overlay::Overlay;
use speed_pc::power::{self, Dial};
use speed_pc::programs::{self, Rank};
use speed_pc::services::{self, Service, Start};
use speed_pc::spies::{self, Use};
use speed_pc::starts::{Entry, From};
use speed_pc::trust::Seal;
use speed_pc::virus::{self, Answer, No};
use speed_pc::whose::{self, List};
use speed_pc::{Hive, gzip, net, number as sha, tweaks};
use speed_window::Bell;
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// What comes back from the threads.
pub enum News {
    Said(String, bool),
    Looking(usize),
    Found(Vec<Find>),
    Uses(Vec<Use>),
    Names(HashMap<IpAddr, String>),
    ListFar(usize, Option<usize>),
    List(Result<Arc<List>, String>),
    Pace(Vec<Pace>),
    CountEnd(u32),
    BenchAt(&'static str, String, Option<f64>),
    Cpu(Option<Tested>),
    Gpu(Option<Drawn>),
    Virus(String, Result<Answer, No>),
    VirusEnd,
    TrialEnd(String, bool),
}

#[derive(Clone)]
pub struct Teller {
    pub inbox: Arc<Mutex<Vec<News>>>,
    pub bell: Bell,
}

impl Teller {
    pub fn send(&self, news: News) {
        self.inbox.lock().unwrap_or_else(|e| e.into_inner()).push(news);
        self.bell.ring();
    }
}

/// What a line of a menu or a button of a question does.
#[derive(Clone, Debug, PartialEq)]
pub enum Todo {
    Nothing,
    Look(Look),
    Do(Deed, String),
    Dial(Dial, u32),
    Fetch,
    VirusAll,
    Try,
    Kinds(bool),
    Act(crate::Act),
    /// Another menu in the same place.
    More(Vec<Item>),
    Copy(String),
    File(String),
    Virus(String),
    Open(String),
    /// Something with the words in the field that was pressed.
    Type(crate::Act, u16),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub words: String,
    pub sign: Option<crate::drawings::Drawing>,
    pub on: bool,
    /// With a line above it.
    pub apart: bool,
    pub todo: Todo,
}

pub struct Menu {
    pub at: (f32, f32),
    /// How tall the button is that it hangs below. Nothing if it hangs on the mouse.
    pub below: f32,
    pub items: Vec<Item>,
    pub on: Option<usize>,
    pub since: Instant,
}

/// A question that has to be answered first.
pub struct Ask {
    pub title: String,
    pub words: String,
    pub choices: Vec<(String, Todo)>,
    pub on: usize,
}

/// How far fetching the list of companies is.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Owners {
    #[default]
    No,
    Fetching(usize, Option<usize>),
    Reading,
    Here,
    Failed(String),
}

pub struct Trial {
    pub since: Instant,
    /// 0: nobody said anything yet. 1: keep it. 2: back to how it was.
    pub answer: Arc<AtomicU8>,
}

pub const TRIAL: Duration = Duration::from_secs(20);
const TOO_HOT: f32 = 95.0;

#[derive(Default)]
pub struct BenchAt {
    pub what: &'static str,
    pub at: String,
    pub seconds: Vec<f64>,
    pub since: Option<Instant>,
    pub stop: Arc<AtomicBool>,
}

pub struct State {
    pub watch: Arc<Watch>,
    pub tell: Teller,
    pub seen: Seen,
    pub admin: bool,
    pub page: Page,
    pub back: Vec<Page>,
    pub ahead: Vec<Page>,
    pub find: Field,
    pub key: Field,
    pub wishes: kept::Lines,
    pub news: Option<(String, bool, Instant)>,
    pub menu: Option<Menu>,
    pub ask: Option<Ask>,

    pub sort: u8,
    pub tree: bool,
    pub open: HashSet<u64>,
    /// The order the programs stand in, so that nothing runs away from under the mouse.
    pub order: HashMap<u64, usize>,
    pub hold: bool,
    pub prog: Option<u64>,
    pub service: Option<u64>,
    pub start: Option<u64>,
    pub tweak: Option<usize>,
    pub knot: Option<(u8, u64)>,
    /// Which part of the services and of the starts is shown.
    pub which: [u8; 2],

    pub names: HashMap<IpAddr, String>,
    pub names_at: Option<Instant>,
    pub owners: Owners,
    pub list: Arc<List>,

    pub looking: Option<usize>,
    pub finds: Option<Arc<Vec<Find>>>,
    pub uses: Arc<Vec<Use>>,
    pub answers: HashMap<String, Result<Answer, No>>,
    pub virus_left: Option<(usize, usize)>,
    pub virus_stop: Arc<AtomicBool>,
    pub has_key: bool,

    pub paces: Vec<Pace>,
    pub count: Option<Arc<AtomicBool>>,
    pub count_error: Option<u32>,
    pub plate: Arc<AtomicBool>,

    pub bench: Option<BenchAt>,
    pub cpu: Option<Tested>,
    pub gpu: Option<Drawn>,
    pub runs: Vec<Run>,

    pub tune: Option<Tune>,
    pub trial: Option<Trial>,
    pub guard: Option<Arc<AtomicU8>>,
}

/// Which of the lists on the page can be narrowed by typing.
pub fn has_list(page: Page) -> bool {
    matches!(page, Page::Programs | Page::Services | Page::Starts | Page::Network | Page::Privacy | Page::Games)
}

pub fn group_of(p: &Prog) -> u64 {
    number(("group", &p.path, &p.name))
}
pub fn one_of(p: &Prog) -> u64 {
    number(("one", p.who()))
}
pub fn id_of(e: &Entry) -> u64 {
    number(("start", format!("{:?}", e.from), &e.id))
}
pub fn service_id(name: &str) -> u64 {
    number(("service", name))
}

impl State {
    pub fn new(bell: Bell, page: Page) -> State {
        let watch = Watch::start(bell);
        let tell = Teller { inbox: Arc::default(), bell };
        let mut state = State {
            watch, tell, seen: Seen::default(), admin: speed_pc::is_admin(), page, back: Vec::new(), ahead: Vec::new(), find: Field::default(), key: Field::secret(), wishes: kept::wishes(), news: None, menu: None, ask: None,
            sort: 1, tree: false, open: HashSet::new(), order: HashMap::new(), hold: false, prog: None, service: None, start: None, tweak: None, knot: None, which: [0, 0],
            names: HashMap::new(), names_at: None, owners: Owners::No, list: Arc::default(), looking: None, finds: None, uses: Arc::default(), answers: HashMap::new(), virus_left: None, virus_stop: Arc::default(), has_key: false,
            paces: Vec::new(), count: None, count_error: None, plate: Arc::default(), bench: None, cpu: None, gpu: None, runs: kept::tests(), tune: None, trial: None, guard: None,
        };
        state.has_key = state.wishes.get("virustotal").is_some();
        state.arrive();
        state
    }

    pub fn say(&mut self, words: &str, good: bool) {
        self.news = Some((words.into(), good, Instant::now()));
    }

    fn background(&self, work: impl FnOnce(&Teller) + Send + 'static) {
        let tell = self.tell.clone();
        std::thread::spawn(move || work(&tell));
    }

    pub fn go(&mut self, page: Page) {
        if page != self.page {
            self.back.push(self.page);
            self.ahead.clear();
            self.turn_to(page);
        }
    }

    pub fn turn_to(&mut self, page: Page) {
        self.page = page;
        self.find = Field::default();
        self.arrive();
    }

    /// What a page needs that nobody looks at all the time.
    fn arrive(&mut self) {
        match self.page {
            Page::Network => {
                self.look_up_names();
                if self.owners == Owners::No {
                    self.read_owners();
                }
            }
            Page::Hidden => {
                if self.finds.is_none() {
                    self.look_for_hidden();
                } else {
                    self.look_for_uses();
                }
            }
            Page::Starts => self.watch.look(What::Starts),
            Page::Power => self.watch.look(What::Power),
            Page::Privacy | Page::Games => self.watch.look(What::Tweaks),
            Page::Safety => self.watch.look(What::Facts),
            _ => (),
        }
    }

    // ---------- Programs ----------

    /// Everything that is meant by what was picked: one program, or all of the same name.
    pub fn progs_of(&self, key: u64) -> Vec<&Prog> {
        self.seen.snap.progs.iter().filter(|p| group_of(p) == key || one_of(p) == key).collect()
    }

    pub fn picked(&self) -> Vec<&Prog> {
        self.prog.map(|key| self.progs_of(key)).unwrap_or_default()
    }

    /// Everything that was started by these, and by what they started.
    pub fn children_of(&self, of: &[(u32, u64)]) -> Vec<(u32, u64)> {
        let mut all = of.to_vec();
        let mut n = 0;
        while n < all.len() {
            let parent = all[n];
            for p in &self.seen.snap.progs {
                // A number can be given again, so whoever is older than its parent has another one.
                if p.parent == parent.0 && p.born >= parent.1 && !all.contains(&p.who()) {
                    all.push(p.who());
                }
            }
            n += 1;
        }
        all.split_off(of.len())
    }

    pub fn is_needed(p: &Prog) -> bool {
        p.critical || p.pid == 4 || programs::is_needed(&p.file, p.pid)
    }

    /// Puts the groups in order again, unless the mouse is on them.
    pub fn arrange(&mut self) {
        let mut sums: HashMap<u64, (String, [f64; 4])> = HashMap::new();
        for p in &self.seen.snap.progs {
            let one = sums.entry(group_of(p)).or_insert_with(|| (p.name.to_lowercase(), [0.0; 4]));
            for (at, n) in one.1.iter_mut().zip([p.cpu as f64, p.memory as f64, p.disk, p.graphics as f64]) {
                *at += n;
            }
        }
        if self.hold && !self.order.is_empty() {
            let mut next = self.order.len();
            for key in sums.keys() {
                self.order.entry(*key).or_insert_with(|| {
                    next += 1;
                    next
                });
            }
            return;
        }
        let mut all: Vec<_> = sums.into_iter().collect();
        let by = self.sort;
        all.sort_by(|(_, a), (_, b)| {
            let amount = if by == 0 { std::cmp::Ordering::Equal } else { b.1[by as usize - 1].total_cmp(&a.1[by as usize - 1]) };
            // Almost nothing is nothing: such ones stay by size, or they would swap all the time.
            amount.then(if by == 0 { std::cmp::Ordering::Equal } else { b.1[1].total_cmp(&a.1[1]) }).then_with(|| a.0.cmp(&b.0))
        });
        self.order = all.into_iter().enumerate().map(|(n, (key, _))| (key, n)).collect();
    }

    pub fn deed(&mut self, deed: Deed, said: String) {
        let watch = self.watch.clone();
        self.background(move |tell| {
            let look = |deed: &Deed| match deed {
                Deed::Switch(..) | Deed::RunTask(_) | Deed::StopTask(_) => Some(What::Starts),
                Deed::Tweak(..) => Some(What::Tweaks),
                Deed::Plan(_) | Deed::Turn(..) => Some(What::Power),
                _ => None,
            };
            let what = match &deed { Deed::All(all) => all.first().and_then(look), one => look(one) };
            let result = deed.carry_out();
            watch.hurry();
            if let Some(what) = what {
                watch.look_now(what);
            }
            tell.send(match result {
                Ok(()) => News::Said(said, true),
                // Windows asked, and the person said no.
                Err(1223) => News::Said("Nothing was changed.".into(), true),
                Err(error) => News::Said(format!("That did not work. {}", speed_pc::why(error)), false),
            });
        });
    }

    pub fn close_kindly(&mut self) {
        let all: Vec<_> = self.picked().iter().filter(|p| p.window.is_some()).map(|p| (p.who(), p.name.clone())).collect();
        let Some(name) = all.first().map(|a| a.1.clone()) else { return };
        let watch = self.watch.clone();
        self.background(move |tell| {
            for (who, _) in &all {
                let _ = programs::ask_to_close(who.0, who.1);
            }
            std::thread::sleep(Duration::from_millis(1500));
            watch.hurry();
            let left = programs::all().iter().any(|p| all.iter().any(|(who, _)| *who == (p.pid, p.born)));
            tell.send(News::Said(if left { format!("{name} was asked to close. It may ask you something first.") } else { format!("{name} is closed.") }, true));
        });
    }

    pub fn ask_to_stop(&mut self) {
        let all: Vec<Prog> = self.picked().into_iter().filter(|p| !State::is_needed(p)).cloned().collect();
        let Some(first) = all.first() else {
            return self.say("Windows needs this one, so it stays.", false);
        };
        let whos: Vec<_> = all.iter().map(Prog::who).collect();
        let children: Vec<_> = self.children_of(&whos).into_iter().filter(|who| self.seen.snap.progs.iter().any(|p| p.who() == *who && !State::is_needed(p))).collect();
        let name = first.name.clone();
        let how_many = if all.len() > 1 { format!("All {} of it are stopped. ", all.len()) } else { String::new() };
        let lost = if first.services.is_empty() { "What is not saved in it is lost." } else { "A service lives in it. Stop the service instead if you can, that is kinder." };
        let mut choices = vec![("Stop it".to_string(), Todo::Do(Deed::End(whos.clone()), format!("{name} was stopped.")))];
        if !children.is_empty() {
            choices.push((format!("Also what it started ({})", children.len()), Todo::Do(Deed::End([whos, children].concat()), format!("{name} was stopped, with everything it started."))));
        }
        choices.push(("Leave it".into(), Todo::Nothing));
        self.question(format!("Stop {name}?"), format!("{how_many}{lost}"), choices);
    }

    pub fn question(&mut self, title: String, words: String, choices: Vec<(String, Todo)>) {
        self.menu = None;
        // The keys start on the way out, so nobody says yes by accident.
        let on = choices.len() - 1;
        self.ask = Some(Ask { title, words, choices, on });
    }

    pub fn pause(&mut self) {
        let all: Vec<_> = self.picked().into_iter().filter(|p| !State::is_needed(p)).map(|p| (p.who(), p.paused, p.name.clone())).collect();
        let Some((_, paused, name)) = all.first().cloned() else {
            return self.say("Windows needs this one, so it goes on.", false);
        };
        let deeds = all.iter().map(|((pid, born), ..)| Deed::Pause(*pid, *born, !paused)).collect();
        self.deed(Deed::All(deeds), if paused { format!("{name} goes on.") } else { format!("{name} stands still until you let it go on.") });
    }

    pub fn rank_menu(&self) -> Vec<Item> {
        let all: Vec<_> = self.picked().iter().filter(|p| !State::is_needed(p)).map(|p| (p.who(), p.name.clone())).collect();
        let Some((who, name)) = all.first().cloned() else { return Vec::new() };
        let now = programs::rank(who.0, who.1);
        let each = |f: &dyn Fn(u32, u64) -> Deed| Deed::All(all.iter().map(|((p, b), _)| f(*p, *b)).collect());
        let mut items: Vec<Item> = Rank::ALL.into_iter().rev().map(|r| Item { words: r.name().into(), sign: Some(crate::drawings::sign::RANKS[r as usize]), on: now == Some(r), apart: false, todo: Todo::Do(each(&|p, b| Deed::Rank(p, b, r)), format!("{name}: {}.", r.name().to_lowercase())) }).collect();
        items.push(Item { words: "Save power with it".into(), sign: Some(crate::drawings::sign::GREENER), on: false, apart: false, todo: Todo::Do(each(&|p, b| Deed::HoldBack(p, b, true)), format!("{name} runs slowly and saves power.")) });
        items.push(Item { words: "Full speed again".into(), sign: Some(crate::drawings::sign::FAST), on: false, apart: false, todo: Todo::Do(each(&|p, b| Deed::HoldBack(p, b, false)), format!("{name} runs at full speed.")) });
        items
    }

    // ---------- Services ----------

    pub fn service_of(&self, key: u64) -> Option<&Service> {
        self.seen.snap.services.iter().find(|s| service_id(&s.name) == key)
    }

    pub fn switch_service(&mut self, key: u64, on: bool) {
        let Some(service) = self.service_of(key).cloned() else { return };
        if on {
            return self.deed(Deed::StartService(service.name), format!("{} is running.", service.title));
        }
        if services::is_needed(&service.name) {
            return self.say(&format!("Windows cannot do without {}, so it stays.", service.title), false);
        }
        let leaning = services::leaning_on(&service.name);
        let said = format!("{} was stopped.", service.title);
        if leaning.is_empty() {
            self.deed(Deed::StopService(service.name), said);
        } else {
            let titles: Vec<String> = leaning.iter().map(|n| self.seen.snap.services.iter().find(|s| s.name == *n).map_or(n.clone(), |s| s.title.clone())).collect();
            self.question(format!("Stop {}?", service.title), format!("These need it and stop as well: {}.", titles.join(", ")), vec![("Stop all of them".into(), Todo::Do(Deed::StopService(service.name), said)), ("Leave it".into(), Todo::Nothing)]);
        }
    }

    pub fn start_menu(&self, key: u64) -> Vec<Item> {
        let Some(service) = self.service_of(key) else { return Vec::new() };
        Start::ALL.into_iter().map(|how| Item { words: how.name().into(), sign: Some(match how { Start::Automatic => crate::drawings::sign::START, Start::Delayed => crate::drawings::sign::CLOCK, Start::Manual => crate::drawings::sign::BELL, Start::Disabled => crate::drawings::sign::STOP }), on: service.start == how, apart: false, todo: Todo::Do(Deed::ServiceStart(service.name.clone(), how), format!("{}: {}.", service.title, how.name().to_lowercase())) }).collect()
    }

    // ---------- Starts by itself ----------

    pub fn entry_of(&self, key: u64) -> Option<&Entry> {
        self.seen.starts.as_ref()?.iter().find(|e| id_of(e) == key)
    }

    pub fn switch_start(&mut self, key: u64) {
        let Some(entry) = self.entry_of(key).cloned() else { return };
        let on = !entry.on;
        let said = if on { format!("{} starts by itself again.", entry.name) } else { format!("{} does not start by itself any more.", entry.name) };
        self.deed(Deed::Switch(entry.from, entry.id, on), said);
    }

    // ---------- Settings of Windows ----------

    pub fn turn_tweaks(&mut self, which: &[usize], on: bool) {
        let all: Vec<_> = which.iter().map(|&n| &tweaks::ALL[n]).collect();
        let mut before = kept::before();
        all.iter().for_each(|t| before.keep(t));
        // Without a way back nothing is changed.
        if !kept::keep_before(&before) {
            return self.say("How it was could not be written down, so nothing was changed.", false);
        }
        let said = match all.as_slice() {
            [one] => format!("{}: {}.", one.title, match (on, one.needs) { (false, tweaks::Needs::Nothing) => "off", (true, tweaks::Needs::Nothing) => "on", (_, tweaks::Needs::SignOut) => "counts after you sign in again", _ => "counts after a restart" }),
            all => format!("{} changed. Some count after a restart.", say::many(all.len(), "setting")),
        };
        let (mut deeds, mut wrong) = (Vec::new(), None);
        for t in all {
            let values = before.values(t, on);
            wrong = wrong.or(tweaks::apply(t, Hive::Me, &values).err());
            if t.needs_admin() {
                deeds.push(Deed::Tweak(t.id.into(), values));
            }
        }
        if let Some(error) = wrong {
            self.watch.look(What::Tweaks);
            return self.say(&format!("That did not work. {}", speed_pc::why(error)), false);
        }
        if deeds.is_empty() {
            self.watch.look(What::Tweaks);
            return self.say(&said, true);
        }
        self.deed(Deed::All(deeds), said);
    }

    /// The settings of a kind that suit everybody and are not on yet.
    pub fn good_ones(&self, kind: tweaks::Kind) -> Vec<usize> {
        let build = self.seen.facts.as_ref().map_or(0, |f| f.build);
        tweaks::ALL.iter().enumerate().filter(|(n, t)| t.kind == kind && t.fit == tweaks::Fit::Good && t.since <= build && self.seen.tweaks.get(*n).is_some_and(|s| *s != tweaks::State::On)).map(|t| t.0).collect()
    }

    // ---------- Power ----------

    pub fn turn_dial(&mut self, dial: Dial, value: u32) {
        let now = self.seen.power.as_ref().and_then(|p| p.dial(dial));
        if !dial.accepts(value) || !watch::remember_dial(dial, now) {
            return self.say("How it was could not be written down, so nothing was changed.", false);
        }
        self.deed(Deed::Turn(dial, value), "Done. It counts right away.".into());
    }

    pub fn power_back(&mut self) {
        let before = watch::dials_before();
        if before.is_empty() {
            return self.say("Everything is as it was.", true);
        }
        self.deed(Deed::All(before.into_iter().map(|(d, v)| Deed::Turn(d, v)).collect()), "Everything is as it was before.".into());
    }

    pub fn fastest_plan(&mut self) {
        let watch = self.watch.clone();
        self.background(move |tell| {
            let result = power::add_fastest_plan().and_then(power::use_plan);
            watch.look_now(What::Power);
            tell.send(match result { Ok(()) => News::Said("The fastest plan is on.".into(), true), Err(e) => News::Said(format!("That did not work. {}", speed_pc::why(e)), false) });
        });
    }

    // ---------- The graphics card ----------

    pub fn card(&self) -> Option<(&Card, Option<Tune>, Option<Tune>)> {
        self.seen.card.as_ref().map(|c| (&c.0, c.1, c.2))
    }

    /// Sets the card, and takes it back after 20 seconds unless somebody says that all is well.
    pub fn try_tune(&mut self) {
        let Some(card) = self.seen.card.clone() else { return };
        let Some(tune) = self.tune.and_then(|t| card.0.allowed(t)) else { return self.say("The card does not take these numbers.", false) };
        if let Some(old) = self.guard.take() {
            old.store(3, Relaxed);
        }
        let answer = Arc::new(AtomicU8::new(0));
        self.trial = Some(Trial { since: Instant::now(), answer: answer.clone() });
        self.guard = Some(answer.clone());
        let watch = self.watch.clone();
        self.background(move |tell| {
            let (card, old) = (&card.0, card.1);
            let back = || old.map_or_else(|| card.reset(), |old| card.set(old).or_else(|_| card.reset()));
            let end = |words: String, good| {
                watch.look_now(What::Cards);
                tell.send(News::TrialEnd(words, good));
            };
            if let Err(error) = card.set(tune) {
                let _ = card.reset();
                return end(format!("The driver did not take it, so the card runs as it was made. {}", speed_pc::why(error)), false);
            }
            let since = Instant::now();
            loop {
                std::thread::sleep(Duration::from_millis(250));
                let said = answer.load(Relaxed);
                if said == 3 {
                    return;
                }
                if card.now().heat.is_some_and(|h| h >= TOO_HOT) {
                    let _ = card.reset();
                    return end(format!("The card got {TOO_HOT:.0} °C hot, so it runs as it was made again."), false);
                }
                if said == 2 || said == 0 && since.elapsed() > TRIAL {
                    let _ = back();
                    return end("The card runs as before.".into(), true);
                }
            }
        });
    }

    pub fn answer_trial(&mut self, keep: bool) {
        if let Some(trial) = self.trial.take() {
            trial.answer.store(if keep { 1 } else { 2 }, Relaxed);
            if keep {
                self.watch.look(What::Cards);
                self.say("Kept until the next restart. If it gets too hot, it goes back by itself while this window is open.", true);
            }
        }
    }

    pub fn card_normal(&mut self) {
        let Some(card) = self.seen.card.clone() else { return };
        if let Some(old) = self.guard.take() {
            old.store(3, Relaxed);
        }
        self.trial = None;
        self.tune = None;
        let watch = self.watch.clone();
        self.background(move |tell| {
            let result = card.0.reset();
            watch.look_now(What::Cards);
            tell.send(match result { Ok(()) => News::Said("The card runs as it was made.".into(), true), Err(e) => News::Said(format!("That did not work. {}", speed_pc::why(e)), false) });
        });
    }

    // ---------- Tests ----------

    fn begin(&mut self, what: &'static str) -> Arc<AtomicBool> {
        let bench = BenchAt { what, since: Some(Instant::now()), ..BenchAt::default() };
        let stop = bench.stop.clone();
        self.bench = Some(bench);
        stop
    }

    pub fn test_cpu(&mut self) {
        let stop = self.begin("cpu");
        self.background(move |tell| {
            let result = bench::test(Duration::from_secs(15), &stop, |at, second| tell.send(News::BenchAt("cpu", at.into(), second)));
            tell.send(News::Cpu(result));
        });
    }

    pub fn test_gpu(&mut self) {
        let stop = self.begin("gpu");
        self.background(move |tell| {
            tell.send(News::BenchAt("gpu", "Getting the card ready".into(), None));
            let result = draws::test(None, Duration::from_secs(15), |second| {
                tell.send(News::BenchAt("gpu", "The card computes".into(), Some(second)));
                !stop.load(Relaxed)
            });
            tell.send(News::Gpu(result.filter(|_| !stop.load(Relaxed))));
        });
    }

    // ---------- Frames ----------

    pub fn count_frames(&mut self) {
        if let Some(stop) = self.count.take() {
            stop.store(true, Relaxed);
            self.paces.clear();
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.count = Some(stop.clone());
        self.count_error = None;
        let plate = self.plate.clone();
        self.background(move |tell| {
            let counter = match Counter::start() {
                Ok(counter) => counter,
                Err(error) => return tell.send(News::CountEnd(error)),
            };
            // Windows draws the whole screen with this one. It is no game, and would always be there.
            let screen: Vec<u32> = programs::all().iter().filter(|p| p.name.eq_ignore_ascii_case("dwm.exe")).map(|p| p.pid).collect();
            let mut shown: Option<Overlay> = None;
            while !stop.load(Relaxed) {
                std::thread::sleep(Duration::from_millis(400));
                let mut all = counter.all();
                all.retain(|p| !screen.contains(&p.pid));
                if plate.load(Relaxed) {
                    let front = programs::in_front();
                    let pace = all.iter().find(|p| p.pid == front).or(all.iter().max_by(|a, b| a.now.total_cmp(&b.now)));
                    if shown.is_none() {
                        shown = Overlay::show();
                    }
                    if let (Some(shown), Some(p)) = (&shown, pace) {
                        shown.say(format!("{:.0}", p.now), format!("average {:.0}   1 % low {}", p.average, p.low.map_or("–".into(), |l| format!("{l:.0}"))));
                    }
                } else {
                    shown = None;
                }
                tell.send(News::Pace(all));
            }
        });
    }

    // ---------- Network ----------

    pub fn look_up_names(&mut self) {
        self.names_at = Some(Instant::now());
        #[cfg(debug_assertions)]
        if crate::made_up::on() {
            self.names = crate::made_up::names();
            return;
        }
        self.background(|tell| tell.send(News::Names(net::names())));
    }

    /// The list that says which company owns an address, if it is on this PC.
    fn read_owners(&mut self) {
        let Some(at) = kept::path_of(OWNERS).filter(|p| p.exists()) else { return };
        self.owners = Owners::Reading;
        self.background(move |tell| tell.send(News::List(std::fs::read(at).map_err(|e| e.to_string()).and_then(|b| read_list(&b)))));
    }

    pub fn fetch_owners(&mut self) {
        self.owners = Owners::Fetching(0, None);
        self.background(|tell| {
            let mut last = Instant::now();
            let got = net::fetch(whose::HOST, whose::PATH, "", 64 << 20, |far, of| {
                if last.elapsed() > Duration::from_millis(100) {
                    last = Instant::now();
                    tell.send(News::ListFar(far, of));
                }
                true
            });
            let list = match got {
                Ok((200, bytes)) => read_list(&bytes).and_then(|list| kept::write_bytes(OWNERS, &bytes).then_some(list).ok_or_else(|| "It could not be saved.".to_string())),
                Ok((status, _)) => Err(format!("The website answered with {status}.")),
                Err(error) => Err(speed_pc::why(error)),
            };
            tell.send(News::List(list));
        });
    }

    // ---------- Hidden and spying ----------

    pub fn look_for_hidden(&mut self) {
        if self.looking.is_some() {
            return;
        }
        #[cfg(debug_assertions)]
        if crate::made_up::on() {
            return;
        }
        self.looking = Some(0);
        self.look_for_uses();
        self.background(|tell| {
            speed_pc::trust::prepare(false);
            let finds = hidden::look(|n| {
                tell.send(News::Looking(n));
                true
            });
            tell.send(News::Found(finds.unwrap_or_default()));
        });
    }

    pub fn look_for_uses(&self) {
        #[cfg(debug_assertions)]
        if crate::made_up::on() {
            return;
        }
        self.background(|tell| tell.send(News::Uses(spies::uses())));
    }

    /// The programs that run and are odd in more than one way, the oddest first.
    pub fn odd_ones(&self) -> Vec<(&Prog, u32, Vec<&'static str>)> {
        let mut paths = HashSet::new();
        let starts: HashSet<String> = self.seen.starts.iter().flat_map(|s| s.iter()).filter(|e| e.on).map(|e| e.program.to_lowercase()).collect();
        let own = std::env::current_exe().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mut all: Vec<_> = self.seen.snap.progs.iter().filter(|p| p.path.to_lowercase() != own && paths.insert(p.path.to_lowercase())).filter_map(|p| {
            let seal = p.seal.as_ref();
            let talks = self.seen.snap.lines.iter().any(|l| l.pid == p.pid && l.there.is_some_and(|t| !whose::is_near(t.ip())));
            let (points, why) = spies::odd(spies::Shape { file: &p.file, path: &p.path, signed: seal.map(|s| !matches!(s, Seal::None | Seal::Broken)), broken: seal == Some(&Seal::Broken), window: p.window.is_some(), starts_alone: starts.contains(&p.path.to_lowercase()), talks, admin: p.admin });
            (points >= 5).then_some((p, points, why))
        }).collect();
        all.sort_by_key(|a| std::cmp::Reverse(a.1));
        all
    }

    // ---------- VirusTotal ----------

    /// Opens what VirusTotal knows about a file. Only its number is sent, never the file.
    pub fn open_virus(&mut self, path: String) {
        self.background(move |tell| match sha::of_file(&path) {
            Ok(number) => {
                if let Err(error) = speed_pc::open(&virus::page(&number)) {
                    tell.send(News::Said(speed_pc::why(error), false));
                }
            }
            Err(error) => tell.send(News::Said(format!("The file could not be read. {error}"), false)),
        });
    }

    pub fn keep_key(&mut self) {
        let key = String::from_utf16_lossy(self.key.text()).trim().to_string();
        if !virus::is_key(&key) {
            return self.say("That is not a key of VirusTotal. It has 64 letters and numbers.", false);
        }
        let Some(locked) = net::lock(&key) else { return self.say("Windows could not lock the key, so it was not kept.", false) };
        self.wishes.0.insert("virustotal".into(), locked);
        kept::keep_wishes(&self.wishes);
        self.key.wipe();
        self.key = Field::secret();
        self.has_key = true;
        self.say("The key is kept, locked by Windows for your account only.", true);
    }

    pub fn forget_key(&mut self) {
        self.virus_stop.store(true, Relaxed);
        self.wishes.0.remove("virustotal");
        kept::keep_wishes(&self.wishes);
        self.has_key = false;
        self.say("The key is gone.", true);
    }

    /// Every program that runs or starts by itself, and that Microsoft did not make.
    pub fn to_ask(&self) -> Vec<String> {
        let mut seen = HashSet::new();
        let running = self.seen.snap.progs.iter().filter(|p| !p.seal.as_ref().is_some_and(Seal::is_microsoft)).map(|p| p.path.clone());
        let starting = self.seen.starts.iter().flat_map(|s| s.iter()).filter(|e| e.on).map(|e| e.program.clone()).filter(|p| !self.seen.known.get(p).and_then(|k| k.1.as_ref()).is_some_and(Seal::is_microsoft));
        running.chain(starting).filter(|p| p.contains('\\') && !self.answers.get(p).is_some_and(|a| a.is_ok()) && seen.insert(p.to_lowercase())).collect()
    }

    pub fn ask_all(&mut self) {
        let Some(key) = self.wishes.get("virustotal").and_then(net::unlock) else { return self.say("Windows could not open the key. Put it in again.", false) };
        let all = self.to_ask();
        if all.is_empty() {
            return self.say("Everything was asked already.", true);
        }
        self.virus_left = Some((0, all.len()));
        self.virus_stop = Arc::default();
        let stop = self.virus_stop.clone();
        self.background(move |tell| {
            'all: for path in all {
                let Ok(number) = sha::of_file(&path) else {
                    tell.send(News::Virus(path, Err(No::Failed(2))));
                    continue;
                };
                let answer = virus::ask(&key, &number);
                let ends = matches!(answer, Err(No::WrongKey | No::TooMany));
                tell.send(News::Virus(path, answer));
                if ends {
                    break;
                }
                // Free keys may ask four times a minute.
                for _ in 0..62 {
                    std::thread::sleep(Duration::from_millis(250));
                    if stop.load(Relaxed) {
                        break 'all;
                    }
                }
            }
            tell.send(News::VirusEnd);
        });
    }

    // ---------- News ----------

    /// Takes in what the threads found out.
    pub fn take_news(&mut self) {
        self.seen = self.watch.seen();
        self.arrange();
        // Windows forgets names after a few seconds, so they are written down from the start.
        if self.names_at.is_none_or(|t| t.elapsed() > Duration::from_secs(6)) {
            self.look_up_names();
        }
        let all = std::mem::take(&mut *self.tell.inbox.lock().unwrap_or_else(|e| e.into_inner()));
        for news in all {
            match news {
                News::Said(words, good) => self.say(&words, good),
                News::Looking(n) => self.looking = Some(n),
                News::Found(all) => (self.finds, self.looking) = (Some(Arc::new(all)), None),
                News::Uses(all) => self.uses = Arc::new(all),
                News::Names(new) => self.names.extend(new),
                News::ListFar(far, of) => self.owners = Owners::Fetching(far, of),
                News::List(Ok(list)) => (self.list, self.owners) = (list, Owners::Here),
                News::List(Err(why)) => self.owners = Owners::Failed(why),
                News::Pace(all) if self.count.is_some() => self.paces = all,
                News::Pace(_) => (),
                News::CountEnd(error) => (self.count, self.count_error) = (None, Some(error)),
                News::BenchAt(what, at, second) => {
                    if let Some(bench) = self.bench.as_mut().filter(|b| b.what == what) {
                        bench.at = at;
                        bench.seconds.extend(second);
                    }
                }
                News::Cpu(result) => {
                    self.bench = None;
                    if let Some(t) = result {
                        self.keep_run("cpu", vec![t.whole_one, t.whole_all, t.sums_one, t.sums_all, t.memory, t.wrong as f64]);
                        self.cpu = Some(t);
                    }
                }
                News::Gpu(result) => {
                    let stopped = self.bench.take().is_some_and(|b| b.stop.load(Relaxed));
                    match result {
                        Some(d) => {
                            self.keep_run("gpu", vec![d.sums, d.memory, d.wrong as f64]);
                            self.gpu = Some(d);
                        }
                        None if !stopped => self.say("The card could not be tested. Its driver does not offer what the test needs.", false),
                        None => (),
                    }
                }
                News::Virus(path, answer) => {
                    if let Err(no) = &answer {
                        self.say(&no.says(), false);
                    }
                    self.answers.insert(path, answer);
                    if let Some(left) = &mut self.virus_left {
                        left.0 += 1;
                    }
                }
                News::VirusEnd => self.virus_left = None,
                News::TrialEnd(words, good) => {
                    (self.trial, self.guard, self.tune) = (None, None, None);
                    self.say(&words, good);
                }
            }
        }
    }

    fn keep_run(&mut self, of: &str, numbers: Vec<f64>) {
        self.runs.push(Run { at: speed_pc::now(), of: of.into(), numbers });
        kept::keep_tests(&self.runs);
    }

    pub fn from_microsoft(&self, e: &Entry) -> bool {
        // What a program says about itself only counts until its signature was read. Anybody can write Microsoft there.
        let by_word = e.author.contains("Microsoft") || matches!(&e.from, From::Task) && e.id.starts_with(r"\Microsoft\");
        match self.seen.known.get(&e.program).and_then(|k| k.1.as_ref()) {
            Some(Seal::None) if !std::path::Path::new(&e.program).is_file() => by_word,
            Some(seal) => seal.is_microsoft(),
            None => by_word,
        }
    }

    /// What starts with Windows or when somebody signs in, and is not part of Windows.
    pub fn early(&self) -> usize {
        self.seen.starts.iter().flat_map(|s| s.iter()).filter(|e| e.early && e.on && !self.from_microsoft(e)).count()
    }
}

const OWNERS: &str = "ip2asn-combined.tsv.gz";

fn read_list(bytes: &[u8]) -> Result<Arc<List>, String> {
    let text = unpack(bytes)?;
    let list = List::read(&text);
    if list.is_empty() { Err("There was no list in it.".into()) } else { Ok(Arc::new(list)) }
}

fn unpack(bytes: &[u8]) -> Result<String, String> {
    gzip(bytes, 512 << 20).map(|b| String::from_utf8_lossy(&b).into_owned()).ok_or_else(|| "The file was damaged on the way.".to_string())
}
