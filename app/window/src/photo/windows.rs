//! Turning a picture of any kind that Windows can read into another kind. Line by line, so that a big photo does not
//! have to stand in memory twice. The right side goes up, and the colours stay what they were.

use super::*;
use crate::{Made, Seen, Shape};

const FACTORY: Guid = Guid(0xCACAF262, 0x9370, 0x4615, [0xA1, 0x3B, 0x9F, 0x55, 0x39, 0xDA, 0x4C, 0x0A]);
const I_FACTORY: Guid = Guid(0xEC5EC8A9, 0xC395, 0x4314, [0x9C, 0x77, 0x54, 0xD7, 0xA9, 0x35, 0xFF, 0x70]);
const JPG: Guid = Guid(0x19E4A5AA, 0x5662, 0x4FC5, [0xA0, 0xC0, 0x17, 0x58, 0x02, 0x8E, 0x10, 0x57]);
const PNG: Guid = Guid(0x1B7CFAF4, 0x713F, 0x473C, [0xBB, 0xCD, 0x61, 0x37, 0x42, 0x5F, 0xAE, 0xAF]);

/// What can give fewer dots from the start.
const STRAIGHT: Guid = Guid(0x3B16811B, 0x6A43, 0x4EC9, [0xB7, 0x13, 0x3D, 0x5A, 0x0C, 0x13, 0xB9, 0x40]);

/// The simple ways to write down dots, all but the last number of them.
const fn dots(last: u8) -> Guid {
    Guid(0x6FDDC324, 0x4E03, 0x4BFE, [0xB1, 0x85, 0x3D, 0x77, 0x76, 0x8D, 0xC9, last])
}
const GRAY: Guid = dots(0x08);
const BGR: Guid = dots(0x0C);
const BGRA: Guid = dots(0x0F);
/// The same, with the colours already mixed with how solid they are. That is what goes on the screen.
const MIXED: Guid = dots(0x10);
/// Those that cannot be seen through: black and white, grays, and colours with nothing beside them.
const SOLID: [u8; 9] = [0x05, 0x06, 0x07, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E];
/// Four inks, for printing.
const INKS: Guid = dots(0x1C);

/// So many lines are worked on at once.
const LINES: u32 = 64;
/// About 400 megapixels. More is no photo.
const MOST: u64 = 400_000_000;
/// Makes pictures smaller, dot by dot, with all of the dots counting.
const EVENLY: u32 = 3;
/// JPEG loses a little. At this, nobody sees it.
const GOOD: f32 = 0.93;

#[repr(C)]
struct Setting {
    kind: u32,
    value: u16,
    form: u16,
    hint: u32,
    name: *const u16,
    class: Guid,
}

#[repr(C)]
struct Value {
    kind: u16,
    rest: [u16; 3],
    number: f32,
    more: [u32; 3],
}

/// What is known of a picture before its dots are read.
struct Open {
    factory: Shared,
    frame: Shared,
    wide: u32,
    high: u32,
    /// So many pictures are in the file.
    pages: u32,
    form: Guid,
    /// The colours it means, if they are not the usual ones.
    colours: Option<(Shared, Vec<u8>)>,
}

/// # Safety
/// COM has to be started on this thread.
unsafe fn open(file: &[u8], page: u32) -> Option<Open> {
    // SAFETY: slots and forms as documented. The stream only reads, and `file` lives longer than everything made here.
    unsafe {
        let mut object = null_mut();
        let factory = Shared::take(CoCreateInstance(&FACTORY, null_mut(), 1, &I_FACTORY, &mut object), object)?;
        let mut object = null_mut();
        let stream = Shared::take(call!(factory.0, 14, (*mut Object) -> i32, &mut object), object)?;
        if call!(stream.0, 16, (*const u8, u32) -> i32, file.as_ptr(), u32::try_from(file.len()).ok()?) < 0 {
            return None;
        }
        let mut object = null_mut();
        let decoder = Shared::take(call!(factory.0, 4, (Object, *const Guid, u32, *mut Object) -> i32, stream.0, null(), 0, &mut object), object)?;
        let mut object = null_mut();
        let frame = Shared::take(call!(decoder.0, 13, (u32, *mut Object) -> i32, page, &mut object), object)?;
        let mut pages = 1;
        call!(decoder.0, 12, (*mut u32) -> i32, &mut pages);
        let (mut wide, mut high, mut form) = (0, 0, BGR);
        if call!(frame.0, 3, (*mut u32, *mut u32) -> i32, &mut wide, &mut high) < 0 || call!(frame.0, 4, (*mut Guid) -> i32, &mut form) < 0 {
            return None;
        }
        if wide == 0 || high == 0 || u64::from(wide) * u64::from(high) > MOST {
            return None;
        }
        let colours = colours_of(&factory, &frame);
        Some(Open { factory, frame, wide, high, pages, form, colours })
    }
}

/// The list that says which colours are meant. Only one for red, green and blue: another one would not fit what is written.
///
/// # Safety
/// Both are alive.
unsafe fn colours_of(factory: &Shared, frame: &Shared) -> Option<(Shared, Vec<u8>)> {
    // SAFETY: slots and forms as documented, and every space has its true length.
    unsafe {
        let mut count = 0;
        if call!(frame.0, 9, (u32, *mut Object, *mut u32) -> i32, 0, null_mut(), &mut count) < 0 || !(1..=8).contains(&count) {
            return None;
        }
        let mut all = Vec::new();
        for _ in 0..count {
            let mut object = null_mut();
            all.push(Shared::take(call!(factory.0, 15, (*mut Object) -> i32, &mut object), object)?);
        }
        let mut places: Vec<Object> = all.iter().map(|c| c.0).collect();
        if call!(frame.0, 9, (u32, *mut Object, *mut u32) -> i32, count, places.as_mut_ptr(), &mut count) < 0 {
            return None;
        }
        all.into_iter().find_map(|one| {
            let mut long = 0;
            if call!(one.0, 7, (u32, *mut u8, *mut u32) -> i32, 0, null_mut(), &mut long) < 0 || !(128..1 << 24).contains(&long) {
                return None;
            }
            let mut bytes = vec![0u8; long as usize];
            let fine = call!(one.0, 7, (u32, *mut u8, *mut u32) -> i32, long, bytes.as_mut_ptr(), &mut long) >= 0;
            (fine && &bytes[16..20] == b"RGB ").then_some((one, bytes))
        })
    }
}

fn started<T>(work: impl FnOnce() -> T) -> T {
    // SAFETY: may be called as often as one likes. It is given back only if it worked.
    let begun = unsafe { CoInitializeEx(null_mut(), 0) } >= 0;
    let done = work();
    if begun {
        // SAFETY: once for each start, and everything that was made is gone by now.
        unsafe { CoUninitialize() };
    }
    done
}

/// For work with many pictures on this thread. What Windows reads them with stays loaded until it is over, and is not
/// fetched again for every single one, which takes longer than most pictures.
pub fn many_pictures<T>(work: impl FnOnce() -> T) -> T {
    started(work)
}

/// How big a picture is as it is written, and the colours it means. None if Windows cannot read this kind.
pub fn picture_about(file: &[u8]) -> Option<Made> {
    // SAFETY: COM is started.
    started(|| unsafe { open(file, 0) }.map(|o| Made { pages: o.pages, bytes: Vec::new(), wide: o.wide, high: o.high, colours: o.colours.map(|c| c.1).unwrap_or_default() }))
}

/// The same picture as another kind of file. `up` is which side is up, as cameras count it from 1 to 8, and is put
/// right. `page` is which one of them, if there are more in it. None if Windows cannot read it, or if `go_on` said no.
pub fn picture_as(file: &[u8], page: u32, shape: Shape, up: u16, go_on: &dyn Fn() -> bool) -> Option<Made> {
    // SAFETY: COM is started.
    started(|| unsafe { made(file, page, shape, up, (u32::MAX, GOOD), go_on) })
}

/// The same photo as a smaller JPEG. Its longer side is no longer than `most`, and `good` is how little gets lost, up to 1.
pub fn picture_small(file: &[u8], up: u16, most: u32, good: f32, go_on: &dyn Fn() -> bool) -> Option<Made> {
    // SAFETY: COM is started.
    started(|| unsafe { made(file, 0, Shape::Jpg, up, (most, good), go_on) })
}

/// The same photo with an eighth, a quarter or half of its dots each way, read like that from the start. That is many
/// times faster than to read all of them first, and only a JPEG can do it. None if it cannot.
///
/// # Safety
/// COM has to be started on this thread.
unsafe fn fewer(open: &Open, most: u32) -> Option<(Shared, u32, u32)> {
    if open.form != BGR {
        return None;
    }
    // SAFETY: slots and forms as documented. The space for the dots has its true length, and the picture made from it
    // keeps a copy of its own.
    unsafe {
        let mut object = null_mut();
        let straight = Shared::take(call!(open.frame.0, 0, (*const Guid, *mut Object) -> i32, &STRAIGHT, &mut object), object)?;
        // Some more dots than asked for, so that the last step still has something to even out.
        let part = [8, 4, 2].into_iter().find(|part| open.wide.max(open.high) / part >= most + most / 2)?;
        let (mut wide, mut high) = (open.wide.div_ceil(part), open.high.div_ceil(part));
        if call!(straight.0, 4, (*mut u32, *mut u32) -> i32, &mut wide, &mut high) < 0 || wide.max(high) < most || wide >= open.wide || high == 0 || wide == 0 {
            return None;
        }
        let mut form = BGR;
        if call!(straight.0, 5, (*mut Guid) -> i32, &mut form) < 0 || form != BGR {
            return None;
        }
        let line = (wide * 3).next_multiple_of(4);
        let mut dots = vec![0u8; line as usize * high as usize];
        let long = u32::try_from(dots.len()).ok()?;
        if call!(straight.0, 3, (*const [i32; 4], u32, u32, *const Guid, u32, u32, u32, *mut u8) -> i32, null(), wide, high, &form, 0, line, long, dots.as_mut_ptr()) < 0 {
            return None;
        }
        let mut object = null_mut();
        let made = call!(open.factory.0, 20, (u32, u32, *const Guid, u32, u32, *const u8, *mut Object) -> i32, wide, high, &BGR, line, long, dots.as_ptr(), &mut object);
        Some((Shared::take(made, object)?, wide, high))
    }
}

/// The dots of a photo, its right side up, to count them. Its longer side is no longer than `most`.
pub fn picture_seen(file: &[u8], up: u16, most: u32) -> Option<Seen> {
    // SAFETY: COM is started, and the space for the dots has its true length.
    started(|| unsafe {
        let mut open = open(file, 0)?;
        let whole = (open.wide, open.high);
        // Only for a small look: how sharp it is has to be told from all of its dots.
        if most <= 400 && let Some(less) = fewer(&open, most) {
            (open.frame, open.wide, open.high) = less;
        }
        let (source, wide, high) = readied(&open, &BGR, up, most)?;
        let line = (wide * 3).next_multiple_of(4);
        let mut dots = vec![0u8; line as usize * high as usize];
        let long = u32::try_from(dots.len()).ok()?;
        if call!(source.0, 7, (*const [i32; 4], u32, u32, *mut u8) -> i32, null(), line, long, dots.as_mut_ptr()) < 0 {
            return None;
        }
        // Without the empty end of each line.
        if line != wide * 3 {
            for y in 1..high as usize {
                dots.copy_within(y * line as usize..y * line as usize + wide as usize * 3, y * wide as usize * 3);
            }
            dots.truncate(wide as usize * high as usize * 3);
        }
        Some(Seen { wide, high, full: if up >= 5 { (whole.1, whole.0) } else { whole }, dots })
    })
}

/// The dots of a photo for the screen, its right side up. Its longer side is no longer than `most`. Nothing is written
/// anywhere for this.
pub(crate) fn picture_dots(file: &[u8], up: u16, most: u32) -> Option<Picture> {
    // SAFETY: COM is started, and the space for the dots has its true length.
    started(|| unsafe {
        let open = open(file, 0)?;
        let (source, width, height) = readied(&open, &MIXED, up, most)?;
        let mut dots = vec![0u8; width as usize * height as usize * 4];
        let long = u32::try_from(dots.len()).ok()?;
        let fine = call!(source.0, 7, (*const [i32; 4], u32, u32, *mut u8) -> i32, null(), width * 4, long, dots.as_mut_ptr()) >= 0;
        fine.then(|| Picture { id: NEXT.fetch_add(1, Relaxed), width, height, dots })
    })
}

/// A picture with its dots written down like this, no longer than `most`, and its right side up. Gives how wide and high
/// it is then.
///
/// # Safety
/// COM has to be started on this thread.
unsafe fn readied(open: &Open, from: &Guid, up: u16, most: u32) -> Option<(Shared, u32, u32)> {
    let &Open { ref factory, ref frame, wide, high, form, .. } = open;
    // SAFETY: slots and forms as documented. Everything holds on to what it reads from.
    unsafe {
        let mut source = frame.again();
        if form != *from {
            let mut object = null_mut();
            let turner = Shared::take(call!(factory.0, 10, (*mut Object) -> i32, &mut object), object)?;
            if call!(turner.0, 8, (Object, *const Guid, u32, Object, f64, u32) -> i32, source.0, from, 0, null_mut(), 0.0, 0) < 0 {
                return None;
            }
            source = turner;
        }
        let mut size = (wide, high);
        if wide.max(high) > most {
            let less = |n: u32| ((u64::from(n) * u64::from(most) + u64::from(wide.max(high)) / 2) / u64::from(wide.max(high))).max(1) as u32;
            size = (less(wide), less(high));
            let mut object = null_mut();
            let scaler = Shared::take(call!(factory.0, 11, (*mut Object) -> i32, &mut object), object)?;
            if call!(scaler.0, 8, (Object, u32, u32, u32) -> i32, source.0, size.0, size.1, EVENLY) < 0 {
                return None;
            }
            source = scaler;
        }
        let (wide, high) = size;
        // Turned to the right by quarters, after it was flipped from left to right.
        let way = [0, 8, 2, 8 | 2, 8 | 3, 1, 8 | 1, 3][usize::from(up.clamp(1, 8)) - 1];
        if way != 0 {
            // Line by line it would start again from the top for every line, so the dots are fetched first.
            let mut object = null_mut();
            let whole = Shared::take(call!(factory.0, 18, (Object, u32, *mut Object) -> i32, source.0, 2, &mut object), object)?;
            let mut object = null_mut();
            let turner = Shared::take(call!(factory.0, 13, (*mut Object) -> i32, &mut object), object)?;
            if call!(turner.0, 8, (Object, u32) -> i32, whole.0, way) < 0 {
                return None;
            }
            source = turner;
        }
        Some(if up >= 5 { (source, high, wide) } else { (source, wide, high) })
    }
}

/// # Safety
/// COM has to be started on this thread.
unsafe fn made(file: &[u8], page: u32, shape: Shape, up: u16, (most, good): (u32, f32), go_on: &dyn Fn() -> bool) -> Option<Made> {
    // SAFETY: slots and forms as documented. Everything is held until its last use, and all spaces have their true length.
    unsafe {
        let open = open(file, page)?;
        let form = open.form;
        let solid = form == INKS || SOLID.iter().any(|&s| form == dots(s));
        // How it is read, how it is written, and how many bytes a dot has in each.
        let (from, to) = match shape {
            _ if form == GRAY => (GRAY, GRAY),
            Shape::Png if !solid => (BGRA, BGRA),
            _ if solid => (BGR, BGR),
            _ => (BGRA, BGR),
        };
        let bytes = |g: &Guid| if *g == GRAY { 1 } else if *g == BGR { 3 } else { 4 };
        let (each, out) = (bytes(&from), bytes(&to));
        let (source, wide, high) = readied(&open, &from, up, most)?;

        let memory: unsafe extern "system" fn(*const u8, u32) -> Object = transmute(function("shlwapi.dll", c"SHCreateMemStream")?);
        let into = Shared::take(0, memory(null(), 0))?;
        let mut object = null_mut();
        let kind = if shape == Shape::Jpg { JPG } else { PNG };
        let encoder = Shared::take(call!(open.factory.0, 8, (*const Guid, *const Guid, *mut Object) -> i32, &kind, null(), &mut object), object)?;
        if call!(encoder.0, 3, (Object, u32) -> i32, into.0, 2) < 0 {
            return None;
        }
        let (mut object, mut bag) = (null_mut(), null_mut());
        let page = Shared::take(call!(encoder.0, 10, (*mut Object, *mut Object) -> i32, &mut object, &mut bag), object)?;
        let bag = Shared::take(0, bag);
        if let (Some(bag), Shape::Jpg) = (&bag, shape) {
            let name = ended("ImageQuality");
            let setting = Setting { kind: 0, value: 4, form: 0, hint: 0, name: name.as_ptr(), class: Guid(0, 0, 0, [0; 8]) };
            let value = Value { kind: 4, rest: [0; 3], number: good, more: [0; 3] };
            call!(bag.0, 4, (u32, *const Setting, *const Value) -> i32, 1, &setting, &value);
        }
        let mut wish = to;
        let fine = call!(page.0, 3, (Object) -> i32, bag.as_ref().map_or(null_mut(), |b| b.0)) >= 0
            && call!(page.0, 4, (u32, u32) -> i32, wide, high) >= 0
            && call!(page.0, 6, (*mut Guid) -> i32, &mut wish) >= 0;
        if !fine || wish != to {
            return None;
        }
        let (pages, colours) = (open.pages, open.colours);
        let colours = colours.filter(|_| to != GRAY && form != INKS);
        if let Some((list, _)) = &colours {
            // Without it the picture is still right on most screens, so a no does not matter.
            call!(page.0, 7, (u32, *const Object) -> i32, 1, &list.0);
        }
        let (line, long) = (wide * each, wide * out);
        let (mut read, mut write) = (vec![0u8; (line * LINES) as usize], vec![0u8; (long * LINES) as usize]);
        let mut y = 0;
        while y < high {
            if !go_on() {
                return None;
            }
            let lines = LINES.min(high - y);
            let part = [0, y as i32, wide as i32, lines as i32];
            if call!(source.0, 7, (*const [i32; 4], u32, u32, *mut u8) -> i32, &part, line, line * lines, read.as_mut_ptr()) < 0 {
                return None;
            }
            let ready = if each == out {
                &read
            } else {
                // What can be seen through lies on white paper now.
                for (dot, onto) in read.chunks_exact(4).zip(write.chunks_exact_mut(3)) {
                    let solid = u32::from(dot[3]);
                    (0..3).for_each(|n| onto[n] = ((u32::from(dot[n]) * solid + 255 * (255 - solid) + 127) / 255) as u8);
                }
                &write
            };
            if call!(page.0, 10, (u32, u32, u32, *const u8) -> i32, lines, long, long * lines, ready.as_ptr()) < 0 {
                return None;
            }
            y += lines;
        }
        if call!(page.0, 12, () -> i32,) < 0 || call!(encoder.0, 11, () -> i32,) < 0 {
            return None;
        }
        let mut long = 0u64;
        if call!(into.0, 5, (i64, u32, *mut u64) -> i32, 0, 2, &mut long) < 0 || call!(into.0, 5, (i64, u32, *mut u64) -> i32, 0, 0, null_mut()) < 0 {
            return None;
        }
        let mut bytes = vec![0u8; usize::try_from(long).ok()?];
        let mut have = 0;
        while have < bytes.len() {
            let mut got = 0u32;
            let most = (bytes.len() - have).min(1 << 24) as u32;
            if call!(into.0, 3, (*mut u8, u32, *mut u32) -> i32, bytes[have..].as_mut_ptr(), most, &mut got) < 0 || got == 0 {
                return None;
            }
            have += got as usize;
        }
        Some(Made { bytes, wide, high, pages, colours: colours.map(|c| c.1).unwrap_or_default() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHOTO: &[u8] = include_bytes!("../facts/made-up.jpg");

    /// The dots of a picture, as blue, green and red.
    fn seen(file: &[u8]) -> (u32, u32, Vec<u8>) {
        started(|| {
            // SAFETY: as above.
            unsafe {
                let o = open(file, 0).unwrap();
                let mut object = null_mut();
                let turner = Shared::take(call!(o.factory.0, 10, (*mut Object) -> i32, &mut object), object).unwrap();
                assert!(call!(turner.0, 8, (Object, *const Guid, u32, Object, f64, u32) -> i32, o.frame.0, &BGRA, 0, null_mut(), 0.0, 0) >= 0);
                let mut dots = vec![0; (o.wide * o.high * 4) as usize];
                assert!(call!(turner.0, 7, (*const [i32; 4], u32, u32, *mut u8) -> i32, null(), o.wide * 4, dots.len() as u32, dots.as_mut_ptr()) >= 0);
                (o.wide, o.high, dots)
            }
        })
    }

    #[test]
    fn it_becomes_another_kind_and_the_right_side_goes_up() {
        let (wide, high, before) = seen(PHOTO);
        let png = picture_as(PHOTO, 0, Shape::Png, 1, &|| true).unwrap();
        assert_eq!((png.wide, png.high, seen(&png.bytes).2 == before), (wide, high, true), "a PNG has every dot as it was");
        assert!(picture_as(&png.bytes, 0, Shape::Jpg, 1, &|| true).unwrap().bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
        let at = |dots: &[u8], w: u32, x: u32, y: u32| dots[((y * w + x) * 4) as usize..][..4].to_vec();
        // Where the dot in the top left corner goes, for each way a camera can be held.
        for (up, corner) in [(2, (wide - 1, 0)), (3, (wide - 1, high - 1)), (4, (0, high - 1)), (5, (0, 0)), (6, (high - 1, 0)), (7, (high - 1, wide - 1)), (8, (0, wide - 1))] {
            let turned = picture_as(PHOTO, 0, Shape::Png, up, &|| true).unwrap();
            let (w, h, after) = seen(&turned.bytes);
            assert_eq!((w, h), if up >= 5 { (high, wide) } else { (wide, high) });
            assert_eq!(at(&after, w, corner.0, corner.1), at(&before, wide, 0, 0), "{up}");
            // And the one beside it, so that a quarter is not taken for a mirror.
            let beside = match up { 2 | 3 => (corner.0 - 1, corner.1), 4 => (corner.0 + 1, corner.1), 5 | 6 => (corner.0, corner.1 + 1), _ => (corner.0, corner.1 - 1) };
            assert_eq!(at(&after, w, beside.0, beside.1), at(&before, wide, 1, 0), "{up}");
        }
        let small = picture_small(PHOTO, 6, wide.max(high) / 2, 0.8, &|| true).unwrap();
        assert_eq!((small.wide.max(small.high), small.wide < small.high), (wide.max(high) / 2, wide > high));
        assert!(small.bytes.len() < PHOTO.len() && seen(&small.bytes).0 == small.wide);
        // For the screen: small, its right side up, and nothing to see through.
        let shown = picture_dots(PHOTO, 6, wide.max(high) / 2).unwrap();
        assert_eq!((shown.width, shown.height), (small.wide, small.high));
        assert!(shown.dots.len() == (small.wide * small.high * 4) as usize && shown.dots.iter().skip(3).step_by(4).all(|&solid| solid == 255));
        assert!(picture_dots(PHOTO, 1, u32::MAX).unwrap().dots == before && picture_dots(b"no picture", 1, 96).is_none());
        assert!(picture_as(PHOTO, 0, Shape::Png, 1, &|| false).is_none());
        assert!(picture_as(b"no picture at all", 0, Shape::Png, 1, &|| true).is_none());
    }
}
