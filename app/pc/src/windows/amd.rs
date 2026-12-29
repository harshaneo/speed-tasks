//! AMD graphics cards: what they measure, and the few things their own driver lets people change (its "Overdrive").
//! Nothing here goes around the driver, and nothing is ever set outside the limits that it gives.

use super::Done;
use std::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Limits {
    pub least: i32,
    pub most: i32,
    pub step: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Parameters {
    bytes: i32,
    levels: i32,
    activity: i32,
    fixed: i32,
    zero: i32,
    engine: Limits,
    memory: Limits,
    volts: Limits,
}

/// Clocks in hundredths of a MHz, and thousandths of a volt.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Level {
    pub engine: i32,
    pub memory: i32,
    pub volts: i32,
}

const MOST_LEVELS: usize = 8;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Levels {
    bytes: i32,
    zero: i32,
    all: [Level; MOST_LEVELS],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Activity {
    bytes: i32,
    engine: i32,
    memory: i32,
    volts: i32,
    busy: i32,
    level: i32,
    bus_speed: i32,
    bus_lanes: i32,
    bus_most: i32,
    zero: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Adapter {
    bytes: i32,
    index: i32,
    udid: [u8; 256],
    bus: i32,
    device: i32,
    function: i32,
    vendor: i32,
    name: [u8; 256],
    screen: [u8; 256],
    present: i32,
    exist: i32,
    driver: [u8; 256],
    driver_more: [u8; 256],
    plug: [u8; 256],
    order: i32,
}

late! { "atiadlxx.dll":
    fn ADL_Main_Control_Create(room: unsafe extern "system" fn(i32) -> *mut c_void, connected: i32) -> i32, or -1;
    fn ADL_Adapter_NumberOfAdapters_Get(into: *mut i32) -> i32, or -1;
    fn ADL_Adapter_AdapterInfo_Get(into: *mut Adapter, bytes: i32) -> i32, or -1;
    fn ADL_Overdrive5_CurrentActivity_Get(card: i32, into: *mut Activity) -> i32, or -1;
    fn ADL_Overdrive5_Temperature_Get(card: i32, sensor: i32, into: *mut [i32; 2]) -> i32, or -1;
    fn ADL_Overdrive5_FanSpeed_Get(card: i32, sensor: i32, into: *mut [i32; 4]) -> i32, or -1;
    fn ADL_Overdrive5_FanSpeedInfo_Get(card: i32, sensor: i32, into: *mut [i32; 6]) -> i32, or -1;
    fn ADL_Overdrive5_FanSpeed_Set(card: i32, sensor: i32, from: *const [i32; 4]) -> i32, or -1;
    fn ADL_Overdrive5_FanSpeedToDefault_Set(card: i32, sensor: i32) -> i32, or -1;
    fn ADL_Overdrive5_ODParameters_Get(card: i32, into: *mut Parameters) -> i32, or -1;
    fn ADL_Overdrive5_ODPerformanceLevels_Get(card: i32, normal: i32, into: *mut Levels) -> i32, or -1;
    fn ADL_Overdrive5_ODPerformanceLevels_Set(card: i32, from: *const Levels) -> i32, or -1;
    fn ADL_Overdrive5_PowerControl_Caps(card: i32, into: *mut i32) -> i32, or -1;
    fn ADL_Overdrive5_PowerControlInfo_Get(card: i32, into: *mut Limits) -> i32, or -1;
    fn ADL_Overdrive5_PowerControl_Get(card: i32, now: *mut i32, normal: *mut i32) -> i32, or -1;
    fn ADL_Overdrive5_PowerControl_Set(card: i32, value: i32) -> i32, or -1;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetProcessHeap() -> *mut c_void;
    fn HeapAlloc(heap: *mut c_void, flags: u32, bytes: usize) -> *mut c_void;
}

/// The driver asks us for room for its own notes. It is a few hundred bytes and only once.
unsafe extern "system" fn room(bytes: i32) -> *mut c_void {
    // SAFETY: filled with zeros, from the usual place.
    unsafe { HeapAlloc(GetProcessHeap(), 8, bytes.max(0) as usize) }
}

/// What the card measures now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Now {
    /// In °C.
    pub heat: Option<f32>,
    pub fan_percent: Option<i32>,
    pub fan_turns: Option<i32>,
    /// In MHz and volts.
    pub engine: Option<f32>,
    pub memory: Option<f32>,
    pub volts: Option<f32>,
    pub busy: Option<f32>,
}

/// What can be changed, within which limits.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Range {
    pub engine: Limits,
    pub memory: Limits,
    /// All zeros if the driver does not let anybody change the voltage.
    pub volts: Limits,
    pub power: Option<Limits>,
    pub fan: Option<Limits>,
}

/// What it is set to: its top speed, how much power it may take beside its normal amount, and its fan.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tune {
    pub top: Level,
    pub power: i32,
    /// None lets the card decide.
    pub fan: Option<i32>,
}

/// One card of AMD, with a driver that answers.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    index: i32,
    pub name: String,
    pub range: Option<Range>,
    levels: usize,
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&bytes[..bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len())]).trim().to_string()
}

fn as_done(result: i32) -> Done {
    // The driver's own numbers for "no" mean nothing to Windows. 31 is "a device does not work as it should".
    if result >= 0 { Ok(()) } else { Err(31) }
}

impl Card {
    /// The first card that can be asked.
    pub fn find() -> Option<Card> {
        static STARTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        // SAFETY: forms are as AMD documents them, spaces are ours and passed with their true size.
        unsafe {
            if !STARTED.get_or_init(|| ADL_Main_Control_Create(room, 1) == 0) {
                return None;
            }
            let mut count = 0;
            if ADL_Adapter_NumberOfAdapters_Get(&mut count) != 0 || !(1..=64).contains(&count) {
                return None;
            }
            let mut all = vec![std::mem::zeroed::<Adapter>(); count as usize];
            if ADL_Adapter_AdapterInfo_Get(all.as_mut_ptr(), count * size_of::<Adapter>() as i32) != 0 {
                return None;
            }
            all.iter().filter(|a| a.present != 0).find_map(|a| {
                let mut card = Card { index: a.index, name: text(&a.name), range: None, levels: 0 };
                card.now().heat?;
                (card.range, card.levels) = card.limits().map_or((None, 0), |l| (Some(l.0), l.1));
                Some(card)
            })
        }
    }

    fn limits(&self) -> Option<(Range, usize)> {
        let mut p = Parameters { bytes: size_of::<Parameters>() as i32, ..Parameters::default() };
        let mut range = Range::default();
        // SAFETY: as above. Every struct says its own size.
        unsafe {
            if ADL_Overdrive5_ODParameters_Get(self.index, &mut p) != 0 || !(1..=MOST_LEVELS as i32).contains(&p.levels) {
                return None;
            }
            (range.engine, range.memory, range.volts) = (p.engine, p.memory, p.volts);
            let (mut has, mut limits) = (0, Limits::default());
            if ADL_Overdrive5_PowerControl_Caps(self.index, &mut has) == 0 && has != 0 && ADL_Overdrive5_PowerControlInfo_Get(self.index, &mut limits) == 0 && limits.most > limits.least {
                range.power = Some(limits);
            }
            let mut fan = [24, 0, 0, 0, 0, 0];
            const SET_IN_PERCENT: i32 = 2;
            if ADL_Overdrive5_FanSpeedInfo_Get(self.index, 0, &mut fan) == 0 && fan[1] & SET_IN_PERCENT != 0 && fan[3] > fan[2] {
                range.fan = Some(Limits { least: fan[2], most: fan[3], step: 1 });
            }
        }
        Some((range, p.levels as usize))
    }

    pub fn now(&self) -> Now {
        let mut now = Now::default();
        // SAFETY: as above.
        unsafe {
            let mut heat = [8, 0];
            if ADL_Overdrive5_Temperature_Get(self.index, 0, &mut heat) == 0 && (1..150_000).contains(&heat[1]) {
                now.heat = Some(heat[1] as f32 / 1000.0);
            }
            let fan = |kind: i32| {
                let mut fan = [16, kind, 0, 0];
                (ADL_Overdrive5_FanSpeed_Get(self.index, 0, &mut fan) == 0).then_some(fan[2])
            };
            (now.fan_percent, now.fan_turns) = (fan(1), fan(2));
            let mut a = Activity { bytes: size_of::<Activity>() as i32, ..Activity::default() };
            if ADL_Overdrive5_CurrentActivity_Get(self.index, &mut a) == 0 {
                now.engine = Some(a.engine as f32 / 100.0);
                now.memory = Some(a.memory as f32 / 100.0);
                now.volts = (a.volts > 0).then_some(a.volts as f32 / 1000.0);
                now.busy = Some((a.busy as f32 / 100.0).clamp(0.0, 1.0));
            }
        }
        now
    }

    fn all_levels(&self, normal: bool) -> Option<Levels> {
        let mut levels = Levels { bytes: (8 + self.levels * size_of::<Level>()) as i32, ..Levels::default() };
        // SAFETY: there is room for more levels than the card has, and the size that is said is for those it has.
        (self.levels > 0 && unsafe { ADL_Overdrive5_ODPerformanceLevels_Get(self.index, normal.into(), &mut levels) } == 0).then_some(levels)
    }

    /// What it is set to now, or what it had when it left the factory.
    pub fn tune(&self, normal: bool) -> Option<Tune> {
        let levels = self.all_levels(normal)?;
        let (mut power, mut usual, mut fan) = (0, 0, [16, 1, 0, 0]);
        // SAFETY: as above.
        unsafe {
            ADL_Overdrive5_PowerControl_Get(self.index, &mut power, &mut usual);
            ADL_Overdrive5_FanSpeed_Get(self.index, 0, &mut fan);
        }
        const SOMEBODY_SET_IT: i32 = 1;
        Some(Tune { top: levels.all[self.levels - 1], power: if normal { usual } else { power }, fan: (!normal && fan[3] & SOMEBODY_SET_IT != 0).then_some(fan[2]) })
    }

    /// The same, moved to where the driver allows it.
    pub fn allowed(&self, tune: Tune) -> Option<Tune> {
        let range = self.range?;
        // The numbers from the factory do not always lie on a step, and are fine anyway.
        let fit = |value: i32, l: Limits, usual: i32| if value == usual || l.most <= l.least { None } else { Some(l.least + (value.clamp(l.least, l.most) - l.least) / l.step.max(1) * l.step.max(1)) };
        let normal = self.tune(true)?;
        Some(Tune {
            top: Level { engine: fit(tune.top.engine, range.engine, normal.top.engine).unwrap_or(normal.top.engine), memory: fit(tune.top.memory, range.memory, normal.top.memory).unwrap_or(normal.top.memory), volts: fit(tune.top.volts, range.volts, normal.top.volts).unwrap_or(normal.top.volts) },
            power: range.power.and_then(|l| fit(tune.power, l, normal.power)).unwrap_or(normal.power),
            fan: tune.fan.and_then(|f| fit(f, range.fan?, -1)),
        })
    }

    /// Sets it. The lower speeds, for when there is little to do, stay as they are, but never above the new top.
    pub fn set(&self, tune: Tune) -> Done {
        let (Some(tune), Some(normal), Some(range)) = (self.allowed(tune), self.all_levels(true), self.range) else { return Err(50) };
        let mut levels = normal;
        for level in &mut levels.all[..self.levels - 1] {
            *level = Level { engine: level.engine.min(tune.top.engine), memory: level.memory.min(tune.top.memory), volts: if tune.top.volts > 0 { level.volts.min(tune.top.volts) } else { level.volts } };
        }
        levels.all[self.levels - 1] = tune.top;
        // SAFETY: as above.
        unsafe {
            if range.power.is_some() {
                as_done(ADL_Overdrive5_PowerControl_Set(self.index, tune.power))?;
            }
            as_done(ADL_Overdrive5_ODPerformanceLevels_Set(self.index, &levels))?;
            match tune.fan {
                Some(percent) => as_done(ADL_Overdrive5_FanSpeed_Set(self.index, 0, &[16, 1, percent, 1])),
                None if range.fan.is_some() => as_done(ADL_Overdrive5_FanSpeedToDefault_Set(self.index, 0)),
                None => Ok(()),
            }
        }
    }

    /// As it left the factory.
    pub fn reset(&self) -> Done {
        self.set(self.tune(true).ok_or(50u32)?)
    }
}

/// Name, driver and memory of every card, as Windows wrote them down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardFacts {
    pub name: String,
    pub driver: String,
    pub date: String,
    pub memory: u64,
}

pub fn cards() -> Vec<CardFacts> {
    use super::{Hive, Value, setting, subkeys, text};
    const KEY: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    subkeys(Hive::Pc, KEY).iter().filter(|k| k.len() == 4 && k.chars().all(|c| c.is_ascii_digit())).filter_map(|k| {
        let key = format!(r"{KEY}\{k}");
        let of = |name: &str| text(Hive::Pc, &key, name).unwrap_or_default();
        let memory = |name: &str| match setting(Hive::Pc, &key, name) {
            Some(Value::Number(n)) => n as u64,
            Some(Value::Raw(_, b)) if b.len() == 8 || b.len() == 4 => b.iter().rev().fold(0, |n, b| n << 8 | *b as u64),
            _ => 0,
        };
        let memory = match memory("HardwareInformation.qwMemorySize") { 0 => memory("HardwareInformation.MemorySize"), n => n };
        Some(CardFacts { name: of("DriverDesc"), driver: of("DriverVersion"), date: of("DriverDate"), memory }).filter(|c| !c.name.is_empty())
    }).collect()
}


#[cfg(test)]
mod tests {
    use super::*;

    /// Only reads. Nothing on the card is changed.
    #[test]
    fn what_the_card_says() {
        println!("{:?}", cards());
        if let Some(card) = Card::find() {
            println!("{card:#?}\n{:?}\nnow {:?}\nnormal {:?}\nlevels {:?}", card.now(), card.tune(false), card.tune(true), card.all_levels(true).map(|l| l.all));
            let normal = card.tune(true).unwrap();
            assert_eq!(card.allowed(normal), Some(normal), "the factory's own numbers have to be allowed");
            let wild = card.allowed(Tune { top: Level { engine: i32::MAX, memory: i32::MAX, volts: i32::MAX }, power: 999, fan: Some(-5) }).unwrap();
            assert!(wild.top.engine <= card.range.unwrap().engine.most);
        }
    }
}
