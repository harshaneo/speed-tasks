//! Power plans, and what a plan tells the processor.

use super::{Done, Guid, Hive, number, text, text_at};
use std::ffi::c_void;
use std::ptr::{null, null_mut};

late! { "powrprof.dll":
    fn PowerEnumerate(root: *const c_void, plan: *const Guid, group: *const Guid, what: u32, n: u32, into: *mut c_void, bytes: *mut u32) -> u32, or 1;
    fn PowerReadFriendlyName(root: *const c_void, plan: *const Guid, group: *const Guid, setting: *const Guid, into: *mut u16, bytes: *mut u32) -> u32, or 1;
    fn PowerGetActiveScheme(root: *const c_void, into: *mut *mut Guid) -> u32, or 1;
    fn PowerSetActiveScheme(root: *const c_void, plan: *const Guid) -> u32, or 1;
    fn PowerReadACValueIndex(root: *const c_void, plan: *const Guid, group: *const Guid, setting: *const Guid, into: *mut u32) -> u32, or 1;
    fn PowerReadDCValueIndex(root: *const c_void, plan: *const Guid, group: *const Guid, setting: *const Guid, into: *mut u32) -> u32, or 1;
    fn PowerWriteACValueIndex(root: *const c_void, plan: *const Guid, group: *const Guid, setting: *const Guid, value: u32) -> u32, or 1;
    fn PowerWriteDCValueIndex(root: *const c_void, plan: *const Guid, group: *const Guid, setting: *const Guid, value: u32) -> u32, or 1;
    fn PowerDuplicateScheme(root: *const c_void, from: *const Guid, into: *mut *mut Guid) -> u32, or 1;
    fn CallNtPowerInformation(what: i32, from: *const c_void, from_bytes: u32, into: *mut c_void, bytes: u32) -> i32, or -1;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LocalFree(what: *mut c_void) -> *mut c_void;
    fn GetSystemPowerStatus(into: *mut [u8; 12]) -> i32;
    fn IsProcessorFeaturePresent(what: u32) -> i32;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub id: Guid,
    pub name: String,
    pub on: bool,
}

/// One thing that a plan decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dial {
    /// How many of the cores must stay awake, in percent. 100 switches parking off.
    Awake,
    /// The slowest and the fastest speed, in percent of the normal one.
    Slowest,
    Fastest,
    /// Faster than normal while it is cool enough.
    Boost,
    /// 0 is all for speed, 100 is all for saving power.
    Saving,
    /// 0 slows down before the fan gets louder, 1 the other way round.
    Cooling,
    ScreenOff,
    Sleep,
    UsbSleep,
    LinkSaving,
}

impl Dial {
    pub const ALL: [Dial; 10] = [Dial::Awake, Dial::Slowest, Dial::Fastest, Dial::Boost, Dial::Saving, Dial::Cooling, Dial::ScreenOff, Dial::Sleep, Dial::UsbSleep, Dial::LinkSaving];

    fn place(self) -> (Guid, Guid) {
        const PROCESSOR: Guid = Guid::new("54533251-82be-4824-96c1-47b60b740d00");
        match self {
            Dial::Awake => (PROCESSOR, Guid::new("0cc5b647-c1df-4637-891a-dec35c318583")),
            Dial::Slowest => (PROCESSOR, Guid::new("893dee8e-2bef-41e0-89c6-b55d0929964c")),
            Dial::Fastest => (PROCESSOR, Guid::new("bc5038f7-23e0-4960-96da-33abaf5935ec")),
            Dial::Boost => (PROCESSOR, Guid::new("be337238-0d82-4146-a960-4f3749d470c7")),
            Dial::Saving => (PROCESSOR, Guid::new("36687f9e-e3a5-4dbf-b1dc-15eb381c6863")),
            Dial::Cooling => (PROCESSOR, Guid::new("94d3a615-a899-4ac5-ae2b-e4d8f634367f")),
            Dial::ScreenOff => (Guid::new("7516b95f-f776-4464-8c53-06167f40cc99"), Guid::new("3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e")),
            Dial::Sleep => (Guid::new("238c9fa8-0aad-41ed-83f4-97be242c8f20"), Guid::new("29f6c1db-86da-48c5-9fdb-f2b67b1f44da")),
            Dial::UsbSleep => (Guid::new("2a737441-1930-4402-8d77-b2bebba308a3"), Guid::new("48e6b7a6-50f5-4782-a5d4-53bb8f07e226")),
            Dial::LinkSaving => (Guid::new("501a4d13-42af-4429-9fd1-a8218c268e20"), Guid::new("ee12f906-d277-404b-b6da-e5fa1a576df5")),
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Dial::Awake => "awake", Dial::Slowest => "slowest", Dial::Fastest => "fastest", Dial::Boost => "boost", Dial::Saving => "saving",
            Dial::Cooling => "cooling", Dial::ScreenOff => "screen", Dial::Sleep => "sleep", Dial::UsbSleep => "usb", Dial::LinkSaving => "link",
        }
    }

    pub fn from_word(word: &str) -> Option<Dial> {
        Dial::ALL.into_iter().find(|d| d.word() == word)
    }

    /// The highest number that makes sense. A processor that is told to stay below 5 percent makes a PC that nobody can use.
    pub fn accepts(self, value: u32) -> bool {
        match self {
            Dial::Awake | Dial::Slowest | Dial::Saving => value <= 100,
            Dial::Fastest => (30..=100).contains(&value),
            Dial::Boost => value <= 6,
            Dial::Cooling | Dial::UsbSleep => value <= 1,
            Dial::LinkSaving => value <= 2,
            Dial::ScreenOff | Dial::Sleep => value == 0 || (60..=86_400).contains(&value),
        }
    }
}

fn as_done(error: u32) -> Done {
    if error == 0 { Ok(()) } else { Err(error) }
}

pub fn current() -> Option<Guid> {
    let mut at = null_mut();
    // SAFETY: Windows gives a number that is ours to give back.
    unsafe {
        if PowerGetActiveScheme(null(), &mut at) != 0 || at.is_null() {
            return None;
        }
        let plan = *at;
        LocalFree(at.cast());
        Some(plan)
    }
}

pub fn plans() -> Vec<Plan> {
    const PLANS: u32 = 16;
    let on = current();
    let mut all = Vec::new();
    for n in 0..50 {
        let (mut id, mut bytes) = (Guid::default(), 16);
        let (mut name, mut long) = ([0u16; 256], 512);
        // SAFETY: both spaces are ours and passed with their true size.
        unsafe {
            if PowerEnumerate(null(), null(), null(), PLANS, n, (&raw mut id).cast(), &mut bytes) != 0 {
                break;
            }
            PowerReadFriendlyName(null(), &id, null(), null(), name.as_mut_ptr(), &mut long);
            name[255] = 0;
            all.push(Plan { id, name: text_at(name.as_ptr()), on: on == Some(id) });
        }
    }
    all
}

pub fn use_plan(id: Guid) -> Done {
    // SAFETY: the number is ours and only read.
    as_done(unsafe { PowerSetActiveScheme(null(), &id) })
}

/// The plan that Windows keeps hidden on most PCs. Gives the new one.
pub fn add_fastest_plan() -> Result<Guid, u32> {
    const FASTEST: Guid = Guid::new("e9a42b02-d5df-448d-aa00-03f14749eb61");
    let mut at = null_mut();
    // SAFETY: as in `current`.
    unsafe {
        as_done(PowerDuplicateScheme(null(), &FASTEST, &mut at))?;
        if at.is_null() {
            return Err(2);
        }
        let id = *at;
        LocalFree(at.cast());
        Ok(id)
    }
}

/// What the plan in use says. None if this PC does not have that dial.
pub fn dial(dial: Dial) -> Option<u32> {
    let (plan, (group, setting), mut value) = (current()?, dial.place(), 0);
    // SAFETY: all numbers are ours.
    let error = unsafe {
        if on_battery() == Some(true) { PowerReadDCValueIndex(null(), &plan, &group, &setting, &mut value) } else { PowerReadACValueIndex(null(), &plan, &group, &setting, &mut value) }
    };
    (error == 0).then_some(value)
}

/// Changes the plan in use, for both the socket and the battery, except for how long the screen stays on.
pub fn turn(dial: Dial, value: u32) -> Done {
    const NOT_ALLOWED: u32 = 87;
    if !dial.accepts(value) {
        return Err(NOT_ALLOWED);
    }
    let (Some(plan), (group, setting)) = (current(), dial.place()) else { return Err(2) };
    let battery = on_battery();
    // SAFETY: all numbers are ours. A plan counts again as soon as it is chosen, also if it was chosen already.
    unsafe {
        if battery != Some(true) || !matches!(dial, Dial::ScreenOff | Dial::Sleep) {
            as_done(PowerWriteACValueIndex(null(), &plan, &group, &setting, value))?;
        }
        if battery == Some(true) || battery.is_some() && !matches!(dial, Dial::ScreenOff | Dial::Sleep) {
            as_done(PowerWriteDCValueIndex(null(), &plan, &group, &setting, value))?;
        }
        as_done(PowerSetActiveScheme(null(), &plan))
    }
}

/// None if there is no battery.
pub fn on_battery() -> Option<bool> {
    let mut status = [0u8; 12];
    // SAFETY: twelve bytes are what Windows writes.
    if unsafe { GetSystemPowerStatus(&mut status) } == 0 || status[1] == 255 || status[1] & 128 != 0 {
        return None;
    }
    Some(status[0] == 0)
}

/// How full the battery is, in percent.
pub fn battery() -> Option<u8> {
    let mut status = [0u8; 12];
    on_battery()?;
    // SAFETY: as above.
    unsafe { GetSystemPowerStatus(&mut status) };
    (status[2] <= 100).then_some(status[2])
}

/// What the processor is, and what its maker lets people change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Processor {
    pub name: String,
    pub maker: Maker,
    /// Its normal speed in MHz.
    pub normal: u32,
    /// Whether its maker lets people change its speed. None if its name does not say.
    pub unlocked: Option<bool>,
    pub avx2: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Maker {
    Intel,
    Amd,
    #[default]
    Other,
}

/// From the name alone, by the makers' own rules for names.
pub fn is_unlocked(name: &str, maker: Maker) -> Option<bool> {
    let model = |word: &str| word.chars().filter(char::is_ascii_digit).count() >= 3;
    match maker {
        Maker::Intel => {
            let words: Vec<&str> = name.split([' ', '-']).collect();
            let model = words.iter().find(|w| w.starts_with(|c: char| c.is_ascii_digit()) && model(w) && !w.contains("GHz"))?;
            let end = model.trim_start_matches(|c: char| c.is_ascii_digit());
            Some(["K", "KF", "KS", "X", "XE", "HK", "HX", "C"].contains(&end))
        }
        // Every Ryzen for sockets is open, except where the extra memory on top would get too hot.
        Maker::Amd if name.contains("Ryzen") => {
            let end = name.split(' ').find(|w| w.starts_with(|c: char| c.is_ascii_digit()) && model(w))?.trim_start_matches(|c: char| c.is_ascii_digit());
            match end { "X3D" | "U" | "HS" | "H" | "C" => Some(false), "" | "X" | "XT" | "G" | "GE" | "F" => Some(true), _ => None }
        }
        Maker::Amd if name.contains("FX") => Some(true),
        _ => None,
    }
}

pub fn processor() -> Processor {
    const KEY: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
    let name = text(Hive::Pc, KEY, "ProcessorNameString").unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    let maker = match text(Hive::Pc, KEY, "VendorIdentifier").as_deref() { Some("GenuineIntel") => Maker::Intel, Some("AuthenticAMD") => Maker::Amd, _ => Maker::Other };
    // SAFETY: takes a number and gives a number. 40 is AVX2.
    let avx2 = unsafe { IsProcessorFeaturePresent(40) } != 0;
    Processor { unlocked: is_unlocked(&name, maker), maker, normal: speeds().first().map(|s| s.0).filter(|n| *n > 0).or(number(Hive::Pc, KEY, "~MHz")).unwrap_or(0), name, avx2 }
}

/// For each core: its normal speed and the limit it has now, in MHz.
pub fn speeds() -> Vec<(u32, u32)> {
    let count = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut all = vec![[0u32; 6]; count];
    // SAFETY: 24 bytes for each core, and that is what is said.
    let result = unsafe { CallNtPowerInformation(11, null(), 0, all.as_mut_ptr().cast(), (count * 24) as u32) };
    if result != 0 { Vec::new() } else { all.iter().map(|c| (c[1], c[3])).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_and_dials() {
        let plans = plans();
        println!("{plans:?} {:?} {:?}", processor(), speeds());
        assert!(plans.iter().filter(|p| p.on).count() == 1 && plans.iter().all(|p| !p.name.is_empty()));
        for d in Dial::ALL {
            println!("{d:?} {:?}", dial(d));
            assert_eq!(Dial::from_word(d.word()), Some(d));
        }
        assert!(dial(Dial::Fastest).is_some_and(|n| n > 0 && n <= 100));
        assert!(dial(Dial::ScreenOff).is_some() && dial(Dial::Sleep).is_some());
    }

    /// Refused before Windows is asked.
    #[test]
    fn silly_numbers_are_refused() {
        assert_eq!((turn(Dial::Fastest, 5), turn(Dial::Awake, 101), turn(Dial::Sleep, 3)), (Err(87), Err(87), Err(87)));
    }

    #[test]
    fn names_say_what_is_open() {
        let intel = |n| is_unlocked(n, Maker::Intel);
        assert_eq!(intel("Intel(R) Core(TM) i5-2500 CPU @ 3.30GHz"), Some(false));
        assert_eq!(intel("Intel(R) Core(TM) i5-2500K CPU @ 3.30GHz"), Some(true));
        assert_eq!(intel("13th Gen Intel(R) Core(TM) i9-13900KS"), Some(true));
        assert_eq!(intel("Intel(R) Core(TM) i7-1185G7 @ 3.00GHz"), Some(false));
        assert_eq!(intel("Intel(R) Core(TM) Ultra 9 285K"), Some(true));
        let amd = |n| is_unlocked(n, Maker::Amd);
        assert_eq!((amd("AMD Ryzen 7 5800X3D 8-Core Processor"), amd("AMD Ryzen 5 3600 6-Core Processor"), amd("AMD Ryzen 7 5800H with Radeon Graphics")), (Some(false), Some(true), Some(false)));
        assert_eq!(is_unlocked("Snapdragon", Maker::Other), None);
    }
}
