//! For people who hear the screen instead of seeing it. Programs such as Narrator ask here what is in the window, and
//! press things in it. Until one of them asks, none of this does anything.

use super::{Box4, ClientToScreen, GetClientRect, Guid, Handle, I_UNKNOWN, Object, OleInitialize, Point, ScreenToClient, Shared, State, Window, function, state_of};
use crate::{Heard, Role, Thing, Touch};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::transmute;
use std::ptr::null_mut;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

/// The number in a message that means: what is in this window?
pub const ASKED: i32 = -25;

const FINE: i32 = 0;
const UNKNOWN: i32 = 0x8000_4002u32 as i32;
/// It is not on the screen any more.
const GONE: i32 = 0x8004_0201u32 as i32;

#[link(name = "oleaut32")]
unsafe extern "system" {
    fn SysAllocStringLen(text: *const u16, length: u32) -> *mut u16;
    fn SysFreeString(text: *mut u16);
    fn SafeArrayCreateVector(kind: u16, first: i32, count: u32) -> *mut c_void;
    fn SafeArrayPutElement(list: *mut c_void, at: *const i32, value: *const c_void) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindowThreadProcessId(window: Handle, process: *mut u32) -> u32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThreadId() -> u32;
}

/// A value of any kind, the way Windows passes them around.
#[repr(C)]
#[derive(Clone, Copy)]
struct Any {
    kind: u16,
    rest: [u16; 3],
    value: u64,
    more: u64,
}

impl Any {
    const NOTHING: Any = Any { kind: 0, rest: [0; 3], value: 0, more: 0 };
    fn number(n: i32) -> Any {
        Any { kind: 3, value: n as u32 as u64, ..Any::NOTHING }
    }
    fn yes(is: bool) -> Any {
        Any { kind: 11, value: if is { 0xFFFF } else { 0 }, ..Any::NOTHING }
    }
    /// Whoever gets it, frees it.
    fn text(text: &str) -> Any {
        Any { kind: 8, value: own_text(text) as u64, ..Any::NOTHING }
    }
}

fn own_text(text: &str) -> *mut u16 {
    let text: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: the text is passed with its length and copied.
    unsafe { SysAllocStringLen(text.as_ptr(), text.len() as u32) }
}

type Return = unsafe extern "system" fn(Handle, usize, isize, Object) -> isize;
type Host = unsafe extern "system" fn(Handle, *mut Object) -> i32;
type Happened = unsafe extern "system" fn(Object, i32) -> i32;
type Changed = unsafe extern "system" fn(Object, i32, Any, Any) -> i32;
type Rebuilt = unsafe extern "system" fn(Object, i32, *mut i32, i32) -> i32;
type Say = unsafe extern "system" fn(Object, i32, i32, *mut u16, *mut u16) -> i32;
type Listening = unsafe extern "system" fn() -> i32;

/// The part of Windows that stands between us and the readers. Only loaded once one of them asks.
struct Between {
    answer: Return,
    host: Host,
    happened: Happened,
    changed: Changed,
    rebuilt: Rebuilt,
    listening: Listening,
    /// Not in the oldest Windows 10.
    say: Option<Say>,
}

fn between() -> Option<&'static Between> {
    static BETWEEN: OnceLock<Option<Between>> = OnceLock::new();
    let get = |name| function("uiautomationcore.dll", name);
    // SAFETY: every function has the documented form of its name.
    let load = || unsafe {
        Some(Between {
            answer: transmute::<*const c_void, Return>(get(c"UiaReturnRawElementProvider")?),
            host: transmute::<*const c_void, Host>(get(c"UiaHostProviderFromHwnd")?),
            happened: transmute::<*const c_void, Happened>(get(c"UiaRaiseAutomationEvent")?),
            changed: transmute::<*const c_void, Changed>(get(c"UiaRaiseAutomationPropertyChangedEvent")?),
            rebuilt: transmute::<*const c_void, Rebuilt>(get(c"UiaRaiseStructureChangedEvent")?),
            listening: transmute::<*const c_void, Listening>(get(c"UiaClientsAreListening")?),
            say: get(c"UiaRaiseNotificationEvent").map(|f| transmute::<*const c_void, Say>(f)),
        })
    };
    BETWEEN.get_or_init(load).as_ref()
}

// ---------- One thing, as Windows sees it ----------

const SIMPLE: usize = 0;
const PIECE: usize = 1;
const ROOT: usize = 2;
const PRESS: usize = 3;
const FILL: usize = 4;
const PICK: usize = 5;
const TICK: usize = 6;

/// The faces of a thing: what it can be asked, and what can be done with it.
const FACES: [Guid; 7] = [
    Guid(0xD6DD68D1, 0x86FD, 0x4332, [0x86, 0x66, 0x9A, 0xBE, 0xDE, 0xA2, 0xD2, 0x4C]),
    Guid(0xF7063DA8, 0x8359, 0x439C, [0x92, 0x97, 0xBB, 0xC5, 0x29, 0x9A, 0x7D, 0x87]),
    Guid(0x620CE2A5, 0xAB8F, 0x40A9, [0x86, 0xCB, 0xDE, 0x3C, 0x75, 0x59, 0x9B, 0x58]),
    Guid(0x54FCB24B, 0xE18E, 0x47A2, [0xB4, 0xD3, 0xEC, 0xCB, 0xE7, 0x75, 0x99, 0xA2]),
    Guid(0xC7935180, 0x6FB3, 0x4201, [0xB1, 0x74, 0x7D, 0xF7, 0x3A, 0xDB, 0xF6, 0x4A]),
    Guid(0x2ACAD808, 0xB2D4, 0x452D, [0xA4, 0x07, 0x91, 0xFF, 0x1A, 0xD1, 0x67, 0xB2]),
    Guid(0x56D00BD0, 0xC4F4, 0x433C, [0xA8, 0x36, 0x1A, 0x52, 0xA5, 0x7E, 0x08, 0x92]),
];

/// It knows only which thing it stands for, and looks it up every time it is asked something.
#[repr(C)]
struct Element {
    /// One for every face. Whoever holds a face, holds the address of its place in here.
    tables: [*const c_void; 7],
    shares: AtomicU32,
    window: Handle,
    /// 0 is the window itself.
    id: u64,
}

struct Table<const N: usize>([*const c_void; N]);
// SAFETY: only the addresses of functions, which never change.
unsafe impl<const N: usize> Sync for Table<N> {}

static SIMPLE_TABLE: Table<7> = Table([ask::<SIMPLE> as *const c_void, share as *const c_void, unshare::<SIMPLE> as *const c_void, options as *const c_void, pattern as *const c_void, property as *const c_void, host as *const c_void]);
static PIECE_TABLE: Table<9> = Table([ask::<PIECE> as *const c_void, share_as::<PIECE> as *const c_void, unshare::<PIECE> as *const c_void, walk as *const c_void, number as *const c_void, place as *const c_void, others as *const c_void, focus as *const c_void, root as *const c_void]);
static ROOT_TABLE: Table<5> = Table([ask::<ROOT> as *const c_void, share_as::<ROOT> as *const c_void, unshare::<ROOT> as *const c_void, at_point as *const c_void, focused as *const c_void]);
static PRESS_TABLE: Table<4> = Table([ask::<PRESS> as *const c_void, share_as::<PRESS> as *const c_void, unshare::<PRESS> as *const c_void, press as *const c_void]);
static FILL_TABLE: Table<6> = Table([ask::<FILL> as *const c_void, share_as::<FILL> as *const c_void, unshare::<FILL> as *const c_void, fill as *const c_void, value as *const c_void, never as *const c_void]);
static PICK_TABLE: Table<8> = Table([ask::<PICK> as *const c_void, share_as::<PICK> as *const c_void, unshare::<PICK> as *const c_void, pick_only as *const c_void, pick as *const c_void, unpick as *const c_void, is_picked as *const c_void, holder as *const c_void]);
static TICK_TABLE: Table<5> = Table([ask::<TICK> as *const c_void, share_as::<TICK> as *const c_void, unshare::<TICK> as *const c_void, tick as *const c_void, is_ticked as *const c_void]);

/// Makes one share of a new element. Gives its address as the face that is asked for.
fn make(window: Handle, id: u64, face: usize) -> Object {
    let tables = [SIMPLE_TABLE.0.as_ptr().cast(), PIECE_TABLE.0.as_ptr().cast(), ROOT_TABLE.0.as_ptr().cast(), PRESS_TABLE.0.as_ptr().cast(), FILL_TABLE.0.as_ptr().cast(), PICK_TABLE.0.as_ptr().cast(), TICK_TABLE.0.as_ptr().cast()];
    let element = Box::into_raw(Box::new(Element { tables, shares: AtomicU32::new(1), window, id }));
    // SAFETY: a face is one of the seven places at its start.
    unsafe { element.cast::<*const c_void>().add(face).cast() }
}

/// From one of its faces back to the element.
///
/// # Safety
/// `this` is the face with number `FACE` of a living element.
unsafe fn whole<const FACE: usize>(this: Object) -> *mut Element {
    // SAFETY: the faces stand next to each other at its start.
    unsafe { this.cast::<*const c_void>().sub(FACE).cast() }
}

unsafe extern "system" fn ask<const FACE: usize>(this: Object, kind: *const Guid, into: *mut Object) -> i32 {
    // SAFETY: Windows passes a living face and a place to write to, as documented.
    unsafe {
        let element = whole::<FACE>(this);
        let found = if *kind == I_UNKNOWN { Some(SIMPLE) } else { FACES.iter().position(|f| f == &*kind) };
        // Only the window is a root, and it cannot be pressed.
        let found = found.filter(|&f| f <= PIECE || (f == ROOT) == ((*element).id == 0));
        *into = match found {
            Some(face) => {
                (*element).shares.fetch_add(1, Ordering::Relaxed);
                element.cast::<*const c_void>().add(face).cast()
            }
            None => null_mut(),
        };
        if found.is_some() { FINE } else { UNKNOWN }
    }
}

unsafe extern "system" fn share(this: Object) -> u32 {
    // SAFETY: passed on.
    unsafe { share_as::<SIMPLE>(this) }
}

unsafe extern "system" fn share_as<const FACE: usize>(this: Object) -> u32 {
    // SAFETY: a living face. Shares are counted so that any thread may do it.
    unsafe { (*whole::<FACE>(this)).shares.fetch_add(1, Ordering::Relaxed) + 1 }
}

unsafe extern "system" fn unshare<const FACE: usize>(this: Object) -> u32 {
    // SAFETY: a living face. Whoever gives back the last share does not use it any more.
    unsafe {
        let element = whole::<FACE>(this);
        let left = (*element).shares.fetch_sub(1, Ordering::AcqRel) - 1;
        if left == 0 {
            drop(Box::from_raw(element));
        }
        left
    }
}

/// Looks up what the app says about it now. None if it is gone, or if the app is in the middle of something.
///
/// # Safety
/// `this` is the face with number `FACE` of a living element.
unsafe fn look<const FACE: usize, T>(this: Object, f: impl FnOnce(&Heard, u64, Handle) -> Option<T>) -> Option<T> {
    // SAFETY: passed on.
    let (window, id) = unsafe { ((*whole::<FACE>(this)).window, (*whole::<FACE>(this)).id) };
    let state = state_near(window)?;
    let app = state.app.try_borrow().ok()?;
    f(app.as_ref()?.heard()?, id, window)
}

/// As `look`, for one thing that is not the window itself.
///
/// # Safety
/// As above.
unsafe fn look_at<const FACE: usize, T>(this: Object, f: impl FnOnce(&Heard, &Thing) -> Option<T>) -> Option<T> {
    // SAFETY: passed on.
    unsafe { look::<FACE, T>(this, |heard, id, _| f(heard, heard.things.iter().find(|t| t.id == id)?)) }
}

/// The state, but only on the window's own thread. We ask Windows to call us there, and make sure of it.
fn state_near(window: Handle) -> Option<std::rc::Rc<State>> {
    // SAFETY: only asks.
    let near = unsafe { GetWindowThreadProcessId(window, null_mut()) == GetCurrentThreadId() };
    near.then(|| state_of(window)).flatten()
}

/// Lets the person do something with it.
///
/// # Safety
/// As above.
unsafe fn touch<const FACE: usize>(this: Object, how: Touch) -> i32 {
    // SAFETY: passed on.
    let (window, id) = unsafe { ((*whole::<FACE>(this)).window, (*whole::<FACE>(this)).id) };
    let done = state_near(window).and_then(|state| state.app(|app| app.touch(id, how)));
    if done == Some(true) { FINE } else { GONE }
}

// ---------- What it is ----------

unsafe extern "system" fn options(_: Object, into: *mut i32) -> i32 {
    // SAFETY: a place to write to. 2: we answer from inside our own program (with 1, all we tell is lost without a word).
    // 32: only call us on the window's thread.
    unsafe { *into = 0x22 };
    FINE
}

fn can(thing: &Thing, face: usize) -> bool {
    match face {
        PRESS => matches!(thing.role, Role::Button | Role::Choice | Role::Tick | Role::Tab | Role::Row | Role::Line),
        FILL => thing.role == Role::Field,
        TICK => thing.role == Role::Tick,
        _ => thing.on.is_some() && thing.role != Role::Tick,
    }
}

unsafe extern "system" fn pattern(this: Object, which: i32, into: *mut Object) -> i32 {
    // SAFETY: as documented. The element gets one more share for whoever asked.
    unsafe {
        *into = null_mut();
        let face = match which {
            10000 => PRESS,
            10002 => FILL,
            10010 => PICK,
            10015 => TICK,
            _ => return FINE,
        };
        if look_at::<SIMPLE, _>(this, |_, thing| Some(can(thing, face))) == Some(true) {
            share_as::<SIMPLE>(this);
            *into = this.cast::<*const c_void>().add(face).cast();
        }
    }
    FINE
}

fn kind_of(role: Role) -> i32 {
    match role {
        Role::Words => 50020,
        Role::Button => 50000,
        Role::Choice => 50013,
        Role::Tick => 50002,
        Role::Tab => 50019,
        Role::Row => 50007,
        Role::Line => 50011,
        Role::Field => 50004,
        Role::Tabs => 50018,
        Role::List => 50008,
        Role::Menu => 50009,
        Role::Dialog => 50032,
    }
}

unsafe extern "system" fn property(this: Object, which: i32, into: *mut Any) -> i32 {
    // SAFETY: as documented, with a place to write to.
    unsafe {
        *into = Any::NOTHING;
        if (*whole::<SIMPLE>(this)).id == 0 {
            return FINE; // Windows knows all about the window itself
        }
        let text = |t: &str| if t.is_empty() { Any::NOTHING } else { Any::text(t) };
        let found = look_at::<SIMPLE, _>(this, |heard, thing| {
            Some(match which {
                30002 => Any::number(std::process::id() as i32),
                30003 => Any::number(kind_of(thing.role)),
                30005 => text(&thing.name),
                30006 => text(&thing.keys),
                30008 => Any::yes(heard.focus == Some(thing.id)),
                30009 => Any::yes(!matches!(thing.role, Role::Words | Role::Tabs | Role::List | Role::Menu | Role::Dialog)),
                30174 => Any::yes(thing.role == Role::Dialog),
                30010 | 30016 | 30017 => Any::yes(true),
                30013 => text(&thing.more),
                30022 => Any::yes(false),
                30152 => thing.count.map_or(Any::NOTHING, |c| Any::number(c.0 as i32)),
                30153 => thing.count.map_or(Any::NOTHING, |c| Any::number(c.1 as i32)),
                _ => Any::NOTHING,
            })
        });
        match found {
            Some(found) => *into = found,
            None => return GONE,
        }
    }
    FINE
}

unsafe extern "system" fn host(this: Object, into: *mut Object) -> i32 {
    // SAFETY: as documented.
    unsafe {
        *into = null_mut();
        let element = whole::<SIMPLE>(this);
        match between() {
            Some(between) if (*element).id == 0 => (between.host)((*element).window, into),
            _ => FINE,
        }
    }
}

// ---------- Where it is ----------

/// What stands next to it, in it or around it. 0 is the window. None if there is nothing.
fn next_to(heard: &Heard, id: u64, way: i32) -> Option<u64> {
    let inside = |holder: u64| heard.things.iter().filter(move |t| t.inside == holder).map(|t| t.id);
    let holder = || heard.things.iter().find(|t| t.id == id).map(|t| t.inside);
    match way {
        0 => holder(),
        1 => inside(holder()?).skip_while(|&n| n != id).nth(1),
        2 => inside(holder()?).take_while(|&n| n != id).last(),
        3 => inside(id).next(),
        _ => inside(id).next_back(),
    }
}

unsafe extern "system" fn walk(this: Object, way: i32, into: *mut Object) -> i32 {
    // SAFETY: as documented, with a place to write to.
    unsafe {
        *into = look::<PIECE, _>(this, |heard, id, window| next_to(heard, id, way).map(|to| make(window, to, PIECE))).unwrap_or(null_mut());
    }
    FINE
}

unsafe extern "system" fn number(this: Object, into: *mut *mut c_void) -> i32 {
    // SAFETY: as documented. The list belongs to whoever asked.
    unsafe {
        let id = (*whole::<PIECE>(this)).id;
        *into = null_mut();
        if id != 0 {
            let list = SafeArrayCreateVector(3, 0, 3);
            // 3 means: after the number of the window.
            for (at, part) in [3, (id >> 32) as i32, id as i32].iter().enumerate() {
                SafeArrayPutElement(list, &(at as i32), (&raw const *part).cast());
            }
            *into = list;
        }
    }
    FINE
}

unsafe extern "system" fn place(this: Object, into: *mut [f64; 4]) -> i32 {
    // SAFETY: as documented, with a place to write to.
    unsafe {
        *into = [0.0; 4];
        let window = (*whole::<PIECE>(this)).window;
        let Some(scale) = state_near(window).map(|s| s.scale.get()) else { return GONE };
        let found = look::<PIECE, _>(this, |heard, id, _| {
            if id == 0 {
                let mut area = Box4::default();
                GetClientRect(window, &mut area);
                return Some([0, 0, area.right, area.bottom]);
            }
            let r = heard.things.iter().find(|t| t.id == id)?.place;
            Some([r.x, r.y, r.w, r.h].map(|n| (n * scale).round() as i32))
        });
        let Some([x, y, w, h]) = found else { return GONE };
        let mut at = Point { x, y };
        ClientToScreen(window, &mut at);
        *into = [at.x, at.y, w, h].map(f64::from);
    }
    FINE
}

unsafe extern "system" fn others(_: Object, into: *mut *mut c_void) -> i32 {
    // SAFETY: a place to write to. There are no other windows in ours.
    unsafe { *into = null_mut() };
    FINE
}

unsafe extern "system" fn focus(this: Object) -> i32 {
    // SAFETY: passed on.
    unsafe { if (*whole::<PIECE>(this)).id == 0 { FINE } else { touch::<PIECE>(this, Touch::Focus) } }
}

unsafe extern "system" fn root(this: Object, into: *mut Object) -> i32 {
    // SAFETY: as documented, with a place to write to.
    unsafe { *into = make((*whole::<PIECE>(this)).window, 0, ROOT) };
    FINE
}

/// What is at this point. Nothing holds more than what is in it, so what is held goes first.
fn found_at(heard: &Heard, x: f32, y: f32) -> u64 {
    let holds = |t: &&Thing| matches!(t.role, Role::Tabs | Role::List | Role::Menu | Role::Dialog);
    let mut here: Vec<&Thing> = heard.things.iter().filter(|t| t.place.has(x, y)).collect();
    here.reverse(); // later ones lie on top
    here.iter().find(|t| !holds(t)).or(here.first()).map_or(0, |t| t.id)
}

unsafe extern "system" fn at_point(this: Object, x: f64, y: f64, into: *mut Object) -> i32 {
    // SAFETY: as documented, with a place to write to.
    unsafe {
        let window = (*whole::<ROOT>(this)).window;
        let mut at = Point { x: x as i32, y: y as i32 };
        ScreenToClient(window, &mut at);
        let scale = state_near(window).map_or(1.0, |s| s.scale.get());
        *into = look::<ROOT, _>(this, |heard, _, _| Some(make(window, found_at(heard, at.x as f32 / scale, at.y as f32 / scale), PIECE))).unwrap_or(null_mut());
    }
    FINE
}

unsafe extern "system" fn focused(this: Object, into: *mut Object) -> i32 {
    // SAFETY: as documented, with a place to write to.
    unsafe { *into = look::<ROOT, _>(this, |heard, _, window| heard.focus.map(|id| make(window, id, PIECE))).unwrap_or(null_mut()) };
    FINE
}

// ---------- What can be done with it ----------

unsafe extern "system" fn press(this: Object) -> i32 {
    // SAFETY: passed on.
    unsafe { touch::<PRESS>(this, Touch::Press) }
}

unsafe extern "system" fn fill(this: Object, words: *const u16) -> i32 {
    // SAFETY: the text ends in 0, or there is none.
    unsafe {
        let length = if words.is_null() { 0 } else { (0..).take_while(|&n| *words.add(n) != 0).count() };
        let words = (0..length).map(|n| *words.add(n)).collect();
        touch::<FILL>(this, Touch::Fill(words))
    }
}

unsafe extern "system" fn value(this: Object, into: *mut *mut u16) -> i32 {
    // SAFETY: as documented. The text belongs to whoever asked.
    unsafe {
        let found = look_at::<FILL, _>(this, |_, thing| Some(own_text(&thing.value)));
        *into = found.unwrap_or(null_mut());
        if found.is_some() { FINE } else { GONE }
    }
}

unsafe extern "system" fn never(_: Object, into: *mut i32) -> i32 {
    // SAFETY: a place to write to.
    unsafe { *into = 0 };
    FINE
}

unsafe extern "system" fn tick(this: Object) -> i32 {
    // SAFETY: passed on.
    unsafe { touch::<TICK>(this, Touch::Press) }
}

unsafe extern "system" fn is_ticked(this: Object, into: *mut i32) -> i32 {
    // SAFETY: as documented, with a place to write to.
    unsafe {
        let found = look_at::<TICK, _>(this, |_, thing| thing.on);
        *into = (found == Some(true)) as i32;
        if found.is_some() { FINE } else { GONE }
    }
}

unsafe extern "system" fn pick_only(this: Object) -> i32 {
    // SAFETY: passed on.
    unsafe { touch::<PICK>(this, Touch::Pick { on: true, only: true }) }
}

unsafe extern "system" fn pick(this: Object) -> i32 {
    // SAFETY: passed on.
    unsafe { touch::<PICK>(this, Touch::Pick { on: true, only: false }) }
}

unsafe extern "system" fn unpick(this: Object) -> i32 {
    // SAFETY: passed on.
    unsafe { touch::<PICK>(this, Touch::Pick { on: false, only: false }) }
}

unsafe extern "system" fn is_picked(this: Object, into: *mut i32) -> i32 {
    // SAFETY: as documented, with a place to write to.
    unsafe {
        let found = look_at::<PICK, _>(this, |_, thing| thing.on);
        *into = (found == Some(true)) as i32;
        if found.is_some() { FINE } else { GONE }
    }
}

unsafe extern "system" fn holder(_: Object, into: *mut Object) -> i32 {
    // SAFETY: a place to write to.
    unsafe { *into = null_mut() };
    FINE
}

// ---------- Telling what happens ----------

/// What the readers of a window were told last.
#[derive(Default)]
pub struct Reader {
    asked: Cell<bool>,
    told: RefCell<Told>,
}

#[derive(Clone, Default, PartialEq)]
struct Told {
    focus: Option<u64>,
    value: String,
    on: Option<bool>,
    news: String,
    things: Vec<u64>,
}

/// A program wants to know what is in the window.
pub fn answer(window: Handle, state: &State, a: usize, b: isize) -> isize {
    let Some(between) = between() else { return 0 };
    if !state.reader.asked.replace(true) {
        Window(window).redraw(); // and with that it hears where the keys are
    }
    // SAFETY: the window is ours. Being called on this thread needs the first line, and asking for it twice does no harm.
    unsafe {
        OleInitialize(null_mut());
        let root = Shared(make(window, 0, SIMPLE));
        (between.answer)(window, a, b, root.0)
    }
}

/// The window was drawn. `still` means nothing in it is moving any more.
pub fn drawn(window: Handle, state: &State, still: bool) {
    if !state.reader.asked.get() {
        return;
    }
    let Some(between) = between() else { return };
    // SAFETY: only asks.
    if unsafe { (between.listening)() } == 0 {
        return;
    }
    let now = {
        let Ok(app) = state.app.try_borrow() else { return };
        let Some(heard) = app.as_ref().and_then(|app| app.heard()) else { return };
        let at = heard.focus.and_then(|id| heard.things.iter().find(|t| t.id == id));
        Told {
            focus: at.map(|t| t.id),
            value: at.map(|t| t.value.clone()).unwrap_or_default(),
            on: at.and_then(|t| t.on),
            news: heard.news.clone(),
            // While things glide along, only what is next to be heard matters.
            things: if still { heard.things.iter().map(|t| t.id).collect() } else { state.reader.told.borrow().things.clone() },
        }
    };
    // Put away first: telling may bring us right back here.
    let before = state.reader.told.replace(now.clone());
    if now == before {
        return;
    }
    let root = Shared(make(window, 0, SIMPLE));
    // SAFETY: forms as documented. Every object lives through its call, and every text is freed once.
    unsafe {
        if now.things != before.things {
            (between.rebuilt)(root.0, 2, null_mut(), 0);
        }
        if let Some(id) = now.focus {
            let thing = Shared(make(window, id, SIMPLE));
            if now.focus != before.focus {
                (between.happened)(thing.0, 20005);
            } else {
                if now.value != before.value {
                    let (old, new) = (Any::text(&before.value), Any::text(&now.value));
                    (between.changed)(thing.0, 30045, old, new);
                    SysFreeString(old.value as *mut u16);
                    SysFreeString(new.value as *mut u16);
                }
                if let (Some(old), Some(new)) = (before.on, now.on)
                    && old != new
                {
                    (between.changed)(thing.0, 30079, Any::yes(old), Any::yes(new));
                    (between.happened)(thing.0, if new { 20010 } else { 20011 });
                }
            }
        }
        if let Some(say) = between.say
            && now.news != before.news
            && !now.news.is_empty()
        {
            let (words, name) = (own_text(&now.news), own_text("news"));
            say(root.0, 4, 3, words, name); // of what is said quickly after each other, only the last is heard
            SysFreeString(words);
            SysFreeString(name);
        }
    }
}

/// The window closes, so nothing in it can be asked about any more.
pub fn gone(window: Handle, state: &State) {
    if state.reader.asked.get()
        && let Some(between) = between()
    {
        // SAFETY: the documented way to say goodbye.
        unsafe { (between.answer)(window, 0, 0, null_mut()) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rect;

    fn heard() -> Heard {
        let thing = |id, inside, role, y, h| Thing { id, inside, role, place: rect(0.0, y, 100.0, h), ..Thing::default() };
        Heard { things: vec![thing(1, 0, Role::Field, 0.0, 20.0), thing(2, 0, Role::List, 20.0, 60.0), thing(3, 2, Role::Row, 20.0, 20.0), thing(4, 2, Role::Row, 40.0, 20.0), thing(5, 0, Role::Button, 80.0, 20.0)], ..Heard::default() }
    }

    #[test]
    fn walking_around() {
        let heard = heard();
        let ways = |id| [0, 1, 2, 3, 4].map(|way| next_to(&heard, id, way));
        assert_eq!(ways(0), [None, None, None, Some(1), Some(5)]);
        assert_eq!(ways(1), [Some(0), Some(2), None, None, None]);
        assert_eq!(ways(2), [Some(0), Some(5), Some(1), Some(3), Some(4)]);
        assert_eq!(ways(3), [Some(2), Some(4), None, None, None]);
        assert_eq!(ways(4), [Some(2), None, Some(3), None, None]);
        assert_eq!(ways(9), [None; 5], "not there any more");
    }

    #[test]
    fn what_is_at_a_point() {
        let heard = heard();
        assert_eq!([10.0, 30.0, 50.0, 70.0, 90.0, 200.0].map(|y| found_at(&heard, 5.0, y)), [1, 3, 4, 2, 5, 0]);
    }

    /// Every face must lead back to the same element, and the last share must be the end of it.
    #[test]
    fn faces_and_shares() {
        let mut other = null_mut();
        // SAFETY: the element is ours, and is not used after its last share is given back.
        unsafe {
            let first = make(null_mut(), 7, SIMPLE);
            for face in [PIECE, PRESS, FILL, PICK, TICK] {
                assert_eq!(ask::<SIMPLE>(first, &FACES[face], &mut other), FINE);
                assert_eq!(other, first.cast::<*const c_void>().add(face).cast());
                assert_eq!(call!(other, 2, () -> u32,), 1);
            }
            assert_eq!(ask::<SIMPLE>(first, &FACES[ROOT], &mut other), UNKNOWN, "only the window is a root");
            assert!(other.is_null());
            assert_eq!(call!(first, 2, () -> u32,), 0);
            let window = make(null_mut(), 0, ROOT);
            assert_eq!(ask::<ROOT>(window, &I_UNKNOWN, &mut other), FINE);
            assert_eq!(ask::<ROOT>(window, &FACES[PRESS], &mut Object::cast(null_mut::<c_void>())), UNKNOWN);
            assert_eq!(call!(other, 2, () -> u32,), 1);
            assert_eq!(call!(window, 2, () -> u32,), 0);
        }
    }
}