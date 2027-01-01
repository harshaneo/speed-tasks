//! Speed Tasks: what runs on this PC, how it is doing, and what can be done about it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod draw;
mod drawings;
mod field;
mod kept;
#[cfg(debug_assertions)]
mod made_up;
mod pages;
mod panel;
mod reel;
mod say;
mod state;
mod talk;
mod tools;
mod watch;

use draw::{AIR, CALM, Colours, PLAIN, SMALL, Scene, scroll_bar};
use drawings::{Drawing, sign};
use field::Field;
use speed_window::{App, Button, Event, Heard, Held, Part, Pictures, Pointer, Rect, Thing, Touch, Want, Window, contrast_wanted, copy_text, dark_wanted, key, motion_wanted, open_window, paste_text, rect};
use state::{State, Todo};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Now,
    Programs,
    Services,
    Starts,
    Network,
    Power,
    Card,
    Games,
    Privacy,
    Bench,
    Safety,
    Hidden,
}

impl Page {
    pub const ALL: [Page; 12] = [Page::Now, Page::Programs, Page::Services, Page::Starts, Page::Network, Page::Power, Page::Card, Page::Games, Page::Privacy, Page::Bench, Page::Safety, Page::Hidden];

    pub fn name(self) -> &'static str {
        match self {
            Page::Now => "Right now", Page::Programs => "Programs", Page::Services => "Services", Page::Starts => "Starts by itself", Page::Network => "Network", Page::Power => "Power & processor",
            Page::Card => "Graphics card", Page::Games => "Gaming", Page::Privacy => "Privacy", Page::Bench => "Test bench", Page::Safety => "Safety", Page::Hidden => "Hidden & spies",
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            Page::Now => "now", Page::Programs => "programs", Page::Services => "services", Page::Starts => "starts", Page::Network => "network", Page::Power => "power",
            Page::Card => "card", Page::Games => "games", Page::Privacy => "privacy", Page::Bench => "bench", Page::Safety => "safety", Page::Hidden => "hidden",
        }
    }
    pub fn drawing(self) -> Drawing {
        match self {
            Page::Now => drawings::NOW, Page::Programs => drawings::PROGRAMS, Page::Services => drawings::SERVICES, Page::Starts => drawings::STARTS, Page::Network => drawings::WORLD, Page::Power => drawings::POWER,
            Page::Card => drawings::CARD, Page::Games => drawings::GAMES, Page::Privacy => drawings::PRIVACY, Page::Bench => drawings::BENCH, Page::Safety => drawings::SAFETY, Page::Hidden => drawings::MASK,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Look {
    #[default]
    Windows,
    Sky,
    Field,
    Evening,
    Night,
    LightSky,
    LightField,
    LightEvening,
    Dusk,
}

impl Look {
    pub const ALL: [Look; 9] = [Look::Windows, Look::Sky, Look::Field, Look::Evening, Look::Night, Look::LightSky, Look::LightField, Look::LightEvening, Look::Dusk];

    pub fn name(self) -> &'static str {
        match self {
            Look::Windows => "As Windows", Look::Sky => "Sky", Look::Field => "Field", Look::Evening => "Evening", Look::Night => "Night",
            Look::LightSky => "Light sky", Look::LightField => "Light field", Look::LightEvening => "Light evening", Look::Dusk => "Dusk",
        }
    }
}

/// Everything that can be pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    Close,
    Maximise,
    Minimise,
    Looks,
    Admin,
    Back,
    Forward,
    Again,
    Find,
    Wipe,
    Panel,
    Fold(usize),
    Go(Page),
    Bar,
    Menu,
    Item(usize),
    Talk,
    Choice(usize),

    Sort(u8),
    Tree,
    Open(u64),
    Prog(u64),
    CloseIt,
    StopIt,
    PauseIt,
    RankIt,
    ShowFile,
    AskVirus,

    Which(u8),
    Service(u64),
    ServiceSwitch(u64),
    ServiceAgain(u64),
    ServiceStart(u64),
    Start(u64),
    StartSwitch(u64),
    RunNow,

    Tweak(usize),
    TweakSwitch(usize),
    GoodOnes,

    Plan(usize),
    FastPlan,
    Step(usize, u32),
    DialMenu(usize),
    PowerBack,

    Tune(u8, i32),
    Fan,
    Try,
    CardNormal,

    Count,
    CountAgain,
    Plate,

    TestCpu,
    TestGpu,
    TestStop,

    Way(usize),
    Chosen(usize),

    LookHidden,
    ShowFind(usize, usize),
    VirusFind(usize, usize),
    Sense(usize),
    OddOne(u64),
    Key,
    KeepKey,
    ForgetKey,
    VirusAll,
    VirusStop,

    Knot(u8, u64),
    /// A connection: its program, and where it goes.
    Line(u64, u64),
    Fetch,

    /// The reel as big as the page, or small again, and the one before or after.
    Big,
    Next(bool),
}

/// Below this the panel on the left becomes two rows above the page.
const NARROW: f32 = 860.0;
/// From here on there is room for the frame on the right.
const WITH_SIDE: f32 = 1180.0;
const STATUS: f32 = 38.0;

struct Tasks {
    window: Window,
    state: State,
    pictures: Pictures,
    look: Look,
    dark: bool,
    motion: bool,
    active: bool,
    spots: Vec<(Rect, Act)>,
    aloud: Heard,
    aloud_acts: Vec<Option<Act>>,
    mouse: (f32, f32),
    over: Option<Act>,
    pressed: Option<Act>,
    focus: Option<Act>,
    by_keys: bool,
    typed: Instant,
    folded: [bool; 2],
    /// Where the panel and the page stand, and how far each can go.
    panel: (f32, f32),
    scroll: f32,
    scroll_to: f32,
    most: f32,
    /// The page as it was drawn, and where on the handle it was taken.
    room: Rect,
    grip: f32,
    reel: reel::Reel,
    big: bool,
    flows: speed_window::Flows,
    last: Instant,
    /// What is known of the picked one: where it is, how far it is scrolled, and how far it can be.
    facts: (Rect, f32, f32),
}

impl Tasks {
    fn new(window: Window, page: Page) -> Tasks {
        let state = State::new(window.bell(), page);
        let look = state.wishes.get("look").and_then(|name| Look::ALL.into_iter().find(|l| l.name() == name)).unwrap_or_default();
        Tasks {
            window, state, look, pictures: Pictures::new(window.bell(), Box::new(|_: &[u16]| speed_window::Lies::OnDrive)), dark: dark_wanted(), motion: motion_wanted(), active: true, spots: Vec::new(), aloud: Heard::default(), aloud_acts: Vec::new(),
            mouse: (-1.0, -1.0), over: None, pressed: None, focus: None, by_keys: false, typed: Instant::now(), folded: [false; 2], panel: (0.0, 0.0), scroll: 0.0, scroll_to: 0.0, most: 0.0, room: Rect::default(), grip: 0.0, reel: reel::Reel::default(), big: false, flows: speed_window::Flows::default(), last: Instant::now(), facts: (Rect::default(), 0.0, 0.0),
        }
    }

    fn hover(&mut self) {
        let (x, y) = self.mouse;
        let over = self.spots.iter().rev().find(|s| s.0.has(x, y)).map(|s| s.1);
        // The list of programs stands still while the mouse is on it.
        self.state.hold = self.state.menu.is_some() || self.room.has(x, y) && matches!(over, Some(Act::Prog(_) | Act::Open(_))) || self.big || matches!(over, Some(Act::Big | Act::Next(_)));
        if over != self.over {
            self.over = over;
            self.window.redraw();
        }
        self.window.point(match over {
            Some(Act::Find | Act::Key) => Pointer::Text,
            Some(Act::Panel | Act::Talk | Act::Menu) | None => Pointer::Arrow,
            Some(_) => Pointer::Arrow,
        });
    }

    fn scroll_by(&mut self, by: f32) {
        self.scroll_to = (self.scroll_to + by).clamp(0.0, self.most);
        self.window.redraw();
    }

    fn field(&mut self) -> Option<&mut Field> {
        match self.focus {
            Some(Act::Find) => Some(&mut self.state.find),
            Some(Act::Key) => Some(&mut self.state.key),
            _ => None,
        }
    }

    fn typed_over(&mut self) {
        self.typed = Instant::now();
        if self.focus == Some(Act::Find) {
            (self.scroll, self.scroll_to) = (0.0, 0.0);
        }
        self.window.redraw();
    }

    fn go(&mut self, page: Page) {
        self.state.go(page);
        (self.scroll, self.scroll_to) = (0.0, 0.0);
    }

    fn open_menu(&mut self, items: Vec<state::Item>, by: Act) {
        if items.is_empty() {
            return;
        }
        let (at, below) = self.spots.iter().rev().find(|s| s.1 == by).map_or((self.mouse, 0.0), |s| ((s.0.x, s.0.bottom()), s.0.h));
        self.hang_menu(items, at, below);
    }

    fn hang_menu(&mut self, items: Vec<state::Item>, at: (f32, f32), below: f32) {
        self.state.menu = (!items.is_empty()).then(|| state::Menu { at, below, on: if self.by_keys { Some(0) } else { None }, items, since: Instant::now() });
    }

    /// The right mouse button, or the menu key: what can be done with what is there.
    fn right(&mut self) {
        self.window.redraw();
        self.state.menu = None;
        if self.state.ask.is_some() || self.state.trial.is_some() {
            return;
        }
        let what = |s: &&(Rect, Act)| !matches!(s.1, Act::Menu | Act::Item(_));
        let (at, on) = if self.by_keys {
            let state = &self.state;
            let picked = match state.page { Page::Programs => state.prog.map(Act::Prog), Page::Services => state.service.map(Act::Service), Page::Starts => state.start.map(Act::Start), _ => state.tweak.map(Act::Tweak) };
            let Some(on) = self.focus.or(picked) else { return };
            let Some((r, _)) = self.spots.iter().rev().filter(what).find(|s| s.1 == on) else { return };
            ((r.x + 40.0, r.bottom()), Some(on))
        } else {
            let (x, y) = self.mouse;
            let on = self.spots.iter().rev().filter(what).find(|s| s.0.has(x, y)).map(|s| s.1);
            // Beside the page there is nothing to offer.
            if on.is_none() && !self.room.has(x, y) {
                return;
            }
            (self.mouse, on)
        };
        let items = match on {
            Some(field @ (Act::Find | Act::Key)) => {
                self.focus = Some(field);
                self.field_items(field)
            }
            on => pages::right::items(&mut self.state, on),
        };
        self.hang_menu(items, at, 0.0);
    }

    fn field_items(&mut self, act: Act) -> Vec<state::Item> {
        let window = self.window;
        let Some(field) = self.field() else { return Vec::new() };
        let (some, marked) = (!field.is_empty(), !field.marked().is_empty());
        let can_paste = !paste_text(window).is_empty();
        // The key stays in its field: it can be put in and taken away, but not copied out.
        [(sign::CUT, "Cut", b'X', marked && act == Act::Find), (sign::COPY, "Copy", b'C', marked && act == Act::Find), (sign::PASTE, "Paste", b'V', can_paste), (sign::MARK, "Mark everything", b'A', some), (sign::DELETE, "Empty it", 0, some)]
            .into_iter()
            .filter(|i| i.3)
            .map(|(sign, words, key, _)| state::Item { words: words.into(), sign: Some(sign), on: false, apart: false, todo: Todo::Type(act, key as u16) })
            .collect()
    }

    /// What was chosen in a menu or answered to a question.
    fn todo(&mut self, todo: Todo) {
        match todo {
            Todo::Nothing => (),
            Todo::Act(act) => self.act(act),
            Todo::Copy(text) => {
                let good = copy_text(self.window, &text.encode_utf16().collect::<Vec<_>>());
                self.state.say(if good { "Copied." } else { "Another program is using the clipboard. Try it again." }, good);
            }
            Todo::File(path) => {
                if let Err(error) = speed_pc::programs::show_file(&path) {
                    self.state.say(&speed_pc::why(error), false);
                }
            }
            Todo::Virus(path) => self.state.open_virus(path),
            Todo::Open(what) => {
                if let Err(error) = speed_pc::open(&what) {
                    self.state.say(&speed_pc::why(error), false);
                }
            }
            Todo::Type(field, key) => {
                self.focus = Some(field);
                let by_keys = self.by_keys;
                match key {
                    0 => {
                        if let Some(field) = self.field() {
                            *field = Field::default();
                        }
                        self.typed_over();
                    }
                    key => self.key(key, Held { ctrl: true, ..Held::default() }),
                }
                self.by_keys = by_keys;
            }
            Todo::More(_) => (), // the menu itself opens it
            Todo::Look(look) => {
                self.look = look;
                self.state.wishes.0.insert("look".into(), look.name().into());
                kept::keep_wishes(&self.state.wishes);
            }
            Todo::Do(deed, said) => self.state.deed(deed, said),
            Todo::Dial(dial, value) => self.state.turn_dial(dial, value),
            Todo::Fetch => self.state.fetch_owners(),
            Todo::VirusAll => self.state.ask_all(),
            Todo::Try => self.state.try_tune(),
            Todo::Kinds(speed) => {
                let all = self.state.good_ones(if speed { speed_pc::tweaks::Kind::Speed } else { speed_pc::tweaks::Kind::Privacy });
                self.state.turn_tweaks(&all, true);
            }
        }
    }

    fn act(&mut self, act: Act) {
        self.window.redraw();
        if !matches!(act, Act::Item(_) | Act::Menu) {
            self.state.menu = None;
        }
        match act {
            Act::Big => self.turn_big(!self.big),
            Act::Next(on) => self.reel_step(if on { 1 } else { -1 }),
            Act::Close => self.window.close(),
            Act::Maximise => self.window.maximise(),
            Act::Minimise => self.window.minimise(),
            Act::Looks => {
                let now = self.look;
                let items = Look::ALL.into_iter().map(|l| state::Item { words: l.name().into(), sign: None, on: l == now, apart: false, todo: Todo::Look(l) }).collect();
                self.open_menu(items, act);
            }
            Act::Admin => match speed_pc::as_admin(&format!("--page {}", self.state.page.word()), false) {
                Ok(()) => self.window.close(),
                Err(1223) => self.state.say("Nothing was changed.", true),
                Err(error) => self.state.say(&speed_pc::why(error), false),
            },
            Act::Back => {
                if let Some(page) = self.state.back.pop() {
                    self.state.ahead.push(self.state.page);
                    self.state.turn_to(page);
                    (self.scroll, self.scroll_to) = (0.0, 0.0);
                }
            }
            Act::Forward => {
                if let Some(page) = self.state.ahead.pop() {
                    self.state.back.push(self.state.page);
                    self.state.turn_to(page);
                    (self.scroll, self.scroll_to) = (0.0, 0.0);
                }
            }
            Act::Item(n) => {
                if let Some(menu) = self.state.menu.take()
                    && let Some(item) = menu.items.into_iter().nth(n)
                {
                    match item.todo {
                        Todo::More(items) => self.hang_menu(items, menu.at, menu.below),
                        todo => self.todo(todo),
                    }
                }
            }
            Act::Menu => self.state.menu = None,
            Act::Choice(n) => {
                if self.state.trial.is_some() {
                    self.state.answer_trial(n == 0);
                } else if let Some(ask) = self.state.ask.take()
                    && let Some(choice) = ask.choices.into_iter().nth(n)
                {
                    self.todo(choice.1);
                }
            }
            Act::Find | Act::Key => {
                self.focus = Some(act);
                self.typed = Instant::now();
            }
            Act::Wipe => {
                self.state.find = Field::default();
                (self.scroll, self.scroll_to) = (0.0, 0.0);
            }
            Act::Fold(n) => self.folded[n] = !self.folded[n],
            Act::Go(page) => self.go(page),
            Act::Sort(by) => {
                (self.state.sort, self.state.tree, self.state.hold) = (by, false, false);
                self.state.arrange();
            }
            Act::RankIt => {
                let items = self.state.rank_menu();
                if items.is_empty() {
                    self.state.say("Windows needs this one, so it stays as it is.", false);
                }
                self.open_menu(items, act);
            }
            Act::ServiceStart(key) => {
                let items = self.state.start_menu(key);
                self.open_menu(items, act);
            }
            Act::DialMenu(n) => {
                let items = pages::power::choices(&self.state, n);
                self.open_menu(items, act);
            }
            Act::Panel | Act::Bar | Act::Talk => (),
            other => {
                if let Some(page) = pages::press(&mut self.state, other) {
                    self.go(page);
                }
            }
        }
    }

    /// The things that Tab goes through, in the order they stand on the screen.
    fn next_focus(&mut self, back: bool) {
        let only = if self.state.ask.is_some() || self.state.trial.is_some() { Some(true) } else { None };
        let mut all: Vec<Act> = Vec::new();
        for (_, act) in &self.spots {
            let fits = if only.is_some() { matches!(act, Act::Choice(_)) } else { !matches!(act, Act::Panel | Act::Bar | Act::Menu | Act::Talk | Act::Close | Act::Maximise | Act::Minimise) };
            if fits && !all.contains(act) {
                all.push(*act);
            }
        }
        if all.is_empty() {
            return;
        }
        let now = self.focus.and_then(|f| all.iter().position(|a| *a == f));
        let next = match (now, back) {
            (Some(n), false) => (n + 1) % all.len(),
            (Some(n), true) => (n + all.len() - 1) % all.len(),
            (None, _) => 0,
        };
        self.focus = Some(all[next]);
        self.typed = Instant::now();
    }

    /// Up and down go through the list on the page.
    fn walk(&mut self, by: isize) {
        let is_row = |act: &Act| matches!(act, Act::Prog(_) | Act::Service(_) | Act::Start(_) | Act::Tweak(_));
        let rows: Vec<(Rect, Act)> = self.spots.iter().filter(|s| is_row(&s.1)).copied().collect();
        if rows.is_empty() {
            return self.scroll_by(by as f32 * 80.0);
        }
        let picked = [self.state.prog.map(Act::Prog), self.state.service.map(Act::Service), self.state.start.map(Act::Start), self.state.tweak.map(Act::Tweak)];
        let now = rows.iter().position(|r| picked.contains(&Some(r.1)));
        let next = match now {
            Some(n) => (n as isize + by).clamp(0, rows.len() as isize - 1) as usize,
            None => 0,
        };
        let (r, act) = rows[next];
        // The one below the edge is only half there, so the page moves along.
        if r.bottom() > self.room.bottom() - r.h {
            self.scroll_by(r.h * 2.0);
        } else if r.y < self.room.y + r.h {
            self.scroll_by(-r.h * 2.0);
        }
        if Some(act) != picked.iter().flatten().find(|p| **p == act).copied() {
            pages::press(&mut self.state, act);
        }
        self.focus = Some(act);
    }

    fn key(&mut self, k: u16, held: Held) {
        self.by_keys = true;
        self.window.redraw();
        if let Some(menu) = &mut self.state.menu {
            let count = menu.items.len();
            match k {
                key::DOWN => menu.on = Some(menu.on.map_or(0, |n| (n + 1) % count)),
                key::UP => menu.on = Some(menu.on.map_or(count - 1, |n| (n + count - 1) % count)),
                key::ENTER => {
                    if let Some(n) = menu.on {
                        self.act(Act::Item(n));
                    }
                }
                key::ESCAPE => self.state.menu = None,
                _ => (),
            }
            return;
        }
        if self.state.ask.is_some() || self.state.trial.is_some() {
            match k {
                key::ESCAPE => {
                    let last = self.state.ask.as_ref().map_or(1, |a| a.choices.len() - 1);
                    self.act(Act::Choice(last));
                }
                key::TAB => self.next_focus(held.shift),
                key::LEFT | key::RIGHT => self.next_focus(k == key::LEFT),
                key::ENTER => {
                    if let Some(act @ Act::Choice(_)) = self.focus {
                        self.act(act);
                    } else if let Some(n) = self.state.ask.as_ref().map(|a| a.on) {
                        self.act(Act::Choice(n));
                    }
                }
                _ => (),
            }
            return;
        }
        if held.alt && k == key::LEFT {
            return self.act(Act::Back);
        }
        if held.alt && k == key::RIGHT {
            return self.act(Act::Forward);
        }
        if held.ctrl && k == b'F' as u16 {
            return self.act(Act::Find);
        }
        let window = self.window;
        if let Some(field) = self.field() {
            let mut used = true;
            match k {
                key::LEFT | key::RIGHT => field.go(k == key::RIGHT, held.ctrl, held.shift),
                key::HOME => field.go_to(0, held.shift),
                key::END => field.go_to(field.text().len(), held.shift),
                key::BACKSPACE => field.delete(false, held.ctrl),
                key::DELETE if !field.is_empty() => field.delete(true, held.ctrl),
                _ if held.ctrl && k == b'A' as u16 => field.mark_all(),
                _ if held.ctrl && k == b'V' as u16 => {
                    let text: Vec<u16> = paste_text(window).into_iter().filter(|c| *c >= 32).collect();
                    field.put(&text);
                }
                _ if held.ctrl && (k == b'C' as u16 || k == b'X' as u16) => {
                    let marked = field.marked();
                    if !marked.is_empty() {
                        copy_text(window, &field.text()[marked]);
                        if k == b'X' as u16 {
                            field.delete(false, false);
                        }
                    }
                }
                _ => used = false,
            }
            if used {
                return self.typed_over();
            }
        }
        let on_row = matches!(self.focus, None | Some(Act::Prog(_) | Act::Service(_) | Act::Start(_) | Act::Big));
        match k {
            key::ESCAPE | key::BACKSPACE if self.big => return self.turn_big(false),
            key::LEFT | key::UP | key::PAGE_UP if self.big => return self.reel_step(-1),
            key::RIGHT | key::DOWN | key::PAGE_DOWN if self.big => return self.reel_step(1),
            key::HOME | key::END if self.big => return self.reel_step(if k == key::HOME { -1_000_000 } else { 1_000_000 }),
            0x20 if on_row && (self.big || reel::picked(&self.state).is_some()) => return self.turn_big(!self.big),
            _ => (),
        }
        match k {
            key::TAB => self.next_focus(held.shift),
            key::ENTER => match self.focus {
                Some(Act::Key) => self.act(Act::KeepKey),
                Some(Act::Find) | None => (),
                Some(act) => self.act(act),
            },
            0x20 if !matches!(self.focus, Some(Act::Find | Act::Key) | None) => {
                if let Some(act) = self.focus {
                    self.act(act);
                }
            }
            key::ESCAPE => {
                if !self.state.find.is_empty() {
                    self.act(Act::Wipe);
                } else {
                    self.focus = None;
                    (self.state.prog, self.state.service, self.state.start, self.state.tweak, self.state.knot) = (None, None, None, None, None);
                }
            }
            key::DOWN => self.walk(1),
            key::UP => self.walk(-1),
            key::PAGE_DOWN => self.scroll_by(self.room.h * 0.9),
            key::PAGE_UP => self.scroll_by(-self.room.h * 0.9),
            key::HOME => self.scroll_by(-1e9),
            key::END => self.scroll_by(1e9),
            key::DELETE if self.state.page == Page::Programs && self.state.prog.is_some() => self.act(Act::StopIt),
            key::F5 => self.act(Act::Again),
            // The menu key, or Shift and F10 on a keyboard without one.
            0x5D => self.right(),
            0x79 if held.shift => self.right(),
            _ if held.ctrl && (b'1' as u16..=b'9' as u16).contains(&k) => self.act(Act::Go(Page::ALL[(k - b'1' as u16) as usize])),
            _ => (),
        }
    }

    fn drag_bar(&mut self, y: f32) {
        let all = self.room.h + self.most;
        let long = (self.room.h / all * self.room.h).max(44.0);
        let part = ((y - self.grip - self.room.y) / (self.room.h - long).max(1.0)).clamp(0.0, 1.0);
        self.scroll = part * self.most;
        self.scroll_to = self.scroll;
        self.window.redraw();
    }

    fn keep_heard(&mut self, drawn: Vec<(Option<Act>, Thing)>) {
        let things: Vec<Thing>;
        (self.aloud_acts, things) = drawn.into_iter().unzip();
        let of = |act: Act| self.aloud_acts.iter().position(|a| *a == Some(act)).map(|n| things[n].id);
        let focus = match &self.state.menu {
            _ if !self.active => None,
            Some(menu) => of(menu.on.map_or(Act::Menu, Act::Item)),
            None => self.focus.and_then(of),
        };
        let news = match (&self.state.ask, &self.state.news) {
            (Some(ask), _) => format!("{} {}", ask.title, ask.words),
            (None, Some(news)) => news.0.clone(),
            _ => String::new(),
        };
        self.aloud = Heard { things, focus, news };
    }
}

impl App for Tasks {
    fn draw(&mut self, paint: &mut speed_window::Paint) -> bool {
        let (w, h) = (paint.width(), paint.height());
        let c = contrast_wanted().map_or_else(|| Colours::look(self.look, self.dark), Colours::of);
        let away = self.scroll_to - self.scroll;
        self.scroll = if !self.motion || away.abs() < 0.6 { self.scroll_to } else { self.scroll + away * 0.32 };
        let moving = self.scroll != self.scroll_to;
        let types = self.active && matches!(self.focus, Some(Act::Find | Act::Key)) && self.state.ask.is_none();
        let since = self.typed.elapsed().as_millis();
        let caret = types && (since > CALM || (since / 530).is_multiple_of(2));
        if types && since <= CALM {
            self.window.wake_in((530 - since % 530) as u32 + 1);
        }
        let focus = self.focus.filter(|f| self.by_keys && self.active && !matches!(f, Act::Find | Act::Key));
        let all = rect(0.0, 0.0, w, h);
        let step = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        // From another page or another way to look at the list, nothing flows over.
        let place = draw::number((self.state.page, self.state.tree, self.state.which, self.state.sort, !self.state.find.is_empty()));
        let (mut flows, mut reel) = (std::mem::take(&mut self.flows), std::mem::take(&mut self.reel));
        flows.begin(step, self.motion);
        let mut s = Scene {
            p: paint, c, pen: c.ink, spots: std::mem::take(&mut self.spots), heard: Vec::new(), inside: 0, over: self.over, focus, motion: self.motion, caret, typing_in: if types { self.focus } else { None }, more: moving, pressed: self.pressed, room: all, wants: Vec::<Want>::new(), pictures: &self.pictures,
            flows: &mut flows, mute: false, on_sky: false, list: Vec::new(), place, in_rows: false,
        };
        s.spots.clear();
        draw::behind(&mut s, all, 1.0);
        let state = &self.state;
        let picked = reel::picked(state);
        let with_reel = reel::wanted(state.page);
        self.big &= with_reel && !reel.list.is_empty();
        reel.step(&mut s, picked, draw::number(state.page), self.big, self.mouse);
        let m = reel.open.at.clamp(0.0, 1.0);
        // How much of the page is there. It makes room for what is as big as the page.
        let there = (1.0 - m * 1.7).clamp(0.0, 1.0);
        let beside = w >= WITH_SIDE && with_reel;
        if beside || m > 0.0 {
            reel.shine(&mut s, state);
        }
        let before = reel.area;
        let top = tools::draw(&mut s, state, w, self.window.is_maximised());
        let narrow = w <= NARROW;
        let mut body = rect(0.0, top, w, (h - top - STATUS).max(0.0));
        let jobs = panel::jobs(state);
        let (margin, left) = if narrow { (AIR / 2.0, AIR / 2.0) } else { (AIR, AIR + panel::WIDE) };
        if narrow {
            let tall = panel::rows(&mut s, state, &jobs, body);
            (body.y, body.h) = (body.y + tall, body.h - tall);
        } else {
            // Its glass goes on under the page.
            s.float(rect(AIR, body.y, panel::WIDE, body.h), draw::SHEET);
            s.pane(rect(AIR, body.y, panel::WIDE + panel::UNDER * there, body.h), draw::SHEET, c.glass);
        }
        let large = rect(left, body.y, w - margin - left, body.h);
        let sheet = Rect { w: large.w - if beside { reel::WIDE + reel::BESIDE } else { 0.0 }, ..large };
        if there > 0.0 {
            let was = s.fade(there);
            s.sheet(sheet);
            s.p.faint(was);
        }
        if !narrow {
            let r = rect(AIR, body.y, panel::WIDE, body.h);
            s.room = r;
            s.p.clip(rect(r.x, r.y + 2.0, r.w + 3.0, r.h - 4.0));
            panel::draw(&mut s, state, &jobs, r, self.folded, &mut self.panel, there);
            s.p.unclip();
        }
        let page = rect(sheet.x, sheet.y + 8.0, sheet.w, (sheet.h - 16.0).max(0.0));
        if there > 0.0 {
            s.room = page;
            s.p.clip(page);
            // Nothing on it answers any more while it goes.
            s.mute = self.big;
            let was = s.fade(there);
            let edge = if narrow { 16.0 } else { draw::EDGE };
            let inner = rect(page.x + edge, page.y + 10.0 - self.scroll, page.w - edge * 2.0 - 6.0, page.h);
            let end = pages::draw(&mut s, state, inner);
            self.most = (end - (page.y - self.scroll) + 24.0 - page.h).max(0.0);
            if self.most > 0.0 {
                let (rail, high) = (page.y + 10.0, page.h - 20.0);
                let long = (page.h / (page.h + self.most) * high).max(44.0);
                let at = rail + (self.scroll / self.most).min(1.0) * (high - long);
                scroll_bar(&mut s, Act::Bar, page.right() - 13.0, at, long, rect(page.right() - 16.0, page.y, 16.0, page.h));
            }
            s.p.faint(was);
            s.p.unclip();
            s.mute = false;
            reel.list = std::mem::take(&mut s.list);
        }
        self.room = page;
        if !beside {
            self.facts = Default::default();
        }
        if with_reel {
            s.room = rect(0.0, large.y, w, large.h);
            if m == 0.0 {
                reel.from = reel.list.iter().find(|l| Some(l.0) == picked).map(|l| l.1);
            }
            let mut side = None;
            if beside {
                // The reel takes half of it at most, and what is known gets the rest.
                let (x, high) = (w - margin - reel::WIDE, (large.h * 0.5).clamp(200.0, 460.0));
                side = Some(rect(x, large.y, reel::WIDE, high));
                let most = large.h - high - 15.0;
                // How tall it has to be is known from the last time.
                let facts = rect(x, large.y + high + 15.0, reel::WIDE, if self.facts.2 > 0.0 { self.facts.2.min(most) } else { most });
                let turn = if let Some(n) = reel.list.iter().position(|l| Some(l.0) == picked) { n as f32 } else { -1.0 } - reel.turned.at;
                if there > 0.0 && facts.h > 40.0 {
                    let was = s.fade(there);
                    s.mute = self.big;
                    self.facts.1 = self.facts.1.clamp(0.0, (self.facts.2 - facts.h).max(0.0));
                    let tall = pages::side::draw(&mut s, state, facts, self.facts.1, turn);
                    s.more |= tall != self.facts.2;
                    (self.facts.0, self.facts.2) = (facts, tall);
                    s.mute = false;
                    s.p.faint(was);
                }
            }
            let mut room = large;
            if self.big || m > 0.0 {
                s.mute = !self.big;
                let was = s.fade(((m - 0.35) / 0.65).clamp(0.0, 1.0));
                room = reel::above(&mut s, &reel, state, large);
                s.p.faint(was);
                s.mute = false;
            }
            reel.place(side, room);
            if beside || m > 0.0 {
                s.p.clip(rect(0.0, reel.area.y - 6.0, w, large.bottom() - reel.area.y + 6.0));
                reel.draw(&mut s, state);
                s.p.unclip();
            }
            // Its light is drawn first, so it follows one picture later.
            s.more |= before != reel.area;
        }
        s.room = all;
        status(&mut s, state, rect(0.0, h - STATUS, w, STATUS));
        s.c = c;
        s.pen = s.c.ink;
        if let Some(menu) = &state.menu {
            talk::menu(&mut s, menu, w, h);
        }
        talk::ask(&mut s, state, w, h);
        s.more |= s.flows.end();

        let (spots, heard, wants, more) = (std::mem::take(&mut s.spots), std::mem::take(&mut s.heard), std::mem::take(&mut s.wants), s.more);
        self.spots = spots;
        (self.flows, self.reel) = (flows, reel);
        self.pictures.want(wants);
        self.keep_heard(heard);
        if self.scroll_to > self.most {
            self.scroll_to = self.most;
            self.window.redraw();
        }
        // What was drawn may have moved below a mouse that rests.
        let (x, y) = self.mouse;
        let over = self.spots.iter().rev().find(|r| r.0.has(x, y)).map(|r| r.1);
        if over != self.over && self.pressed.is_none() {
            self.over = over;
            self.window.redraw();
        }
        more || self.state.trial.is_some()
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Move { x, y, .. } => {
                if (x, y) == self.mouse {
                    return;
                }
                self.mouse = (x, y);
                if self.reel_move(x, y) {
                    return;
                }
                if self.pressed == Some(Act::Bar) {
                    return self.drag_bar(y);
                }
                self.hover();
                if let Some(menu) = &mut self.state.menu {
                    let on = if let Some(Act::Item(n)) = self.over { Some(n) } else { None };
                    if on.is_some() && menu.on != on {
                        menu.on = on;
                        self.window.redraw();
                    }
                }
            }
            Event::Leave => {
                self.mouse = (-1.0, -1.0);
                self.hover();
            }
            Event::Down { x, y, button, .. } => {
                self.mouse = (x, y);
                self.by_keys = false;
                self.hover();
                match button {
                    Button::Back => return self.act(Act::Back),
                    Button::Forward => return self.act(Act::Forward),
                    Button::Right => return self.right(),
                    Button::Middle => return,
                    Button::Left => (),
                }
                self.window.hold_mouse();
                self.pressed = self.over;
                self.focus = self.over.filter(|a| !matches!(a, Act::Panel | Act::Bar | Act::Talk | Act::Menu));
                match self.over {
                    Some(Act::Bar) => {
                        let long = (self.room.h / (self.room.h + self.most) * self.room.h).max(44.0);
                        let at = self.room.y + self.scroll / self.most.max(1.0) * (self.room.h - long);
                        self.grip = if y >= at && y < at + long { y - at } else { long / 2.0 };
                        self.drag_bar(y);
                    }
                    // Places and rows answer as the finger lands. What changes something waits until it lifts.
                    Some(act @ (Act::Go(_) | Act::Line(..) | Act::Prog(_) | Act::Service(_) | Act::Start(_) | Act::Tweak(_) | Act::Find | Act::Key | Act::Open(_) | Act::Sort(_) | Act::Which(_) | Act::Knot(..) | Act::Menu)) => {
                        self.act(act);
                        self.pressed = None;
                    }
                    _ => (),
                }
                self.reel_down(x, y);
                self.window.redraw();
            }
            Event::Up { x, y, .. } => {
                self.mouse = (x, y);
                if self.reel_up() {
                    self.pressed = None;
                    return self.hover();
                }
                let pressed = self.pressed.take();
                self.hover();
                self.window.redraw();
                if let Some(act) = pressed.filter(|p| self.over == Some(*p) && *p != Act::Bar) {
                    self.act(act);
                }
            }
            Event::Lost => {
                self.pressed = None;
                self.reel_up();
            }
            Event::Wheel { x, y, by, .. } => {
                if self.state.menu.is_some() || self.state.ask.is_some() {
                    return;
                }
                if self.reel_wheel(by) {
                    return;
                }
                let by = by * 90.0;
                if self.facts.0.has(x, y) && !self.big && self.facts.2 > self.facts.0.h {
                    self.facts.1 += by;
                    self.window.redraw();
                } else if x < panel::WIDE + AIR && !self.room.has(x, y) && self.panel.1 > 0.0 {
                    self.panel.0 = (self.panel.0 + by).clamp(0.0, self.panel.1);
                    self.window.redraw();
                } else {
                    self.scroll_by(by);
                }
            }
            Event::Key { key, held } => self.key(key, held),
            Event::KeyUp { .. } => (),
            Event::Typed(c) => {
                if c < 32 || c == 127 || self.state.menu.is_some() || self.state.ask.is_some() || self.state.trial.is_some() {
                    return;
                }
                let on_button = !matches!(self.focus, None | Some(Act::Find | Act::Key));
                if c == 32 && (on_button && self.by_keys || self.focus != Some(Act::Find) && reel::picked(&self.state).is_some()) {
                    return;
                }
                if on_button || self.focus.is_none() {
                    self.focus = Some(Act::Find);
                }
                if let Some(field) = self.field() {
                    field.put(&[c]);
                }
                self.typed_over();
            }
            Event::Active(on) => {
                self.active = on;
                self.typed = Instant::now();
                self.window.redraw();
            }
            Event::Rang => {
                self.state.take_news();
                self.window.redraw();
            }
            Event::Woke | Event::Drives => self.window.redraw(),
            Event::Settings => {
                (self.dark, self.motion) = (dark_wanted(), motion_wanted());
                self.window.redraw();
            }
        }
    }

    fn part(&self, x: f32, y: f32) -> Part {
        let spot = self.spots.iter().rev().find(|s| s.0.has(x, y)).map(|s| s.1);
        match spot {
            Some(Act::Maximise) => Part::Maximise,
            None if y < tools::BAND => Part::Bar,
            _ => Part::Inside,
        }
    }

    fn may_close(&mut self) -> bool {
        // Nobody said that the new numbers are fine, so they do not stay.
        if self.state.trial.is_some()
            && let Some(card) = &self.state.seen.card
        {
            let _ = card.0.reset();
        }
        if let Some(bench) = &self.state.bench {
            bench.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        true
    }

    fn heard(&self) -> Option<&Heard> {
        Some(&self.aloud)
    }

    fn touch(&mut self, thing: u64, how: Touch) -> bool {
        let Some(act) = self.aloud.things.iter().position(|t| t.id == thing).and_then(|n| self.aloud_acts[n]) else { return false };
        self.by_keys = true;
        match how {
            Touch::Press | Touch::Pick { .. } => self.act(act),
            Touch::Focus => self.focus = Some(act),
            Touch::Fill(words) => {
                self.focus = Some(act);
                if let Some(field) = self.field() {
                    field.mark_all();
                    field.put(&words);
                }
                self.typed_over();
            }
        }
        self.window.redraw();
        true
    }

    fn is_busy(&self) -> bool {
        self.state.bench.is_some() || self.state.trial.is_some()
    }
}

/// The line at the bottom: how the PC is doing, or what just happened.
fn status(s: &mut Scene, state: &State, r: Rect) {
    s.c = s.c.on_sky();
    let mut right = r.right() - AIR - 12.0;
    let left = AIR + 12.0;
    s.pen = s.c.ink;
    if state.admin {
        s.put_right(right, r.y + 9.0, "Administrator", SMALL, s.c.soft);
        right -= 120.0;
    } else if r.w > 700.0 {
        let words = "Restart as administrator";
        let w = s.width(words);
        right -= w;
        s.button(right, r.y, STATUS, words, Act::Admin, false, 300.0);
        right -= 30.0;
        s.sign(sign::ADMIN, right, r.y + 8.0, 22.0, false);
        right -= 24.0;
    }
    let y = r.y + 8.0;
    let new = state.news.as_ref().filter(|n| n.2.elapsed().as_secs() < 8);
    if let Some((words, good, _)) = new {
        s.shape_sign(if *good { drawings::verdict::GOOD } else { drawings::verdict::BAD }, left, r.y + 8.0, 22.0);
        s.say(left + 32.0, y, words, PLAIN, s.c.ink, Some((right - left - 32.0, 1)));
        return;
    }
    let snap = &state.seen.snap;
    if snap.progs.is_empty() {
        s.say(left, y, "Taking a first look at this PC.", PLAIN, s.c.soft, Some((right - left - 4.0, 1)));
        return;
    }
    let memory = &snap.gauges.memory;
    let words = format!("{}   ·   Processor {}   ·   Memory {} of {}   ·   On for {}", say::many(snap.progs.len(), "program"), say::percent(snap.gauges.busy), say::size((memory.total - memory.free) as f64), say::size(memory.total as f64), say::long(snap.gauges.up / 1000));
    s.say(left, y, &words, PLAIN, s.c.ink, Some((right - left - 4.0, 1)));
}

/// What the field at the top looks through on this page.
pub fn finds_here(page: Page) -> &'static str {
    match page {
        Page::Programs => "Find a program",
        Page::Services => "Find a service",
        Page::Starts => "Find what starts",
        Page::Network => "Find a connection",
        _ => "Just type to find",
    }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    // The part that has administrator rights: it does one thing and is gone.
    if words.first().is_some_and(|w| w == "--deed") {
        let code = match speed_pc::deeds::Deed::read(&words[1..]) {
            Some(deed) => deed.run().err().unwrap_or(0),
            None => 87,
        };
        std::process::exit(code as i32);
    }
    // Only in test builds: counts pictures of a known speed, writes down both numbers, shows the page for a while, and ends.
    #[cfg(debug_assertions)]
    if let [first, file] = words.as_slice() && first == "--try-frames" {
        use speed_pc::frames::tryout;
        let said = tryout::all();
        let file = file.clone();
        std::thread::spawn(move || {
            let since = std::time::Instant::now();
            let mut done = false;
            let _ = tryout::show(tryout::Way::Flip, 0, |n| {
                tryout::uneven(n);
                if !done && since.elapsed().as_secs() > 14 {
                    done = true;
                    let all = [("Speed Tasks", "page"), ("speed.exe frames", "plate")].map(|(title, name)| tryout::picture(title, &format!("{file}.{name}.bmp")));
                    let _ = std::fs::write(&file, format!("{said}\npictures {all:?}\nshowing\n"));
                    tryout::close("Speed Tasks");
                }
                since.elapsed().as_secs() < 25
            });
        });
        open_window("Speed Tasks", [1600.0, 1000.0], [480.0, 420.0], |window| {
            let mut tasks = Tasks::new(window, Page::Games);
            tasks.state.plate.store(true, std::sync::atomic::Ordering::Relaxed);
            tasks.state.count_frames();
            Box::new(tasks)
        });
        speed_pc::frames::end();
        speed_window::leave()
    }
    let page = words.iter().position(|w| w == "--page").and_then(|n| words.get(n + 1)).and_then(|w| Page::ALL.into_iter().find(|p| p.word() == w)).unwrap_or(Page::Now);
    open_window("Speed Tasks", [1600.0, 1000.0], [480.0, 420.0], |window| Box::new(Tasks::new(window, page)));
    speed_pc::frames::end();
    speed_window::leave()
}
