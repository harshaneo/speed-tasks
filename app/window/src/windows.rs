//! Everything a window needs from Windows: the window itself, drawing, text, pictures and the clipboard.
//! With the files of the same name in `base` and `change`, this is the only place with unsafe code.
#![allow(unsafe_code)]

use crate::shape::{self, Step};
use crate::{App, Button, Colour, Event, Fate, Font, Held, Load, Part, Rect};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::mem::{size_of, transmute, zeroed};
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::JoinHandle;

type Handle = *mut c_void;
type Object = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Box4<T> {
    left: T,
    top: T,
    right: T,
    bottom: T,
}

/// A place with round corners: how round they are across and down.
#[repr(C)]
struct Rounded(Box4<f32>, f32, f32);

#[repr(C)]
struct Message {
    window: Handle,
    what: u32,
    a: usize,
    b: isize,
    time: u32,
    at: Point,
    more: u32,
}

#[repr(C)]
struct Class {
    bytes: u32,
    style: u32,
    answer: unsafe extern "system" fn(Handle, u32, usize, isize) -> isize,
    extra: [i32; 2],
    program: Handle,
    icon: Handle,
    cursor: Handle,
    brush: Handle,
    menu: *const u16,
    name: *const u16,
    small_icon: Handle,
}

#[repr(C)]
struct MonitorInfo {
    bytes: u32,
    whole: Box4<i32>,
    work: Box4<i32>,
    flags: u32,
}

#[repr(C)]
struct MinMax {
    reserved: Point,
    max_size: Point,
    max_at: Point,
    min_track: Point,
    max_track: Point,
}

#[repr(C)]
struct TrackMouse {
    bytes: u32,
    flags: u32,
    window: Handle,
    time: u32,
}

#[repr(C)]
struct BitmapHeader {
    bytes: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    rest: [u32; 6],
    colours: [u32; 4],
}

#[repr(C)]
struct Bitmap {
    kind: i32,
    width: i32,
    height: i32,
    row_bytes: i32,
    planes: u16,
    bits: u16,
    data: *const c_void,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassExW(class: *const Class) -> u16;
    fn CreateWindowExW(more_style: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Handle, menu: Handle, program: Handle, extra: *mut c_void) -> Handle;
    fn DefWindowProcW(window: Handle, what: u32, a: usize, b: isize) -> isize;
    fn GetMessageW(message: *mut Message, window: Handle, first: u32, last: u32) -> i32;
    fn TranslateMessage(message: *const Message) -> i32;
    fn DispatchMessageW(message: *const Message) -> isize;
    fn PostMessageW(window: Handle, what: u32, a: usize, b: isize) -> i32;
    fn PostQuitMessage(code: i32);
    fn SetTimer(window: Handle, id: usize, after: u32, call: *const c_void) -> usize;
    fn KillTimer(window: Handle, id: usize) -> i32;
    fn InvalidateRect(window: Handle, part: *const Box4<i32>, erase: i32) -> i32;
    fn ValidateRect(window: Handle, part: *const Box4<i32>) -> i32;
    fn GetClientRect(window: Handle, into: *mut Box4<i32>) -> i32;
    fn GetWindowRect(window: Handle, into: *mut Box4<i32>) -> i32;
    fn SetCapture(window: Handle) -> Handle;
    fn ReleaseCapture() -> i32;
    fn TrackMouseEvent(track: *mut TrackMouse) -> i32;
    fn LoadCursorW(program: Handle, name: *const u16) -> Handle;
    fn LoadIconW(program: Handle, name: *const u16) -> Handle;
    fn SetCursor(cursor: Handle) -> Handle;
    fn ShowWindow(window: Handle, how: i32) -> i32;
    fn SetForegroundWindow(window: Handle) -> i32;
    fn IsZoomed(window: Handle) -> i32;
    fn IsWindowVisible(window: Handle) -> i32;
    fn ScreenToClient(window: Handle, at: *mut Point) -> i32;
    fn GetKeyState(key: i32) -> i16;
    fn MonitorFromPoint(at: Point, else_which: u32) -> Handle;
    fn MonitorFromWindow(window: Handle, else_which: u32) -> Handle;
    fn GetMonitorInfoW(monitor: Handle, info: *mut MonitorInfo) -> i32;
    fn GetCursorPos(at: *mut Point) -> i32;
    fn SystemParametersInfoW(what: u32, a: u32, b: *mut c_void, save: u32) -> i32;
    fn SetWindowPos(window: Handle, after: Handle, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn SetWindowLongPtrW(window: Handle, which: i32, value: isize) -> isize;
    fn GetWindowLongPtrW(window: Handle, which: i32) -> isize;
    fn SetWindowTextW(window: Handle, title: *const u16) -> i32;
    fn OpenClipboard(window: Handle) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn GetClipboardData(kind: u32) -> Handle;
    fn SetClipboardData(kind: u32, data: Handle) -> Handle;
    fn IsClipboardFormatAvailable(kind: u32) -> i32;
    fn RegisterClipboardFormatW(name: *const u16) -> u32;
    fn GetDC(window: Handle) -> Handle;
    fn ReleaseDC(window: Handle, dc: Handle) -> i32;
    fn ClientToScreen(window: Handle, at: *mut Point) -> i32;
    fn WindowFromPoint(at: Point) -> Handle;
    fn GetAncestor(window: Handle, which: u32) -> Handle;
    fn GetAsyncKeyState(key: i32) -> i16;
    fn GetSystemMetrics(which: i32) -> i32;
    fn GetSysColor(which: i32) -> u32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
    fn LoadLibraryExW(name: *const u16, file: Handle, flags: u32) -> Handle;
    fn GetProcAddress(library: Handle, name: *const u8) -> *const c_void;
    fn GetModuleHandleExW(flags: u32, name: *const c_void, into: *mut Handle) -> i32;
    fn GetModuleFileNameW(library: Handle, into: *mut u16, len: u32) -> u32;
    fn SetUnhandledExceptionFilter(call: unsafe extern "system" fn(*const Fault) -> i32) -> *const c_void;
    fn CreateNamedPipeW(name: *const u16, open: u32, mode: u32, most: u32, out: u32, into: u32, wait: u32, security: *const c_void) -> Handle;
    fn ConnectNamedPipe(pipe: Handle, later: *mut c_void) -> i32;
    fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
    fn GlobalFree(memory: Handle) -> Handle;
    fn GlobalLock(memory: Handle) -> *mut c_void;
    fn GlobalUnlock(memory: Handle) -> i32;
    fn GlobalSize(memory: Handle) -> usize;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn GetObjectW(object: Handle, bytes: i32, into: *mut c_void) -> i32;
    fn GetDIBits(dc: Handle, bitmap: Handle, first: u32, rows: u32, into: *mut c_void, info: *mut BitmapHeader, colours: u32) -> i32;
    fn DeleteObject(object: Handle) -> i32;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(window: Handle, what: *const u16, file: *const u16, more: *const u16, folder: *const u16, show: i32) -> isize;
    fn SHCreateItemFromParsingName(path: *const u16, bind: Object, kind: *const Guid, item: *mut Object) -> i32;
    fn SHOpenWithDialog(window: Handle, ask: *const OpenAs) -> i32;
    fn ILCreateFromPathW(path: *const u16) -> *mut c_void;
    fn ILFree(id: *mut c_void);
    fn ILCombine(folder: *const c_void, thing: *const c_void) -> *mut c_void;
    fn SHBindToObject(from: Object, id: *const c_void, bind: Object, kind: *const Guid, object: *mut Object) -> i32;
    fn SHCreateShellItemArrayFromIDLists(count: u32, ids: *const *mut c_void, items: *mut Object) -> i32;
    fn SHDoDragDrop(window: Handle, data: Object, source: Object, may: u32, effect: *mut u32) -> i32;
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, how: u32) -> i32;
    fn CoCreateInstance(what: *const Guid, outer: Object, how: u32, kind: *const Guid, object: *mut Object) -> i32;
    fn CoTaskMemFree(memory: *mut c_void);
    fn CoUninitialize();
    fn OleInitialize(reserved: *mut c_void) -> i32;
    fn RegisterDragDrop(window: Handle, target: *const Catcher) -> i32;
    fn RevokeDragDrop(window: Handle) -> i32;
    fn ReleaseStgMedium(medium: *mut Medium);
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegGetValueW(root: Handle, key: *const u16, value: *const u16, flags: u32, kind: *mut u32, into: *mut c_void, bytes: *mut u32) -> i32;
    fn RegOpenKeyExW(root: Handle, key: *const u16, options: u32, access: u32, into: *mut Handle) -> i32;
    fn RegEnumKeyExW(key: Handle, n: u32, name: *mut u16, long: *mut u32, reserved: *mut u32, class: *mut u16, class_long: *mut u32, time: *mut c_void) -> i32;
    fn RegCloseKey(key: Handle) -> i32;
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
struct Guid(u32, u16, u16, [u8; 8]);

const D2D_FACTORY: Guid = Guid(0x06152247, 0x6F50, 0x465A, [0x92, 0x45, 0x11, 0x8B, 0xFD, 0x3B, 0x60, 0x07]);
/// The first version that can unpack web fonts and read fonts from memory (Windows 10, early 2017).
const DWRITE_FACTORY: Guid = Guid(0x958DB99A, 0xBE2A, 0x4F09, [0xAF, 0x7D, 0x65, 0x18, 0x98, 0x03, 0xD1, 0xD3]);
const TEXT_LAYOUT_1: Guid = Guid(0x9064D822, 0x80A7, 0x465C, [0xA9, 0x86, 0xDF, 0x65, 0xF7, 0x8B, 0x8F, 0xEB]);
const ITEM_IMAGES: Guid = Guid(0xBCC18B79, 0xBA16, 0x442F, [0x80, 0xC4, 0x8A, 0x59, 0xC3, 0x0C, 0x46, 0x3B]);

const I_UNKNOWN: Guid = Guid(0, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const DATA_OBJECT: Guid = Guid(0x10E, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const DROP_TARGET: Guid = Guid(0x122, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const SHELL_FOLDER: Guid = Guid(0x214E6, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
/// Asks a list of files for the form in which they are dragged.
const AS_DATA: Guid = Guid(0xB8C0BD9F, 0xED24, 0x455C, [0x83, 0xE6, 0xD5, 0x39, 0x0C, 0x4F, 0xE8, 0xC4]);
/// For data whose owner can wait until we are done with it.
const WAITS: Guid = Guid(0x3D8B0590, 0xF691, 0x11D2, [0x8E, 0xA9, 0x00, 0x60, 0x97, 0xDF, 0x5B, 0xD4]);

/// Calls number `$slot` in the list of functions of a Windows object.
macro_rules! call {
    ($object:expr, $slot:literal, ($($kind:ty),*) $(-> $answer:ty)?, $($value:expr),* $(,)?) => {{
        let object: Object = $object;
        let table = *object.cast::<*const *const c_void>();
        let f: unsafe extern "system" fn(Object $(, $kind)*) $(-> $answer)? = transmute(*table.add($slot));
        f(object $(, $value)*)
    }};
}

#[path = "reader/windows.rs"]
mod reader;

#[path = "soft/windows.rs"]
mod soft;

#[path = "photo/windows.rs"]
mod photo;
pub use photo::{picture_about, picture_as, picture_seen, picture_small, many_pictures};
use photo::picture_dots;

#[path = "film/windows.rs"]
mod film;
pub use film::{film_about, film_made_up, film_make, film_start};

#[path = "more/windows.rs"]
mod more;
pub use more::{extras_of, let_in_front};

#[path = "facts/windows.rs"]
mod facts;
pub use facts::{Shield, facts_of, guards, seal_of, unlisted_guard, virus_list_date};

/// A Windows object that we hold one share of.
struct Shared(Object);

impl Shared {
    /// Takes over the object a Windows function just handed out.
    fn take(result: i32, object: Object) -> Option<Shared> {
        // Only made if there is one: an empty one would be given back, and that ends the program.
        (result >= 0 && !object.is_null()).then(|| Shared(object))
    }

    /// One more share of the same object.
    fn again(&self) -> Shared {
        // SAFETY: the object is alive, and the new share is given back once like every other. Slot 1 is AddRef.
        unsafe { call!(self.0, 1, () -> u32,) };
        Shared(self.0)
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        // SAFETY: we own one share, and give it back once. Slot 2 is Release in every Windows object.
        unsafe { call!(self.0, 2, () -> u32,) };
    }
}

fn ended(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// A function from one of Windows' own libraries, if this Windows has it.
fn function(library: &str, name: &std::ffi::CStr) -> Option<*const c_void> {
    let library = ended(library);
    // SAFETY: both texts end in 0. The flag means: only from the Windows folder, so nobody can slip in another file.
    let f = unsafe {
        let library = LoadLibraryExW(library.as_ptr(), null_mut(), 0x800);
        if library.is_null() { null() } else { GetProcAddress(library, name.to_bytes_with_nul().as_ptr()) }
    };
    (!f.is_null()).then_some(f)
}

// ---------- Text ----------

const OURS: &str = "Faculty Glyphic";
const FALLBACK: &str = "Segoe UI";

struct Writer {
    factory: Shared,
    /// Our own font. Without it Windows' own is used.
    fonts: Option<Shared>,
    formats: RefCell<HashMap<u32, Rc<Format>>>,
    /// How far the letters reach up and down, as a part of the size.
    reach: Cell<Option<(f32, f32)>>,
}

struct Format {
    format: Shared,
    dots: Option<Shared>,
}

#[repr(C)]
#[derive(Default)]
struct TextMetrics {
    left: f32,
    top: f32,
    width: f32,
    width_with_spaces: f32,
    height: f32,
    layout: [f32; 2],
    depth: u32,
    lines: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct LineMetrics {
    length: u32,
    spaces: u32,
    newline: u32,
    height: f32,
    baseline: f32,
    trimmed: i32,
}

#[repr(C)]
#[derive(Default)]
struct HitMetrics {
    position: u32,
    length: u32,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    level: u32,
    is_text: i32,
    is_trimmed: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct TextRange {
    start: u32,
    length: u32,
}

/// Reads our font out of the program itself.
fn load_fonts(factory: &Shared) -> Option<Shared> {
    // SAFETY: every object comes from the call before it, was checked, and is used by its documented slots.
    // The font bytes are part of the program, so they stay where they are as long as it runs.
    unsafe {
        let mut loader = null_mut();
        let loader = Shared::take(call!(factory.0, 44, (*mut Object) -> i32, &mut loader), loader)?;
        if call!(factory.0, 13, (Object) -> i32, loader.0) < 0 {
            return None;
        }
        let mut builder = null_mut();
        let builder = Shared::take(call!(factory.0, 43, (*mut Object) -> i32, &mut builder), builder)?;
        let bytes = include_bytes!("../../../brand/fonts/faculty-glyphic.ttf");
        let mut file = null_mut();
        let result = call!(loader.0, 4, (Object, *const u8, u32, Object, *mut Object) -> i32, factory.0, bytes.as_ptr(), bytes.len() as u32, null_mut(), &mut file);
        let file = Shared::take(result, file)?;
        if call!(builder.0, 7, (Object) -> i32, file.0) < 0 {
            return None;
        }
        let mut set = null_mut();
        let set = Shared::take(call!(builder.0, 6, (*mut Object) -> i32, &mut set), set)?;
        let mut fonts = null_mut();
        let result = call!(factory.0, 37, (Object, *mut Object) -> i32, set.0, &mut fonts);
        std::mem::forget(loader); // Windows keeps using it
        Shared::take(result, fonts)
    }
}

fn text_factory() -> Option<Shared> {
    let create = function("dwrite.dll", c"DWriteCreateFactory")?;
    let mut factory = null_mut();
    // SAFETY: this is the documented form of DWriteCreateFactory. 0 is "shared with other programs".
    let result = unsafe {
        let create: unsafe extern "system" fn(i32, *const Guid, *mut Object) -> i32 = transmute(create);
        create(0, &DWRITE_FACTORY, &mut factory)
    };
    Shared::take(result, factory)
}

/// Unpacks a web font into a plain one. Only used by the tool that prepares our fonts.
pub fn fonts_from(web_font: &[u8]) -> Option<Vec<u8>> {
    let factory = text_factory()?;
    // SAFETY: slots and forms as documented; the piece of memory is read before it is given back.
    unsafe {
        let mut stream = null_mut();
        let result = call!(factory.0, 47, (i32, *const u8, u32, *mut Object) -> i32, 2, web_font.as_ptr(), web_font.len() as u32, &mut stream);
        let stream = Shared::take(result, stream)?;
        let (mut bytes, mut start, mut context) = (0u64, null::<u8>(), null_mut::<c_void>());
        if call!(stream.0, 5, (*mut u64) -> i32, &mut bytes) < 0 || call!(stream.0, 3, (*mut *const u8, u64, u64, *mut *mut c_void) -> i32, &mut start, 0, bytes, &mut context) < 0 {
            return None;
        }
        let font = std::slice::from_raw_parts(start, bytes as usize).to_vec();
        call!(stream.0, 4, (*mut c_void), context);
        Some(font)
    }
}

impl Writer {
    fn new() -> Option<Writer> {
        let factory = text_factory()?;
        let fonts = load_fonts(&factory);
        Some(Writer { factory, fonts, formats: RefCell::default(), reach: Cell::default() })
    }

    /// `size` is in dots of the screen.
    fn format(&self, size: f32) -> Option<Rc<Format>> {
        let mut formats = self.formats.borrow_mut();
        if let Some(format) = formats.get(&size.to_bits()) {
            return Some(format.clone());
        }
        if formats.len() > 100 {
            formats.clear(); // sizes change while a window is made bigger or smaller
        }
        let name = ended(if self.fonts.is_none() { FALLBACK } else { OURS });
        let fonts = self.fonts.as_ref().map_or(null_mut(), |f| f.0);
        let locale = ended("en-gb");
        let (mut format, mut dots) = (null_mut(), null_mut());
        // SAFETY: the texts end in 0 and live through the calls, slots and forms are as documented.
        let format = unsafe {
            let result = call!(self.factory.0, 15, (*const u16, Object, i32, i32, i32, f32, *const u16, *mut Object) -> i32,
                name.as_ptr(), fonts, 400, 0, 5, size, locale.as_ptr(), &mut format);
            let format = Shared::take(result, format)?;
            let dots = Shared::take(call!(self.factory.0, 20, (Object, *mut Object) -> i32, format.0, &mut dots), dots);
            Rc::new(Format { format, dots })
        };
        formats.insert(size.to_bits(), format.clone());
        Some(format)
    }

    fn reach(&self) -> (f32, f32) {
        if let Some(reach) = self.reach.get() {
            return reach;
        }
        let measure = || {
            let layout = self.layout(&[120], 100.0, 1e4, 1e4)?;
            let (mut line, mut count) = (LineMetrics::default(), 0);
            // SAFETY: room for one line, and that is what is said.
            let ok = unsafe { call!(layout.0, 59, (*mut LineMetrics, u32, *mut u32) -> i32, &mut line, 1, &mut count) };
            (ok >= 0).then_some((line.baseline / 100.0, (line.height - line.baseline) / 100.0))
        };
        let reach = measure().unwrap_or((1.0, 0.3));
        self.reach.set(Some(reach));
        reach
    }

    fn layout(&self, text: &[u16], size: f32, width: f32, height: f32) -> Option<Shared> {
        let format = self.format(size)?;
        let mut layout = null_mut();
        // SAFETY: the text is passed with its length and copied by the call.
        let result = unsafe { call!(self.factory.0, 18, (*const u16, u32, Object, f32, f32, *mut Object) -> i32, text.as_ptr(), text.len() as u32, format.format.0, width, height, &mut layout) };
        Shared::take(result, layout)
    }
}

/// Words that are measured and ready to be drawn.
pub struct Words {
    layout: Option<Shared>,
    scale: f32,
    pub w: f32,
    pub h: f32,
    pub lines: u32,
    /// From the top to the line the letters stand on.
    pub baseline: f32,
    /// Not all of it fits, so it ends in dots.
    pub cut: bool,
}

/// Words that were measured before. The same ones come back in every picture, and often twice in one.
struct Known {
    text: Vec<u16>,
    how: How,
    words: Words,
    /// The last picture they were in.
    seen: u64,
}

/// Everything besides the text that the outcome depends on: scale, size, spacing, line, and how much room there is.
type How = ([u32; 4], Option<(u32, u32)>);

/// So many are kept before those that are gone from the window are forgotten.
const MANY: usize = 600;

impl Words {
    fn again(&self) -> Words {
        Words { layout: self.layout.as_ref().map(Shared::again), ..*self }
    }

    /// Where the caret stands before this piece of the text: left, top and height.
    pub fn caret(&self, at: usize) -> (f32, f32, f32) {
        let (mut x, mut y, mut hit) = (0.0, 0.0, HitMetrics::default());
        if let Some(layout) = &self.layout {
            // SAFETY: everything written to is ours.
            unsafe { call!(layout.0, 65, (u32, i32, *mut f32, *mut f32, *mut HitMetrics) -> i32, at as u32, 0, &mut x, &mut y, &mut hit) };
        }
        (x / self.scale, y / self.scale, hit.height / self.scale)
    }

    /// How far from their left edge the first letters really begin. Big letters have some air there.
    pub fn air(&self) -> f32 {
        let mut over = Box4::<f32>::default();
        if let Some(layout) = &self.layout {
            // SAFETY: what is written to is ours.
            unsafe { call!(layout.0, 61, (*mut Box4<f32>) -> i32, &mut over) };
        }
        -over.left / self.scale
    }

    /// The place in the text that is nearest to a point.
    pub fn nearest(&self, x: f32, y: f32) -> usize {
        let (mut behind, mut inside, mut hit) = (0, 0, HitMetrics::default());
        if let Some(layout) = &self.layout {
            // SAFETY: everything written to is ours.
            unsafe { call!(layout.0, 64, (f32, f32, *mut i32, *mut i32, *mut HitMetrics) -> i32, x * self.scale, y * self.scale, &mut behind, &mut inside, &mut hit) };
        }
        (hit.position + if behind != 0 { hit.length } else { 0 }) as usize
    }
}

// ---------- Drawing ----------

/// A picture in memory: blue, green, red and how solid, for every dot.
pub struct Picture {
    id: u64,
    pub width: u32,
    pub height: u32,
    dots: Vec<u8>,
}

struct Target {
    target: Shared,
    brush: Shared,
    pictures: HashMap<u64, Shared>,
    /// How much room they take.
    bytes: usize,
    /// The screens beside the window, by their names, and the shadows.
    asides: HashMap<u32, soft::Aside>,
    shades: HashMap<[u32; 6], soft::Shade>,
}

/// The graphics card takes longer to start than everything else together. So the first pictures are made without it, and
/// it takes over once it is ready and nothing moves.
enum Card {
    /// The window has only just opened.
    Later,
    /// It is getting ready on a thread of its own, which says so with `READY`.
    Starting(JoinHandle<Option<Drawn>>),
    Ready(Drawn),
    /// It draws, or there is none and Windows does its work.
    Drawing,
}

/// What draws, and what makes the shapes for it. They belong together.
struct Drawn {
    factory: Shared,
    target: Target,
}

// SAFETY: none of these objects belongs to a thread. They only must not be used by two at once, and they are handed over
// whole: the thread that made them has ended by then.
unsafe impl Send for Drawn {}

/// The letters, for the thread that gets the graphics card ready.
struct Letters(Writer, Vec<f32>);

// SAFETY: the two objects in it are Windows' text factory and a list of fonts, which any number of threads may use at once.
// The rest is new and goes along.
unsafe impl Send for Letters {}

struct Drawer {
    /// What the first pictures are drawn with. It is made while Windows is still busy with the window.
    early: Option<JoinHandle<Option<Drawn>>>,
    factory: Shared,
    writer: Writer,
    window: Handle,
    target: Option<Target>,
    card: Card,
    /// How many pictures in a row went wrong.
    failed: u32,
    /// Shapes in dots of the screen, by their text, scale and whether their corners are put on whole dots.
    shapes: HashMap<(usize, u32, u32, bool), Option<Shared>>,
    known: RefCell<HashMap<u64, Known>>,
    /// So many pictures were drawn.
    frames: u64,
}

#[repr(C)]
struct TargetSettings {
    kind: i32,
    format: [i32; 2],
    dpi: [f32; 2],
    usage: i32,
    level: i32,
}

#[repr(C)]
struct WindowSettings {
    window: Handle,
    size: [u32; 2],
    present: i32,
}

#[repr(C)]
struct ArcSegment {
    to: [f32; 2],
    radius: [f32; 2],
    turned: f32,
    clockwise: i32,
    large: i32,
}

fn colour(c: Colour) -> [f32; 4] {
    let part = |n: u32| ((c >> n) & 255) as f32 / 255.0;
    [part(16), part(8), part(0), 1.0]
}

fn drawing_factory() -> Option<Shared> {
    let create = function("d2d1.dll", c"D2D1CreateFactory")?;
    let mut factory = null_mut();
    // SAFETY: this is the documented form of D2D1CreateFactory. 0 is "used from one thread at a time".
    let result = unsafe {
        let create: unsafe extern "system" fn(i32, *const Guid, *const c_void, *mut Object) -> i32 = transmute(create);
        create(0, &D2D_FACTORY, null(), &mut factory)
    };
    Shared::take(result, factory)
}

/// `kind` is 0 for the graphics card, if there is one, and 1 for doing without.
fn make_target(factory: &Shared, window: Handle, size: [u32; 2], kind: i32) -> Option<Target> {
    // 96 dots per inch: we count in dots of the screen and scale ourselves, so that edges land on whole dots.
    let settings = TargetSettings { kind, format: [0, 0], dpi: [96.0, 96.0], usage: 0, level: 0 };
    let window = WindowSettings { window, size, present: 0 };
    let (mut target, mut brush) = (null_mut(), null_mut());
    // SAFETY: slots and forms as documented, all structs are ours.
    unsafe {
        let result = call!(factory.0, 14, (*const TargetSettings, *const WindowSettings, *mut Object) -> i32, &settings, &window, &mut target);
        let target = Shared::take(result, target)?;
        let result = call!(target.0, 8, (*const [f32; 4], *const c_void, *mut Object) -> i32, &colour(0), null(), &mut brush);
        Some(Target { brush: Shared::take(result, brush)?, target, pictures: HashMap::new(), bytes: 0, asides: HashMap::new(), shades: HashMap::new() })
    }
}

/// How big the inside of a window is, in dots.
fn size_of_window(window: Handle) -> [u32; 2] {
    let mut area = Box4::default();
    // SAFETY: `area` is ours.
    unsafe { GetClientRect(window, &mut area) };
    [area.right.max(1) as u32, area.bottom.max(1) as u32]
}

/// Starts the graphics card for this window, and lets it draw every size of letter once where nobody sees it. What it
/// does the first time takes long, and would be felt later.
fn start_card(window: Handle, letters: &Letters) -> Option<Drawn> {
    let factory = drawing_factory()?;
    let target = make_target(&factory, window, size_of_window(window), 0)?;
    let Letters(writer, sizes) = letters;
    let (mut aside, mut brush) = (null_mut(), null_mut());
    let sample = crate::wide("abcdefghijklmnopqrstuvwxyz ABCDEFGHIJKLMNOPQRSTUVWXYZ 0123456789 .,:-_()");
    // SAFETY: slots and forms as documented. The picture aside is on the same card as the window, and begin and end
    // belong together. If any of it fails, the card is only a little slower the first time.
    unsafe {
        let room = [1200f32, 900f32];
        let result = call!(target.target.0, 12, (*const [f32; 2], *const c_void, *const c_void, i32, *mut Object) -> i32, &room, null(), null(), 0, &mut aside);
        if let Some(aside) = Shared::take(result, aside)
            && let Some(brush) = Shared::take(call!(aside.0, 8, (*const [f32; 4], *const c_void, *mut Object) -> i32, &colour(0x808080), null(), &mut brush), brush)
        {
            call!(aside.0, 48, (),);
            // Letters are only made sharp for the screen on a solid ground, as in the window.
            call!(aside.0, 47, (*const [f32; 4]), &colour(0xFFFFFF));
            for &size in sizes {
                if let Some(layout) = writer.layout(&sample, size, room[0], room[1]) {
                    call!(aside.0, 28, ([f32; 2], Object, Object, i32), [0.0, 0.0], layout.0, brush.0, 4);
                }
            }
            call!(aside.0, 49, (*mut u64, *mut u64) -> i32, null_mut(), null_mut());
        }
    }
    Some(Drawn { factory, target })
}

/// So often in a row the graphics card may fail before we do without it.
const TRIES: u32 = 3;

impl Drawer {
    fn new(window: Handle) -> Option<Drawer> {
        Some(Drawer { early: None, factory: drawing_factory()?, writer: Writer::new()?, window, target: None, card: Card::Later, failed: 0, shapes: HashMap::new(), known: RefCell::default(), frames: 0 })
    }

    /// Makes what the first pictures are drawn with, on a thread of its own.
    fn start_early(window: Handle) -> JoinHandle<Option<Drawn>> {
        let window = window as usize;
        std::thread::spawn(move || {
            let factory = drawing_factory()?;
            let target = make_target(&factory, window as Handle, size_of_window(window as Handle), 1)?;
            Some(Drawn { factory, target })
        })
    }

    /// Gets the graphics card ready while the window is already in use.
    fn call_card(&mut self) {
        if !matches!(self.card, Card::Later) {
            return;
        }
        let sizes = self.writer.formats.borrow().keys().map(|&size| f32::from_bits(size)).collect();
        let writer = Writer { factory: self.writer.factory.again(), fonts: self.writer.fonts.as_ref().map(Shared::again), formats: RefCell::default(), reach: Cell::default() };
        let (letters, window) = (Letters(writer, sizes), self.window as usize);
        self.card = Card::Starting(std::thread::spawn(move || {
            let letters = letters; // all of it, not only its parts
            let drawn = start_card(window as Handle, &letters);
            // SAFETY: sending a message is allowed from any thread, also after the window is gone.
            unsafe { PostMessageW(window as Handle, READY, 0, 0) };
            drawn
        }));
    }

    /// The thread has said that it is done.
    fn card_ready(&mut self) {
        if let Card::Starting(thread) = std::mem::replace(&mut self.card, Card::Drawing) {
            // Without a graphics card everything stays as it is.
            if let Ok(Some(drawn)) = thread.join() {
                self.card = Card::Ready(drawn);
            }
        }
    }

    /// Lets the graphics card draw from now on, if it is ready. True if it just took over.
    fn take_card(&mut self) -> bool {
        match std::mem::replace(&mut self.card, Card::Drawing) {
            Card::Ready(Drawn { factory, target }) => {
                self.shapes.clear(); // they belong to the old factory
                self.target = Some(target);
                self.factory = factory;
                true
            }
            other => {
                self.card = other;
                false
            }
        }
    }

    /// Draws the window once. True if there is more to come right away.
    fn frame(&mut self, app: &mut dyn App, scale: f32) -> bool {
        // If it did not work out, the target is made below.
        if let Some(early) = self.early.take()
            && let Ok(Some(Drawn { factory, target })) = early.join()
        {
            (self.factory, self.target) = (factory, Some(target));
        }
        let size = size_of_window(self.window);
        if self.target.is_none() {
            // Something went wrong while the card was still starting: then it is taken as soon as it is there.
            // A card that keeps failing is left alone.
            let first = if matches!(self.card, Card::Drawing) && self.failed < TRIES { 0 } else { 1 };
            self.target = make_target(&self.factory, self.window, size, first).or_else(|| make_target(&self.factory, self.window, size, 1 - first));
        }
        let Some(target) = &self.target else { return false };
        let object = target.target.0;
        // SAFETY: the target is alive, and begin and end belong together.
        unsafe {
            // Does nothing if the size is the same. If it cannot, a new target has the right size from the start.
            if call!(object, 58, (*const [u32; 2]) -> i32, &size) < 0 {
                self.target = None;
                return true;
            }
            call!(object, 48, (),);
        }
        self.frames += 1;
        if FORGET.swap(false, Relaxed)
            && let Some(target) = &mut self.target
        {
            (target.pictures, target.bytes) = (HashMap::new(), 0);
        }
        if self.known.borrow().len() > MANY {
            let last = self.frames - 1;
            self.known.borrow_mut().retain(|_, it| it.seen >= last);
        }
        let mut paint = Paint { drawer: self, scale, size: [size[0] as f32, size[1] as f32], clips: Vec::new(), turned: LEVEL, part: 1.0, outer: None };
        let more = app.draw(&mut paint);
        paint.aside_end();
        debug_assert!(paint.clips.is_empty());
        // SAFETY: as above. The two nulls say we do not need to know where it went wrong.
        let result = unsafe { call!(object, 49, (*mut u64, *mut u64) -> i32, null_mut(), null_mut()) };
        if result < 0 {
            // The graphics card was reset or the screen changed: everything on it has to be made again.
            // Drawn again right away, or the window would stay as it is. But not for ever.
            self.target = None;
            self.failed += 1;
            return self.failed <= 2 * TRIES;
        }
        self.failed = 0;
        more
    }

    fn shape(&mut self, path: &'static str, scale: [f32; 2], sharp: bool) -> Option<Object> {
        let key = (path.as_ptr() as usize ^ path.len() << 48, scale[0].to_bits(), scale[1].to_bits(), sharp);
        if self.shapes.len() > 1000 {
            self.shapes.clear();
        }
        if !self.shapes.contains_key(&key) {
            let shape = self.make_shape(path, scale, sharp);
            self.shapes.insert(key, shape);
        }
        self.shapes[&key].as_ref().map(|s| s.0)
    }

    fn make_shape(&self, path: &str, scale: [f32; 2], sharp: bool) -> Option<Shared> {
        self.make_steps(&shape::read(path)?, scale, sharp)
    }

    fn make_steps(&self, steps: &[Step], scale: [f32; 2], sharp: bool) -> Option<Shared> {
        let at = |p: [f32; 2]| {
            let p = [p[0] * scale[0], p[1] * scale[1]];
            if sharp { p.map(f32::round) } else { p }
        };
        let (mut shape, mut sink) = (null_mut(), null_mut());
        // SAFETY: slots and forms as documented. Every figure that is begun is ended before the sink is closed.
        unsafe {
            let shape = Shared::take(call!(self.factory.0, 10, (*mut Object) -> i32, &mut shape), shape)?;
            let sink = Shared::take(call!(shape.0, 17, (*mut Object) -> i32, &mut sink), sink)?;
            let mut open = false;
            for &step in steps {
                match step {
                    Step::Start(p) => {
                        if open {
                            call!(sink.0, 8, (i32), 1);
                        }
                        call!(sink.0, 5, ([f32; 2], i32), at(p), 0);
                        open = true;
                    }
                    Step::Line(p) => call!(sink.0, 10, ([f32; 2]), at(p)),
                    Step::Curve(a, b, to) => call!(sink.0, 11, (*const [[f32; 2]; 3]), &[at(a), at(b), at(to)]),
                    Step::Arc { to, radius, large, clockwise } => {
                        let arc = ArcSegment { to: at(to), radius: [radius[0] * scale[0], radius[1] * scale[1]], turned: 0.0, clockwise: clockwise as i32, large: large as i32 };
                        call!(sink.0, 14, (*const ArcSegment), &arc);
                    }
                    Step::Close => {
                        if open {
                            call!(sink.0, 8, (i32), 1);
                        }
                        open = false;
                    }
                }
            }
            if open {
                call!(sink.0, 8, (i32), 1);
            }
            (call!(sink.0, 9, () -> i32,) >= 0).then_some(shape)
        }
    }
}

/// Nothing is turned or moved.
const LEVEL: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// What an app draws with. It is there only while the window is being drawn.
pub struct Paint<'a> {
    drawer: &'a mut Drawer,
    scale: f32,
    size: [f32; 2],
    clips: Vec<Rect>,
    /// How everything is turned right now.
    turned: [f32; 6],
    /// How solid everything is right now.
    part: f32,
    outer: Option<soft::Outer>,
}

impl Paint<'_> {
    pub fn width(&self) -> f32 {
        self.size[0] / self.scale
    }

    pub fn height(&self) -> f32 {
        self.size[1] / self.scale
    }

    /// Dots of the screen for every unit of size.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Edges always land on whole dots, so nothing is ever soft.
    fn dots(&self, r: Rect) -> Box4<f32> {
        let s = self.scale;
        Box4 { left: (r.x * s).round(), top: (r.y * s).round(), right: (r.right() * s).round(), bottom: (r.bottom() * s).round() }
    }

    fn target(&self) -> Object {
        self.drawer.target.as_ref().map_or(null_mut(), |t| t.target.0)
    }

    fn brush(&self, c: Colour) -> Object {
        let brush = self.drawer.target.as_ref().map_or(null_mut(), |t| t.brush.0);
        let [red, green, blue, _] = colour(c);
        // SAFETY: a frame is only drawn with a target and its brush in place.
        unsafe { call!(brush, 8, (*const [f32; 4]), &[red, green, blue, self.part]) };
        brush
    }

    fn fill_dots(&mut self, r: Box4<f32>, c: Colour) {
        let brush = self.brush(c);
        // SAFETY: target and brush are alive during a frame.
        unsafe { call!(self.target(), 17, (*const Box4<f32>, Object), &r, brush) };
    }

    pub fn fill(&mut self, r: Rect, c: Colour) {
        let r = self.dots(r);
        if r.right > r.left && r.bottom > r.top {
            self.fill_dots(r, c);
        }
    }

    /// A level line. It has the same thickness everywhere, however the rest falls on the dots of the screen.
    pub fn line(&mut self, x: f32, bottom: f32, w: f32, thick: f32, c: Colour) {
        let mut r = self.dots(Rect { x, y: bottom, w, h: 0.0 });
        r.top = r.bottom - (thick * self.scale).round().max(1.0);
        if r.right > r.left {
            self.fill_dots(r, c);
        }
    }

    /// The edge of a place, drawn inside it.
    pub fn frame(&mut self, r: Rect, thick: f32, c: Colour) {
        let r = self.dots(r);
        let t = (thick * self.scale).round().max(1.0);
        self.fill_dots(Box4 { bottom: r.top + t, ..r }, c);
        self.fill_dots(Box4 { top: r.bottom - t, ..r }, c);
        self.fill_dots(Box4 { right: r.left + t, ..r }, c);
        self.fill_dots(Box4 { left: r.right - t, ..r }, c);
    }

    /// A round spot around a point.
    pub fn disc(&mut self, x: f32, y: f32, radius: f32, c: Colour) {
        #[repr(C)]
        struct Ellipse([f32; 2], f32, f32);
        let (s, brush) = (self.scale, self.brush(c));
        // SAFETY: target and brush are alive during a frame.
        unsafe { call!(self.target(), 21, (*const Ellipse, Object), &Ellipse([x * s, y * s], radius * s, radius * s), brush) };
    }

    /// A straight line in any direction, for small signs such as a check.
    pub fn stroke(&mut self, from: [f32; 2], to: [f32; 2], thick: f32, c: Colour) {
        let (s, brush) = (self.scale, self.brush(c));
        // SAFETY: as above. Null means a plain line without dashes.
        unsafe { call!(self.target(), 15, ([f32; 2], [f32; 2], Object, f32, Object), from.map(|n| n * s), to.map(|n| n * s), brush, thick * s, null_mut()) };
    }

    /// From here on everything is turned around this point, until `level`. Clockwise, a full circle is 2 pi.
    /// Set no clip while it is turned: clips stay level.
    pub fn turn(&mut self, x: f32, y: f32, by: f32) {
        let (x, y, sin, cos) = (x * self.scale, y * self.scale, by.sin(), by.cos());
        self.turned = [cos, sin, -sin, cos, x - x * cos + y * sin, y - x * sin - y * cos];
        self.moved([0.0, 0.0]);
    }

    pub fn level(&mut self) {
        self.turned = LEVEL;
        self.moved([0.0, 0.0]);
    }

    /// Moves what comes next, on top of how it is turned.
    fn moved(&mut self, by: [f32; 2]) {
        let t = self.turned;
        let all = [t[0], t[1], t[2], t[3], t[4] + by[0] * t[0] + by[1] * t[2], t[5] + by[0] * t[1] + by[1] * t[3]];
        // SAFETY: the target is alive during a frame, and the numbers are copied.
        unsafe { call!(self.target(), 30, (*const [f32; 6]), &all) };
    }

    /// Fills the area between these points.
    pub fn patch(&mut self, points: &[[f32; 2]], c: Colour) {
        let s = self.scale;
        let at = |p: &[f32; 2]| [p[0] * s, p[1] * s];
        let Some((first, rest)) = points.split_first() else { return };
        let brush = self.brush(c);
        let (mut shape, mut sink) = (null_mut(), null_mut());
        // SAFETY: slots and forms as documented, as in `make_shape`. The one figure is ended before the sink is closed.
        unsafe {
            let Some(shape) = Shared::take(call!(self.drawer.factory.0, 10, (*mut Object) -> i32, &mut shape), shape) else { return };
            let Some(sink) = Shared::take(call!(shape.0, 17, (*mut Object) -> i32, &mut sink), sink) else { return };
            call!(sink.0, 5, ([f32; 2], i32), at(first), 0);
            for p in rest {
                call!(sink.0, 10, ([f32; 2]), at(p));
            }
            call!(sink.0, 8, (i32), 1);
            if call!(sink.0, 9, () -> i32,) >= 0 {
                call!(self.target(), 23, (Object, Object, Object), shape.0, brush, null_mut());
            }
        }
    }

    /// Fills a place with round corners, or with round ends where `round` is half as tall. Not moved to whole dots, so
    /// thin layers over each other can shine softly.
    pub fn round(&mut self, r: Rect, round: f32, c: Colour) {
        let Some(shape) = self.rounded(r, round) else { return };
        let brush = self.brush(c);
        // SAFETY: target and brush are alive during a frame.
        unsafe { call!(self.target(), 19, (*const Rounded, Object), &shape, brush) };
    }

    /// The edge of such a place, drawn inside it.
    pub fn ring(&mut self, r: Rect, round: f32, thick: f32, c: Colour) {
        let half = thick / 2.0;
        let Some(shape) = self.rounded(Rect { x: r.x + half, y: r.y + half, w: r.w - thick, h: r.h - thick }, round - half) else { return };
        let brush = self.brush(c);
        // SAFETY: as above. Null means a plain line without dashes.
        unsafe { call!(self.target(), 18, (*const Rounded, Object, f32, Object), &shape, brush, thick * self.scale, null_mut()) };
    }

    fn rounded(&self, r: Rect, round: f32) -> Option<Rounded> {
        let (s, round) = (self.scale, round.min(r.w / 2.0).min(r.h / 2.0).max(0.0));
        (r.w > 0.0 && r.h > 0.0).then(|| Rounded(Box4 { left: r.x * s, top: r.y * s, right: r.right() * s, bottom: r.bottom() * s }, round * s, round * s))
    }

    /// Lays a thin colour over what is there. 0 is nothing, 1 covers it.
    pub fn veil(&mut self, r: Rect, c: Colour, part: f32) {
        let (r, brush) = (self.dots(r), self.brush(c));
        // SAFETY: target and brush are alive during a frame. The brush is made solid again right after.
        unsafe {
            call!(brush, 4, (f32), part.clamp(0.0, 1.0));
            call!(self.target(), 17, (*const Box4<f32>, Object), &r, brush);
            call!(brush, 4, (f32), 1.0);
        }
    }

    /// Only what is inside `r` is drawn, until `unclip`.
    pub fn clip(&mut self, r: Rect) {
        self.clips.push(r);
        let dots = self.dots(r);
        // SAFETY: every push is followed by one pop. 1 is "no soft edges".
        unsafe { call!(self.target(), 45, (*const Box4<f32>, i32), &dots, 1) };
    }

    pub fn unclip(&mut self) {
        if self.clips.pop().is_some() {
            // SAFETY: there was a push before.
            unsafe { call!(self.target(), 46, (),) };
        }
    }

    /// Draws a shape. `view` is the part of the shape's own drawing that is stretched over `to`.
    /// Sharp puts every corner on a whole dot.
    pub fn shape(&mut self, path: &'static str, view: Rect, to: Rect, sharp: bool, c: Colour) {
        let to = self.dots(to);
        let scale = [(to.right - to.left) / view.w, (to.bottom - to.top) / view.h];
        let Some(shape) = self.drawer.shape(path, scale, sharp) else { return };
        let offset = [to.left - view.x * scale[0], to.top - view.y * scale[1]];
        let offset = if sharp { offset.map(f32::round) } else { offset };
        let brush = self.brush(c);
        self.moved(offset);
        // SAFETY: all objects are alive during a frame.
        unsafe { call!(self.target(), 23, (Object, Object, Object), shape, brush, null_mut()) };
        self.moved([0.0, 0.0]);
    }

    /// The picture as the target knows it. It is handed over once.
    fn bitmap(&mut self, picture: &Picture) -> Option<Object> {
        let target = self.drawer.target.as_mut()?;
        if target.pictures.len() > 600 || target.bytes > 256 << 20 {
            target.pictures.clear();
            target.bytes = 0;
        }
        let object = target.target.0;
        let bitmap = match target.pictures.get(&picture.id) {
            Some(bitmap) => bitmap.0,
            None => {
                let settings = ([87i32, 1i32], [96f32, 96f32]); // blue green red solid, colours already mixed with "solid"
                let mut bitmap = null_mut();
                // SAFETY: the dots are width * 4 bytes for every row, checked when the picture was made.
                let result = unsafe { call!(object, 4, ([u32; 2], *const u8, u32, *const c_void, *mut Object) -> i32, [picture.width, picture.height], picture.dots.as_ptr(), picture.width * 4, (&raw const settings).cast(), &mut bitmap) };
                let bitmap = Shared::take(result, bitmap)?;
                target.bytes += picture.dots.len();
                target.pictures.entry(picture.id).or_insert(bitmap).0
            }
        };
        Some(bitmap)
    }

    /// Fills `to` with the picture; what sticks out at two sides is left away.
    pub fn picture(&mut self, picture: &Picture, to: Rect) {
        let to = self.dots(to);
        let (object, Some(bitmap)) = (self.target(), self.bitmap(picture)) else { return };
        let (w, h) = (picture.width as f32, picture.height as f32);
        let fit = ((to.right - to.left) / w).max((to.bottom - to.top) / h);
        let (cut_w, cut_h) = ((to.right - to.left) / fit, (to.bottom - to.top) / fit);
        let from = Box4 { left: (w - cut_w) / 2.0, top: (h - cut_h) / 2.0, right: (w + cut_w) / 2.0, bottom: (h + cut_h) / 2.0 };
        // SAFETY: both are alive during a frame. 1 is "smooth between dots".
        unsafe { call!(object, 26, (Object, *const Box4<f32>, f32, i32, *const Box4<f32>), bitmap, &to, self.part, 1, &from) };
    }

    /// Measures words. They wrap at `width`, and after `lines` lines they end in dots. No limit means one endless line.
    pub fn words(&self, text: &[u16], font: Font, limit: Option<(f32, u32)>) -> Words {
        let how: How = ([self.scale, font.size, font.spacing, font.line].map(f32::to_bits), limit.map(|(w, lines)| (w.to_bits(), lines)));
        let mut hasher = DefaultHasher::new();
        (text, how).hash(&mut hasher);
        let key = hasher.finish();
        let (mut known, seen) = (self.drawer.known.borrow_mut(), self.drawer.frames);
        if let Some(it) = known.get_mut(&key).filter(|it| it.how == how && it.text == text) {
            it.seen = seen;
            return it.words.again();
        }
        let words = self.measure(text, font, limit);
        known.insert(key, Known { text: text.to_vec(), how, words: words.again(), seen });
        words
    }

    fn measure(&self, text: &[u16], font: Font, limit: Option<(f32, u32)>) -> Words {
        let s = self.scale;
        let size = font.size * s;
        let step = (size * font.line).round();
        let (width, height) = limit.map_or((1e6, 1e6), |(w, lines)| ((w * s).max(1.0), if lines == 0 { 1e6 } else { step * lines as f32 + 0.5 }));
        let mut words = Words { layout: None, scale: s, w: 0.0, h: step / s, lines: 1, baseline: step / s, cut: false };
        let writer = &self.drawer.writer;
        let Some(layout) = writer.layout(text, size, width, height) else { return words };
        let (up, down) = writer.reach();
        let baseline = ((step - (up + down) * size) / 2.0 + up * size).round();
        let (mut metrics, mut one) = (TextMetrics::default(), null_mut());
        // SAFETY: slots and forms as documented, everything written to is ours and has the size that is said.
        unsafe {
            call!(layout.0, 10, (i32, f32, f32) -> i32, 1, step, baseline);
            call!(layout.0, 5, (i32) -> i32, match limit { None => 1, Some((_, 1)) => 1, _ => 2 }); // 1: one line, 2: break long words if there is no other way
            if limit.is_some()
                && let Some(format) = writer.format(size)
                && let Some(dots) = &format.dots
            {
                #[repr(C)]
                struct Trimming(i32, u32, u32);
                call!(layout.0, 9, (*const Trimming, Object) -> i32, &Trimming(1, 0, 0), dots.0);
            }
            if font.spacing != 0.0 && call!(layout.0, 0, (*const Guid, *mut Object) -> i32, &TEXT_LAYOUT_1, &mut one) >= 0 {
                let one = Shared(one);
                call!(one.0, 69, (f32, f32, f32, TextRange) -> i32, 0.0, font.spacing * size, 0.0, TextRange { start: 0, length: text.len() as u32 });
            }
            call!(layout.0, 60, (*mut TextMetrics) -> i32, &mut metrics);
            let (mut lines, mut count) = ([LineMetrics::default(); 8], 0);
            if call!(layout.0, 59, (*mut LineMetrics, u32, *mut u32) -> i32, lines.as_mut_ptr(), 8, &mut count) >= 0 {
                words.cut = lines[..count.min(8) as usize].iter().any(|l| l.trimmed != 0);
            }
        }
        let shown = match limit { Some((_, most)) if most > 0 => metrics.lines.min(most), _ => metrics.lines }.max(1);
        words.layout = Some(layout);
        (words.w, words.lines, words.h, words.baseline) = (metrics.width_with_spaces / s, shown, step * shown as f32 / s, baseline / s);
        words
    }

    /// Draws words with their top left corner here.
    pub fn write(&mut self, words: &Words, x: f32, y: f32, c: Colour) {
        let at = [(x * self.scale).round(), (y * self.scale).round()];
        let brush = self.brush(c);
        if let Some(layout) = &words.layout {
            // SAFETY: all objects are alive during a frame. 4: letters that have their own colours, such as smileys, keep them.
            unsafe { call!(self.target(), 28, ([f32; 2], Object, Object, i32), at, layout.0, brush, 4) };
        }
    }
}

// ---------- The window ----------

struct State {
    app: RefCell<Option<Box<dyn App>>>,
    drawer: RefCell<Drawer>,
    /// Dots for every unit of size: how sharp the screen is, times how large the person wants their text.
    scale: Cell<f32>,
    /// Only how sharp the screen is.
    sharp: Cell<f32>,
    inside: Cell<bool>,
    /// The mouse went down on the maximise button.
    pressed: Cell<bool>,
    least: Cell<[f32; 2]>,
    /// Whether the window fills the screen.
    full: Cell<bool>,
    /// It covers the whole screen, also the taskbar. This is where it was before, and whether it filled the screen then.
    whole: Cell<Option<(Box4<i32>, bool)>>,
    /// Files that are about to go out of the window with the mouse, and whether they may move.
    leaving: RefCell<Option<(Vec<Vec<u16>>, bool)>>,
    /// They are out now, so what comes over the window may be our own.
    out: Cell<bool>,
    /// What is held over the window.
    load: RefCell<Option<Load>>,
    /// Apps that wait until we are done with their files, each with what became of them.
    givers: RefCell<Vec<(Shared, u32)>>,
    /// Set once a program asks what is on the screen, to read it to the person.
    reader: reader::Reader,
}

impl State {
    /// Asks or tells the app something. None if it is in the middle of something else.
    fn app<T>(&self, f: impl FnOnce(&mut dyn App) -> T) -> Option<T> {
        self.app.try_borrow_mut().ok()?.as_mut().map(|app| f(app.as_mut()))
    }

    /// Everything grows together with the text, so nothing is ever cut off or lies over something else.
    fn measure(&self, window: Handle) {
        if self.scale.replace(self.sharp.get() * text_size()) != self.scale.get() {
            Window(window).redraw();
        }
    }

    fn is_busy(&self) -> bool {
        self.app(|app| app.is_busy()).unwrap_or(false)
    }
}

/// The state of a window, held for as long as the answer is kept, so it cannot go away in between.
fn state_of(window: Handle) -> Option<Rc<State>> {
    // SAFETY: only set to a living state, right after the window is made, and taken away after the last message.
    unsafe {
        let state = GetWindowLongPtrW(window, -21) as *const State;
        if state.is_null() {
            return None;
        }
        Rc::increment_strong_count(state);
        Some(Rc::from_raw(state))
    }
}

/// The window, as the app sees it. Everything asked here happens a moment later, never in the middle of something else.
#[derive(Clone, Copy)]
pub struct Window(Handle);

const RANG: u32 = 0x8001;
const OUT: u32 = 0x8002;
const AGAIN: u32 = 0x8003;
const READY: u32 = 0x8004;
const WHOLE: u32 = 0x8005;
const TIMER: usize = 1;
/// Time to get the graphics card ready. Not sooner: while it starts, Windows is slower to show the new window.
const CARD: usize = 2;
const CARD_AFTER: u32 = 300;

impl Window {
    pub fn redraw(&self) {
        // SAFETY: the window is ours; for all calls below an old or wrong handle only means nothing happens.
        unsafe { InvalidateRect(self.0, null(), 0) };
    }

    pub fn close(&self) {
        unsafe { PostMessageW(self.0, 0x10, 0, 0) };
    }

    pub fn minimise(&self) {
        unsafe { PostMessageW(self.0, 0x112, 0xF020, 0) };
    }

    /// Fill the screen, or go back.
    pub fn maximise(&self) {
        if self.covers_all() {
            return self.cover_all();
        }
        unsafe { PostMessageW(self.0, 0x112, if self.is_maximised() { 0xF120 } else { 0xF030 }, 0) };
    }

    pub fn is_maximised(&self) -> bool {
        unsafe { IsZoomed(self.0) != 0 }
    }

    /// Cover the whole screen with nothing around it, or go back.
    pub fn cover_all(&self) {
        unsafe { PostMessageW(self.0, WHOLE, 0, 0) };
    }

    pub fn covers_all(&self) -> bool {
        state_of(self.0).is_some_and(|s| s.whole.get().is_some())
    }

    pub fn set_title(&self, title: &[u16]) {
        let title: Vec<u16> = title.iter().copied().chain([0]).collect();
        unsafe { SetWindowTextW(self.0, title.as_ptr()) };
    }

    /// Keeps telling where the mouse is, also outside the window, until the button is let go.
    pub fn hold_mouse(&self) {
        unsafe { SetCapture(self.0) };
    }

    /// Sends `Event::Woke` after this many milliseconds. A new time takes the place of the old one.
    pub fn wake_in(&self, after: u32) {
        unsafe { SetTimer(self.0, TIMER, after, null()) };
    }

    pub fn point(&self, how: Pointer) {
        let name = match how {
            Pointer::Arrow => 32512usize,
            Pointer::Text => 32513,
            Pointer::Hand => 32649,
            Pointer::Around => 32646,
            Pointer::Across => 32644,
            Pointer::Down => 32645,
            Pointer::Slant => 32642,
            Pointer::Rise => 32643,
            Pointer::Cross => 32515,
        };
        unsafe { SetCursor(LoadCursorW(null_mut(), name as *const u16)) };
    }

    /// Whether this point is on the window, and no other window lies over it there.
    pub fn is_on(&self, x: f32, y: f32) -> bool {
        let scale = state_of(self.0).map_or(1.0, |s| s.scale.get());
        let mut at = Point { x: (x * scale) as i32, y: (y * scale) as i32 };
        unsafe {
            ClientToScreen(self.0, &mut at);
            GetAncestor(WindowFromPoint(at), 2) == self.0
        }
    }

    /// Hands dragged files to Windows, so they can be let go in any app. `App::taken_out` hears when it is over, and
    /// until then the app is told through `load_over` when they are back over this window.
    /// False if the button is not really down, and then nothing happens.
    pub fn take_out(&self, files: Vec<Vec<u16>>, may_move: bool) -> bool {
        let Some(state) = state_of(self.0).filter(|s| is_button_down() && !s.out.get()) else { return false };
        *state.leaving.borrow_mut() = Some((files, may_move));
        unsafe { PostMessageW(self.0, OUT, 0, 0) != 0 }
    }

    /// Something another thread can ring, which arrives as `Event::Rang`.
    pub fn bell(&self) -> Bell {
        Bell(self.0 as usize)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointer {
    Arrow,
    Text,
    Hand,
    /// Something can be moved everywhere.
    Around,
    /// An edge can be pulled: left and right, up and down, from the upper left to the lower right, or the other way.
    Across,
    Down,
    Slant,
    Rise,
    /// Something new can be drawn.
    Cross,
}

#[derive(Clone, Copy)]
pub struct Bell(usize);

impl Bell {
    pub fn ring(&self) {
        // SAFETY: sending a message is allowed from any thread, also after the window is gone.
        unsafe { PostMessageW(self.0 as Handle, RANG, 0, 0) };
    }
}

/// Opens a window, and returns when it is closed. False if this Windows cannot draw it.
/// `make` gets the window and gives the app. `least` is the smallest size it can have.
pub fn open_window(title: &str, size: [f32; 2], least: [f32; 2], make: impl FnOnce(Window) -> Box<dyn App>) -> bool {
    let (class_name, title) = (ended("speed.exe window"), ended(title));
    // SAFETY: every struct is ours and filled as documented; texts end in 0; the state lives until the loop has ended.
    unsafe {
        if let Some(f) = function("user32.dll", c"SetProcessDpiAwarenessContext") {
            let f: unsafe extern "system" fn(isize) -> i32 = transmute(f);
            f(-4); // sharp on every screen, also when it is moved between them
        }
        let program = GetModuleHandleW(null());
        let icon = LoadIconW(program, std::ptr::without_provenance(1));
        let class = Class {
            bytes: size_of::<Class>() as u32,
            style: 0x8, // tell about double clicks
            answer: on_message,
            extra: [0; 2],
            program,
            icon,
            cursor: null_mut(),
            brush: null_mut(),
            menu: null(),
            name: class_name.as_ptr(),
            small_icon: null_mut(),
        };
        if RegisterClassExW(&class) == 0 {
            return false;
        }
        // On the screen the mouse is on, in the middle.
        let (mut mouse, mut info) = (Point::default(), MonitorInfo { bytes: size_of::<MonitorInfo>() as u32, whole: Box4::default(), work: Box4::default(), flags: 0 });
        GetCursorPos(&mut mouse);
        let monitor = MonitorFromPoint(mouse, 2);
        GetMonitorInfoW(monitor, &mut info);
        let sharp = monitor_scale(monitor);
        let scale = sharp * text_size();
        let (room_w, room_h) = (info.work.right - info.work.left, info.work.bottom - info.work.top);
        let (w, h) = (((size[0] * scale) as i32).min(room_w * 94 / 100), ((size[1] * scale) as i32).min(room_h * 92 / 100));
        let (x, y) = (info.work.left + (room_w - w) / 2, info.work.top + (room_h - h) / 2);
        let window = CreateWindowExW(0, class_name.as_ptr(), title.as_ptr(), 0x00CF_0000, x, y, w, h, null_mut(), null_mut(), program, null_mut());
        if window.is_null() {
            return false;
        }
        let early = Drawer::start_early(window);
        let Some(mut drawer) = Drawer::new(window) else { return false };
        drawer.early = Some(early);
        let state = Rc::new(State { app: RefCell::new(None), drawer: RefCell::new(drawer), scale: Cell::new(scale), sharp: Cell::new(sharp), inside: Cell::new(false), pressed: Cell::new(false), least: Cell::new(least), full: Cell::new(false), whole: Cell::new(None), leaving: RefCell::default(), out: Cell::new(false), load: RefCell::default(), givers: RefCell::default(), reader: reader::Reader::default() });
        SetWindowLongPtrW(window, -21, Rc::as_ptr(&state) as isize);
        *state.app.borrow_mut() = Some(make(Window(window)));

        let style = |which: u32, value: i32| {
            if let Some(f) = function("dwmapi.dll", c"DwmSetWindowAttribute") {
                let f: unsafe extern "system" fn(Handle, u32, *const i32, u32) -> i32 = transmute(f);
                f(window, which, &value, 4);
            }
        };
        style(33, 1); // straight corners
        shadow(window, true);
        SetWindowPos(window, null_mut(), 0, 0, 0, 0, 0x37); // our own title bar from the start
        // Hidden until the first picture is there, so it never flashes white.
        style(13, 1);
        // A window of a test must never take the keyboard away from the person who works on this PC.
        let quiet = made_up("SPEED_TEST_QUIET").is_some();
        ShowWindow(window, if quiet { 4 } else { 5 });
        // Showing it usually draws it already. Once is enough.
        if state.drawer.borrow().target.is_none() {
            draw(window, &state);
        }
        style(13, 0);
        if !quiet {
            SetForegroundWindow(window);
        }
        // Files can be dropped here. Done last, so the window is there sooner.
        if OleInitialize(null_mut()) >= 0 {
            RegisterDragDrop(window, Box::leak(Box::new(Catcher { table: &CATCHER.0, window })));
        }
        SetTimer(window, CARD, CARD_AFTER, null());

        let mut message: Message = zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        SetWindowLongPtrW(window, -21, 0);
        // Closed before the card was ready: its thread ends first, so nothing is cut off in the middle.
        state.drawer.borrow_mut().card_ready();
        true
    }
}

fn monitor_scale(monitor: Handle) -> f32 {
    let (mut x, mut y) = (96, 96);
    if let Some(f) = function("shcore.dll", c"GetDpiForMonitor") {
        // SAFETY: the documented form; both numbers are ours.
        unsafe {
            let f: unsafe extern "system" fn(Handle, i32, *mut u32, *mut u32) -> i32 = transmute(f);
            f(monitor, 0, &mut x, &mut y);
        }
    }
    x as f32 / 96.0
}

/// Keeps the shadow that Windows gives to its own windows. It costs the top row of dots, which Windows then colours. The
/// thin edge covers that row, but not when the window fills the screen, where a shadow is of no use anyway.
fn shadow(window: Handle, on: bool) {
    if let Some(f) = function("dwmapi.dll", c"DwmExtendFrameIntoClientArea") {
        // SAFETY: the documented form; the four numbers are ours.
        unsafe {
            let f: unsafe extern "system" fn(Handle, *const [i32; 4]) -> i32 = transmute(f);
            f(window, &[0, 0, on as i32, 0]);
        }
    }
}

/// Covers the whole screen, or goes back to how it was.
fn cover_all(window: Handle, state: &State) {
    const SHOW_ALL_OF_IT_ANEW: u32 = 0x34;
    // SAFETY: the window is ours, and all structs have the documented form.
    unsafe {
        if let Some((was, full)) = state.whole.take() {
            SetWindowPos(window, null_mut(), was.left, was.top, was.right - was.left, was.bottom - was.top, SHOW_ALL_OF_IT_ANEW);
            shadow(window, true);
            if full {
                ShowWindow(window, 3);
            }
            return;
        }
        let full = IsZoomed(window) != 0;
        if full {
            ShowWindow(window, 9);
        }
        let mut was = Box4::default();
        let mut info = MonitorInfo { bytes: size_of::<MonitorInfo>() as u32, whole: Box4::default(), work: Box4::default(), flags: 0 };
        if GetWindowRect(window, &mut was) == 0 || GetMonitorInfoW(MonitorFromWindow(window, 2), &mut info) == 0 {
            return;
        }
        state.whole.set(Some((was, full)));
        shadow(window, false);
        let all = info.whole;
        SetWindowPos(window, null_mut(), all.left, all.top, all.right - all.left, all.bottom - all.top, SHOW_ALL_OF_IT_ANEW);
    }
}

fn draw(window: Handle, state: &State) {
    // SAFETY: the window is ours. Done before drawing, so that asking to be drawn again while drawing is not lost.
    unsafe { ValidateRect(window, null()) };
    let (Ok(mut app), Ok(mut drawer)) = (state.app.try_borrow_mut(), state.drawer.try_borrow_mut()) else {
        // In the middle of something else, for example when the size changes during the very first picture. Asked for
        // again as a message, so it comes right after. Without this the new part of the window would stay empty.
        // SAFETY: the window is ours.
        unsafe { PostMessageW(window, AGAIN, 0, 0) };
        return;
    };
    let mut more = app.as_mut().is_some_and(|app| drawer.frame(app.as_mut(), state.scale.get()));
    // Between two pictures and with nothing moving, so nobody can see it happen.
    if !more && drawer.take_card() {
        more = app.as_mut().is_some_and(|app| drawer.frame(app.as_mut(), state.scale.get()));
    }
    if more {
        Window(window).redraw();
    }
    drop((app, drawer)); // a reader may ask back right away
    reader::drawn(window, state, !more);
}

fn held() -> Held {
    // SAFETY: only asks about keys.
    let down = |key| unsafe { GetKeyState(key) < 0 };
    Held { ctrl: down(0x11), shift: down(0x10), alt: down(0x12) }
}

unsafe extern "system" fn on_message(window: Handle, what: u32, a: usize, b: isize) -> isize {
    // SAFETY: Windows calls this with the documented meaning of every message. The state is set right after the
    // window is made and taken away after the last message.
    unsafe {
        let Some(state) = state_of(window) else { return DefWindowProcW(window, what, a, b) };
        let scale = state.scale.get();
        let tell = |event: Event| {
            state.app(|app| app.event(event));
        };
        let part = |x: f32, y: f32| state.app.try_borrow().ok().and_then(|app| app.as_ref().map(|app| app.part(x, y))).unwrap_or(Part::Inside);
        let (low, high) = ((b & 0xFFFF) as i16 as i32, ((b >> 16) & 0xFFFF) as i16 as i32);
        let here = (low as f32 / scale, high as f32 / scale);
        let from_screen = || {
            let mut at = Point { x: low, y: high };
            ScreenToClient(window, &mut at);
            (at.x as f32 / scale, at.y as f32 / scale)
        };
        // How thick the edge is that makes the window bigger and smaller.
        let edge = (8.0 * scale) as i32;
        match what {
            0x0F => draw(window, &state), // paint
            0x14 => return 1,             // erase: we draw everything
            0x05 => {
                InvalidateRect(window, null(), 0); // new size
                if a != 1 && state.whole.get().is_some() {
                    // Windows made it smaller, for example to put it on one half of the screen. So it does not cover it any more.
                    let mut info = MonitorInfo { bytes: size_of::<MonitorInfo>() as u32, whole: Box4::default(), work: Box4::default(), flags: 0 };
                    if GetMonitorInfoW(MonitorFromWindow(window, 2), &mut info) != 0 && (low & 0xFFFF, high & 0xFFFF) != (info.whole.right - info.whole.left, info.whole.bottom - info.whole.top) {
                        state.whole.set(None);
                        shadow(window, a != 2);
                    }
                }
                if a != 1 {
                    if state.full.replace(a == 2) != (a == 2) {
                        shadow(window, a != 2);
                    }
                    // Right away, so the picture keeps up with the edge. Before the window shows, once is enough.
                    if IsWindowVisible(window) != 0 {
                        draw(window, &state);
                    }
                }
            }
            // The whole window is ours, also the title bar.
            0x83 if a != 0 => {
                if IsZoomed(window) != 0 {
                    // A window that fills the screen sticks out a little on every side. Stay on the screen,
                    // and leave one row of dots free for a hidden taskbar.
                    let area = &mut *(b as *mut Box4<i32>);
                    let mut info = MonitorInfo { bytes: size_of::<MonitorInfo>() as u32, whole: Box4::default(), work: Box4::default(), flags: 0 };
                    if GetMonitorInfoW(MonitorFromWindow(window, 2), &mut info) != 0 {
                        *area = info.work;
                        if info.work.bottom == info.whole.bottom && info.work.top == info.whole.top && info.work.left == info.whole.left && info.work.right == info.whole.right {
                            area.bottom -= 1;
                        }
                    }
                }
                return 0;
            }
            // Windows must always hear this one and 0x85, also when the window fills the screen. Otherwise it gives the
            // window an old outline with cut corners and no shadow. The -1 keeps it from drawing its own title bar.
            0x86 => return DefWindowProcW(window, what, a, -1),
            0x84 => {
                let (x, y) = from_screen();
                let mut area = Box4::default();
                GetClientRect(window, &mut area);
                let (px, py) = ((x * scale) as i32, (y * scale) as i32);
                let whole = state.whole.get().is_some();
                if IsZoomed(window) == 0 && !whole {
                    let side = if px < edge { 0 } else if px >= area.right - edge { 2 } else { 1 };
                    let level = if py < edge { 0 } else if py >= area.bottom - edge { 2 } else { 1 };
                    let found = [[13, 12, 14], [10, 0, 11], [16, 15, 17]][level][side];
                    if found != 0 {
                        return found;
                    }
                }
                return match part(x, y) {
                    Part::Inside => 1,
                    Part::Bar if whole => 1, // there is nowhere to move it
                    Part::Bar => 2,
                    Part::Maximise => 9,
                };
            }
            0x24 => {
                let sizes = &mut *(b as *mut MinMax);
                let [w, h] = state.least.get();
                sizes.min_track = Point { x: (w * scale) as i32, y: (h * scale) as i32 };
                // With very large text on a small screen, it must still fit there.
                let mut info = MonitorInfo { bytes: size_of::<MonitorInfo>() as u32, whole: Box4::default(), work: Box4::default(), flags: 0 };
                if GetMonitorInfoW(MonitorFromWindow(window, 2), &mut info) != 0 {
                    sizes.min_track.x = sizes.min_track.x.min(info.work.right - info.work.left);
                    sizes.min_track.y = sizes.min_track.y.min(info.work.bottom - info.work.top);
                }
            }
            0x2E0 => {
                state.sharp.set((a & 0xFFFF) as f32 / 96.0);
                state.measure(window);
                let to = &*(b as *const Box4<i32>);
                SetWindowPos(window, null_mut(), to.left, to.top, to.right - to.left, to.bottom - to.top, 0x14);
                InvalidateRect(window, null(), 0);
            }
            0x200 | 0xA0 => {
                let (x, y) = if what == 0x200 { here } else { from_screen() };
                if !state.inside.replace(true) {
                    let mut track = TrackMouse { bytes: size_of::<TrackMouse>() as u32, flags: if what == 0x200 { 2 } else { 0x12 }, window, time: 0 };
                    TrackMouseEvent(&mut track);
                }
                tell(Event::Move { x, y, held: held() });
                if what == 0xA0 {
                    return DefWindowProcW(window, what, a, b);
                }
            }
            0x2A3 | 0x2A2 => {
                state.inside.set(false);
                state.pressed.set(false);
                tell(Event::Leave);
            }
            0x201 | 0x203 => tell(Event::Down { x: here.0, y: here.1, button: Button::Left, twice: what == 0x203, held: held() }),
            0x204 | 0x206 => tell(Event::Down { x: here.0, y: here.1, button: Button::Right, twice: false, held: held() }),
            0x207 | 0x209 => tell(Event::Down { x: here.0, y: here.1, button: Button::Middle, twice: false, held: held() }),
            0x20B | 0x20D => {
                let button = if (a >> 16) & 1 != 0 { Button::Back } else { Button::Forward };
                tell(Event::Down { x: here.0, y: here.1, button, twice: false, held: held() });
                return 1;
            }
            0x202 => {
                tell(Event::Up { x: here.0, y: here.1, held: held() });
                ReleaseCapture();
            }
            0x215 => tell(Event::Lost), // after every Up too, and then it means nothing
            // The maximise button belongs to Windows, so its clicks come this way.
            0xA1 | 0xA3 if a == 9 => state.pressed.set(true),
            0xA2 if a == 9 => {
                if state.pressed.replace(false) {
                    Window(window).maximise();
                }
            }
            0x20A => {
                let (x, y) = from_screen();
                tell(Event::Wheel { x, y, by: -(((a >> 16) & 0xFFFF) as i16 as f32) / 120.0, held: held() });
            }
            0x100 | 0x104 => {
                tell(Event::Key { key: a as u16, held: held() });
                if what == 0x104 && a != 0x79 {
                    // F10 would go to a menu bar, and we have none.
                    return DefWindowProcW(window, what, a, b); // Alt and F4, Alt and space
                }
            }
            0x101 | 0x105 => {
                tell(Event::KeyUp { key: a as u16, held: held() });
                return DefWindowProcW(window, what, a, b);
            }
            0x10 => {
                let may = state.app(|app| app.may_close()).unwrap_or(true);
                if may {
                    return DefWindowProcW(window, what, a, b);
                }
            }
            0x102 => tell(Event::Typed(a as u16)),
            0x106 if a != 32 => {} // a letter with Alt: no beep
            0x06 => {
                // Not every Windows says so when the size of text changes, so it is looked at here as well.
                state.measure(window);
                tell(Event::Active(a & 0xFFFF != 0));
                return DefWindowProcW(window, what, a, b);
            }
            0x20 if b & 0xFFFF == 1 => return 1, // the pointer inside is ours
            0x113 if a == CARD => {
                // If it is busy, the timer rings again.
                if let Ok(mut drawer) = state.drawer.try_borrow_mut() {
                    KillTimer(window, CARD);
                    drawer.call_card();
                }
            }
            0x113 if a == TIMER => {
                KillTimer(window, TIMER);
                tell(Event::Woke);
            }
            0x219 => {
                tell(Event::Drives);
                return 1;
            }
            // A setting, a colour or the theme changed.
            0x1A | 0x15 | 0x31A => {
                state.measure(window);
                tell(Event::Settings);
            }
            RANG => {
                tell(Event::Rang);
                thank_givers(&state);
            }
            AGAIN => Window(window).redraw(),
            WHOLE => cover_all(window, &state),
            READY => {
                // Never busy here: a message only comes between two pictures. If it were, the card would just not be used.
                if let Ok(mut drawer) = state.drawer.try_borrow_mut() {
                    drawer.card_ready();
                }
                Window(window).redraw(); // and with that it takes over, if nothing moves
            }
            OUT => take_out(window, &state),
            0x3D if b as i32 == reader::ASKED => return reader::answer(window, &state, a, b),
            0x02 => {
                reader::gone(window, &state);
                RevokeDragDrop(window);
                PostQuitMessage(0);
            }
            _ => return DefWindowProcW(window, what, a, b),
        }
        0
    }
}

// ---------- Settings of this PC ----------

/// Whether the person chose dark for their apps.
pub fn dark_wanted() -> bool {
    let (key, value) = (ended(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), ended("AppsUseLightTheme"));
    let (mut light, mut bytes) = (1u32, 4u32);
    // SAFETY: only reads one number (0x10) into four bytes that are ours. The handle means "this person's settings".
    unsafe { RegGetValueW(0xFFFF_FFFF_8000_0001usize as Handle, key.as_ptr(), value.as_ptr(), 0x10, null_mut(), (&raw mut light).cast(), &mut bytes) };
    light == 0
}

/// Only in test builds: a setting that is made up for the test, so nobody has to change the real one.
fn made_up(name: &str) -> Option<String> {
    if cfg!(debug_assertions) { std::env::var(name).ok() } else { None }
}

/// All sizes in our apps were once chosen larger than today's apps are. This makes everything finer at once, by the same.
const SMALLER: f32 = 0.8;

/// How large the person wants their text: 1 is as usual, and Windows goes up to 2.25.
fn text_size() -> f32 {
    let (key, value) = (ended(r"Software\Microsoft\Accessibility"), ended("TextScaleFactor"));
    let (mut size, mut bytes) = (100u32, 4u32);
    // SAFETY: as above. If it was never set, the 100 stays.
    let found = unsafe { RegGetValueW(0xFFFF_FFFF_8000_0001usize as Handle, key.as_ptr(), value.as_ptr(), 0x10, null_mut(), (&raw mut size).cast(), &mut bytes) } == 0;
    if let Some(test) = made_up("SPEED_TEST_TEXT").and_then(|t| t.parse::<f32>().ok()) {
        return test.clamp(40.0, 225.0) / 100.0 * SMALLER; // very small makes a small screen into a large one
    }
    (if found { size } else { 100 }).clamp(100, 225) as f32 / 100.0 * SMALLER
}

/// The colours of a contrast theme. People who choose one need exactly these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contrast {
    pub ground: Colour,
    pub ink: Colour,
    /// What is chosen, and the words on it.
    pub chosen: Colour,
    pub chosen_ink: Colour,
}

/// The contrast theme, if the person has one on.
pub fn contrast_wanted() -> Option<Contrast> {
    #[repr(C)]
    struct HighContrast {
        bytes: u32,
        flags: u32,
        scheme: *mut u16,
    }
    if let Some(test) = made_up("SPEED_TEST_CONTRAST") {
        let mut colours = test.split(',').filter_map(|c| u32::from_str_radix(c, 16).ok());
        return Some(Contrast { ground: colours.next()?, ink: colours.next()?, chosen: colours.next()?, chosen_ink: colours.next()? });
    }
    let mut now = HighContrast { bytes: size_of::<HighContrast>() as u32, flags: 0, scheme: null_mut() };
    // SAFETY: the struct is ours and says how big it is. The rest only asks for colours by their number.
    unsafe {
        if SystemParametersInfoW(0x42, now.bytes, (&raw mut now).cast(), 0) == 0 || now.flags & 1 == 0 {
            return None;
        }
        // Windows has blue first.
        let colour = |which| (GetSysColor(which) & 0xFF_FFFF).swap_bytes() >> 8;
        Some(Contrast { ground: colour(5), ink: colour(8), chosen: colour(13), chosen_ink: colour(14) })
    }
}

/// Whether the person wants things to move.
pub fn motion_wanted() -> bool {
    let mut on = 1i32;
    // SAFETY: only asks, and writes one number that is ours.
    unsafe { SystemParametersInfoW(0x1042, 0, (&raw mut on).cast(), 0) };
    on != 0
}

// ---------- Clipboard ----------

const TEXT: u32 = 13;
const FILES: u32 = 15;

/// Only one app at a time can have the clipboard, and mostly for a moment. So it is worth waiting for a little.
fn open_clipboard(window: Window) -> bool {
    (0..8).any(|n| {
        if n > 0 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        // SAFETY: only asks. Whoever gets it closes it again.
        unsafe { OpenClipboard(window.0) != 0 }
    })
}

/// Puts data on the clipboard, in one or more forms. False if not all of it got there.
fn offer(window: Window, forms: &[(u32, &[u8])]) -> bool {
    if !open_clipboard(window) {
        return false;
    }
    let mut all = true;
    // SAFETY: the memory is as big as the data. Windows takes it over if it accepts it, otherwise we free it.
    unsafe {
        EmptyClipboard();
        for (kind, data) in forms {
            let memory = GlobalAlloc(2, data.len());
            let to = if memory.is_null() { null_mut() } else { GlobalLock(memory).cast::<u8>() };
            all &= !to.is_null();
            if !to.is_null() {
                to.copy_from_nonoverlapping(data.as_ptr(), data.len());
                GlobalUnlock(memory);
                if SetClipboardData(*kind, memory).is_null() {
                    GlobalFree(memory);
                    all = false;
                }
            }
        }
        CloseClipboard();
    }
    all
}

/// What is on the clipboard in this form, but no more bytes than `most`.
fn offered(window: Window, kind: u32, most: usize) -> Option<Vec<u8>> {
    if !open_clipboard(window) {
        return None;
    }
    // SAFETY: the memory belongs to the clipboard, and is read while it is locked and no further than its size.
    unsafe {
        let memory = GetClipboardData(kind);
        let from = if memory.is_null() { null_mut() } else { GlobalLock(memory).cast::<u8>() };
        let data = (!from.is_null()).then(|| std::slice::from_raw_parts(from, GlobalSize(memory).min(most)).to_vec());
        if data.is_some() {
            GlobalUnlock(memory);
        }
        CloseClipboard();
        data
    }
}

fn bytes(text: &[u16]) -> Vec<u8> {
    text.iter().flat_map(|c| c.to_le_bytes()).collect()
}

fn letters(bytes: &[u8]) -> Vec<u16> {
    bytes.as_chunks().0.iter().map(|&c| u16::from_le_bytes(c)).collect()
}

/// Only in test builds: a file that takes the place of the text on the clipboard, so that a test leaves the real one alone.
const TEST_CLIPBOARD: &str = "SPEED_TEST_CLIPBOARD";

/// False if it did not get there.
pub fn copy_text(window: Window, text: &[u16]) -> bool {
    if let Some(file) = made_up(TEST_CLIPBOARD) {
        return std::fs::write(file, String::from_utf16_lossy(text)).is_ok();
    }
    offer(window, &[(TEXT, &bytes(&[text, &[0]].concat()))])
}

fn text_of(window: Window, most: usize) -> Vec<u16> {
    if let Some(file) = made_up(TEST_CLIPBOARD) {
        return std::fs::read_to_string(file).unwrap_or_default().encode_utf16().collect();
    }
    let text = offered(window, TEXT, most).map(|t| letters(&t)).unwrap_or_default();
    text.into_iter().take_while(|&c| c != 0).collect()
}

pub fn paste_text(window: Window) -> Vec<u16> {
    text_of(window, usize::MAX)
}

/// Enough of the text on the clipboard to see whether it is an address, however long it is.
pub fn start_of_text(window: Window) -> Vec<u16> {
    if has_text() { text_of(window, 1 << 16) } else { Vec::new() }
}

pub fn has_text() -> bool {
    if let Some(file) = made_up(TEST_CLIPBOARD) {
        return std::fs::read(file).is_ok_and(|text| !text.is_empty());
    }
    // SAFETY: only asks.
    unsafe { IsClipboardFormatAvailable(TEXT) != 0 }
}

/// How Windows says whether files on the clipboard are to be moved or copied.
fn move_or_copy() -> u32 {
    let name = ended("Preferred DropEffect");
    // SAFETY: the text ends in 0. The same name always gives the same number.
    unsafe { RegisterClipboardFormatW(name.as_ptr()) }
}

/// Reads a list of files in the form Windows passes them around.
fn files_in(data: &[u8]) -> Option<Vec<Vec<u16>>> {
    let number = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    if number(16)? == 0 {
        return None; // from a very old app
    }
    let text = letters(data.get(number(0)? as usize..)?);
    // Some apps write / between folders, or \ at the end.
    let tidy = |path: &[u16]| {
        let mut path: Vec<u16> = path.iter().map(|&c| if c == 47 { 92 } else { c }).collect();
        path.pop_if(|c| *c == 92);
        path
    };
    let paths: Vec<Vec<u16>> = text.split(|&c| c == 0).take_while(|p| !p.is_empty()).map(tidy).collect();
    (!paths.is_empty()).then_some(paths)
}

/// Whether files are rather to be moved or to be copied, if that is said at all.
fn wish_in(data: &[u8]) -> Option<Fate> {
    match data.first()? & 3 {
        1 => Some(Fate::Copy),
        2 => Some(Fate::Move),
        _ => None,
    }
}

/// Puts files on the clipboard, so that any app that takes files can paste them.
pub fn copy_files(window: Window, paths: &[Vec<u16>], moving: bool) {
    let mut data: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|n| n.to_le_bytes()).collect(); // the paths start after 20 bytes, and are wide
    paths.iter().for_each(|p| data.extend(bytes(&[p, &[0][..]].concat())));
    data.extend([0, 0]);
    offer(window, &[(FILES, &data), (move_or_copy(), &if moving { 2u32 } else { 5 }.to_le_bytes())]);
}

/// The files on the clipboard, and whether they are to be moved.
pub fn paste_files(window: Window) -> Option<(Vec<Vec<u16>>, bool)> {
    let paths = files_in(&offered(window, FILES, usize::MAX)?)?;
    let moving = offered(window, move_or_copy(), usize::MAX).and_then(|how| wish_in(&how)) == Some(Fate::Move);
    Some((paths, moving))
}

pub fn has_files() -> bool {
    // SAFETY: only asks.
    unsafe { IsClipboardFormatAvailable(FILES) != 0 }
}

/// A picture that some app copied: a whole PNG, or the dots as Windows has them.
pub enum Copied {
    Png(Vec<u8>),
    Dots(Vec<u8>),
}

const PICTURE: u32 = 8;
/// Only in test builds: a file with such dots, which takes the place of a picture on the clipboard.
const TEST_PICTURE: &str = "SPEED_TEST_PICTURE";

fn as_png() -> u32 {
    let name = ended("PNG");
    // SAFETY: the text ends in 0. The same name always gives the same number.
    unsafe { RegisterClipboardFormatW(name.as_ptr()) }
}

pub fn has_picture() -> bool {
    if made_up(TEST_CLIPBOARD).is_some() {
        return made_up(TEST_PICTURE).is_some();
    }
    // SAFETY: only asks.
    unsafe { IsClipboardFormatAvailable(PICTURE) != 0 || IsClipboardFormatAvailable(as_png()) != 0 }
}

pub fn paste_picture(window: Window) -> Option<Copied> {
    if made_up(TEST_CLIPBOARD).is_some() {
        return std::fs::read(made_up(TEST_PICTURE)?).ok().map(Copied::Dots);
    }
    // Only a PNG keeps what is see-through.
    let png = offered(window, as_png(), usize::MAX).filter(|p| p.starts_with(b"\x89PNG\r\n\x1A\n"));
    png.map(Copied::Png).or_else(|| offered(window, PICTURE, usize::MAX).map(Copied::Dots))
}

/// Files that were moved are not where the clipboard says any more.
pub fn forget_files(window: Window) {
    offer(window, &[]);
}

// ---------- Dragging between apps ----------

const EFFECT_COPY: u32 = 1;
const EFFECT_MOVE: u32 = 2;
const EFFECT_LINK: u32 = 4;

/// Which form of the data we want: which kind, for the screen, all of it, in shared memory.
#[repr(C)]
struct Form {
    kind: u16,
    device: *const c_void,
    aspect: u32,
    piece: i32,
    medium: u32,
}

#[repr(C)]
struct Medium {
    kind: u32,
    memory: Handle,
    owner: Object,
}

/// Fetches one form of what is being dragged.
///
/// # Safety
/// `data` is a living IDataObject.
unsafe fn data_in(data: Object, kind: u32) -> Option<Vec<u8>> {
    let form = Form { kind: kind as u16, device: null(), aspect: 1, piece: -1, medium: 1 };
    let mut medium = Medium { kind: 0, memory: null_mut(), owner: null_mut() };
    // SAFETY: slot and form as documented. The memory is read while locked, no further than its size, and given back once.
    unsafe {
        if call!(data, 3, (*const Form, *mut Medium) -> i32, &form, &mut medium) < 0 {
            return None;
        }
        let from = if medium.kind == 1 && !medium.memory.is_null() { GlobalLock(medium.memory).cast::<u8>() } else { null_mut() };
        let bytes = (!from.is_null()).then(|| std::slice::from_raw_parts(from, GlobalSize(medium.memory)).to_vec());
        if bytes.is_some() {
            GlobalUnlock(medium.memory);
        }
        ReleaseStgMedium(&mut medium);
        bytes
    }
}

/// Whether the person holds the left button down right now, also if they swapped the two.
fn is_button_down() -> bool {
    // SAFETY: only asks.
    unsafe { GetAsyncKeyState(if GetSystemMetrics(23) != 0 { 2 } else { 1 }) < 0 }
}

/// How the shell calls a file or folder. Given back once.
struct ShellId(*mut c_void);

impl ShellId {
    fn take(id: *mut c_void) -> Option<ShellId> {
        (!id.is_null()).then(|| ShellId(id))
    }
}

impl Drop for ShellId {
    fn drop(&mut self) {
        // SAFETY: it is ours, never empty, and only given back here.
        unsafe { ILFree(self.0) };
    }
}

/// The ids of files. Every folder is opened only once, which is many times faster than asking for whole paths.
fn shell_ids(files: &[Vec<u16>]) -> Option<Vec<ShellId>> {
    let mut folders: HashMap<Vec<u16>, (ShellId, Shared)> = HashMap::new();
    let mut ids = Vec::with_capacity(files.len());
    for file in files {
        let cut = file.iter().rposition(|&c| c == 92)?;
        // "C:" alone would mean something else than the drive itself.
        let up = &file[..if file.get(cut.wrapping_sub(1)) == Some(&58) { cut + 1 } else { cut }];
        // SAFETY: texts end in 0, forms and slots as documented, and every id and object is checked and given back once.
        unsafe {
            if !folders.contains_key(up) {
                let id = ShellId::take(ILCreateFromPathW([up, &[0]].concat().as_ptr()))?;
                let mut folder = null_mut();
                let result = SHBindToObject(null_mut(), id.0, null_mut(), &SHELL_FOLDER, &mut folder);
                folders.insert(up.to_vec(), (id, Shared::take(result, folder)?));
            }
            let (up, folder) = &folders[up];
            let (name, mut thing) = ([&file[cut + 1..], &[0]].concat(), null_mut());
            let result = call!(folder.0, 3, (Handle, Object, *const u16, *mut u32, *mut *mut c_void, *mut u32) -> i32, null_mut(), null_mut(), name.as_ptr(), null_mut(), &mut thing, null_mut());
            let thing = ShellId::take(thing).filter(|_| result >= 0)?;
            ids.push(ShellId::take(ILCombine(up.0, thing.0))?);
        }
    }
    Some(ids)
}

/// Packs files the way every app on Windows understands. None if Windows would make other files of them.
fn data_of(files: &[Vec<u16>]) -> Option<Shared> {
    let ids = shell_ids(files)?;
    let list: Vec<*mut c_void> = ids.iter().map(|id| id.0).collect();
    // SAFETY: the ids live to the end and are copied by the call; slots and forms as documented.
    let data = unsafe {
        let (mut items, mut data) = (null_mut(), null_mut());
        let items = Shared::take(SHCreateShellItemArrayFromIDLists(list.len() as u32, list.as_ptr(), &mut items), items)?;
        Shared::take(call!(items.0, 3, (Object, *const Guid, *const Guid, *mut Object) -> i32, null_mut(), &AS_DATA, &DATA_OBJECT, &mut data), data)?
    };
    // The shell changes odd names, such as ones that end with a space. Never hand over anything but exactly these.
    // SAFETY: the object is alive.
    let packed = files_in(&unsafe { data_in(data.0, FILES) }?)?;
    (packed == files).then_some(data)
}

/// Whether the owner of the data can wait. Gives what to tell when we are done.
fn waits(data: Object) -> Option<Shared> {
    let (mut found, mut on) = (null_mut(), 0);
    // SAFETY: `data` is alive for the call that passes it to us. Slots and forms as documented.
    unsafe {
        let owner = Shared::take(call!(data, 0, (*const Guid, *mut Object) -> i32, &WAITS, &mut found), found)?;
        (call!(owner.0, 4, (*mut i32) -> i32, &mut on) >= 0 && on != 0).then_some(owner)
    }
}

/// From here on Windows moves the files along with the mouse, until they are let go.
fn take_out(window: Handle, state: &State) {
    let Some((files, may_move)) = state.leaving.take() else { return };
    let mut dropped = false;
    if is_button_down()
        && let Some(data) = data_of(&files)
    {
        let (mut owner, mut effect) = (null_mut(), 0);
        state.out.set(true);
        // SAFETY: slots and forms as documented. Messages keep coming meanwhile, and nothing of ours is held.
        unsafe {
            // The other app may take its time, and this window goes on.
            if let Some(owner) = Shared::take(call!(data.0, 0, (*const Guid, *mut Object) -> i32, &WAITS, &mut owner), owner) {
                call!(owner.0, 3, (i32) -> i32, 1);
            }
            let may = EFFECT_COPY | EFFECT_LINK | if may_move { EFFECT_MOVE } else { 0 };
            // Whatever comes back: we never take the old files away ourselves. Who moves them, does that too.
            dropped = SHDoDragDrop(window, data.0, null_mut(), may, &mut effect) == 0x0004_0100;
        }
        state.out.set(false);
    }
    state.app(|app| app.taken_out(dropped));
}

/// Tells the apps that waited that their files are theirs again.
fn thank_givers(state: &State) {
    if !state.givers.borrow().is_empty() && !state.is_busy() {
        for (owner, effect) in state.givers.take() {
            // SAFETY: we hold a share of it. The null means there is nothing more to say.
            unsafe { call!(owner.0, 7, (i32, Object, u32) -> i32, 0, null_mut(), effect) };
        }
    }
}

/// Listens for files that are dragged over the window.
#[repr(C)]
struct Catcher {
    table: *const [*const c_void; 7],
    window: Handle,
}

struct CatcherTable([*const c_void; 7]);
// SAFETY: only the addresses of functions, which never change.
unsafe impl Sync for CatcherTable {}

static CATCHER: CatcherTable = CatcherTable([
    target_ask as *const c_void,
    target_share as *const c_void,
    target_share as *const c_void,
    target_enter as *const c_void,
    target_over as *const c_void,
    target_leave as *const c_void,
    target_drop as *const c_void,
]);

unsafe extern "system" fn target_ask(target: *mut Catcher, kind: *const Guid, into: *mut *mut Catcher) -> i32 {
    // SAFETY: Windows passes a place to write to, as documented.
    unsafe {
        let ours = *kind == I_UNKNOWN || *kind == DROP_TARGET;
        *into = if ours { target } else { null_mut() };
        if ours { 0 } else { 0x8000_4002u32 as i32 }
    }
}
/// It stays for as long as the program runs, so shares are not counted.
unsafe extern "system" fn target_share(_: *mut Catcher) -> u32 {
    1
}

/// Reads what is being dragged. Anything but files is none of our business.
///
/// # Safety
/// `data` is a living IDataObject.
unsafe fn load_in(data: Object, may: u32, ours: bool) -> Option<Load> {
    // SAFETY: passed on.
    let (files, wish) = unsafe { (files_in(&data_in(data, FILES)?)?, data_in(data, move_or_copy())) };
    Some(Load { files, ours, may_copy: may & EFFECT_COPY != 0, may_move: may & EFFECT_MOVE != 0, rather_copy: wish.and_then(|w| wish_in(&w)) == Some(Fate::Copy) })
        .filter(|l| l.may_copy || l.may_move)
}

/// Where the mouse is in the window, and what is held down.
fn aimed(window: Handle, state: &State, keys: u32, mut at: Point) -> (f32, f32, Held) {
    // SAFETY: the window is ours and so is the point.
    unsafe { ScreenToClient(window, &mut at) };
    let scale = state.scale.get();
    (at.x as f32 / scale, at.y as f32 / scale, Held { ctrl: keys & 8 != 0, shift: keys & 4 != 0, alt: keys & 32 != 0 })
}

unsafe extern "system" fn target_enter(target: *mut Catcher, data: Object, keys: u32, at: Point, effect: *mut u32) -> i32 {
    // SAFETY: Windows calls this as documented, with living objects and a number that is ours to change.
    unsafe {
        if let Some(state) = state_of((*target).window) {
            *state.load.borrow_mut() = load_in(data, *effect, state.out.get());
        }
        target_over(target, keys, at, effect)
    }
}

unsafe extern "system" fn target_over(target: *mut Catcher, keys: u32, at: Point, effect: *mut u32) -> i32 {
    // SAFETY: as above.
    unsafe {
        let window = (*target).window;
        let fate = state_of(window).and_then(|state| {
            let load = state.load.borrow();
            let (x, y, held) = aimed(window, &state, keys, at);
            load.as_ref().and_then(|load| state.app(|app| app.load_over(load, x, y, held)))
        });
        *effect = match fate {
            Some(Fate::Copy) => EFFECT_COPY,
            Some(Fate::Move) => EFFECT_MOVE,
            _ => 0,
        };
    }
    0
}

unsafe extern "system" fn target_leave(target: *mut Catcher) -> i32 {
    // SAFETY: as above.
    if let Some(state) = state_of(unsafe { (*target).window })
        && state.load.take().is_some()
    {
        state.app(|app| app.load_gone());
    }
    0
}

unsafe extern "system" fn target_drop(target: *mut Catcher, data: Object, keys: u32, at: Point, effect: *mut u32) -> i32 {
    // SAFETY: as above.
    unsafe {
        let (window, may) = ((*target).window, *effect);
        *effect = 0;
        let Some(state) = state_of(window) else { return 0 };
        let ours = state.out.get();
        let held_over = state.load.take().is_some();
        // Read again: some apps only make the files at this moment.
        let Some(load) = load_in(data, may, ours) else {
            if held_over {
                state.app(|app| app.load_gone());
            }
            return 0;
        };
        let (x, y, held) = aimed(window, &state, keys, at);
        let fate = state.app(|app| app.load_dropped(&load, x, y, held)).unwrap_or(Fate::Nothing);
        // An app that hears "moved" takes its files away. We do that ourselves, and only once they are safe,
        // so it hears nothing of it.
        *effect = if fate == Fate::Copy { EFFECT_COPY } else { 0 };
        if ours || fate == Fate::Nothing || !state.is_busy() {
            return 0;
        }
        // Many apps throw their files away as soon as this returns, for example what was unpacked just for this.
        match waits(data) {
            Some(owner) if call!(owner.0, 5, (Object) -> i32, null_mut()) >= 0 => state.givers.borrow_mut().push((owner, *effect)),
            _ => {
                let mut message: Message = zeroed();
                while state.is_busy() {
                    if GetMessageW(&mut message, null_mut(), 0, 0) <= 0 {
                        PostQuitMessage(0); // for the loop around this one
                        break;
                    }
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        }
        0
    }
}

// ---------- Files ----------

/// Opens a file in the app that belongs to it, as a double click in Windows does. `then` hears whether it worked.
pub fn run_file(path: &[u16], then: impl FnOnce(bool) + Send + 'static) {
    run(path, None, then);
}

/// The same as an administrator. Windows asks the person first, and if they say no, nothing happens.
pub fn run_as_admin(path: &[u16], then: impl FnOnce(bool) + Send + 'static) {
    run(path, Some(ended("runas")), then);
}

/// Lets the app that prints such files print it, as Windows does. `then` hears whether there is one.
pub fn print_file(path: &[u16], then: impl FnOnce(bool) + Send + 'static) {
    run(path, Some(ended("print")), then);
}

impl Window {
    /// Windows' own window for choosing a folder, on top of this one. `then` gets the folder, or nothing.
    pub fn pick_folder(&self, title: &str, start: &[u16], then: impl FnOnce(Option<Vec<u16>>) + Send + 'static) {
        const PICKER: Guid = Guid(0xDC1C5A9C, 0xE88A, 0x4DDE, [0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7]);
        const OPEN_DIALOG: Guid = Guid(0xD57C7288, 0xD4AD, 0x4768, [0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60]);
        const ITEM: Guid = Guid(0x43826D1E, 0xE718, 0x42EE, [0xBC, 0x55, 0xA1, 0xE2, 0x61, 0xC3, 0x7B, 0xFE]);
        const ONLY_FOLDERS_ON_DRIVES: u32 = 0x20 | 0x40;
        const AS_A_PATH: u32 = 0x8005_8000;
        if let Some(test) = made_up("SPEED_TEST_PICK") {
            return then(Some(test.encode_utf16().collect()));
        }
        let (title, start) = (ended(title), start.iter().copied().chain([0]).collect::<Vec<u16>>());
        let owner = self.0 as usize;
        std::thread::spawn(move || {
            // SAFETY: the kinds and the numbers of the functions are as in Windows' ShObjIdl_core.h. Every object is
            // given back once, every text ends in 0, and the path is copied before its memory goes back.
            let picked = unsafe {
                CoInitializeEx(null_mut(), 2);
                let mut object = null_mut();
                let made = CoCreateInstance(&PICKER, null_mut(), 1, &OPEN_DIALOG, &mut object);
                Shared::take(made, object).and_then(|dialog| {
                    let mut options = 0u32;
                    call!(dialog.0, 10, (*mut u32) -> i32, &mut options);
                    call!(dialog.0, 9, (u32) -> i32, options | ONLY_FOLDERS_ON_DRIVES);
                    call!(dialog.0, 17, (*const u16) -> i32, title.as_ptr());
                    let mut folder = null_mut();
                    let found = SHCreateItemFromParsingName(start.as_ptr(), null_mut(), &ITEM, &mut folder);
                    if let Some(folder) = Shared::take(found, folder) {
                        call!(dialog.0, 12, (Object) -> i32, folder.0);
                    }
                    if call!(dialog.0, 3, (Handle) -> i32, owner as Handle) < 0 {
                        return None;
                    }
                    let mut item = null_mut();
                    let item = Shared::take(call!(dialog.0, 20, (*mut Object) -> i32, &mut item), item)?;
                    let mut text: *mut u16 = null_mut();
                    if call!(item.0, 5, (u32, *mut *mut u16) -> i32, AS_A_PATH, &mut text) < 0 || text.is_null() {
                        return None;
                    }
                    let long = (0..).take_while(|&n| *text.add(n) != 0).count();
                    let path = std::slice::from_raw_parts(text, long).to_vec();
                    CoTaskMemFree(text.cast());
                    Some(path)
                })
            };
            then(picked);
        });
    }
}

/// Makes a photo the picture behind everything on the desktop. It takes a moment.
pub fn put_on_desktop(path: &[u16]) -> bool {
    const PICTURE: u32 = 0x14;
    const KEEP_AND_TELL: u32 = 3;
    let mut path: Vec<u16> = path.iter().copied().chain([0]).collect();
    // SAFETY: the text ends in 0, and Windows only reads it.
    unsafe { SystemParametersInfoW(PICTURE, 0, path.as_mut_ptr().cast(), KEEP_AND_TELL) != 0 }
}

fn run(path: &[u16], how: Option<Vec<u16>>, then: impl FnOnce(bool) + Send + 'static) {
    if made_up("SPEED_TEST_RUN").is_some() {
        return then(true); // no other app comes up while something is tried out
    }
    let file: Vec<u16> = path.iter().copied().chain([0]).collect();
    let end = path.iter().rposition(|&c| c == 92).unwrap_or(0);
    let folder: Vec<u16> = path[..end].iter().copied().chain([92, 0]).collect();
    // On a thread of its own, because some apps take long to start.
    std::thread::spawn(move || {
        const SAID_NO: i32 = 1223;
        // SAFETY: all texts end in 0 and live through the call.
        let (result, error) = unsafe {
            CoInitializeEx(null_mut(), 6);
            let result = ShellExecuteW(null_mut(), how.as_ref().map_or(null(), |h| h.as_ptr()), file.as_ptr(), null(), folder.as_ptr(), 1);
            (result, std::io::Error::last_os_error().raw_os_error())
        };
        then(result > 32 || (how.is_some() && error == Some(SAID_NO)));
    });
}

/// Runs one of Windows' own tools with these words as an administrator, without a window. Windows asks the person first.
/// `then` hears whether it was started.
pub fn run_with_right(program: &str, words: &str, then: impl FnOnce(bool) + Send + 'static) {
    let (program, words, how) = (ended(program), ended(words), ended("runas"));
    std::thread::spawn(move || {
        // SAFETY: all texts end in 0 and live through the call.
        let result = unsafe {
            CoInitializeEx(null_mut(), 6);
            ShellExecuteW(null_mut(), how.as_ptr(), program.as_ptr(), words.as_ptr(), null(), 0)
        };
        then(result > 32);
    });
}

/// Starts this program once more as an administrator, with this word and the name of a pipe, and gives what that one sends
/// through the pipe. Windows asks the person first. The error says whether they said no.
pub fn ask_admin(word: &str, pipe: &str, then: impl FnOnce(Result<Vec<u8>, bool>) + Send + 'static) {
    use std::hash::{BuildHasher, Hasher};
    use std::io::Read;
    use std::os::windows::{ffi::OsStrExt, io::FromRawHandle};
    use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
    const COMES_IN: u32 = 1;
    const ONLY_MINE: u32 = 0x0008_0000; // fails if somebody has a pipe with this name already
    const NOT_FROM_OUTSIDE: u32 = 8;
    const THERE_ALREADY: i32 = 535;
    const SAID_NO: i32 = 1223;
    const MOST: u64 = 64 << 20;
    // Nobody can guess it, so nobody can be there before the helper.
    let chance = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    let pipe = format!("{pipe}{:016x}{:016x}", chance(), chance());
    let words = ended(&format!("{word} {pipe}"));
    std::thread::spawn(move || {
        let Ok(program) = std::env::current_exe() else { return then(Err(false)) };
        let program: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
        let name = ended(&pipe);
        // SAFETY: the name ends in 0, and the handle belongs to the file from here on, which closes it.
        let mut comes = unsafe {
            let handle = CreateNamedPipeW(name.as_ptr(), COMES_IN | ONLY_MINE, NOT_FROM_OUTSIDE, 1, 0, 65536, 0, null());
            if handle as isize == -1 {
                return then(Err(false));
            }
            std::fs::File::from_raw_handle(handle.cast())
        };
        let how = ended("runas");
        // SAFETY: all texts end in 0 and live through the call.
        let (result, error) = unsafe {
            CoInitializeEx(null_mut(), 6);
            let result = ShellExecuteW(null_mut(), how.as_ptr(), program.as_ptr(), words.as_ptr(), null(), 0);
            (result, std::io::Error::last_os_error().raw_os_error())
        };
        if result <= 32 {
            return then(Err(error == Some(SAID_NO)));
        }
        // If the helper never comes, this waits for nobody: then we come ourselves, and send nothing.
        let here = Arc::new(AtomicBool::new(false));
        let (came, at) = (here.clone(), pipe.clone());
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(30));
            if !came.load(Ordering::Relaxed) {
                let _ = std::fs::OpenOptions::new().write(true).open(at);
            }
        });
        // SAFETY: the handle is open as long as `comes` lives.
        let met = unsafe { ConnectNamedPipe(std::os::windows::io::AsRawHandle::as_raw_handle(&comes).cast(), null_mut()) != 0 } || std::io::Error::last_os_error().raw_os_error() == Some(THERE_ALREADY);
        here.store(true, Ordering::Relaxed);
        let mut all = Vec::new();
        // At the end the other side is gone, and Windows calls that an error on some pipes.
        let _ = comes.by_ref().take(MOST).read_to_end(&mut all);
        then(if met && !all.is_empty() { Ok(all) } else { Err(false) });
    });
}

#[repr(C)]
struct OpenAs {
    file: *const u16,
    class: *const u16,
    flags: u32,
}

/// Lets the person choose the app for a file, in Windows' own list, which can also make it the app for all files like it.
pub fn open_with(path: &[u16], then: impl FnOnce(bool) + Send + 'static) {
    const REMEMBER: u32 = 1;
    const OPEN: u32 = 4;
    const CANCELLED: i32 = 0x8007_04C7u32 as i32;
    let file: Vec<u16> = path.iter().copied().chain([0]).collect();
    std::thread::spawn(move || {
        let ask = OpenAs { file: file.as_ptr(), class: null(), flags: REMEMBER | OPEN };
        // SAFETY: the text ends in 0, and it and the request live through the call. No window is fine.
        let result = unsafe {
            CoInitializeEx(null_mut(), 6);
            SHOpenWithDialog(null_mut(), &ask)
        };
        then(result >= 0 || result == CANCELLED);
    });
}

/// A small picture that is wanted of a file.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Want {
    pub path: Vec<u16>,
    /// So that a changed photo gets a new picture.
    pub time: u64,
    /// The longest side, in dots of the screen.
    pub size: u32,
    /// Of a PDF: which page, and how often it is turned to the right by a quarter. Of a film: the thousandth of a second
    /// at which it is seen, and 1 if one a little before it will do. None is the usual picture of a file.
    pub page: Option<(u32, u8)>,
}

#[derive(Default)]
struct Wanted {
    todo: Vec<Want>,
    doing: Vec<Want>,
    /// None: there is no picture of it. The number is when it was last asked for.
    done: HashMap<Want, (Option<Arc<Picture>>, u64)>,
    asked: u64,
}

/// So many bytes of pictures are kept, and so many pictures. After that, those that nobody looked at for longest go.
const KEPT: (usize, usize) = (256 << 20, 1500);

impl Wanted {
    fn tidy(&mut self) {
        let bytes = |p: &Option<Arc<Picture>>| p.as_ref().map_or(0, |p| p.dots.len());
        let mut all: usize = self.done.values().map(|d| bytes(&d.0)).sum();
        if all <= KEPT.0 && self.done.len() <= KEPT.1 {
            return;
        }
        let mut old: Vec<(u64, Want)> = self.done.iter().map(|(want, d)| (d.1, want.clone())).collect();
        old.sort_unstable_by_key(|o| o.0);
        for (_, want) in old {
            if all <= KEPT.0 / 4 * 3 && self.done.len() <= KEPT.1 / 4 * 3 {
                break;
            }
            if let Some((picture, _)) = self.done.remove(&want) {
                all -= bytes(&picture);
            }
        }
    }
}

/// Where a file is that a picture is wanted of.
pub enum Lies {
    OnDrive,
    /// What is in it, and which side of a photo is up, as cameras count it from 1 to 8. It is on no drive like this, so
    /// it is not given to anybody who might keep it.
    Here(Vec<u8>, u16),
    Nowhere,
}

pub type Reach = Box<dyn Fn(&[u16]) -> Lies + Send + Sync>;

/// What the graphics card has is not to be seen any more either.
static FORGET: AtomicBool = AtomicBool::new(false);

/// Fetches small pictures of photos in the background.
pub struct Pictures(Arc<(Mutex<Wanted>, Condvar)>);

impl Pictures {
    /// `reach` says where each file is.
    pub fn new(bell: Bell, reach: Reach) -> Pictures {
        let shared = Arc::new((Mutex::new(Wanted::default()), Condvar::new()));
        let reach = Arc::new(reach);
        for _ in 0..2 {
            let (shared, reach) = (shared.clone(), reach.clone());
            std::thread::spawn(move || {
                // SAFETY: once for every thread, before anything else on it.
                unsafe { CoInitializeEx(null_mut(), 6) };
                let (wanted, wake) = &*shared;
                loop {
                    let want = {
                        let mut now = wanted.lock().unwrap();
                        loop {
                            if let Some(want) = now.todo.pop() {
                                now.doing.push(want.clone());
                                break want;
                            }
                            now = wake.wait(now).unwrap();
                        }
                    };
                    let picture = match reach(&want.path) {
                        Lies::OnDrive => fetch(&want),
                        Lies::Here(mut file, up) => {
                            let picture = fetch_from(&want, &file, up);
                            file.fill(0);
                            std::hint::black_box(&file);
                            picture
                        }
                        Lies::Nowhere => None,
                    }
                    .map(Arc::new);
                    let mut now = wanted.lock().unwrap();
                    // It may be that nobody is to see it any more.
                    let Some(n) = now.doing.iter().position(|w| *w == want) else { continue };
                    now.doing.swap_remove(n);
                    let asked = now.asked;
                    now.done.insert(want, (picture, asked));
                    now.tidy();
                    drop(now);
                    bell.ring();
                }
            });
        }
        Pictures(shared)
    }

    /// The picture, if it is there already. Some(None) if there is none to be had.
    pub fn get(&self, want: &Want) -> Option<Option<Arc<Picture>>> {
        let now = &mut *self.0.0.lock().unwrap();
        now.asked += 1;
        now.done.get_mut(want).map(|(picture, last)| {
            *last = now.asked;
            picture.clone()
        })
    }

    /// The pictures of these files are not to be seen any more, nor those that are being made right now.
    pub fn forget(&self, is: impl Fn(&[u16]) -> bool) {
        let now = &mut *self.0.0.lock().unwrap();
        now.todo.retain(|w| !is(&w.path));
        now.doing.retain(|w| !is(&w.path));
        now.done.retain(|w, _| !is(&w.path));
        FORGET.store(true, Relaxed);
    }

    /// What is on the screen now and still has no picture, first one first. Older wishes are dropped.
    pub fn want(&self, mut wants: Vec<Want>) {
        let mut now = self.0.0.lock().unwrap();
        wants.retain(|w| !now.done.contains_key(w) && !now.doing.contains(w));
        wants.reverse();
        now.todo = wants;
        if !now.todo.is_empty() {
            self.0.1.notify_all();
        }
    }
}

/// Numbers for pictures, so no two are ever the same.
static NEXT: AtomicU64 = AtomicU64::new(1);

fn is_pdf(path: &[u16]) -> bool {
    path.len() > 4 && String::from_utf16_lossy(&path[path.len() - 4..]).eq_ignore_ascii_case(".pdf")
}

/// The picture of a file that is only in memory. Windows' own small pictures are not for this: it keeps them on the drive.
fn fetch_from(want: &Want, file: &[u8], up: u16) -> Option<Picture> {
    if !is_pdf(&want.path) {
        return if want.page.is_none() { picture_dots(file, up, want.size) } else { None };
    }
    first_page(want, Some(file)).map(|p| (0..want.page.map_or(0, |p| p.1) % 4).fold(p, |p, _| turned(p)))
}

fn fetch(want: &Want) -> Option<Picture> {
    let pdf = is_pdf(&want.path);
    if let Some((at, near)) = want.page.filter(|_| !pdf) {
        return film::film_picture(&want.path, u64::from(at) * 10_000, want.size, near == 1);
    }
    if let Some((_, turns)) = want.page {
        return first_page(want, None).map(|p| (0..turns % 4).fold(p, |p, _| turned(p)));
    }
    // Windows only has pictures of PDFs if some app makes them, but it can read them itself.
    small(want).or_else(|| if pdf { first_page(want, None) } else { None })
}

/// The same picture, turned to the right by a quarter.
fn turned(p: Picture) -> Picture {
    let (w, h) = (p.width as usize, p.height as usize);
    let mut dots = Vec::with_capacity(p.dots.len());
    for x in 0..w {
        (0..h).rev().for_each(|y| dots.extend_from_slice(&p.dots[(y * w + x) * 4..][..4]));
    }
    Picture { id: NEXT.fetch_add(1, Relaxed), width: p.height, height: p.width, dots }
}

/// The first page of a PDF, or the one that is wanted, read by the part of Windows that is made for it. From the drive,
/// or from memory.
fn first_page(want: &Want, held: Option<&[u8]>) -> Option<Picture> {
    type Text = *mut c_void;
    const DOCUMENTS: Guid = Guid(0x433A0B5F, 0xC007, 0x4788, [0x90, 0xF2, 0x08, 0x14, 0x3D, 0x92, 0x25, 0x99]);
    const OPTIONS: Guid = Guid(0x3C98056F, 0xB7CF, 0x4C29, [0x9A, 0x04, 0x52, 0xD9, 0x02, 0x67, 0xF4, 0x25]);
    const STREAM: Guid = Guid(0x905A0FE1, 0xBC53, 0x11DF, [0x8C, 0x49, 0x00, 0x1E, 0x4F, 0xC6, 0x86, 0xDA]);
    const WAITING: Guid = Guid(0x36, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
    const BMP: Guid = Guid(0x69BE8BB4, 0xD66D, 0x47C8, [0x86, 0x5A, 0xED, 0x15, 0x89, 0x43, 0x37, 0x82]);
    /// Waits until Windows is done with something. False if it failed, or took too long.
    ///
    /// # Safety
    /// `work` must be one of Windows' things to wait for.
    unsafe fn wait(work: &Shared) -> bool {
        let mut info = null_mut();
        // SAFETY: slot 0 asks for another form of the same object. Then 7 is how far it is, and 9 stops it.
        unsafe {
            let Some(info) = Shared::take(call!(work.0, 0, (*const Guid, *mut Object) -> i32, &WAITING, &mut info), info) else { return false };
            for _ in 0..1000 {
                let mut state = 0;
                if call!(info.0, 7, (*mut i32) -> i32, &mut state) < 0 || state > 1 {
                    return false;
                }
                if state == 1 {
                    return true;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            call!(info.0, 9, () -> i32,);
        }
        false
    }
    let path: Vec<u16> = want.path.iter().copied().chain([0]).collect();
    // SAFETY: all of these are documented, with these forms and slots. Every object is held until its last use, and
    // the two texts are given back once.
    unsafe {
        let new_text: unsafe extern "system" fn(*const u16, u32, *mut Text) -> i32 = transmute(function("combase.dll", c"WindowsCreateString")?);
        let end_text: unsafe extern "system" fn(Text) -> i32 = transmute(function("combase.dll", c"WindowsDeleteString")?);
        let class_of: unsafe extern "system" fn(Text, *const Guid, *mut Object) -> i32 = transmute(function("combase.dll", c"RoGetActivationFactory")?);
        let make: unsafe extern "system" fn(Text, *mut Object) -> i32 = transmute(function("combase.dll", c"RoActivateInstance")?);
        let on_file: unsafe extern "system" fn(*const u16, u32, *const Guid, *mut Object) -> i32 = transmute(function("shcore.dll", c"CreateRandomAccessStreamOnFile")?);
        let over: unsafe extern "system" fn(Object, u32, *const Guid, *mut Object) -> i32 = transmute(function("shcore.dll", c"CreateRandomAccessStreamOverStream")?);
        let memory: unsafe extern "system" fn(*const u8, u32) -> Object = transmute(function("shlwapi.dll", c"SHCreateMemStream")?);
        let named = |name: &str| {
            let (name, mut text) = (name.encode_utf16().collect::<Vec<u16>>(), null_mut());
            (new_text(name.as_ptr(), name.len() as u32, &mut text) >= 0).then_some(text)
        };

        let mut object = null_mut();
        let name = named("Windows.Data.Pdf.PdfDocument")?;
        let result = class_of(name, &DOCUMENTS, &mut object);
        end_text(name);
        let documents = Shared::take(result, object)?;
        let mut object = null_mut();
        let file = match held {
            None => Shared::take(on_file(path.as_ptr(), 0, &STREAM, &mut object), object)?,
            Some(held) => {
                let lies = Shared::take(0, memory(held.as_ptr(), u32::try_from(held.len()).ok()?))?;
                Shared::take(over(lies.0, 0, &STREAM, &mut object), object)?
            }
        };
        let mut object = null_mut();
        let opening = Shared::take(call!(documents.0, 8, (Object, *mut Object) -> i32, file.0, &mut object), object)?;
        if !wait(&opening) {
            return None; // maybe it needs a password
        }
        let mut object = null_mut();
        let document = Shared::take(call!(opening.0, 8, (*mut Object) -> i32, &mut object), object)?;
        let mut object = null_mut();
        let page = Shared::take(call!(document.0, 6, (u32, *mut Object) -> i32, want.page.map_or(0, |p| p.0), &mut object), object)?;
        let mut size = [0f32; 2];
        if call!(page.0, 10, (*mut [f32; 2]) -> i32, &mut size) < 0 || size[0] < 1.0 || size[1] < 1.0 {
            return None;
        }
        let part = want.size as f32 / size[0].max(size[1]);
        let [width, height] = size.map(|s| ((s * part).round() as u32).clamp(1, want.size));

        let name = named("Windows.Data.Pdf.PdfPageRenderOptions")?;
        let mut object = null_mut();
        let result = make(name, &mut object);
        end_text(name);
        let options = Shared::take(result, object)?;
        let mut object = null_mut();
        let options = Shared::take(call!(options.0, 0, (*const Guid, *mut Object) -> i32, &OPTIONS, &mut object), object)?;
        call!(options.0, 9, (u32) -> i32, width);
        call!(options.0, 11, (u32) -> i32, height);
        call!(options.0, 15, (u8) -> i32, 1);
        if call!(options.0, 17, (Guid) -> i32, BMP) < 0 {
            return None;
        }
        let plain = Shared::take(0, memory(null(), 0))?;
        let mut object = null_mut();
        let into = Shared::take(over(plain.0, 0, &STREAM, &mut object), object)?;
        let mut object = null_mut();
        let drawing = Shared::take(call!(page.0, 7, (Object, Object, *mut Object) -> i32, into.0, options.0, &mut object), object)?;
        if !wait(&drawing) {
            return None;
        }
        // Back to the start, and then all of it.
        call!(plain.0, 5, (i64, u32, *mut u64) -> i32, 0, 0, null_mut());
        let (mut all, mut piece) = (Vec::new(), vec![0u8; 1 << 16]);
        loop {
            let mut got = 0u32;
            if call!(plain.0, 3, (*mut u8, u32, *mut u32) -> i32, piece.as_mut_ptr(), piece.len() as u32, &mut got) < 0 {
                return None;
            }
            if got == 0 {
                break;
            }
            all.extend_from_slice(&piece[..got as usize]);
        }
        from_bmp(&all)
    }
}

/// The dots of a picture in the simplest form there is.
fn from_bmp(all: &[u8]) -> Option<Picture> {
    let number = |at: usize| Some(i32::from_le_bytes(all.get(at..at + 4)?.try_into().ok()?));
    let (start, width, height) = (number(10)? as usize, number(18)?, number(22)?);
    let each = match u16::from_le_bytes(all.get(28..30)?.try_into().ok()?) {
        24 => 3,
        32 => 4,
        _ => return None,
    };
    let (wide, tall) = (usize::try_from(width).ok()?, height.unsigned_abs() as usize);
    if wide == 0 || tall == 0 || wide > 4096 || tall > 4096 {
        return None;
    }
    let line = (wide * each).next_multiple_of(4);
    let mut dots = Vec::with_capacity(wide * tall * 4);
    for y in 0..tall {
        // The lowest line comes first, unless the height is less than 0.
        let from = start + line * if height > 0 { tall - 1 - y } else { y };
        for dot in all.get(from..from + wide * each)?.chunks_exact(each) {
            dots.extend([dot[0], dot[1], dot[2], 255]);
        }
    }
    Some(Picture { id: NEXT.fetch_add(1, Relaxed), width: wide as u32, height: tall as u32, dots })
}

/// The picture that Windows shows for a file, if it has one.
fn small(want: &Want) -> Option<Picture> {
    let path: Vec<u16> = want.path.iter().copied().chain([0]).collect();
    // SAFETY: forms and slots as documented. The bitmap is ours after the call and is freed once.
    unsafe {
        let mut item = null_mut();
        let item = Shared::take(SHCreateItemFromParsingName(path.as_ptr(), null_mut(), &ITEM_IMAGES, &mut item), item)?;
        let mut bitmap: Handle = null_mut();
        let size = [want.size as i32; 2];
        // 4: the sign of the program, 8: only a picture of what is in the file.
        let ends = String::from_utf16_lossy(&want.path[want.path.len().saturating_sub(4)..]).to_lowercase();
        let how = if ends == ".exe" { 4 } else { 8 };
        // A program always has a sign, but Windows is sometimes not ready with it when there is much to do.
        let mut tries = if ends == ".exe" { 5 } else { 1 };
        while call!(item.0, 3, ([i32; 2], i32, *mut Handle) -> i32, size, how, &mut bitmap) < 0 || bitmap.is_null() {
            tries -= 1;
            if tries == 0 {
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
        let mut about: Bitmap = zeroed();
        GetObjectW(bitmap, size_of::<Bitmap>() as i32, (&raw mut about).cast());
        let (width, height) = (about.width.max(0), about.height.abs());
        let mut dots = vec![0u8; width as usize * height as usize * 4];
        let mut header = BitmapHeader { bytes: 40, width, height: -height, planes: 1, bits: 32, rest: [0; 6], colours: [0; 4] };
        let dc = GetDC(null_mut());
        let rows = GetDIBits(dc, bitmap, 0, height as u32, dots.as_mut_ptr().cast(), &mut header, 0);
        ReleaseDC(null_mut(), dc);
        DeleteObject(bitmap);
        if rows == 0 || width == 0 {
            return None;
        }
        if dots.iter().skip(3).step_by(4).all(|&solid| solid == 0) {
            dots.iter_mut().skip(3).step_by(4).for_each(|solid| *solid = 255); // no "how solid" in it at all
        }
        Some(Picture { id: NEXT.fetch_add(1, Relaxed), width: width as u32, height: height as u32, dots })
    }
}

// ---------- When it breaks ----------

#[repr(C)]
struct Fault {
    record: *const FaultRecord,
    state: *const c_void,
}

/// The start of what Windows says about it. The rest is not needed.
#[repr(C)]
struct FaultRecord {
    code: u32,
    flags: u32,
    before: *const c_void,
    at: *const c_void,
}

static BROKE: OnceLock<fn(&str)> = OnceLock::new();

/// Ends the program right here. Everything has to be saved by now.
///
/// Windows' own reader for PDFs keeps a graphics device in the background. Ending the usual way takes the drivers out
/// one by one, and some then trip over what it still holds: the window is long gone, but Windows notes a crash.
pub fn leave() -> ! {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn TerminateProcess(process: *mut c_void, code: u32) -> i32;
    }
    // SAFETY: -1 always means this program itself.
    unsafe { TerminateProcess(-1isize as *mut c_void, 0) };
    std::process::exit(0)
}

/// Calls `tell` with the place, if something breaks so badly that Windows ends the program. Only the first call counts.
pub fn when_it_breaks(tell: fn(&str)) {
    if BROKE.set(tell).is_ok() {
        // SAFETY: `broke` has the form Windows expects and is there as long as the program.
        unsafe { SetUnhandledExceptionFilter(broke) };
    }
}

unsafe extern "system" fn broke(fault: *const Fault) -> i32 {
    // SAFETY: Windows hands over a record that stays until we return. The name has room for its true length.
    unsafe {
        let record = &*(*fault).record;
        let (mut library, mut name) = (null_mut(), [0u16; 520]);
        // Finds the library that holds this place, without keeping it.
        let found = GetModuleHandleExW(4 | 2, record.at, &mut library) != 0;
        let len = if found { GetModuleFileNameW(library, name.as_mut_ptr(), name.len() as u32) as usize } else { 0 };
        // Only its name: the folder can hold the name of a person.
        let name = String::from_utf16_lossy(name[..len.min(name.len())].rsplit(|&c| c == 92).next().unwrap_or_default());
        if let Some(tell) = BROKE.get() {
            tell(&format!("Windows ended it: {:#X} in {} at {:#X}", record.code, if found { &name } else { "no library" }, record.at as usize - library as usize));
        }
    }
    0 // Windows goes on as if we had not looked
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// Made-up files in a folder of their own, which goes away at the end.
    struct Room(std::path::PathBuf);

    impl Room {
        fn new(name: &str) -> Room {
            let at = std::env::temp_dir().join(format!("speed window test {} {name}", std::process::id()));
            std::fs::create_dir_all(&at).unwrap();
            Room(at)
        }
        fn file(&self, name: &str) -> Vec<u16> {
            use std::os::windows::ffi::OsStrExt;
            let at = self.0.join(name);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(&at, "made up").unwrap();
            at.as_os_str().encode_wide().collect()
        }
    }

    impl Drop for Room {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn ready() {
        // SAFETY: once for the thread of a test, before anything else on it.
        assert!(unsafe { OleInitialize(null_mut()) } >= 0);
    }

    /// Runs itself once more as a program of its own, and lets that one break.
    #[test]
    fn a_fault_is_told() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetErrorMode(mode: u32) -> u32;
        }
        if std::env::var_os("SPEED_TEST_BREAK").is_some() {
            when_it_breaks(|what| std::fs::write(std::env::var_os("SPEED_TEST_BREAK").unwrap(), what).unwrap());
            // SAFETY: not safe, and meant so. Nothing is ever at place 64. No window of Windows shows up about it.
            unsafe {
                SetErrorMode(2);
                std::ptr::without_provenance::<u8>(64).read_volatile();
            }
        }
        let room = Room::new("fault");
        let note = room.0.join("note.txt");
        let run = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "windows::tests::a_fault_is_told"])
            .env("SPEED_TEST_BREAK", &note)
            .output()
            .unwrap();
        let text = std::fs::read_to_string(note).unwrap_or_default();
        assert!(!run.status.success());
        assert!(text.starts_with("Windows ended it: 0xC0000005 in ") && text.contains(".exe at 0x") && !text.contains('\\'), "{text}");
    }

    #[test]
    fn a_picture_of_a_pdf() {
        // In a program of its own, which ends like the app does. Ending the usual way, Windows' reader may trip: see `leave`.
        if std::env::var_os("SPEED_TEST_PDF").is_none() {
            let mut same = std::process::Command::new(std::env::current_exe().unwrap());
            let done = same.args(["--exact", "windows::tests::a_picture_of_a_pdf", "--nocapture"]).env("SPEED_TEST_PDF", "1").output().unwrap();
            let said = String::from_utf8_lossy(&done.stdout);
            assert!(done.status.success() && said.contains("every PDF is right"), "{said}{}", String::from_utf8_lossy(&done.stderr));
            return;
        }
        ready();
        let room = Room::new("pdf");
        let path = room.file("a.pdf");
        // One page, twice as tall as wide, with a red field in its lower half.
        let drawn = "1 0 0 rg 0 0 100 100 re f";
        let parts = ["<</Type/Catalog/Pages 2 0 R>>".into(), "<</Type/Pages/Kids[3 0 R]/Count 1>>".into(), "<</Type/Page/Parent 2 0 R/MediaBox[0 0 100 200]/Contents 4 0 R>>".into(), format!("<</Length {}>>stream\n{drawn}\nendstream", drawn.len())];
        let (mut text, mut starts) = (String::from("%PDF-1.4\n"), Vec::new());
        for (n, part) in parts.iter().enumerate() {
            starts.push(text.len());
            text += &format!("{} 0 obj\n{part}\nendobj\n", n + 1);
        }
        let list = text.len();
        text += "xref\n0 5\n0000000000 65535 f \n";
        starts.iter().for_each(|s| text += &format!("{s:010} 00000 n \n"));
        text += &format!("trailer<</Size 5/Root 1 0 R>>\nstartxref\n{list}\n%%EOF");
        std::fs::write(room.0.join("a.pdf"), text).unwrap();
        let picture = first_page(&Want { path: path.clone(), time: 0, size: 96, page: None }, None).expect("Windows reads PDFs");
        assert_eq!((picture.width, picture.height), (48, 96));
        let dot = |x: usize, y: usize| &picture.dots[(y * 48 + x) * 4..][..4];
        assert_eq!((dot(24, 20), dot(24, 80)), (&[255, 255, 255, 255][..], &[0, 0, 255, 255][..]));
        // The same out of memory, without a file.
        let held = std::fs::read(room.0.join("a.pdf")).unwrap();
        let nowhere = |page| Want { path: "X:\\not there\\a.pdf".encode_utf16().collect(), time: 0, size: 96, page };
        assert!(fetch_from(&nowhere(None), &held, 1).unwrap().dots == picture.dots && fetch_from(&nowhere(Some((0, 1))), &held, 1).unwrap().width == 96);
        // Turned to the right, the field is on the left.
        let page = |n, turns| fetch(&Want { path: path.clone(), time: 0, size: 96, page: Some((n, turns)) });
        let side = page(0, 1).unwrap();
        assert_eq!((side.width, side.height, &side.dots[(24 * 96 + 20) * 4..][..4]), (96, 48, &[0, 0, 255, 255][..]));
        assert!(page(1, 0).is_none(), "it has only one");
        assert!(first_page(&Want { path: room.file("b.pdf"), time: 0, size: 96, page: None }, None).is_none(), "that one only says it is a PDF");
        drop(room);
        println!("every PDF is right");
        std::io::Write::flush(&mut std::io::stdout()).unwrap();
        leave();
    }

    #[test]
    fn packed_files_come_out_the_same() {
        ready();
        let room = Room::new("packed");
        let files = [room.file("a.txt"), room.file(r"deep\in\\b with spaces.txt"), room.file("\u{0DB8}\u{0D9C}\u{0DDA}.txt")];
        let files: Vec<Vec<u16>> = files.iter().map(|f| wide_tidy(f)).collect();
        let data = data_of(&files).expect("three files from different folders");
        // SAFETY: the object is alive.
        let load = unsafe { load_in(data.0, 7, false) }.unwrap();
        assert_eq!(load.files, files);
        assert!(load.may_copy && load.may_move && !load.ours);
        // SAFETY: as above.
        assert!(unsafe { load_in(data.0, EFFECT_LINK, false) }.is_none(), "neither a copy nor a move is allowed");
        assert!(waits(data.0).is_none(), "nobody said that it waits");
        // Gone files are not handed over.
        assert!(data_of(&[room.0.join("not there.txt").to_string_lossy().encode_utf16().collect()]).is_none());
    }

    fn wide_tidy(path: &[u16]) -> Vec<u16> {
        String::from_utf16_lossy(path).replace(r"\\", r"\").encode_utf16().collect()
    }

    /// The folders Windows gives other names to. Only looks at them.
    #[test]
    fn known_folders_are_packed_the_same() {
        ready();
        let home = std::env::var("USERPROFILE").unwrap();
        for name in ["Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos"] {
            let file = format!(r"{home}\{name}\desktop.ini");
            for path in [format!(r"{home}\{name}"), file] {
                if std::path::Path::new(&path).exists() {
                    assert!(data_of(&[path.encode_utf16().collect()]).is_some(), "{name}");
                }
            }
        }
        assert!(data_of(&[r"C:\Windows".encode_utf16().collect()]).is_some());
    }

    #[test]
    fn no_picture_is_no_trouble() {
        ready();
        let room = Room::new("no picture");
        let gone = Want { path: room.0.join("gone.jpg").to_string_lossy().encode_utf16().collect(), time: 0, size: 96, page: None };
        assert!(fetch(&gone).is_none());
    }

    #[test]
    fn many_files_are_packed_fast() {
        ready();
        let room = Room::new("many");
        let files: Vec<Vec<u16>> = (0..2000).map(|n| room.file(&format!("{n}.txt"))).collect();
        let since = Instant::now();
        assert!(data_of(&files).is_some());
        println!("2,000 files packed in {} ms", since.elapsed().as_millis());
    }

    #[test]
    fn lists_from_other_apps() {
        let list = |text: &str, wide: u32| -> Vec<u8> { [20, 0, 0, 0, wide].iter().flat_map(|n: &u32| n.to_le_bytes()).chain(bytes(&text.encode_utf16().collect::<Vec<_>>())).collect() };
        let texts = |data: &[u8]| files_in(data).map(|f| f.iter().map(|p| String::from_utf16_lossy(p)).collect::<Vec<_>>());
        assert_eq!(texts(&list("C:\\a.txt\0D:/b/c\0E:\\d\\\0\0junk\0", 1)).unwrap(), [r"C:\a.txt", r"D:\b\c", r"E:\d"]);
        assert_eq!(texts(&list("C:\\a.txt", 1)).unwrap(), [r"C:\a.txt"], "no end marked");
        assert_eq!(texts(&list("C:\\a.txt\0\0", 0)), None);
        assert_eq!(texts(&list("\0\0", 1)), None);
        for broken in [&[][..], &[20], &[255; 20], &[0xFF, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]] {
            assert_eq!(texts(broken), None);
        }
    }

    #[test]
    fn copy_or_move() {
        let load = |may_copy, may_move, rather_copy| Load { files: Vec::new(), ours: false, may_copy, may_move, rather_copy };
        let (none, ctrl, shift) = (Held::default(), Held { ctrl: true, ..Held::default() }, Held { shift: true, ..Held::default() });
        assert_eq!([none, ctrl, shift].map(|h| load(true, true, false).is_copy(h)), [false, true, false]);
        assert_eq!([none, ctrl, shift].map(|h| load(true, true, true).is_copy(h)), [true, true, false]);
        assert_eq!([none, ctrl, shift].map(|h| load(true, false, false).is_copy(h)), [true; 3]);
        assert_eq!([none, ctrl, shift].map(|h| load(false, true, true).is_copy(h)), [false; 3]);
    }
}