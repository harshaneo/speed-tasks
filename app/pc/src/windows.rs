//! Everything the task manager needs from Windows. Only this file and the folder beside it have unsafe code.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_void};
use std::ptr::{null, null_mut};

pub type Handle = *mut c_void;
pub(crate) type Object = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);

impl Guid {
    /// From the usual way of writing it, without brackets.
    pub const fn new(text: &str) -> Guid {
        let t = text.as_bytes();
        const fn hex(c: u8) -> u32 {
            (match c { b'0'..=b'9' => c - b'0', b'a'..=b'f' => c - b'a' + 10, b'A'..=b'F' => c - b'A' + 10, _ => panic!() }) as u32
        }
        const fn many(t: &[u8], from: usize, count: usize) -> u32 {
            let (mut n, mut i) = (0, 0);
            while i < count {
                n = n << 4 | hex(t[from + i]);
                i += 1;
            }
            n
        }
        let mut rest = [0u8; 8];
        let at = [19, 21, 24, 26, 28, 30, 32, 34];
        let mut i = 0;
        while i < 8 {
            rest[i] = many(t, at[i], 2) as u8;
            i += 1;
        }
        Guid(many(t, 0, 8), many(t, 9, 4) as u16, many(t, 14, 4) as u16, rest)
    }
}

impl std::fmt::Display for Guid {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-", self.0, self.1, self.2, self.3[0], self.3[1])?;
        self.3[2..].iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

/// Calls one function of a Windows object, by its place in the table.
macro_rules! call {
    ($object:expr, $slot:literal, ($($kind:ty),*) $(-> $answer:ty)?, $($value:expr),* $(,)?) => {{
        let object: $crate::windows::Object = $object;
        let table = *object.cast::<*const *const std::ffi::c_void>();
        let f: unsafe extern "system" fn($crate::windows::Object $(, $kind)*) $(-> $answer)? = std::mem::transmute(*table.add($slot));
        f(object $(, $value)*)
    }};
}

/// Functions of a library that is only loaded when one of them is needed. If this Windows does not have it, the answer is
/// what stands behind `or`.
macro_rules! late {
    ($library:literal: $($(#[$about:meta])* fn $name:ident($($word:ident: $kind:ty),* $(,)?) -> $answer:ty, or $missing:expr;)*) => {$(
        #[allow(non_snake_case, clippy::too_many_arguments)]
        $(#[$about])*
        unsafe fn $name($($word: $kind),*) -> $answer {
            static F: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
            let name = std::ffi::CStr::from_bytes_with_nul(concat!(stringify!($name), "\0").as_bytes()).expect("ends in 0");
            match F.get_or_init(|| $crate::windows::function($library, name).map(|f| f as usize)) {
                // SAFETY: the form is the documented one. Whoever calls it promises the rest.
                Some(f) => unsafe { std::mem::transmute::<*const std::ffi::c_void, unsafe extern "system" fn($($kind),*) -> $answer>(*f as *const std::ffi::c_void)($($word),*) },
                None => $missing,
            }
        }
    )*};
}

pub mod amd;
pub mod draws;
pub mod frames;
pub mod overlay;
pub mod gauges;
pub mod hidden;
pub mod net;
pub mod power;
pub mod programs;
pub mod services;
pub mod spies;
pub mod starts;
pub mod trust;

/// A Windows object that we hold one share of.
pub(crate) struct Shared(pub Object);

impl Shared {
    pub fn take(result: i32, object: Object) -> Option<Shared> {
        (result >= 0 && !object.is_null()).then(|| Shared(object))
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        // SAFETY: we own one share and give it back once. Slot 2 is Release in every Windows object.
        unsafe { call!(self.0, 2, () -> u32,) };
    }
}

/// Something that has to be closed with CloseHandle.
pub(crate) struct Open(pub Handle);

impl Open {
    pub fn take(handle: Handle) -> Option<Open> {
        (!handle.is_null() && handle as isize != -1).then_some(Open(handle))
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and closed once.
        unsafe { CloseHandle(self.0) };
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub(crate) fn CloseHandle(handle: Handle) -> i32;
    fn LoadLibraryExW(name: *const u16, zero: Handle, flags: u32) -> Handle;
    fn GetProcAddress(library: Handle, name: *const u8) -> *const c_void;
    fn FormatMessageW(flags: u32, from: *const c_void, what: u32, language: u32, into: *mut u16, room: u32, more: *const c_void) -> u32;
    pub(crate) fn GetCurrentProcess() -> Handle;
    fn WaitForSingleObject(handle: Handle, time: u32) -> u32;
    fn GetExitCodeProcess(process: Handle, code: *mut u32) -> i32;
    fn FileTimeToSystemTime(time: *const u64, into: *mut [u16; 8]) -> i32;
    fn SystemTimeToTzSpecificLocalTime(zone: *const c_void, from: *const [u16; 8], into: *mut [u16; 8]) -> i32;
    fn GetSystemTimeAsFileTime(into: *mut u64);
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(root: Handle, key: *const u16, zero: u32, rights: u32, into: *mut Handle) -> i32;
    fn RegCreateKeyExW(root: Handle, key: *const u16, zero: u32, class: *const u16, options: u32, rights: u32, safety: *const c_void, into: *mut Handle, was: *mut u32) -> i32;
    fn RegCloseKey(key: Handle) -> i32;
    fn RegQueryValueExW(key: Handle, name: *const u16, zero: *const u32, kind: *mut u32, into: *mut u8, bytes: *mut u32) -> i32;
    fn RegSetValueExW(key: Handle, name: *const u16, zero: u32, kind: u32, from: *const u8, bytes: u32) -> i32;
    fn RegDeleteValueW(key: Handle, name: *const u16) -> i32;
    fn RegEnumKeyExW(key: Handle, n: u32, name: *mut u16, long: *mut u32, zero: *const u32, class: *mut u16, class_long: *mut u32, time: *mut u64) -> i32;
    fn RegEnumValueW(key: Handle, n: u32, name: *mut u16, long: *mut u32, zero: *const u32, kind: *mut u32, data: *mut u8, bytes: *mut u32) -> i32;
    pub(crate) fn OpenProcessToken(process: Handle, rights: u32, into: *mut Handle) -> i32;
    pub(crate) fn GetTokenInformation(token: Handle, what: u32, into: *mut c_void, room: u32, needs: *mut u32) -> i32;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteExW(about: *mut Execute) -> i32;
}

#[repr(C)]
struct Execute {
    bytes: u32,
    mask: u32,
    window: Handle,
    verb: *const u16,
    file: *const u16,
    words: *const u16,
    folder: *const u16,
    show: i32,
    instance: Handle,
    list: *const c_void,
    class: *const u16,
    class_key: Handle,
    key: u32,
    icon: Handle,
    process: Handle,
}

pub(crate) fn ended(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Reads a text that ends in 0.
pub(crate) unsafe fn text_at(at: *const u16) -> String {
    if at.is_null() {
        return String::new();
    }
    // SAFETY: whoever calls this promises that the text ends in 0.
    unsafe {
        let long = (0..).take_while(|&n| *at.add(n) != 0).count();
        String::from_utf16_lossy(std::slice::from_raw_parts(at, long))
    }
}

/// The text in a space that may be filled up with zeros.
pub(crate) fn text_in(space: &[u16]) -> String {
    String::from_utf16_lossy(&space[..space.iter().position(|&c| c == 0).unwrap_or(space.len())])
}

/// A function from one of Windows' own libraries, if this Windows has it.
pub(crate) fn function(library: &str, name: &CStr) -> Option<*const c_void> {
    let library = ended(library);
    // SAFETY: both texts end in 0. The flag means: only from the Windows folder, so nobody can slip in another file.
    let f = unsafe {
        let library = LoadLibraryExW(library.as_ptr(), null_mut(), 0x800);
        if library.is_null() { null() } else { GetProcAddress(library, name.to_bytes_with_nul().as_ptr()) }
    };
    (!f.is_null()).then_some(f)
}

/// Why something did not work, as Windows says it.
pub fn why(error: u32) -> String {
    match error {
        5 => return "Windows needs administrator rights for that.".into(),
        1223 => return "You said no, so nothing was changed.".into(),
        _ => (),
    }
    let mut text = [0u16; 512];
    // SAFETY: the space is ours and passed with its true length. The flags: from Windows, without places to fill in.
    let long = unsafe { FormatMessageW(0x1200, null(), error, 0, text.as_mut_ptr(), 512, null()) };
    let said = String::from_utf16_lossy(&text[..long as usize]).replace(['\r', '\n'], " ").trim().to_string();
    if said.is_empty() { format!("Windows says error {error}.") } else { said }
}

pub(crate) fn last_error() -> u32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(1) as u32
}

pub type Done = Result<(), u32>;

pub(crate) fn done(worked: bool) -> Done {
    if worked { Ok(()) } else { Err(last_error().max(1)) }
}

// ---------- Settings that Windows keeps (the registry) ----------

/// Whose settings: this person's, or those of the whole PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hive {
    Me,
    Pc,
}

impl Hive {
    fn root(self) -> Handle {
        std::ptr::without_provenance_mut(match self { Hive::Me => 0xFFFF_FFFF_8000_0001, Hive::Pc => 0xFFFF_FFFF_8000_0002 })
    }
    pub fn name(self) -> &'static str {
        match self { Hive::Me => "HKEY_CURRENT_USER", Hive::Pc => "HKEY_LOCAL_MACHINE" }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(u32),
    Text(String),
    /// Text with names in it that Windows fills in.
    Expand(String),
    /// Anything else, with the number of its kind.
    Raw(u32, Vec<u8>),
}

impl Value {
    fn parts(&self) -> (u32, Vec<u8>) {
        let text = |t: &str| ended(t).iter().flat_map(|c| c.to_le_bytes()).collect();
        match self {
            Value::Number(n) => (4, n.to_le_bytes().to_vec()),
            Value::Text(t) => (1, text(t)),
            Value::Expand(t) => (2, text(t)),
            Value::Raw(kind, bytes) => (*kind, bytes.clone()),
        }
    }

    fn from_parts(kind: u32, bytes: Vec<u8>) -> Value {
        let text = |b: &[u8]| text_in(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>());
        match (kind, bytes.as_slice()) {
            (4, &[a, b, c, d]) => Value::Number(u32::from_le_bytes([a, b, c, d])),
            (1, b) => Value::Text(text(b)),
            (2, b) => Value::Expand(text(b)),
            _ => Value::Raw(kind, bytes),
        }
    }

    /// As one word without spaces, to be kept or passed on.
    pub fn code(&self) -> String {
        let (kind, bytes) = self.parts();
        format!("{kind}:{}", bytes.iter().map(|b| format!("{b:02x}")).collect::<String>())
    }

    pub fn from_code(code: &str) -> Option<Value> {
        let (kind, hex) = code.split_once(':')?;
        if hex.len() % 2 != 0 || !hex.is_ascii() {
            return None;
        }
        let bytes = (0..hex.len() / 2).map(|n| u8::from_str_radix(&hex[n * 2..n * 2 + 2], 16).ok()).collect::<Option<Vec<_>>>()?;
        Some(Value::from_parts(kind.parse().ok()?, bytes))
    }

    pub fn text(&self) -> Option<&str> {
        match self { Value::Text(t) | Value::Expand(t) => Some(t), _ => None }
    }

    pub fn number(&self) -> Option<u32> {
        match self { Value::Number(n) => Some(*n), _ => None }
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Value::Number(n) => write!(f, "{n}"),
            Value::Text(t) | Value::Expand(t) => write!(f, "\"{t}\""),
            Value::Raw(_, b) => write!(f, "{} bytes", b.len()),
        }
    }
}

struct Key(Handle);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: opened by us and closed once.
        unsafe { RegCloseKey(self.0) };
    }
}

fn open_key(hive: Hive, key: &str, rights: u32) -> Result<Key, u32> {
    let (key, mut into) = (ended(key), null_mut());
    // SAFETY: the text ends in 0 and the place to write to is ours.
    match unsafe { RegOpenKeyExW(hive.root(), key.as_ptr(), 0, rights, &mut into) } {
        0 => Ok(Key(into)),
        error => Err(error as u32),
    }
}

const LOOK: u32 = 0x20019;
const WRITE: u32 = 0x20006;

pub fn setting(hive: Hive, key: &str, name: &str) -> Option<Value> {
    let key = open_key(hive, key, LOOK).ok()?;
    let name = ended(name);
    let (mut kind, mut bytes) = (0, 0);
    // SAFETY: asked twice, first how long it is, then for that much. The second answer is cut to what was written.
    unsafe {
        if RegQueryValueExW(key.0, name.as_ptr(), null(), &mut kind, null_mut(), &mut bytes) != 0 {
            return None;
        }
        let mut data = vec![0u8; bytes as usize];
        if RegQueryValueExW(key.0, name.as_ptr(), null(), &mut kind, data.as_mut_ptr(), &mut bytes) != 0 {
            return None;
        }
        data.truncate(bytes as usize);
        Some(Value::from_parts(kind, data))
    }
}

pub fn number(hive: Hive, key: &str, name: &str) -> Option<u32> {
    setting(hive, key, name)?.number()
}

pub fn text(hive: Hive, key: &str, name: &str) -> Option<String> {
    setting(hive, key, name)?.text().map(str::to_string)
}

/// Nothing takes the value away, so that Windows decides again.
pub fn set(hive: Hive, key: &str, name: &str, value: Option<&Value>) -> Done {
    let as_done = |error: i32| if error == 0 { Ok(()) } else { Err(error as u32) };
    let Some(value) = value else {
        const NOT_THERE: u32 = 2;
        return match open_key(hive, key, WRITE) {
            // SAFETY: the key is open and the text ends in 0.
            Ok(key) => match unsafe { RegDeleteValueW(key.0, ended(name).as_ptr()) } { 0 | 2 => Ok(()), error => Err(error as u32) },
            Err(NOT_THERE) => Ok(()),
            Err(error) => Err(error),
        };
    };
    let (path, name, mut into) = (ended(key), ended(name), null_mut());
    let (kind, bytes) = value.parts();
    // SAFETY: texts end in 0, the bytes are passed with their true length, and the key is closed at the end.
    unsafe {
        as_done(RegCreateKeyExW(hive.root(), path.as_ptr(), 0, null(), 0, WRITE, null(), &mut into, null_mut()))?;
        let key = Key(into);
        as_done(RegSetValueExW(key.0, name.as_ptr(), 0, kind, bytes.as_ptr(), bytes.len() as u32))
    }
}

/// The names of all values in a key.
pub fn values(hive: Hive, key: &str) -> Vec<String> {
    let Ok(key) = open_key(hive, key, LOOK) else { return Vec::new() };
    let mut all = Vec::new();
    let mut name = vec![0u16; 16384];
    for n in 0.. {
        let mut long = 16384;
        // SAFETY: the space is ours and passed with its true length.
        if unsafe { RegEnumValueW(key.0, n, name.as_mut_ptr(), &mut long, null(), null_mut(), null_mut(), null_mut()) } != 0 {
            break;
        }
        all.push(String::from_utf16_lossy(&name[..long as usize]));
    }
    all
}

pub fn subkeys(hive: Hive, key: &str) -> Vec<String> {
    let Ok(key) = open_key(hive, key, LOOK) else { return Vec::new() };
    let mut all = Vec::new();
    for n in 0.. {
        let (mut name, mut long) = ([0u16; 256], 256);
        // SAFETY: as above.
        if unsafe { RegEnumKeyExW(key.0, n, name.as_mut_ptr(), &mut long, null(), null_mut(), null_mut(), null_mut()) } != 0 {
            break;
        }
        all.push(String::from_utf16_lossy(&name[..long as usize]));
    }
    all
}

// ---------- Rights ----------

pub fn is_admin() -> bool {
    const ELEVATED: u32 = 20;
    let mut token = null_mut();
    // SAFETY: the token is closed by `Open`, and four bytes are all that is written.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), 8, &mut token) == 0 {
            return false;
        }
        let token = Open(token);
        let (mut on, mut needs) = (0u32, 0);
        GetTokenInformation(token.0, ELEVATED, (&raw mut on).cast(), 4, &mut needs) != 0 && on != 0
    }
}

/// Starts this program once more as an administrator with these words. If `wait`, gives what it ended with. Windows asks
/// the person first, unless this PC is set to never ask.
pub fn as_admin(words: &str, wait: bool) -> Done {
    use std::os::windows::ffi::OsStrExt;
    // Windows would stop reading there, and then it would be another command.
    if words.contains('\0') {
        return Err(87);
    }
    let program = std::env::current_exe().map_err(|_| 2u32)?;
    let program: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
    let (verb, words) = (ended("runas"), ended(words));
    // 0x40: we want to know when it ends. 0x400: no message box of its own. 0x100: done when this returns.
    let mut about = Execute { bytes: size_of::<Execute>() as u32, mask: 0x540, window: null_mut(), verb: verb.as_ptr(), file: program.as_ptr(), words: words.as_ptr(), folder: null(), show: 1, instance: null_mut(), list: null(), class: null(), class_key: null_mut(), key: 0, icon: null_mut(), process: null_mut() };
    // SAFETY: the struct is filled as documented, texts end in 0 and live through the call, the handle is closed once.
    unsafe {
        done(ShellExecuteExW(&mut about) != 0)?;
        let Some(process) = Open::take(about.process) else { return Err(2) };
        if !wait {
            return Ok(());
        }
        const TOO_LONG: u32 = 1460;
        if WaitForSingleObject(process.0, 60_000) != 0 {
            return Err(TOO_LONG);
        }
        let mut code = 1;
        GetExitCodeProcess(process.0, &mut code);
        if code == 0 { Ok(()) } else { Err(code) }
    }
}

/// Takes a command apart as Windows does.
#[cfg(test)]
pub(crate) fn apart(command: &str) -> Vec<String> {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn CommandLineToArgvW(line: *const u16, many: *mut i32) -> *mut *mut u16;
    }
    let line: Vec<u16> = format!("x.exe {command}").encode_utf16().chain([0]).collect();
    let mut many = 0;
    // SAFETY: the text ends in 0, and so many texts are there as Windows says. They stay until the test ends.
    unsafe {
        let all = CommandLineToArgvW(line.as_ptr(), &mut many);
        (1..many as usize).map(|n| {
            let at = *all.add(n);
            let long = (0..).take_while(|i| *at.add(*i) != 0).count();
            String::from_utf16(std::slice::from_raw_parts(at, long)).unwrap()
        }).collect()
    }
}

/// Opens a page of Windows' settings, a website, a folder or a file, as a double click does.
pub fn open(what: &str) -> Done {
    open_words(what, "")
}

pub fn open_words(what: &str, words: &str) -> Done {
    if cfg!(debug_assertions) && std::env::var_os("SPEED_TEST_RUN").is_some() {
        return Ok(());
    }
    let (file, words) = (ended(what), ended(words));
    let mut about = Execute { bytes: size_of::<Execute>() as u32, mask: 0x500, window: null_mut(), verb: null(), file: file.as_ptr(), words: words.as_ptr(), folder: null(), show: 1, instance: null_mut(), list: null(), class: null(), class_key: null_mut(), key: 0, icon: null_mut(), process: null_mut() };
    // SAFETY: as above.
    done(unsafe { ShellExecuteExW(&mut about) } != 0)
}

// ---------- Time ----------

/// Now, as Windows counts it: tenths of a microsecond since 1601.
pub fn now() -> u64 {
    let mut time = 0;
    // SAFETY: writes the eight bytes that are ours.
    unsafe { GetSystemTimeAsFileTime(&mut time) };
    time
}

/// Year, month, day, hour, minute, second, as the clock on the wall shows them.
pub fn clock(time: u64) -> [u16; 6] {
    let (mut far, mut here) = ([0u16; 8], [0u16; 8]);
    // SAFETY: both spaces are ours and have the documented size.
    unsafe {
        if FileTimeToSystemTime(&time, &mut far) == 0 || SystemTimeToTzSpecificLocalTime(null(), &far, &mut here) == 0 {
            return [0; 6];
        }
    }
    [here[0], here[1], here[3], here[4], here[5], here[6]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_as_they_were() {
        let key = format!(r"Software\Speed Tasks test {}", std::process::id());
        let all = [Value::Number(7), Value::Text("a b".into()), Value::Expand("%x%".into()), Value::Raw(3, vec![1, 0, 255])];
        for value in &all {
            assert_eq!(Value::from_code(&value.code()).as_ref(), Some(value));
            set(Hive::Me, &key, "v", Some(value)).unwrap();
            assert_eq!(setting(Hive::Me, &key, "v").as_ref(), Some(value));
        }
        assert_eq!(values(Hive::Me, &key), ["v"]);
        set(Hive::Me, &key, "v", None).unwrap();
        set(Hive::Me, &key, "v", None).unwrap();
        assert_eq!(setting(Hive::Me, &key, "v"), None);
        std::process::Command::new("reg").args(["delete", &format!(r"HKCU\{key}"), "/f"]).output().unwrap();
        assert!(set(Hive::Me, &key, "v", None).is_ok());
        assert_eq!((Value::from_code("4:zz"), Value::from_code("x")), (None, None));
    }

    #[test]
    fn guids() {
        assert_eq!(Guid::new("ca11c036-0102-4a2d-a6ad-f03cfed5d3c9").to_string(), "ca11c036-0102-4a2d-a6ad-f03cfed5d3c9");
    }

    #[test]
    fn words_for_errors_and_time() {
        assert!(why(2).len() > 5 && why(5).contains("administrator"));
        assert!(clock(now())[0] >= 2026);
    }
}
