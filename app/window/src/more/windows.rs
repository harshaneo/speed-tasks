//! What Windows and other apps add to a right click: a virus scan, 7-Zip, "Edit with", "Send to" and so on.
//! Their code is loaded into the program that asks. So a small helper asks, and if one of them breaks, only the helper does.

use super::*;
use crate::Extra;
use std::sync::atomic::AtomicU32;

const AS_MENU: Guid = Guid(0x3981E225, 0xF559, 0x11D3, [0x8E, 0x3A, 0x00, 0xC0, 0x4F, 0x68, 0x37, 0xD5]);
const MENU: Guid = Guid(0x214E4, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const MENU_2: Guid = Guid(0x214F4, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const MENU_3: Guid = Guid(0xBCFCE0A0, 0xEC17, 0x11D0, [0x8D, 0x10, 0x00, 0xA0, 0xC9, 0x0F, 0x27, 0x19]);

/// The numbers the menu may use.
const FIRST: u32 = 1;
const LAST: u32 = 0x7FFF;
/// What Speed Files does itself, by its own careful rules.
const OURS: [&str; 16] = ["open", "opennewwindow", "opennewtab", "opennewprocess", "explore", "openas", "openwith", "cut", "copy", "paste", "pastelink", "delete", "rename", "copyaspath", "windows.copyaspath", "undo"];

#[repr(C)]
struct Line {
    bytes: u32,
    mask: u32,
    kind: u32,
    state: u32,
    id: u32,
    inside: Handle,
    checked: Handle,
    unchecked: Handle,
    data: usize,
    text: *mut u16,
    len: u32,
    bitmap: Handle,
}

#[repr(C)]
struct Invoke {
    bytes: u32,
    mask: u32,
    window: Handle,
    verb: usize,
    more: usize,
    folder: usize,
    show: i32,
    key: u32,
    icon: Handle,
    title: usize,
    wide_verb: usize,
    wide_more: usize,
    wide_folder: usize,
    wide_title: usize,
    at: Point,
}

/// Whether this program has a window that can be seen.
#[repr(C)]
struct Seen {
    process: u32,
    any: bool,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn CreatePopupMenu() -> Handle;
    fn GetMenuItemCount(menu: Handle) -> i32;
    fn GetMenuItemInfoW(menu: Handle, item: u32, by_place: i32, info: *mut Line) -> i32;
    fn AllowSetForegroundWindow(process: u32) -> i32;
    fn PeekMessageW(message: *mut Message, window: Handle, first: u32, last: u32, remove: u32) -> i32;
    fn MsgWaitForMultipleObjects(count: u32, handles: *const Handle, all: i32, most: u32, wake: u32) -> u32;
    fn EnumWindows(call: unsafe extern "system" fn(Handle, *mut Seen) -> i32, data: *mut Seen) -> i32;
    fn GetWindowThreadProcessId(window: Handle, process: *mut u32) -> u32;
    fn GetCursorPos(at: *mut Point) -> i32;
}

/// The windows of that program may come to the front, because the person just pressed something for it.
pub fn let_in_front(process: u32) {
    // SAFETY: only a number. If it does not work, its window opens behind ours.
    unsafe { AllowSetForegroundWindow(process) };
}

/// The menu, in the newest form it has.
struct Asked {
    menu: Shared,
    newer: Option<(Shared, bool)>,
}

impl Asked {
    /// Many only fill a menu inside of the menu when it is about to open.
    unsafe fn about_to_open(&self, inside: Handle, place: usize) {
        const OPENS: u32 = 0x117;
        let mut answer = 0isize;
        // SAFETY: slots and forms as documented, and the menu is alive.
        unsafe {
            match &self.newer {
                Some((menu, true)) => call!(menu.0, 7, (u32, usize, isize, *mut isize) -> i32, OPENS, inside as usize, place as isize, &mut answer),
                Some((menu, false)) => call!(menu.0, 6, (u32, usize, isize) -> i32, OPENS, inside as usize, place as isize),
                None => 0,
            };
        }
    }

    /// The name by which programs know this line, in small letters.
    unsafe fn verb(&self, id: u32) -> String {
        const WIDE: u32 = 4;
        let mut text = [0u16; 128];
        // SAFETY: slot 5 as documented. The space is ours, passed with its true length less one, so it always ends in 0.
        let got = unsafe { call!(self.menu.0, 5, (usize, u32, *mut u32, *mut u16, u32) -> i32, (id - FIRST) as usize, WIDE, null_mut(), text.as_mut_ptr(), 127) };
        let end = text.iter().position(|&c| c == 0).unwrap_or(0);
        if got >= 0 { String::from_utf16_lossy(&text[..end]).to_lowercase() } else { String::new() }
    }

    /// All lines of a menu, and those inside of them. Also the number of each.
    unsafe fn read(&self, menu: Handle, inside: Option<usize>, all: &mut Vec<(Extra, u32)>) {
        // SAFETY: the menu is alive, and everything passed is ours and has its true length.
        unsafe {
            for place in 0..GetMenuItemCount(menu).clamp(0, 200) as u32 {
                let mut text = [0u16; 260];
                let mut line = Line { bytes: size_of::<Line>() as u32, mask: 0x1 | 0x2 | 0x4 | 0x40 | 0x100, text: text.as_mut_ptr(), len: 259, ..zeroed() };
                if GetMenuItemInfoW(menu, place, 1, &mut line) == 0 || line.kind & 0x800 != 0 || line.state & 0x3 != 0 {
                    continue; // a line between two parts, or nothing that can be done now
                }
                let name = plain(&text[..text.iter().position(|&c| c == 0).unwrap_or(0)]);
                let opens = !line.inside.is_null();
                let known = (FIRST..=LAST).contains(&line.id);
                if name.is_empty() || (!opens && !known) || (known && OURS.contains(&&self.verb(line.id)[..])) {
                    continue;
                }
                let at = all.len();
                all.push((Extra { text: name, inside, opens }, line.id));
                if opens && inside.is_none() {
                    self.about_to_open(line.inside, place as usize);
                    self.read(line.inside, Some(at), all);
                }
                // One with nothing in it leads nowhere.
                if opens && all.len() == at + 1 {
                    all.pop();
                }
            }
        }
    }
}

/// Without the marks for keys: "&Edit with\tCtrl+E" is "Edit with".
fn plain(text: &[u16]) -> String {
    let text = String::from_utf16_lossy(text);
    let text = text.split('\t').next().unwrap_or_default().replace("&&", "\u{1}").replace('&', "").replace('\u{1}', "&");
    text.trim().trim_end_matches("...").trim_end_matches('…').into()
}

/// Asks for the menu of these files. `choose` hears what is in it and says which one was pressed. That one is done then,
/// and this only comes back when it is finished. Meant for a program that does nothing else.
pub fn extras_of(files: &[Vec<u16>], choose: impl FnOnce(Vec<Extra>) -> Option<usize>) {
    // SAFETY: slots and forms as documented, every object is checked and given back, and all of it stays on this thread.
    unsafe {
        OleInitialize(null_mut());
        let asked = menu_of(files);
        let menu = CreatePopupMenu();
        let mut all = Vec::new();
        if let Some(asked) = &asked
            && call!(asked.menu.0, 3, (Handle, u32, u32, u32, u32) -> i32, menu, 0, FIRST, LAST, 0) >= 0
        {
            asked.read(menu, None, &mut all);
        }
        let ids: Vec<u32> = all.iter().map(|a| a.1).collect();
        let Some(id) = choose(all.into_iter().map(|a| a.0).collect()).and_then(|n| ids.get(n).copied()) else { return };
        let Some(asked) = asked.filter(|_| (FIRST..=LAST).contains(&id)) else { return };
        // Some of them go on in the background, and say here how long they need us.
        let waits: &'static Waits = Box::leak(Box::new(Waits { table: &WAITS_TABLE.0, held: AtomicU32::new(1) }));
        if let Some(f) = function("shcore.dll", c"SetProcessReference") {
            transmute::<*const c_void, unsafe extern "system" fn(*const Waits)>(f)(waits);
        }
        let name = ended("STATIC");
        let window = CreateWindowExW(0x80, name.as_ptr(), name.as_ptr(), 0x8000_0000, 0, 0, 0, 0, null_mut(), null_mut(), null_mut(), null_mut());
        let mut at = Point::default();
        GetCursorPos(&mut at);
        const WIDE: u32 = 0x4000;
        const MAY_GO_ON: u32 = 0x10_0000;
        const AT: u32 = 0x2000_0000;
        let verb = (id - FIRST) as usize;
        let ask = Invoke { bytes: size_of::<Invoke>() as u32, mask: WIDE | MAY_GO_ON | AT, window, verb, wide_verb: verb, show: 1, at, ..zeroed() };
        call!(asked.menu.0, 4, (*const Invoke) -> i32, &ask);
        // Its windows live in this program, so this program stays for as long as there are any.
        let mut quiet = std::time::Instant::now();
        while quiet.elapsed().as_secs() < 4 {
            let mut message: Message = zeroed();
            while PeekMessageW(&mut message, null_mut(), 0, 0, 1) != 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            let mut seen = Seen { process: std::process::id(), any: false };
            EnumWindows(is_seen, &mut seen);
            if seen.any || waits.held.load(Relaxed) > 1 {
                quiet = std::time::Instant::now();
            }
            MsgWaitForMultipleObjects(0, null(), 0, 100, 0x4FF);
        }
    }
}

unsafe extern "system" fn is_seen(window: Handle, seen: *mut Seen) -> i32 {
    // SAFETY: Windows hands back the place that `extras_of` gave it.
    unsafe {
        let mut process = 0;
        GetWindowThreadProcessId(window, &mut process);
        if process == (*seen).process && IsWindowVisible(window) != 0 {
            (*seen).any = true;
            return 0;
        }
    }
    1
}

unsafe fn menu_of(files: &[Vec<u16>]) -> Option<Asked> {
    let ids = shell_ids(files)?;
    let raw: Vec<*mut c_void> = ids.iter().map(|id| id.0).collect();
    let (mut items, mut menu) = (null_mut(), null_mut());
    // SAFETY: slots and forms as documented, and every object is checked.
    unsafe {
        let items = Shared::take(SHCreateShellItemArrayFromIDLists(raw.len() as u32, raw.as_ptr(), &mut items), items)?;
        let menu = Shared::take(call!(items.0, 3, (Object, *const Guid, *const Guid, *mut Object) -> i32, null_mut(), &AS_MENU, &MENU, &mut menu), menu)?;
        let newer = |kind: &Guid| {
            let mut other = null_mut();
            Shared::take(call!(menu.0, 0, (*const Guid, *mut Object) -> i32, kind, &mut other), other)
        };
        let newer = newer(&MENU_3).map(|m| (m, true)).or_else(|| newer(&MENU_2).map(|m| (m, false)));
        Some(Asked { menu, newer })
    }
}

/// An object that only counts who still needs it.
#[repr(C)]
struct Waits {
    table: *const [*const c_void; 3],
    held: AtomicU32,
}

struct WaitsTable([*const c_void; 3]);
// SAFETY: only the addresses of functions, which never change.
unsafe impl Sync for WaitsTable {}
static WAITS_TABLE: WaitsTable = WaitsTable([waits_ask as *const c_void, waits_share as *const c_void, waits_back as *const c_void]);

unsafe extern "system" fn waits_ask(waits: *const Waits, kind: *const Guid, into: *mut *const Waits) -> i32 {
    // SAFETY: Windows passes a place to write to, as documented, and ours lives for ever.
    unsafe {
        let ours = *kind == I_UNKNOWN;
        *into = if ours { waits } else { null() };
        if !ours {
            return 0x8000_4002u32 as i32;
        }
        waits_share(waits);
    }
    0
}
unsafe extern "system" fn waits_share(waits: *const Waits) -> u32 {
    // SAFETY: it lives for ever.
    unsafe { (*waits).held.fetch_add(1, Relaxed) + 1 }
}
unsafe extern "system" fn waits_back(waits: *const Waits) -> u32 {
    // SAFETY: as above.
    unsafe { (*waits).held.fetch_sub(1, Relaxed) - 1 }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_without_marks() {
        let plain = |text: &str| super::plain(&text.encode_utf16().collect::<Vec<_>>());
        assert_eq!((plain("&Edit with\tCtrl+E"), plain("Black && white..."), plain("  P&roperties ")), ("Edit with".into(), "Black & white".into(), "Properties".into()));
    }

    /// Only looks. Nothing in the list is ever pressed.
    #[test]
    fn a_file_has_some() {
        let at = std::env::temp_dir().join(format!("speed-files-test-extras-{}.txt", std::process::id()));
        std::fs::write(&at, "made up").unwrap();
        let path: Vec<u16> = at.to_str().unwrap().encode_utf16().collect();
        let mut all = Vec::new();
        super::extras_of(&[path], |found| {
            all = found;
            None
        });
        std::fs::remove_file(&at).unwrap();
        assert!(!all.is_empty());
        assert!(all.iter().enumerate().all(|(n, e)| !e.text.is_empty() && e.inside.is_none_or(|i| i < n && all[i].opens)));
    }
}
