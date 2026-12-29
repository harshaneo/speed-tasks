//! Who signed a program, which antivirus is there, and what a file says about itself.

use super::{Guid, Handle, Object, Open, Shared, ended};
use std::ffi::c_void;
use std::ptr::{null, null_mut};

/// Who put their name to a program, so that nobody can change it without that being seen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seal {
    None,
    /// It is whole, and Windows trusts whoever it is.
    Good(String),
    /// The file was changed after it was signed.
    Broken,
    /// Windows does not know them, or does not trust them any more.
    Doubtful(String),
}

impl Seal {
    pub fn is_microsoft(&self) -> bool {
        // Microsoft also signs the drivers of others, with "Hardware Compatibility" in the name.
        matches!(self, Seal::Good(who) if who.starts_with("Microsoft") && !who.contains("Hardware"))
    }
}

#[repr(C)]
struct SealedFile {
    bytes: u32,
    path: *const u16,
    file: Handle,
    known: *const Guid,
}

/// Most files of Windows have no signature in themselves. It is in a list beside them.
#[repr(C)]
struct SealedInList {
    bytes: u32,
    version: u32,
    list: *const u16,
    tag: *const u16,
    path: *const u16,
    file: Handle,
    number: *const u8,
    number_bytes: u32,
    more: *const c_void,
    admin: Handle,
}

#[repr(C)]
struct Trust {
    bytes: u32,
    policy: *mut c_void,
    reader: *mut c_void,
    ask: u32,
    revoked: u32,
    kind: u32,
    what: *const c_void,
    action: u32,
    state: Handle,
    address: *const u16,
    flags: u32,
    why: u32,
    more: *mut c_void,
}

#[repr(C)]
struct TrustedPaper {
    bytes: u32,
    paper: *const c_void,
}

late! { "wintrust.dll":
    fn WinVerifyTrust(window: isize, what: *const Guid, about: *mut Trust) -> i32, or 1;
    fn WTHelperProvDataFromStateData(state: Handle) -> *mut c_void, or null_mut();
    fn WTHelperGetProvSignerFromChain(data: *mut c_void, n: u32, counter: i32, m: u32) -> *mut c_void, or null_mut();
    fn WTHelperGetProvCertFromChain(signer: *mut c_void, n: u32) -> *const TrustedPaper, or null();
    fn CryptCATAdminAcquireContext2(into: *mut Handle, system: *const Guid, kind: *const u16, policy: *const c_void, flags: u32) -> i32, or 0;
    fn CryptCATAdminCalcHashFromFileHandle2(admin: Handle, file: Handle, bytes: *mut u32, into: *mut u8, flags: u32) -> i32, or 0;
    fn CryptCATAdminEnumCatalogFromHash(admin: Handle, number: *const u8, bytes: u32, flags: u32, before: *mut Handle) -> Handle, or null_mut();
    fn CryptCATCatalogInfoFromContext(list: Handle, into: *mut ListInfo, flags: u32) -> i32, or 0;
    fn CryptCATAdminReleaseCatalogContext(admin: Handle, list: Handle, flags: u32) -> i32, or 0;
    fn CryptCATAdminReleaseContext(admin: Handle, flags: u32) -> i32, or 0;
}

late! { "crypt32.dll":
    fn CertGetNameStringW(paper: *const c_void, kind: u32, flags: u32, more: *const c_void, into: *mut u16, room: u32) -> u32, or 0;
}

late! { "version.dll":
    fn GetFileVersionInfoSizeW(path: *const u16, zero: *mut u32) -> u32, or 0;
    fn GetFileVersionInfoW(path: *const u16, zero: u32, bytes: u32, into: *mut c_void) -> i32, or 0;
    fn VerQueryValueW(block: *const c_void, what: *const u16, into: *mut *const c_void, long: *mut u32) -> i32, or 0;
}

#[repr(C)]
struct ListInfo {
    bytes: u32,
    path: [u16; 260],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateFileW(path: *const u16, rights: u32, share: u32, safety: *const c_void, how: u32, flags: u32, like: Handle) -> Handle;
    fn GetFileInformationByHandle(file: Handle, about: *mut [u32; 13]) -> i32;
    fn GetFileInformationByHandleEx(file: Handle, what: u32, into: *mut c_void, bytes: u32) -> i32;
    fn GetCurrentThread() -> Handle;
    fn SetThreadPriority(thread: Handle, how: i32) -> i32;
}

#[link(name = "ole32")]
unsafe extern "system" {
    pub(super) fn CoInitializeEx(zero: *mut c_void, how: u32) -> i32;
    pub(super) fn CoCreateInstance(class: *const Guid, outer: Object, place: u32, form: *const Guid, into: *mut Object) -> i32;
}

#[link(name = "oleaut32")]
unsafe extern "system" {
    pub(super) fn SysFreeString(text: *mut u16);
    pub(super) fn SysStringLen(text: *const u16) -> u32;
    pub(super) fn SysAllocStringLen(text: *const u16, long: u32) -> *mut u16;
}

/// Asks Windows and gives its answer with the name of the first who signed.
unsafe fn verify(kind: u32, what: *const c_void) -> (i32, String) {
    const GENERIC: Guid = Guid::new("00AAC56B-CD44-11D0-8CC2-00C04FC295EE");
    const NO_QUESTIONS: u32 = 2;
    const NOT_FROM_THE_INTERNET: u32 = 0x1000 | 0x10;
    let mut ask = Trust { bytes: size_of::<Trust>() as u32, policy: null_mut(), reader: null_mut(), ask: NO_QUESTIONS, revoked: 0, kind, what, action: 1, state: null_mut(), address: null(), flags: NOT_FROM_THE_INTERNET, why: 0, more: null_mut() };
    // SAFETY: `what` is a living struct of the right kind, as whoever calls this promises. Each pointer that comes back is
    // checked before it is used and belongs to the state, which is closed at the end.
    unsafe {
        let result = WinVerifyTrust(-1, &GENERIC, &mut ask);
        let about = if ask.state.is_null() { null_mut() } else { WTHelperProvDataFromStateData(ask.state) };
        let first = if about.is_null() { null_mut() } else { WTHelperGetProvSignerFromChain(about, 0, 0, 0) };
        let own = if first.is_null() { null() } else { WTHelperGetProvCertFromChain(first, 0) };
        let mut who = [0u16; 256];
        let long = if own.is_null() || (*own).paper.is_null() { 0 } else { CertGetNameStringW((*own).paper, 4, 0, null(), who.as_mut_ptr(), 256) as usize };
        ask.action = 2;
        WinVerifyTrust(-1, &GENERIC, &mut ask);
        (result, String::from_utf16_lossy(&who[..long.clamp(1, 256) - 1]))
    }
}

/// Who signed a program. All of it is read for that, so it takes a moment. Nothing is asked on the internet.
pub fn seal_of(path: &str) -> Seal {
    const CHANGED: i32 = 0x8009_6010_u32 as i32;
    let wide = ended(path);
    let file = SealedFile { bytes: size_of::<SealedFile>() as u32, path: wide.as_ptr(), file: null_mut(), known: null() };
    // SAFETY: kind 1 is a file, and the struct and its text live through the call.
    let (result, who) = unsafe { verify(1, (&raw const file).cast()) };
    match result {
        CHANGED => Seal::Broken,
        _ if who.is_empty() => in_a_list(path).unwrap_or(Seal::None),
        0 => Seal::Good(who),
        _ => Seal::Doubtful(who),
    }
}

/// What a file looks like from outside: its size, when it was written and changed, and its number on the drive. Windows
/// itself keeps "changed", and setting the other times back does not bring it back.
pub fn mark_of(path: &str) -> Option<String> {
    let wide = ended(path);
    let (mut about, mut times) = ([0u32; 13], [0i64; 5]);
    // SAFETY: 52 and 40 bytes are ours, and the file is closed at the end.
    unsafe {
        let file = Open::take(CreateFileW(wide.as_ptr(), 0x80, 7, null(), 3, 0, null_mut()))?;
        if GetFileInformationByHandle(file.0, &mut about) == 0 || GetFileInformationByHandleEx(file.0, 0, times.as_mut_ptr().cast(), 40) == 0 {
            return None;
        }
    }
    Some(format!("{:x}-{:x}{:08x}-{:x}-{:x}-{:x}{:08x}", about[7], about[8], about[9], times[2], times[3], about[11], about[12]))
}

fn in_a_list(path: &str) -> Option<Seal> {
    let wide = ended(path);
    // SAFETY: everything opened here is closed here, spaces are passed with their true size, texts end in 0.
    unsafe {
        // Only read, and let everybody else go on with it.
        let file = Open::take(CreateFileW(wide.as_ptr(), 0x8000_0000, 7, null(), 3, 0, null_mut()))?;
        for kind in ["SHA256", "SHA1"] {
            let mut admin = null_mut();
            if CryptCATAdminAcquireContext2(&mut admin, null(), ended(kind).as_ptr(), null(), 0) == 0 {
                continue;
            }
            let (mut number, mut bytes) = ([0u8; 64], 64);
            let mut found = None;
            if CryptCATAdminCalcHashFromFileHandle2(admin, file.0, &mut bytes, number.as_mut_ptr(), 0) != 0 {
                let list = CryptCATAdminEnumCatalogFromHash(admin, number.as_ptr(), bytes, 0, null_mut());
                if !list.is_null() {
                    let mut info = ListInfo { bytes: size_of::<ListInfo>() as u32, path: [0; 260] };
                    if CryptCATCatalogInfoFromContext(list, &mut info, 0) != 0 {
                        let tag = ended(&number[..bytes as usize].iter().map(|b| format!("{b:02X}")).collect::<String>());
                        let what = SealedInList { bytes: size_of::<SealedInList>() as u32, version: 0, list: info.path.as_ptr(), tag: tag.as_ptr(), path: wide.as_ptr(), file: file.0, number: number.as_ptr(), number_bytes: bytes, more: null(), admin };
                        let (result, who) = verify(2, (&raw const what).cast());
                        found = (!who.is_empty()).then_some(if result == 0 { Seal::Good(who) } else { Seal::Doubtful(who) });
                    }
                    CryptCATAdminReleaseCatalogContext(admin, list, 0);
                }
            }
            CryptCATAdminReleaseContext(admin, 0);
            if found.is_some() {
                return found;
            }
        }
    }
    None
}

/// What a program says about itself. Anybody can write anything there, so it is not a proof.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Says {
    pub title: String,
    pub company: String,
    pub version: String,
}

pub fn says(path: &str) -> Says {
    let wide = ended(path);
    let mut says = Says::default();
    // SAFETY: the space has the size that Windows asked for, and what comes back points into it and is read as far as it says.
    unsafe {
        let bytes = GetFileVersionInfoSizeW(wide.as_ptr(), null_mut());
        if bytes == 0 {
            return says;
        }
        let mut block = vec![0u64; bytes as usize / 8 + 1];
        if GetFileVersionInfoW(wide.as_ptr(), 0, bytes, block.as_mut_ptr().cast()) == 0 {
            return says;
        }
        let find = |what: &str| {
            let (mut at, mut long) = (null(), 0);
            (VerQueryValueW(block.as_ptr().cast(), ended(what).as_ptr(), &mut at, &mut long) != 0 && !at.is_null() && long > 0).then_some((at, long as usize))
        };
        let mut languages = vec![(0x0409u16, 0x04B0u16), (0x0409, 0x04E4)];
        if let Some((at, long)) = find(r"\VarFileInfo\Translation") && long >= 4 {
            languages.insert(0, *at.cast::<(u16, u16)>());
        }
        let text = |name: &str| languages.iter().find_map(|(a, b)| {
            let (at, long) = find(&format!(r"\StringFileInfo\{a:04x}{b:04x}\{name}"))?;
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(at.cast::<u16>(), long));
            Some(text.trim_matches(['\0', ' ']).to_string()).filter(|t| !t.is_empty())
        });
        says.title = text("FileDescription").unwrap_or_default();
        says.company = text("CompanyName").unwrap_or_default();
        says.version = text("ProductVersion").or_else(|| text("FileVersion")).unwrap_or_default();
    }
    says
}

/// An antivirus program, as Windows knows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Guard {
    pub name: String,
    pub on: bool,
    pub fresh: bool,
}

/// None if Windows does not say.
pub fn guards() -> Option<Vec<Guard>> {
    const LIST: Guid = Guid::new("17072F7B-9ABE-4A74-A261-1EB76B55107A");
    const I_LIST: Guid = Guid::new("722A338C-6E8E-4E72-AC27-1417FB0C81C2");
    let mut all = Vec::new();
    // SAFETY: slots and forms are as documented, every object is checked before it is used, and texts are given back once.
    unsafe {
        CoInitializeEx(null_mut(), 0);
        let mut list = null_mut();
        let list = Shared::take(CoCreateInstance(&LIST, null_mut(), 1, &I_LIST, &mut list), list)?;
        let mut count = 0i32;
        if call!(list.0, 7, (u32) -> i32, 4) < 0 || call!(list.0, 8, (*mut i32) -> i32, &mut count) < 0 {
            return None;
        }
        for n in 0..count.clamp(0, 50) as u32 {
            let mut one = null_mut();
            let Some(one) = Shared::take(call!(list.0, 9, (u32, *mut Object) -> i32, n, &mut one), one) else { continue };
            let (mut state, mut list_state) = (-1i32, -1i32);
            let mut name = null_mut::<u16>();
            if call!(one.0, 7, (*mut *mut u16) -> i32, &mut name) < 0 || name.is_null() {
                continue;
            }
            let text = take_text(name);
            let on = call!(one.0, 8, (*mut i32) -> i32, &mut state) >= 0 && state == 0;
            let old = call!(one.0, 9, (*mut i32) -> i32, &mut list_state) >= 0 && list_state == 0;
            all.push(Guard { name: text.trim().to_string(), on, fresh: !old });
        }
    }
    Some(all)
}

/// Reads a text that Windows made for us, and gives it back.
pub(super) unsafe fn take_text(text: *mut u16) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: whoever calls this promises that it is one of those texts and that nobody else frees it.
    unsafe {
        let said = String::from_utf16_lossy(std::slice::from_raw_parts(text, SysStringLen(text) as usize));
        SysFreeString(text);
        said
    }
}

/// Each thread that asks Windows about programs has to say so once. If nobody waits for it,
/// it lets everything else go first.
pub fn prepare(nobody_waits: bool) {
    const LOWEST: i32 = -2;
    // SAFETY: more than once does no harm, and it is only about this thread.
    unsafe {
        CoInitializeEx(null_mut(), 0);
        if nobody_waits {
            SetThreadPriority(GetCurrentThread(), LOWEST);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_signed_windows() {
        let windows = std::env::var("SystemRoot").unwrap();
        for name in ["explorer.exe", r"System32\svchost.exe", r"System32\notepad.exe", r"System32\cmd.exe", r"System32\calc.exe"] {
            let seal = seal_of(&format!(r"{windows}\{name}"));
            println!("{name} {seal:?} {:?}", says(&format!(r"{windows}\{name}")));
            assert!(seal.is_microsoft(), "{name} {seal:?}");
        }
        assert_eq!(seal_of(&std::env::current_exe().unwrap().to_string_lossy()), Seal::None);
        assert_eq!(seal_of(r"C:\there is no such file 7c1"), Seal::None);
    }

    #[test]
    fn a_changed_file_is_seen() {
        let from = format!(r"{}\explorer.exe", std::env::var("SystemRoot").unwrap());
        let mut bytes = std::fs::read(from).unwrap();
        let n = bytes.len() / 2;
        bytes[n] ^= 1;
        let at = std::env::temp_dir().join(format!("speed-tasks-test-seal-{}.bin", std::process::id()));
        std::fs::write(&at, bytes).unwrap();
        let seal = seal_of(at.to_str().unwrap());
        std::fs::remove_file(&at).unwrap();
        assert_eq!(seal, Seal::Broken);
    }

    #[test]
    fn asking_for_guards() {
        println!("{:?}", guards());
    }

    #[test]
    fn a_changed_file_has_another_mark() {
        let at = std::env::temp_dir().join(format!("speed tasks mark {}", std::process::id()));
        let path = at.to_str().unwrap();
        std::fs::write(&at, "one").unwrap();
        let (first, same) = (mark_of(path), mark_of(path));
        // The same size, and the time set back to what it was.
        let written = std::fs::metadata(&at).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(&at, "two").unwrap();
        std::fs::File::options().write(true).open(&at).unwrap().set_modified(written).unwrap();
        let back = std::fs::metadata(&at).unwrap().modified().unwrap() == written;
        let second = mark_of(path);
        std::fs::remove_file(&at).unwrap();
        assert!(back && first.is_some() && first == same && second.is_some() && first != second, "{first:?} {second:?}");
        assert_eq!(mark_of(path), None);
    }

}
