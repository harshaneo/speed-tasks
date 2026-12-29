//! Films, through the part of Windows that reads and writes them (Media Foundation). A piece of a film can be taken out
//! without writing its pictures anew, so nothing gets worse. Or it is written anew, smaller, or only its sound is kept.

use super::*;
use crate::{Film, FilmNo, Recipe, Shots, Sound};

/// The end of most numbers here: only the first part says what is meant.
const REST: [u8; 8] = [0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71];
const fn kind(first: u32) -> Guid {
    Guid(first, 0, 0x10, REST)
}
const fn four(name: &[u8; 4]) -> Guid {
    kind(u32::from_le_bytes(*name))
}
const PICTURES: Guid = four(b"vids");
const HEARD: Guid = four(b"auds");
const H264: Guid = four(b"H264");
const HEVC: Guid = four(b"HEVC");
/// Dots the way encoders like them.
const NV12: Guid = four(b"NV12");
const DOTS: Guid = kind(22);
const PCM: Guid = kind(1);
const MP3: Guid = kind(0x55);
const AAC: Guid = kind(0x1610);

const MAJOR: Guid = Guid(0x48EBA18E, 0xF8C9, 0x4687, [0xBF, 0x11, 0x0A, 0x74, 0xC9, 0xF9, 0x6A, 0x8F]);
const MINOR: Guid = Guid(0xF7E34C9A, 0x42E8, 0x4714, [0xB7, 0x4B, 0xCB, 0x29, 0xD7, 0x2C, 0x35, 0xE5]);
const SIZE: Guid = Guid(0x1652C33D, 0xD6B2, 0x4012, [0xB8, 0x34, 0x72, 0x03, 0x08, 0x49, 0xA3, 0x7D]);
const RATE: Guid = Guid(0xC459A2E8, 0x3D2C, 0x4E44, [0xB1, 0x32, 0xFE, 0xE5, 0x15, 0x6C, 0x7B, 0xB0]);
const SQUARE: Guid = Guid(0xC6376A1E, 0x8D0A, 0x4027, [0xBE, 0x45, 0x6D, 0x9A, 0x0A, 0xD3, 0x9B, 0xB6]);
const LACE: Guid = Guid(0xE2724BB8, 0xE676, 0x4806, [0xB4, 0xB2, 0xA8, 0xD6, 0xEF, 0xB4, 0x4C, 0xCD]);
const BITS: Guid = Guid(0x20332624, 0xFB0D, 0x4D9E, [0xBD, 0x0D, 0xCB, 0xF6, 0x78, 0x6C, 0x10, 0x2E]);
const STRIDE: Guid = Guid(0x644B4E48, 0x1E02, 0x4516, [0xB0, 0xEB, 0xC0, 0x1C, 0xA9, 0xD4, 0x9A, 0xC6]);
const TURNED: Guid = Guid(0xC380465D, 0x2271, 0x428C, [0x9B, 0x83, 0xEC, 0xEA, 0x3B, 0x4A, 0x85, 0xC1]);
const PROFILE: Guid = Guid(0xAD76A80B, 0x2D5C, 0x4E0B, [0xB3, 0x75, 0x64, 0xE5, 0x20, 0x13, 0x70, 0x36]);
const CHANNELS: Guid = Guid(0x37E48BF5, 0x645E, 0x4C5B, [0x89, 0xDE, 0xAD, 0xA9, 0xE2, 0x9B, 0x69, 0x6A]);
const HERTZ: Guid = Guid(0x5FAEEAE7, 0x0290, 0x4C31, [0x9E, 0x8A, 0xC5, 0x34, 0xF6, 0x8D, 0x9D, 0xBA]);
const DEPTH: Guid = Guid(0xF2DEB57F, 0x40FA, 0x4764, [0xAA, 0x33, 0xED, 0x4F, 0x2D, 0x1F, 0xF6, 0x69]);
const BLOCK: Guid = Guid(0x322DE230, 0x9EEB, 0x43BD, [0xAB, 0x7A, 0xFF, 0x41, 0x22, 0x51, 0x54, 0x1D]);
const BYTES: Guid = Guid(0x1AAB75C8, 0xCFEF, 0x451C, [0xAB, 0x95, 0xAC, 0x03, 0x4B, 0x8E, 0x17, 0x31]);
/// AAC with something around each piece, as in radio. Not in a file.
const WRAPPED: Guid = Guid(0xBFBABE79, 0x7434, 0x4D1C, [0x94, 0xF0, 0x72, 0xA3, 0xB9, 0xE1, 0x71, 0x88]);
/// How long all of it is, and when a picture has to be read, which can be earlier than it is seen.
const LONG: Guid = Guid(0x6C990D33, 0xBB8E, 0x477A, [0x85, 0x98, 0x0D, 0x5D, 0x96, 0xFC, 0xD8, 0x8A]);
const READ_AT: Guid = Guid(0x73A954D4, 0x09E2, 0x4861, [0xBE, 0xFC, 0x94, 0xBD, 0x97, 0xC0, 0x8E, 0x6E]);
/// The box a film is written in, and that the reader may change size and colours.
const BOX: Guid = Guid(0x150FF23F, 0x4ABC, 0x478B, [0xAC, 0x4F, 0xE1, 0x91, 0x6F, 0xBA, 0x1C, 0xCA]);
const BOX_MP4: Guid = Guid(0xDC6CD05D, 0xB9D0, 0x40EF, [0xBD, 0x35, 0xFA, 0x62, 0x2C, 0x1A, 0xB2, 0x8A]);
const BOX_MP3: Guid = Guid(0xE438B912, 0x83F1, 0x4DE6, [0x9E, 0x3A, 0x9F, 0xFB, 0xC6, 0xDD, 0x24, 0xD1]);
/// So many pictures are made out of the ones before and after them.
const BETWEEN: Guid = Guid(0x8D390AAC, 0xDC5C, 0x4200, [0xB5, 0x7F, 0x81, 0x4D, 0x04, 0xBA, 0xBA, 0xB2]);
const MAY_CHANGE: Guid = Guid(0x0F81DA2C, 0xB537, 0x4672, [0xA8, 0xB2, 0xA6, 0x81, 0xB1, 0x73, 0x07, 0xA3]);

/// The streams of a reader that are asked for by what they are.
const FIRST_PICTURES: u32 = 0xFFFF_FFFC;
const FIRST_SOUND: u32 = 0xFFFF_FFFD;
const EVERY: u32 = 0xFFFF_FFFE;
const WHOLE: u32 = 0xFFFF_FFFF;

/// A number the way Windows hands it around.
#[repr(C)]
struct Number {
    kind: u16,
    rest: [u16; 3],
    value: i64,
    more: u64,
}

type Is<T> = Result<T, FilmNo>;

/// What Windows says about something, as a result.
fn fine(result: i32) -> Is<()> {
    match result as u32 {
        _ if result >= 0 => Ok(()),
        0x8007_0070 | 0x8003_0070 => Err(FilmNo::NoRoom),
        // No such kind, nothing that can read it, and what is broken.
        0xC00D_36C4 | 0xC00D_3E84 | 0xC00D_3E85 | 0xC00D_5212 | 0xC00D_36B4 | 0xC00D_36B3 | 0xC00D_36C3 | 0xC00D_36BE | 0xC00D_36CB => Err(FilmNo::CannotRead),
        n => Err(FilmNo::Other(n)),
    }
}

fn taken(result: i32, object: Object) -> Is<Shared> {
    fine(result)?;
    Shared::take(result, object).ok_or(FilmNo::CannotRead)
}

/// The functions of Windows that are used here, looked up once. None if this Windows came without them ("N" versions).
#[derive(Clone, Copy)]
struct Parts {
    list: unsafe extern "system" fn(*mut Object, u32) -> i32,
    form: unsafe extern "system" fn(*mut Object) -> i32,
    reader: unsafe extern "system" fn(*const u16, Object, *mut Object) -> i32,
    writer: unsafe extern "system" fn(*const u16, Object, Object, *mut Object) -> i32,
    file: unsafe extern "system" fn(u32, u32, u32, *const u16, *mut Object) -> i32,
    ways: unsafe extern "system" fn(*const Guid, u32, Object, *mut Object) -> i32,
}

fn parts() -> Is<Parts> {
    static PARTS: std::sync::OnceLock<Option<Parts>> = std::sync::OnceLock::new();
    let find = || {
        // SAFETY: the shapes are those of the functions with these names.
        unsafe {
            let start: unsafe extern "system" fn(u32, u32) -> i32 = transmute(function("mfplat.dll", c"MFStartup")?);
            let parts = Parts {
                list: transmute::<*const c_void, unsafe extern "system" fn(*mut Object, u32) -> i32>(function("mfplat.dll", c"MFCreateAttributes")?),
                form: transmute::<*const c_void, unsafe extern "system" fn(*mut Object) -> i32>(function("mfplat.dll", c"MFCreateMediaType")?),
                reader: transmute::<*const c_void, unsafe extern "system" fn(*const u16, Object, *mut Object) -> i32>(function("mfreadwrite.dll", c"MFCreateSourceReaderFromURL")?),
                writer: transmute::<*const c_void, unsafe extern "system" fn(*const u16, Object, Object, *mut Object) -> i32>(function("mfreadwrite.dll", c"MFCreateSinkWriterFromURL")?),
                file: transmute::<*const c_void, unsafe extern "system" fn(u32, u32, u32, *const u16, *mut Object) -> i32>(function("mfplat.dll", c"MFCreateFile")?),
                ways: transmute::<*const c_void, unsafe extern "system" fn(*const Guid, u32, Object, *mut Object) -> i32>(function("mf.dll", c"MFTranscodeGetAudioOutputAvailableTypes")?),
            };
            (start(0x0002_0070, 0) >= 0).then_some(parts)
        }
    };
    PARTS.get_or_init(find).ok_or(FilmNo::CannotRead)
}

/// A list of things that are said about a film, a stream of it or a sample. The slots are the same in all of them.
impl Shared {
    fn number(&self, name: &Guid) -> Option<u32> {
        let mut n = 0;
        // SAFETY: slot 7 of a list writes one number.
        (unsafe { call!(self.0, 7, (*const Guid, *mut u32) -> i32, name, &mut n) } >= 0).then_some(n)
    }
    fn long(&self, name: &Guid) -> Option<u64> {
        let mut n = 0;
        // SAFETY: slot 8 writes one long number.
        (unsafe { call!(self.0, 8, (*const Guid, *mut u64) -> i32, name, &mut n) } >= 0).then_some(n)
    }
    fn guid(&self, name: &Guid) -> Option<Guid> {
        let mut n = kind(0);
        // SAFETY: slot 10 writes one of these.
        (unsafe { call!(self.0, 10, (*const Guid, *mut Guid) -> i32, name, &mut n) } >= 0).then_some(n)
    }
    /// Two numbers in one, such as how wide and how high.
    fn two(&self, name: &Guid) -> Option<(u32, u32)> {
        self.long(name).map(|n| ((n >> 32) as u32, n as u32))
    }
    fn set(&self, name: &Guid, n: u32) -> Is<()> {
        // SAFETY: slot 21 takes one number.
        fine(unsafe { call!(self.0, 21, (*const Guid, u32) -> i32, name, n) })
    }
    fn set_long(&self, name: &Guid, n: u64) -> Is<()> {
        // SAFETY: slot 22 takes one long number.
        fine(unsafe { call!(self.0, 22, (*const Guid, u64) -> i32, name, n) })
    }
    fn set_two(&self, name: &Guid, two: (u32, u32)) -> Is<()> {
        self.set_long(name, u64::from(two.0) << 32 | u64::from(two.1))
    }
    fn set_guid(&self, name: &Guid, n: Guid) -> Is<()> {
        // SAFETY: slot 24 takes one of these.
        fine(unsafe { call!(self.0, 24, (*const Guid, *const Guid) -> i32, name, &n) })
    }
}

fn list() -> Is<Shared> {
    let (parts, mut object) = (parts()?, null_mut());
    // SAFETY: it makes one object.
    unsafe { taken((parts.list)(&mut object, 4), object) }
}

/// What a stream holds.
fn form(major: Guid, minor: Guid) -> Is<Shared> {
    let (parts, mut object) = (parts()?, null_mut());
    // SAFETY: it makes one object.
    let form = unsafe { taken((parts.form)(&mut object), object) }?;
    form.set_guid(&MAJOR, major)?;
    form.set_guid(&MINOR, minor)?;
    Ok(form)
}

/// One picture of a film, or a little of its sound.
struct Sample {
    object: Shared,
    at: i64,
}

impl Sample {
    fn long(&self) -> i64 {
        let mut n = 0;
        // SAFETY: slot 37 writes how long it is.
        if unsafe { call!(self.object.0, 37, (*mut i64) -> i32, &mut n) } < 0 { 0 } else { n }
    }
    fn read_at(&self) -> i64 {
        self.object.long(&READ_AT).map_or(self.at, |n| n as i64)
    }
    /// Its bytes, for as long as `work` takes.
    fn bytes<T>(&self, work: impl FnOnce(&[u8]) -> T) -> Is<T> {
        // SAFETY: slot 41 makes one piece out of all. Slot 3 of that says where its bytes are until slot 4.
        unsafe {
            let mut object = null_mut();
            let all = taken(call!(self.object.0, 41, (*mut Object) -> i32, &mut object), object)?;
            let (mut at, mut most, mut len) = (null_mut::<u8>(), 0, 0);
            fine(call!(all.0, 3, (*mut *mut u8, *mut u32, *mut u32) -> i32, &mut at, &mut most, &mut len))?;
            let done = if at.is_null() { Err(FilmNo::CannotRead) } else { Ok(work(std::slice::from_raw_parts(at, len as usize))) };
            call!(all.0, 4, () -> i32,);
            done
        }
    }
}

struct Reader(Shared);

impl Reader {
    fn open(path: &[u16], change: bool) -> Is<Reader> {
        let parts = parts()?;
        let wishes = list()?;
        if change {
            wishes.set(&MAY_CHANGE, 1)?;
        }
        let path: Vec<u16> = path.iter().copied().chain([0]).collect();
        let mut object = null_mut();
        // SAFETY: the path ends in 0, and it makes one object.
        let reader = Reader(unsafe { taken((parts.reader)(path.as_ptr(), wishes.0, &mut object), object) }?);
        reader.choose(EVERY, false)?;
        Ok(reader)
    }
    fn choose(&self, stream: u32, on: bool) -> Is<()> {
        // SAFETY: slot 4 takes a stream and yes or no.
        fine(unsafe { call!(self.0.0, 4, (u32, i32) -> i32, stream, on as i32) })
    }
    /// What the stream holds in the file.
    fn native(&self, stream: u32) -> Option<Shared> {
        let mut object = null_mut();
        // SAFETY: slot 5 makes one object.
        unsafe { taken(call!(self.0.0, 5, (u32, u32, *mut Object) -> i32, stream, 0, &mut object), object) }.ok()
    }
    /// What it is handed out as.
    fn current(&self, stream: u32) -> Is<Shared> {
        let mut object = null_mut();
        // SAFETY: slot 6 makes one object.
        unsafe { taken(call!(self.0.0, 6, (u32, *mut Object) -> i32, stream, &mut object), object) }
    }
    fn want(&self, stream: u32, form: &Shared) -> Is<Shared> {
        // SAFETY: slot 7 takes what it should become. The middle one must be empty.
        fine(unsafe { call!(self.0.0, 7, (u32, *mut u32, Object) -> i32, stream, null_mut(), form.0) })?;
        self.current(stream)
    }
    fn long(&self) -> u64 {
        let mut n = Number { kind: 0, rest: [0; 3], value: 0, more: 0 };
        // SAFETY: slot 12 writes one number, and this one has nothing in it that has to be given back.
        if unsafe { call!(self.0.0, 12, (u32, *const Guid, *mut Number) -> i32, WHOLE, &LONG, &mut n) } < 0 { 0 } else { n.value.max(0) as u64 }
    }
    /// The next sample comes from the last picture before this time that can be read alone.
    fn go(&self, at: u64) -> Is<()> {
        let to = Number { kind: 20, rest: [0; 3], value: at as i64, more: 0 };
        // SAFETY: slot 8 takes a time.
        fine(unsafe { call!(self.0.0, 8, (*const Guid, *const Number) -> i32, &Guid(0, 0, 0, [0; 8]), &to) })
    }
    /// None at the end.
    fn next(&self, stream: u32) -> Is<Option<Sample>> {
        // Now and then there is nothing. That should never be so for long.
        for _ in 0..10_000 {
            let (mut which, mut flags, mut at, mut object) = (0u32, 0u32, 0i64, null_mut());
            // SAFETY: slot 9 writes four things, and makes one object or none.
            let result = unsafe { call!(self.0.0, 9, (u32, u32, *mut u32, *mut u32, *mut i64, *mut Object) -> i32, stream, 0, &mut which, &mut flags, &mut at, &mut object) };
            let object = Shared::take(result, object);
            fine(result)?;
            if flags & 1 != 0 {
                return Err(FilmNo::CannotRead);
            }
            if let Some(object) = object {
                return Ok(Some(Sample { object, at }));
            }
            if flags & 2 != 0 {
                return Ok(None);
            }
        }
        Err(FilmNo::CannotRead)
    }
}

struct Writer(Shared);

impl Writer {
    fn new(path: &[u16], form: Guid) -> Is<Writer> {
        let parts = parts()?;
        let wishes = list()?;
        wishes.set_guid(&BOX, form)?;
        let path: Vec<u16> = path.iter().copied().chain([0]).collect();
        let (mut file, mut object) = (null_mut(), null_mut());
        // SAFETY: the path ends in 0. Both make one object. Read and write; and only if nothing has this name yet.
        unsafe {
            let file = taken((parts.file)(3, 1, 0, path.as_ptr(), &mut file), file)?;
            taken((parts.writer)(null(), file.0, wishes.0, &mut object), object).map(Writer)
        }
    }
    /// A stream that is written as `to` and comes in as `from`.
    fn stream(&self, to: &Shared, from: &Shared, wishes: Option<&Shared>) -> Is<u32> {
        let mut n = 0;
        // SAFETY: slot 3 writes the number of the new stream. Slot 4 takes what comes in, and wishes or nothing.
        unsafe {
            fine(call!(self.0.0, 3, (Object, *mut u32) -> i32, to.0, &mut n))?;
            fine(call!(self.0.0, 4, (u32, Object, Object) -> i32, n, from.0, wishes.map_or(null_mut(), |w| w.0)))?;
        }
        Ok(n)
    }
    fn begin(&self) -> Is<()> {
        // SAFETY: slot 5 takes nothing.
        fine(unsafe { call!(self.0.0, 5, () -> i32,) })
    }
    fn put(&self, stream: u32, sample: &Sample, back: i64) -> Is<()> {
        // SAFETY: slot 36 of a sample sets its time. Slot 6 takes the sample.
        unsafe {
            fine(call!(sample.object.0, 36, (i64) -> i32, sample.at - back))?;
            if let Some(read) = sample.object.long(&READ_AT) {
                sample.object.set_long(&READ_AT, (read as i64 - back) as u64)?;
            }
            fine(call!(self.0.0, 6, (u32, Object) -> i32, stream, sample.object.0))
        }
    }
    /// Nothing more comes for this one, so the others need not wait for it.
    fn over(&self, stream: u32) -> Is<()> {
        // SAFETY: slot 9 takes a stream.
        fine(unsafe { call!(self.0.0, 9, (u32) -> i32, stream) })
    }
    fn end(self) -> Is<()> {
        // SAFETY: slot 11 writes the end of the file.
        fine(unsafe { call!(self.0.0, 11, () -> i32,) })
    }
}

/// Sound as plain numbers.
fn plain(reader: &Reader) -> Is<Shared> {
    let form = form(HEARD, PCM)?;
    form.set(&DEPTH, 16)?;
    reader.want(FIRST_SOUND, &form)
}

/// Pictures as dots, in this size as they are seen. Windows turns them upright and makes them fit.
fn dots(reader: &Reader, minor: Guid, size: (u32, u32)) -> Is<Shared> {
    let form = form(PICTURES, minor)?;
    form.set_two(&SIZE, size)?;
    form.set_two(&SQUARE, (1, 1))?;
    form.set(&LACE, 2)?;
    form.set(&TURNED, 0)?;
    reader.want(FIRST_PICTURES, &form)
}

/// The best way to write sound as this kind that has no more than so many bits a second.
fn best(minor: Guid, from: &Shared, bits: u32) -> Is<Shared> {
    let (parts, mut object) = (parts()?, null_mut());
    // The ones that write sound here, whoever made them: Windows' own come first.
    // SAFETY: it makes a list of what can be had. Slot 3 of that says how many, and slot 4 gives one.
    let all: Vec<Shared> = unsafe {
        let all = taken((parts.ways)(&minor, 0x3F, null_mut(), &mut object), object)?;
        let mut many = 0;
        fine(call!(all.0, 3, (*mut u32) -> i32, &mut many))?;
        (0..many)
            .filter_map(|n| {
                let mut object = null_mut();
                Shared::take(call!(all.0, 4, (u32, *mut Object) -> i32, n, &mut object), object)
            })
            .collect()
    };
    let (channels, hertz) = (from.number(&CHANNELS).unwrap_or(2).min(2), from.number(&HERTZ).unwrap_or(44100));
    // Speech in a low rate is fine in the next higher one.
    let hertz = if minor == AAC || hertz > 48000 { if hertz % 11025 == 0 { 44100 } else { 48000 } } else { [32000, 44100, 48000].into_iter().find(|&h| h >= hertz).unwrap_or(48000) };
    let is = |f: &&Shared| f.guid(&MINOR) == Some(minor) && f.number(&CHANNELS) == Some(channels) && f.number(&HERTZ) == Some(hertz) && f.number(&DEPTH).is_none_or(|d| d == 16 || d == 0) && f.number(&WRAPPED).unwrap_or(0) == 0;
    let rate = |f: &Shared| f.number(&BYTES).unwrap_or(0) * 8;
    let good: Vec<&Shared> = all.iter().filter(is).collect();
    let below = good.iter().filter(|f| rate(f) <= bits).max_by_key(|f| rate(f));
    below.or_else(|| good.iter().min_by_key(|f| rate(f))).map(|f| f.again()).ok_or(FilmNo::CannotRead)
}

/// How big the pictures are as they are seen. A phone that was held upright writes them lying on their side.
fn size_of(native: &Shared) -> (u32, u32) {
    let (w, h) = native.two(&SIZE).unwrap_or_default();
    // Some old films have dots that are not square.
    let (a, b) = native.two(&SQUARE).filter(|s| s.0 > 0 && s.1 > 0).unwrap_or((1, 1));
    let w = if a == b { w } else { (u64::from(w) * u64::from(a) / u64::from(b)).min(16384) as u32 };
    if native.number(&TURNED).unwrap_or(0) / 90 % 2 == 1 { (h, w) } else { (w, h) }
}

fn started<T>(work: impl FnOnce() -> T) -> T {
    // SAFETY: may be called as often as one likes, and is given back only if it worked.
    let begun = unsafe { CoInitializeEx(null_mut(), 0) } >= 0;
    let done = work();
    if begun {
        // SAFETY: once for each start, and everything that was made is gone by now.
        unsafe { CoUninitialize() };
    }
    done
}

/// What is known of a film or a song before anything is done with it.
pub fn film_about(path: &[u16]) -> Is<Film> {
    started(|| {
        let reader = Reader::open(path, false)?;
        let (seen, heard) = (reader.native(FIRST_PICTURES), reader.native(FIRST_SOUND));
        if seen.is_none() && heard.is_none() {
            return Err(FilmNo::CannotRead);
        }
        let mut film = Film { long: reader.long(), sound: heard.is_some(), ..Film::default() };
        if let Some(seen) = &seen {
            (film.wide, film.high) = size_of(seen);
            film.bits = seen.number(&BITS).unwrap_or(0);
            film.rate = seen.two(&RATE).filter(|r| r.1 > 0).map_or(0.0, |r| f64::from(r.0) / f64::from(r.1));
            film.keeps = matches!(seen.guid(&MINOR), Some(m) if m == H264 || m == HEVC);
            drop(reader);
            let reader = Reader::open(path, true)?;
            film.reads = reader.choose(FIRST_PICTURES, true).and_then(|()| dots(&reader, NV12, even((film.wide, film.high)))).is_ok();
        }
        Ok(film)
    })
}

/// Encoders only take even numbers.
fn even(size: (u32, u32)) -> (u32, u32) {
    (size.0.max(2) & !1, size.1.max(2) & !1)
}

/// The last picture up to this time that can be read alone. A piece that is not written anew can only start at one.
pub fn film_start(path: &[u16], at: u64) -> Is<u64> {
    started(|| first_alone(path, at))
}

fn first_alone(path: &[u16], at: u64) -> Is<u64> {
    let reader = Reader::open(path, false)?;
    reader.choose(FIRST_PICTURES, true)?;
    reader.go(at)?;
    Ok(reader.next(FIRST_PICTURES)?.map_or(at, |s| s.at.max(0) as u64))
}

/// The picture that is seen at this time, with its longer side no longer than `most`. With `near`, the last one before it
/// that can be read alone will do, which is much faster.
pub(super) fn film_picture(path: &[u16], at: u64, most: u32, near: bool) -> Option<Picture> {
    let reader = Reader::open(path, true).ok()?;
    reader.choose(FIRST_PICTURES, true).ok()?;
    let size = size_of(&reader.native(FIRST_PICTURES)?);
    let small = f64::min(1.0, f64::from(most) / f64::from(size.0.max(size.1).max(1)));
    let (w, h) = even(((f64::from(size.0) * small).round() as u32, (f64::from(size.1) * small).round() as u32));
    let form = dots(&reader, DOTS, (w, h)).ok()?;
    let stride = form.number(&STRIDE).map_or(w as i32 * 4, |s| s as i32);
    reader.go(at).ok()?;
    let mut last = reader.next(FIRST_PICTURES).ok()??;
    while !near && last.at + last.long().max(1) <= at as i64 {
        let Ok(Some(next)) = reader.next(FIRST_PICTURES) else { break };
        if next.at > at as i64 {
            break;
        }
        last = next;
    }
    let line = w as usize * 4;
    let dots = last
        .bytes(|bytes| {
            let step = stride.unsigned_abs() as usize;
            if step < line || bytes.len() < step * (h as usize - 1) + line {
                return None;
            }
            let mut dots = Vec::with_capacity(line * h as usize);
            for y in 0..h as usize {
                let y = if stride < 0 { h as usize - 1 - y } else { y };
                dots.extend_from_slice(&bytes[y * step..][..line]);
            }
            dots.chunks_exact_mut(4).for_each(|d| d[3] = 255);
            Some(dots)
        })
        .ok()??;
    Some(Picture { id: NEXT.fetch_add(1, Relaxed), width: w, height: h, dots })
}

/// One stream on its way from the old file into the new one.
struct Lane {
    from: u32,
    to: u32,
    next: Option<Sample>,
    /// Waits until it is known whether something before the end needs it.
    held: Vec<Sample>,
    /// Its samples are as they lie in the file.
    same: bool,
}

/// Writes a new film, or only sound, out of an old one. `go_on` hears how much is done, from 0 to 1, and can say no.
pub fn film_make(from: &[u16], to: &[u16], recipe: &Recipe, go_on: &dyn Fn(f32) -> bool) -> Is<()> {
    started(|| made(from, to, recipe, go_on))
}

fn made(from: &[u16], to: &[u16], recipe: &Recipe, go_on: &dyn Fn(f32) -> bool) -> Is<()> {
    let reader = Reader::open(from, recipe.seen != Shots::Same)?;
    let whole = reader.long();
    let (mut start, end) = recipe.part.unwrap_or((0, u64::MAX));
    if recipe.seen == Shots::Same && start > 0 {
        start = first_alone(from, start)?;
    }
    let writer = Writer::new(to, if matches!(recipe.heard, Sound::Mp3(_)) { BOX_MP3 } else { BOX_MP4 })?;
    let mut lanes: Vec<Lane> = Vec::new();
    if let Some(native) = reader.native(FIRST_PICTURES).filter(|_| recipe.seen != Shots::Gone) {
        reader.choose(FIRST_PICTURES, true)?;
        let stream = match recipe.seen {
            Shots::New { wide, high, bits } => {
                let size = even((wide, high));
                let dots = dots(&reader, NV12, size)?;
                let new = form(PICTURES, H264)?;
                new.set_two(&SIZE, size)?;
                new.set_two(&RATE, native.two(&RATE).filter(|r| r.0 > 0 && r.1 > 0).unwrap_or((30, 1)))?;
                new.set_two(&SQUARE, (1, 1))?;
                new.set(&LACE, 2)?;
                new.set(&BITS, bits)?;
                new.set(&PROFILE, 100)?;
                // Each picture comes after the one before it, or they would all be seen a little later than they are heard.
                let wishes = list()?;
                wishes.set(&BETWEEN, 0)?;
                writer.stream(&new, &dots, Some(&wishes))?
            }
            _ => writer.stream(&native, &native, None)?,
        };
        lanes.push(Lane { from: FIRST_PICTURES, to: stream, next: None, held: Vec::new(), same: recipe.seen == Shots::Same });
    }
    if let Some(native) = reader.native(FIRST_SOUND).filter(|_| recipe.heard != Sound::Gone) {
        reader.choose(FIRST_SOUND, true)?;
        let same = recipe.heard == Sound::Same && native.guid(&MINOR).is_some_and(|m| m == AAC || m == MP3);
        let stream = if same {
            writer.stream(&native, &native, None)?
        } else {
            let sound = plain(&reader)?;
            let (minor, bits) = match recipe.heard {
                Sound::Mp3(bits) => (MP3, bits),
                Sound::New(bits) => (AAC, bits),
                _ => (AAC, 192_000),
            };
            writer.stream(&best(minor, &sound, bits)?, &sound, None)?
        };
        lanes.push(Lane { from: FIRST_SOUND, to: stream, next: None, held: Vec::new(), same });
    }
    if lanes.is_empty() {
        return Err(FilmNo::CannotRead);
    }
    writer.begin()?;
    if start > 0 {
        // A little earlier, because songs are not found to the point, and what reads them has to warm up.
        reader.go(start.saturating_sub(10_000_000))?;
    }
    for lane in &mut lanes {
        lane.next = reader.next(lane.from)?;
        // What comes before the start is only read because what comes after needs it.
        while lane.next.as_ref().is_some_and(|s| s.at < start as i64) {
            lane.next = reader.next(lane.from)?;
        }
    }
    // Some pictures are read before they are seen. So all of it moves by as much as the first one needs.
    let back = lanes.iter().filter(|l| l.from == FIRST_PICTURES && l.same).filter_map(|l| l.next.as_ref()).map(|s| s.read_at().min(s.at)).fold(start as i64, i64::min);
    let all = (end.min(whole.max(start + 1)) - start).max(1) as f64;
    let mut count = 0u32;
    // Always the one that is behind, so that sound and pictures lie close to each other in the file.
    while let Some(lane) = lanes.iter_mut().filter(|l| l.next.is_some()).min_by_key(|l| l.next.as_ref().map_or(0, Sample::read_at)) {
        let Some(sample) = lane.next.take() else { break };
        count += 1;
        if count % 16 == 0 && !go_on(((sample.at - start as i64) as f64 / all).clamp(0.0, 1.0) as f32) {
            return Err(FilmNo::Stopped);
        }
        // Those before the start that come after its first picture are made out of ones that are not here any more.
        let over = if sample.at < start as i64 {
            false
        } else if sample.at < end as i64 || end == u64::MAX {
            for early in lane.held.drain(..) {
                writer.put(lane.to, &early, back)?;
            }
            writer.put(lane.to, &sample, back)?;
            false
        } else {
            let over = !lane.same || sample.read_at() >= end as i64 || lane.held.len() > 32;
            lane.held.push(sample);
            over
        };
        lane.next = if over { None } else { reader.next(lane.from)? };
        if lane.next.is_none() {
            writer.over(lane.to)?;
        }
    }
    if !go_on(1.0) {
        return Err(FilmNo::Stopped);
    }
    writer.end()
}

/// A made-up film for tests: the number of each picture is written into its upper half as eight bars, and there is a tone
/// in every second second. `turned` is how it was held, in quarters. With `busy`, a lot goes on in the lower half.
#[doc(hidden)]
pub fn film_made_up(to: &[u16], size: (u32, u32), pictures: u32, bits: u32, turned: u32, between: u32, busy: bool) -> Is<()> {
    started(|| {
        let sample = |bytes: &[u8], at: i64, long: i64| -> Is<Sample> {
            // SAFETY: the shapes are those of the functions with these names. The slots are those of a piece of memory
            // and of a sample, and the piece is as long as what is copied into it.
            unsafe {
                let new: unsafe extern "system" fn(*mut Object) -> i32 = transmute(function("mfplat.dll", c"MFCreateSample").ok_or(FilmNo::CannotRead)?);
                let memory: unsafe extern "system" fn(u32, *mut Object) -> i32 = transmute(function("mfplat.dll", c"MFCreateMemoryBuffer").ok_or(FilmNo::CannotRead)?);
                let (mut a, mut b, mut place) = (null_mut(), null_mut(), null_mut::<u8>());
                let object = taken(new(&mut a), a)?;
                let piece = taken(memory(bytes.len() as u32, &mut b), b)?;
                fine(call!(piece.0, 3, (*mut *mut u8, *mut u32, *mut u32) -> i32, &mut place, null_mut(), null_mut()))?;
                place.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
                call!(piece.0, 4, () -> i32,);
                fine(call!(piece.0, 6, (u32) -> i32, bytes.len() as u32))?;
                fine(call!(object.0, 42, (Object) -> i32, piece.0))?;
                fine(call!(object.0, 36, (i64) -> i32, at))?;
                fine(call!(object.0, 38, (i64) -> i32, long))?;
                Ok(Sample { object, at })
            }
        };
        let writer = Writer::new(to, BOX_MP4)?;
        let picture = |minor| -> Is<Shared> {
            let f = form(PICTURES, minor)?;
            f.set_two(&SIZE, size)?;
            f.set_two(&RATE, (25, 1))?;
            f.set_two(&SQUARE, (1, 1))?;
            f.set(&LACE, 2)?;
            Ok(f)
        };
        let new = picture(H264)?;
        new.set(&BITS, bits)?;
        new.set(&PROFILE, 100)?;
        new.set(&TURNED, turned * 90)?;
        let wishes = list()?;
        wishes.set(&BETWEEN, between)?;
        let seen = writer.stream(&new, &picture(NV12)?, Some(&wishes))?;
        let sound = form(HEARD, PCM)?;
        for (name, n) in [(DEPTH, 16), (CHANNELS, 2), (HERTZ, 44100), (BLOCK, 4), (BYTES, 176_400)] {
            sound.set(&name, n)?;
        }
        let heard = writer.stream(&best(AAC, &sound, 128_000)?, &sound, None)?;
        writer.begin()?;
        let (w, h) = (size.0 as usize, size.1 as usize);
        for n in 0..pictures {
            let mut dots = vec![128u8; w * h * 3 / 2];
            for y in 0..h / 2 {
                (0..w).for_each(|x| dots[y * w + x] = if n >> (x * 8 / w) & 1 == 1 { 210 } else { 40 });
            }
            if busy {
                // Little squares that are never the same, because these need the most room.
                let mut dice = n.wrapping_mul(2_654_435_761) | 1;
                for y in (h / 2..h).step_by(8) {
                    for x in (0..w).step_by(8) {
                        dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        for y in y..(y + 8).min(h) {
                            dots[y * w + x..][..8.min(w - x)].fill((dice >> 24) as u8);
                        }
                    }
                }
            }
            let at = i64::from(n) * 400_000;
            writer.put(seen, &sample(&dots, at, 400_000)?, 0)?;
            let loud = if n / 25 % 2 == 1 { 9000.0 } else { 0.0 };
            let tone: Vec<u8> = (0..1764u32).flat_map(|i| {
                let v = ((f64::from(n * 1764 + i) * 440.0 / 44100.0 * std::f64::consts::TAU).sin() * loud) as i16;
                [v.to_le_bytes(), v.to_le_bytes()].concat()
            }).collect();
            writer.put(heard, &sample(&tone, at, 400_000)?, 0)?;
        }
        writer.end()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Room(std::path::PathBuf);
    impl Room {
        fn new(name: &str) -> Room {
            let room = std::env::temp_dir().join(format!("speed films {name} {}", std::process::id()));
            let _ = std::fs::remove_dir_all(&room);
            std::fs::create_dir_all(&room).unwrap();
            Room(room)
        }
        fn at(&self, name: &str) -> Vec<u16> {
            self.0.join(name).to_string_lossy().encode_utf16().collect()
        }
    }
    impl Drop for Room {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const SECOND: u64 = 10_000_000;

    /// The numbers of the pictures that are seen, and when, and how loud each tenth of a second is.
    fn seen(path: &[u16]) -> (Vec<(i64, u32)>, Vec<f64>) {
        started(|| {
            let reader = Reader::open(path, true).unwrap();
            let mut pictures = Vec::new();
            if let Some(native) = reader.native(FIRST_PICTURES) {
                reader.choose(FIRST_PICTURES, true).unwrap();
                let (w, h) = even(size_of(&native));
                dots(&reader, NV12, (w, h)).unwrap();
                while let Some(s) = reader.next(FIRST_PICTURES).unwrap() {
                    let number = s.bytes(|b| (0..8).filter(|i| b[(h / 4 * w + (i * 2 + 1) * w / 16) as usize] > 125).map(|i| 1 << i).sum()).unwrap();
                    pictures.push((s.at, number));
                }
            }
            let reader = Reader::open(path, true).unwrap();
            let mut loud = Vec::new();
            if reader.native(FIRST_SOUND).is_some() {
                reader.choose(FIRST_SOUND, true).unwrap();
                let form = plain(&reader).unwrap();
                let step = (form.number(&BYTES).unwrap() / 10) as usize;
                let mut all = Vec::new();
                while let Some(s) = reader.next(FIRST_SOUND).unwrap() {
                    // Silence before the first sound is not in the file, only its time is.
                    if all.is_empty() {
                        all.resize((s.at.max(0) as usize / 1000 * step / 1000) & !3, 0);
                    }
                    s.bytes(|b| all.extend_from_slice(b)).unwrap();
                }
                loud = all.chunks(step & !3).map(|c| c.chunks_exact(2).map(|v| f64::from(i16::from_le_bytes([v[0], v[1]]).unsigned_abs())).sum::<f64>() / c.len() as f64 * 2.0).collect();
            }
            (pictures, loud)
        })
    }

    fn count(from: u32, to: u32) -> Vec<u32> {
        (from..to).collect()
    }

    /// About how long the silence and the tones are, in tenths of a second.
    fn tones(loud: &[f64]) -> Vec<(bool, usize)> {
        loud.chunk_by(|a, b| (*a > 2000.0) == (*b > 2000.0)).map(|c| (c[0] > 2000.0, c.len())).collect()
    }

    #[test]
    fn a_made_up_film_is_known() {
        let room = Room::new("known");
        let film = room.at("100% #1 ü.mp4");
        film_made_up(&film, (320, 240), 100, 400_000, 0, 0, false).unwrap();
        let about = film_about(&film).unwrap();
        assert_eq!((about.wide, about.high, about.sound, about.keeps, about.reads), (320, 240, true, true, true));
        assert!(about.long.abs_diff(4 * SECOND) < SECOND / 10 && (about.rate - 25.0).abs() < 0.1);
        let (pictures, loud) = seen(&film);
        assert_eq!(pictures.iter().map(|p| p.1).collect::<Vec<_>>(), count(0, 100));
        assert_eq!(tones(&loud)[..3], [(false, 10), (true, 10), (false, 10)]);
        let picture = started(|| film_picture(&film, 2 * SECOND, 160, false)).unwrap();
        assert_eq!((picture.width, picture.height), (160, 120));
        assert_eq!((0..8).filter(|i| picture.dots[(30 * 160 + i * 20 + 10) * 4] > 125).map(|i| 1 << i).sum::<u32>(), 50);
        std::fs::write(room.0.join("none.mp4"), b"no film at all").unwrap();
        assert_eq!(film_about(&room.at("none.mp4")), Err(FilmNo::CannotRead));
        assert!(film_about(&room.at("gone.mp4")).is_err());
    }

    #[test]
    fn a_piece_without_loss_and_an_exact_one() {
        let room = Room::new("cut");
        for between in [0, 1] {
            let film = room.at(&format!("film {between}.mp4"));
            film_made_up(&film, (320, 240), 250, 400_000, 0, between, false).unwrap();
            let start = film_start(&film, 5 * SECOND).unwrap();
            assert!(start < 5 * SECOND && start > SECOND, "{start}");
            // Pictures that are made out of others are seen a little later.
            let first = ((start - u64::from(between) * 400_000) / 400_000) as u32;
            for (name, shots, first) in [("same", Shots::Same, first), ("exact", Shots::New { wide: 320, high: 240, bits: 800_000 }, 125 - between)] {
                let to = room.at(&format!("{name} {between}.mp4"));
                film_make(&film, &to, &Recipe { part: Some((5 * SECOND, 8 * SECOND)), seen: shots, heard: Sound::Same }, &|_| true).unwrap();
                let (pictures, loud) = seen(&to);
                assert_eq!(pictures.iter().map(|p| p.1).collect::<Vec<_>>(), count(first, 200 - between), "{name} {between}");
                assert!(pictures[0].0 <= 400_000 && pictures.windows(2).all(|p| p[1].0 - p[0].0 == 400_000), "{name} {between}");
                // What is heard still belongs to what is seen: the tone starts with picture 175, a second after 150.
                let at = pictures.iter().find(|p| p.1 == 175).unwrap().0 as usize / 1_000_000;
                assert!(loud[at + 2] > 2000.0 && loud[at - 2] < 2000.0, "{name} {between}: {at} {loud:.0?}");
                assert_eq!(film_about(&to).unwrap().keeps, true);
            }
            // As it is written there already, it stays as it is.
            assert!(film_make(&film, &film, &Recipe { part: None, seen: Shots::Same, heard: Sound::Same }, &|_| true).is_err());
        }
    }

    #[test]
    fn a_film_that_was_held_upright() {
        let room = Room::new("held");
        for turned in 0..4 {
            let film = room.at(&format!("{turned}.mp4"));
            film_made_up(&film, (320, 240), 60, 400_000, turned, 0, false).unwrap();
            let size = if turned % 2 == 1 { (240, 320) } else { (320, 240) };
            for (name, shots) in [("same", Shots::Same), ("new", Shots::New { wide: size.0, high: size.1, bits: 400_000 })] {
                let to = room.at(&format!("{turned} {name}.mp4"));
                film_make(&film, &to, &Recipe { part: None, seen: shots, heard: Sound::New(96_000) }, &|_| true).unwrap();
                let about = film_about(&to).unwrap();
                assert_eq!((about.wide, about.high), size, "{turned} {name}");
                let picture = started(|| film_picture(&to, SECOND, 320, false)).unwrap();
                assert_eq!((picture.width, picture.height), size);
                // The bars lie on the side that was up. The gray half is opposite of them.
                let at = |x: u32, y: u32| picture.dots[((y * size.0 + x) * 4) as usize];
                let gray = [at(20, size.1 - 60), at(20, 20), at(20, 20), at(size.0 - 20, 20)][turned as usize];
                assert!((100..150).contains(&gray), "{turned} {name} {gray}");
            }
        }
    }

    #[test]
    fn smaller_and_stopped() {
        let room = Room::new("small");
        let film = room.at("film.mp4");
        film_made_up(&film, (640, 360), 250, 6_000_000, 0, 0, true).unwrap();
        let size = |name: &str| std::fs::metadata(room.0.join(name)).unwrap().len();
        println!("{}", size("film.mp4"));
        for bits in [200_000, 500_000, 1_500_000] {
            film_make(&film, &room.at(&format!("{bits}.mp4")), &Recipe { part: None, seen: Shots::New { wide: 320, high: 180, bits }, heard: Sound::New(96_000) }, &|_| true).unwrap();
            println!("{bits}: {} of {}", size(&format!("{bits}.mp4")), (bits + 96_000) / 8 * 10);
        }
        assert_eq!(film_make(&film, &room.at("stopped.mp4"), &Recipe { part: None, seen: Shots::Same, heard: Sound::Same }, &|part| part < 0.5), Err(FilmNo::Stopped));
    }

    #[test]
    fn only_its_sound() {
        let room = Room::new("sound");
        let film = room.at("film.mp4");
        film_made_up(&film, (320, 240), 100, 400_000, 0, 0, false).unwrap();
        film_make(&film, &room.at("film.mp3"), &Recipe { part: None, seen: Shots::Gone, heard: Sound::Mp3(192_000) }, &|_| true).unwrap();
        let about = film_about(&room.at("film.mp3")).unwrap();
        assert!(about.wide == 0 && about.sound && about.long.abs_diff(4 * SECOND) < SECOND / 10, "{about:?}");
        assert_eq!(tones(&seen(&room.at("film.mp3")).1)[..3], [(false, 10), (true, 10), (false, 10)]);
        // A piece of it, and from one song to another.
        film_make(&room.at("film.mp3"), &room.at("piece.mp3"), &Recipe { part: Some((SECOND, 2 * SECOND)), seen: Shots::Gone, heard: Sound::Mp3(128_000) }, &|_| true).unwrap();
        assert!(film_about(&room.at("piece.mp3")).unwrap().long.abs_diff(SECOND) < SECOND / 10);
    }
}
