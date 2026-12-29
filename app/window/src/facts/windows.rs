//! What Windows knows about one file: how big a photo is, which camera took it, whose it is, and who may change it.

use super::*;
use crate::{Facts, Guard, Seal};

const ITEM_2: Guid = Guid(0x7E9FB0D3, 0x919F, 0x4307, [0xAB, 0x2E, 0x9B, 0x18, 0x60, 0x31, 0x0C, 0x93]);

/// The name of one fact: a group and a number.
#[repr(C)]
struct Key(Guid, u32);

const IMAGE: Guid = Guid(0x6444048F, 0x4C8B, 0x11D1, [0x8B, 0x70, 0x08, 0x00, 0x36, 0xB1, 0x1A, 0x03]);
const VIDEO: Guid = Guid(0x64440491, 0x4C8B, 0x11D1, [0x8B, 0x70, 0x08, 0x00, 0x36, 0xB1, 0x1A, 0x03]);
const SOUND: Guid = Guid(0x64440490, 0x4C8B, 0x11D1, [0x8B, 0x70, 0x08, 0x00, 0x36, 0xB1, 0x1A, 0x03]);
const PHOTO: Guid = Guid(0x14B81DA1, 0x0135, 0x4D31, [0x96, 0xD9, 0x6C, 0xBF, 0xC9, 0x67, 0x1A, 0x99]);
const SUMMARY: Guid = Guid(0xF29F85E0, 0x4FF9, 0x1068, [0xAB, 0x91, 0x08, 0x00, 0x2B, 0x27, 0xB3, 0xD9]);

const DOCUMENT: Guid = Guid(0xD5CDD502, 0x2E9C, 0x101B, [0x93, 0x97, 0x08, 0x00, 0x2B, 0x2C, 0xF9, 0xAE]);

#[link(name = "advapi32")]
unsafe extern "system" {
    fn GetNamedSecurityInfoW(name: *const u16, kind: u32, which: u32, owner: *mut *const c_void, group: *mut *const c_void, list: *mut *const Rules, audit: *mut *const c_void, all: *mut Handle) -> u32;
    fn GetAce(list: *const Rules, n: u32, rule: *mut *const Rule) -> i32;
    fn LookupAccountSidW(computer: *const u16, who: *const c_void, name: *mut u16, name_len: *mut u32, domain: *mut u16, domain_len: *mut u32, kind: *mut u32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LocalFree(memory: Handle) -> Handle;
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoTaskMemFree(memory: *mut c_void);
    fn CoCreateInstance(class: *const Guid, outer: Object, whose: u32, kind: *const Guid, object: *mut Object) -> i32;
}

#[link(name = "oleaut32")]
unsafe extern "system" {
    fn SysStringLen(text: *const u16) -> u32;
    fn SysFreeString(text: *mut u16);
}

#[repr(C)]
struct Rules {
    version: u8,
    zero: u8,
    bytes: u16,
    count: u16,
    zero_too: u16,
}

/// Behind it comes who it is about.
#[repr(C)]
struct Rule {
    kind: u8,
    flags: u8,
    bytes: u16,
    may: u32,
}

/// Asks Windows. With `inside`, the file itself is read a little. Takes a moment, so never on the thread of a window.
pub fn facts_of(path: &[u16], inside: bool) -> Facts {
    let mut facts = Facts::default();
    let file: Vec<u16> = path.iter().copied().chain([0]).collect();
    // SAFETY: the text ends in 0, slots and forms are as documented, and every object is checked and given back.
    unsafe {
        who(&file, &mut facts);
        if !inside {
            return facts;
        }
        CoInitializeEx(null_mut(), 6);
        let mut item = null_mut();
        let Some(item) = Shared::take(SHCreateItemFromParsingName(file.as_ptr(), null_mut(), &ITEM_2, &mut item), item) else { return facts };
        // Slots of IShellItem2: 15 for a time, 17 for text, 18 for a number, 19 for a long one.
        let number = |key: Key| {
            let mut n = 0u32;
            (call!(item.0, 18, (*const Key, *mut u32) -> i32, &key, &mut n) >= 0).then_some(n).filter(|&n| n > 0)
        };
        let long = |key: Key| {
            let mut n = 0u64;
            (call!(item.0, 19, (*const Key, *mut u64) -> i32, &key, &mut n) >= 0).then_some(n).filter(|&n| n > 0)
        };
        let text = |key: Key| {
            let mut words: *mut u16 = null_mut();
            if call!(item.0, 17, (*const Key, *mut *mut u16) -> i32, &key, &mut words) < 0 || words.is_null() {
                return None;
            }
            let len = (0..1000).position(|i| *words.add(i) == 0).unwrap_or(1000);
            let got = String::from_utf16_lossy(std::slice::from_raw_parts(words, len)).trim().to_string();
            CoTaskMemFree(words.cast());
            Some(got).filter(|t| !t.is_empty())
        };
        facts.wide_high = number(Key(IMAGE, 3)).zip(number(Key(IMAGE, 4))).or_else(|| number(Key(VIDEO, 3)).zip(number(Key(VIDEO, 4))));
        facts.long = long(Key(SOUND, 3));
        facts.maker = text(Key(PHOTO, 271));
        facts.camera = text(Key(PHOTO, 272));
        let mut taken = 0u64;
        if call!(item.0, 15, (*const Key, *mut u64) -> i32, &Key(PHOTO, 36867), &mut taken) >= 0 && taken > 0 {
            facts.taken = Some(taken);
        }
        facts.author = text(Key(SUMMARY, 4));
        facts.title = text(Key(SUMMARY, 2));
        facts.saved_by = text(Key(SUMMARY, 8));
        facts.app = text(Key(SUMMARY, 18));
        facts.company = text(Key(DOCUMENT, 15));
    }
    facts
}

/// When the virus checker of Windows got its newest list of viruses.
pub fn virus_list_date() -> Option<u64> {
    let (key, value) = (ended(r"SOFTWARE\Microsoft\Windows Defender\Signature Updates"), ended("AVSignatureApplied"));
    let (mut time, mut bytes) = (0u64, 8u32);
    // SAFETY: only reads plain bytes (0x8) into eight that are ours. The handle means "the settings of this PC".
    let result = unsafe { RegGetValueW(0xFFFF_FFFF_8000_0002usize as Handle, key.as_ptr(), value.as_ptr(), 0x8, null_mut(), (&raw mut time).cast(), &mut bytes) };
    (result == 0 && bytes == 8 && time > 0).then_some(time)
}

/// The antivirus programs that Windows knows of on this PC. None if Windows does not say, as on a server.
pub fn guards() -> Option<Vec<Guard>> {
    if cfg!(debug_assertions) && let Ok(test) = std::env::var("SPEED_TEST_GUARD") {
        return Some(test.split(';').filter(|t| !t.is_empty()).map(|t| Guard { name: t.trim_end_matches([' ', '-', '~']).into(), on: !t.ends_with('-'), fresh: !t.ends_with('~') }).collect());
    }
    const LIST: Guid = Guid(0x17072F7B, 0x9ABE, 0x4A74, [0xA2, 0x61, 0x1E, 0xB7, 0x6B, 0x55, 0x10, 0x7A]);
    const I_LIST: Guid = Guid(0x722A338C, 0x6E8E, 0x4E72, [0xAC, 0x27, 0x14, 0x17, 0xFB, 0x0C, 0x81, 0xC2]);
    const ANTIVIRUS: u32 = 4;
    let mut all = Vec::new();
    // SAFETY: slots and forms are as documented (7 is the first after the ones that every such object has), every object is
    // checked before it is used, and each text is read only as far as it is long and given back once.
    unsafe {
        CoInitializeEx(null_mut(), 0);
        let mut list = null_mut();
        let list = Shared::take(CoCreateInstance(&LIST, null_mut(), 1, &I_LIST, &mut list), list)?;
        let mut count = 0i32;
        if call!(list.0, 7, (u32) -> i32, ANTIVIRUS) < 0 || call!(list.0, 8, (*mut i32) -> i32, &mut count) < 0 {
            return None;
        }
        for n in 0..count.clamp(0, 50) as u32 {
            let mut one = null_mut();
            let Some(one) = Shared::take(call!(list.0, 9, (u32, *mut Object) -> i32, n, &mut one), one) else { continue };
            let (mut name, mut state, mut list_state) = (null_mut::<u16>(), -1i32, -1i32);
            if call!(one.0, 7, (*mut *mut u16) -> i32, &mut name) < 0 || name.is_null() {
                continue;
            }
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(name, SysStringLen(name) as usize)).trim().to_string();
            SysFreeString(name);
            let on = call!(one.0, 8, (*mut i32) -> i32, &mut state) >= 0 && state == 0;
            let old = call!(one.0, 9, (*mut i32) -> i32, &mut list_state) >= 0 && list_state == 0;
            all.push(Guard { name: text, on, fresh: !old });
        }
    }
    Some(all)
}

/// An antivirus that lets files be shown to it, although Windows does not list it: while it is being set up, or on a
/// server. Only if its program is really there, because some leave their name behind.
pub fn unlisted_guard() -> Option<String> {
    if cfg!(debug_assertions) && std::env::var_os("SPEED_TEST_GUARD").is_some() {
        return std::env::var("SPEED_TEST_UNLISTED").ok();
    }
    const PC: usize = 0xFFFF_FFFF_8000_0002;
    let read = |key: &str| {
        let (key, mut text, mut bytes) = (ended(key), [0u16; 600], 1200u32);
        // SAFETY: the text ends in 0, and the space is ours and passed with its true length. Only a text is accepted.
        let result = unsafe { RegGetValueW(PC as Handle, key.as_ptr(), null(), 0x2, null_mut(), text.as_mut_ptr().cast(), &mut bytes) };
        (result == 0).then(|| text[..text.iter().position(|&c| c == 0).unwrap_or(0)].to_vec()).filter(|t| !t.is_empty())
    };
    let mut list = null_mut();
    // SAFETY: the text ends in 0. What is opened is closed once, below. 8: only look.
    if unsafe { RegOpenKeyExW(PC as Handle, ended(r"SOFTWARE\Microsoft\AMSI\Providers").as_ptr(), 0, 8, &mut list) } != 0 {
        return None;
    }
    let mut all = Vec::new();
    for n in 0..20 {
        let (mut name, mut long) = ([0u16; 80], 80u32);
        // SAFETY: the list is open, and the space is passed with its true length.
        if unsafe { RegEnumKeyExW(list, n, name.as_mut_ptr(), &mut long, null_mut(), null_mut(), null_mut(), null_mut()) } != 0 {
            break;
        }
        all.push(String::from_utf16_lossy(&name[..long as usize]));
    }
    // SAFETY: opened above.
    unsafe { RegCloseKey(list) };
    all.iter().find_map(|class| {
        let program = read(&format!(r"SOFTWARE\Classes\CLSID\{class}\InprocServer32"))?;
        let program: Vec<u16> = String::from_utf16_lossy(&program).trim_matches('"').encode_utf16().collect();
        std::path::Path::new(&String::from_utf16_lossy(&program)).is_file().then(|| facts_of(&program, false).owner.unwrap_or_else(|| "The antivirus on this PC".into()))
    })
}

type Look = unsafe extern "system" fn(Handle, *const c_void, u32, *const u16, Handle, *mut i32) -> i32;

/// A line to whichever antivirus is installed. Windows passes on what it is shown, and brings back what was said.
pub struct Shield {
    line: Handle,
    look: Look,
    end: unsafe extern "system" fn(Handle),
}

impl Shield {
    /// None if no antivirus on this PC answers. Windows says so itself, so silence is never taken for "clean".
    pub fn new() -> Option<Shield> {
        let find = |name: &std::ffi::CStr| {
            if cfg!(debug_assertions) && let Ok(test) = std::env::var("SPEED_TEST_SHIELD") {
                let test = ended(&test);
                // SAFETY: both texts end in 0. Only in builds for testing, with a made-up antivirus of our own.
                let f = unsafe { GetProcAddress(LoadLibraryExW(test.as_ptr(), null_mut(), 0), name.to_bytes_with_nul().as_ptr()) };
                return (!f.is_null()).then_some(f);
            }
            function("amsi.dll", name)
        };
        let (start, look, end) = (find(c"AmsiInitialize")?, find(c"AmsiScanBuffer")?, find(c"AmsiUninitialize")?);
        let mut line = null_mut();
        // SAFETY: the three functions have the documented forms, and the name ends in 0.
        unsafe {
            CoInitializeEx(null_mut(), 0);
            let start: unsafe extern "system" fn(*const u16, *mut Handle) -> i32 = transmute(start);
            (start(ended("Speed Files").as_ptr(), &mut line) >= 0 && !line.is_null()).then(|| Shield { line, look: transmute::<*const c_void, Look>(look), end: transmute::<*const c_void, unsafe extern "system" fn(Handle)>(end) })
        }
    }

    /// Whether the antivirus says that these bytes are bad. None if it did not answer.
    pub fn is_bad(&self, bytes: &[u8], name: &[u16]) -> Option<bool> {
        const BAD: i32 = 0x8000;
        /// The people who look after this PC do not allow it. That says nothing about viruses.
        const NOT_ALLOWED: std::ops::RangeInclusive<i32> = 0x4000..=0x4FFF;
        if bytes.is_empty() {
            return Some(false);
        }
        let name: Vec<u16> = name.iter().copied().chain([0]).collect();
        let mut said = -1;
        // SAFETY: the line is open until this is dropped, the bytes are only read and as many as we say, the name ends in 0.
        let worked = unsafe { (self.look)(self.line, bytes.as_ptr().cast(), u32::try_from(bytes.len()).ok()?, name.as_ptr(), null_mut(), &mut said) };
        (worked >= 0 && said >= 0 && !NOT_ALLOWED.contains(&said)).then_some(said >= BAD)
    }
}

impl Drop for Shield {
    fn drop(&mut self) {
        // SAFETY: the line was opened once and is closed once, here.
        unsafe { (self.end)(self.line) };
    }
}

/// What is to be looked at.
#[repr(C)]
struct SealedFile {
    bytes: u32,
    path: *const u16,
    file: Handle,
    known: *const Guid,
}

/// What Windows wants to know before it looks at a signature.
#[repr(C)]
struct Trust {
    bytes: u32,
    policy: *mut c_void,
    reader: *mut c_void,
    ask: u32,
    revoked: u32,
    kind: u32,
    file: *const SealedFile,
    action: u32,
    state: Handle,
    address: *const u16,
    flags: u32,
    why: u32,
    more: *mut c_void,
}

/// Who signed a program. All of it is read for that, so it takes a moment. Nothing is asked on the internet.
pub fn seal_of(path: &[u16]) -> Seal {
    const GENERIC: Guid = Guid(0x00AAC56B, 0xCD44, 0x11D0, [0x8C, 0xC2, 0x00, 0xC0, 0x4F, 0xC2, 0x95, 0xEE]);
    const NO_QUESTIONS: u32 = 2;
    const A_FILE: u32 = 1;
    const LOOK: u32 = 1;
    const CLOSE: u32 = 2;
    const NOT_FROM_THE_INTERNET: u32 = 0x1000 | 0x10;
    const CHANGED: i32 = 0x8009_6010_u32 as i32;
    type Verify = unsafe extern "system" fn(isize, *const Guid, *mut Trust) -> i32;
    type Data = unsafe extern "system" fn(Handle) -> *mut c_void;
    type Signer = unsafe extern "system" fn(*mut c_void, u32, i32, u32) -> *mut c_void;
    type Paper = unsafe extern "system" fn(*mut c_void, u32) -> *const TrustedPaper;
    type Name = unsafe extern "system" fn(*const c_void, u32, u32, *const c_void, *mut u16, u32) -> u32;
    /// The start of what Windows says about each paper in the chain.
    #[repr(C)]
    struct TrustedPaper {
        bytes: u32,
        paper: *const c_void,
    }
    // Only loaded when somebody asks, because it would make every start slower.
    let trust = |name| function("wintrust.dll", name);
    let (Some(verify), Some(data), Some(signer), Some(paper), Some(name)) = (trust(c"WinVerifyTrust"), trust(c"WTHelperProvDataFromStateData"), trust(c"WTHelperGetProvSignerFromChain"), trust(c"WTHelperGetProvCertFromChain"), function("crypt32.dll", c"CertGetNameStringW")) else { return Seal::None };
    let path: Vec<u16> = path.iter().copied().chain([0]).collect();
    let file = SealedFile { bytes: size_of::<SealedFile>() as u32, path: path.as_ptr(), file: null_mut(), known: null() };
    let mut ask = Trust { bytes: size_of::<Trust>() as u32, policy: null_mut(), reader: null_mut(), ask: NO_QUESTIONS, revoked: 0, kind: A_FILE, file: &file, action: LOOK, state: null_mut(), address: null(), flags: NOT_FROM_THE_INTERNET, why: 0, more: null_mut() };
    // SAFETY: the functions have the documented forms, the path ends in 0, and everything passed lives until the state is
    // closed below. Each pointer that comes back is checked before it is used, and belongs to that state.
    unsafe {
        let (verify, data, signer, paper, name) = (transmute::<_, Verify>(verify), transmute::<_, Data>(data), transmute::<_, Signer>(signer), transmute::<_, Paper>(paper), transmute::<_, Name>(name));
        let result = verify(-1, &GENERIC, &mut ask);
        let about = if ask.state.is_null() { null_mut() } else { data(ask.state) };
        let first = if about.is_null() { null_mut() } else { signer(about, 0, 0, 0) };
        let own = if first.is_null() { null() } else { paper(first, 0) };
        let mut who = [0u16; 256];
        let len = if own.is_null() || (*own).paper.is_null() { 0 } else { name((*own).paper, 4, 0, null(), who.as_mut_ptr(), 256) as usize };
        ask.action = CLOSE;
        verify(-1, &GENERIC, &mut ask);
        let who = String::from_utf16_lossy(&who[..len.clamp(1, 256) - 1]);
        match result {
            CHANGED => Seal::Broken,
            _ if who.is_empty() => Seal::None,
            0 => Seal::Good(who),
            _ => Seal::Doubtful(who),
        }
    }
}

/// Whose it is, and the names of all who may write into it.
unsafe fn who(file: &[u16], facts: &mut Facts) {
    const FILE: u32 = 1;
    const OWNER_AND_LIST: u32 = 1 | 4;
    // To put new things in, or everything.
    const WRITES: u32 = 0x2 | 0x1000_0000 | 0x4000_0000;
    const ONLY_FOR_WHAT_IS_INSIDE: u8 = 8;
    let (mut owner, mut list, mut all) = (null(), null(), null_mut());
    // SAFETY: the text ends in 0, and the places to write to are ours. What Windows gives lives until `all` is freed.
    unsafe {
        if GetNamedSecurityInfoW(file.as_ptr(), FILE, OWNER_AND_LIST, &mut owner, null_mut(), &mut list, null_mut(), &mut all) != 0 {
            return;
        }
        facts.owner = (!owner.is_null()).then(|| name_of(owner)).flatten();
        if !list.is_null() {
            let mut not = Vec::new();
            for n in 0..(*list).count.min(100) as u32 {
                let mut rule = null();
                if GetAce(list, n, &mut rule) == 0 || (*rule).flags & ONLY_FOR_WHAT_IS_INSIDE != 0 || (*rule).may & WRITES == 0 || (*rule).kind > 1 {
                    continue;
                }
                if let Some(name) = name_of(rule.add(1).cast()) {
                    // 0 lets somebody, 1 keeps somebody out, and that counts more.
                    let to = if (*rule).kind == 0 { &mut facts.may } else { &mut not };
                    if !to.contains(&name) {
                        to.push(name);
                    }
                }
            }
            facts.may.retain(|name| !not.contains(name));
        }
        LocalFree(all);
    }
}

/// # Safety
/// `who` is a living number of an account, as Windows keeps them.
unsafe fn name_of(who: *const c_void) -> Option<String> {
    let (mut name, mut domain, mut name_len, mut domain_len, mut kind) = ([0u16; 257], [0u16; 257], 256, 256, 0);
    // SAFETY: the spaces are ours and passed with less than their true length.
    let found = unsafe { LookupAccountSidW(null(), who, name.as_mut_ptr(), &mut name_len, domain.as_mut_ptr(), &mut domain_len, &mut kind) };
    (found != 0 && name_len > 0).then(|| String::from_utf16_lossy(&name[..(name_len as usize).min(256)]))
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_a_photo_tells() {
        let at = std::env::temp_dir().join(format!("speed-files-test-photo-{}.jpg", std::process::id()));
        std::fs::write(&at, include_bytes!("made-up.jpg")).unwrap();
        let facts = super::facts_of(&at.to_str().unwrap().encode_utf16().collect::<Vec<_>>(), true);
        std::fs::remove_file(&at).unwrap();
        assert_eq!((facts.wide_high, facts.maker.as_deref(), facts.camera.as_deref(), facts.long), (Some((24, 16)), Some("Made Up"), Some("Made Up X100"), None));
        // 4 May 2026, in tenths of a microsecond since 1601, and the clock may be up to a day off elsewhere in the world.
        let days = facts.taken.unwrap() / 864_000_000_000;
        assert!((155_350..=155_352).contains(&days), "{days}");
    }

    #[test]
    fn who_signed_it() {
        use crate::Seal;
        let of = |path: &str| super::seal_of(&path.encode_utf16().collect::<Vec<_>>());
        // A program that comes with every Windows and has its signature in itself.
        let windows = std::env::var("SystemRoot").unwrap();
        let signed = [r"\explorer.exe", r"\System32\ntoskrnl.exe", r"\System32\ntdll.dll"].iter().map(|p| format!("{windows}{p}")).find(|p| matches!(of(p), Seal::Good(_)));
        let Some(signed) = signed else { panic!("none of them is signed") };
        assert!(matches!(of(&signed), Seal::Good(who) if who.contains("Microsoft")));
        // One letter in it is another one. It is only written and never started.
        let at = std::env::temp_dir().join(format!("speed-files-test-seal-{}.bin", std::process::id()));
        let mut bytes = std::fs::read(&signed).unwrap();
        let n = bytes.len() / 2;
        bytes[n] ^= 1;
        std::fs::write(&at, &bytes).unwrap();
        let broken = of(at.to_str().unwrap());
        std::fs::write(&at, "made up").unwrap();
        let none = of(at.to_str().unwrap());
        std::fs::remove_file(&at).unwrap();
        assert_eq!((broken, none), (Seal::Broken, Seal::None));
    }

    /// Whatever this PC has: something harmless is never called bad, and no antivirus is not the same as nothing found.
    #[test]
    fn asking_the_antivirus() {
        let all = super::guards();
        assert!(all.iter().flatten().all(|g| !g.name.is_empty()), "{all:?}");
        if let Some(shield) = super::Shield::new() {
            assert_ne!(shield.is_bad(b"a harmless line", &[97]), Some(true));
            assert_eq!(shield.is_bad(b"", &[97]), Some(false));
        }
    }

    #[test]
    fn whose_it_is() {
        let at = std::env::temp_dir().join(format!("speed-files-test-facts-{}.txt", std::process::id()));
        std::fs::write(&at, "made up").unwrap();
        let facts = super::facts_of(&at.to_str().unwrap().encode_utf16().collect::<Vec<_>>(), true);
        std::fs::remove_file(&at).unwrap();
        assert!(facts.owner.is_some() && !facts.may.is_empty() && facts.wide_high.is_none(), "{facts:?}");
        let gone: Vec<u16> = r"C:\there is no such file 7c1".encode_utf16().collect();
        assert_eq!(super::facts_of(&gone, true), Default::default());
    }
}
