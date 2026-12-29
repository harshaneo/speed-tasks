//! The test of the graphics card: gives it sums to do, checks every answer, and measures how fast they came.

use super::{Guid, Object, Shared};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

late! { "d3d11.dll":
    fn D3D11CreateDevice(card: Object, kind: u32, software: *mut c_void, flags: u32, levels: *const u32, count: u32, version: u32, device: *mut Object, level: *mut u32, context: *mut Object) -> i32, or -1;
}

late! { "d3dcompiler_47.dll":
    fn D3DCompile(text: *const u8, bytes: usize, name: *const u8, words: *const c_void, include: *const c_void, start: *const u8, target: *const u8, flags: u32, more: u32, code: *mut Object, errors: *mut Object) -> i32, or -1;
}

late! { "dxgi.dll":
    fn CreateDXGIFactory1(form: *const Guid, into: *mut Object) -> i32, or -1;
}

const WIDE: usize = 256 * 256;
const ROUNDS: u32 = 512;

/// Every one of the 65,536 places does the same kind of sum on numbers of its own. `Sums` is for speed: eight chains of
/// "times and plus" on four numbers at once. `Whole` is for truth: whole numbers have only one right answer on every card.
const PROGRAM: &str = r"
RWStructuredBuffer<uint> answers : register(u0);
[numthreads(256, 1, 1)]
void Sums(uint3 id : SV_DispatchThreadID) {
    float4 a = float4(id.x, id.x + 1, id.x + 2, id.x + 3) * 0.00001, b = a + 0.1, c = a + 0.2, d = a + 0.3;
    float4 e = a + 0.4, f = a + 0.5, g = a + 0.6, h = a + 0.7;
    const float4 m = 0.9999, p = 0.0001;
    [loop] for (uint n = 0; n < 512; n++) {
        a = mad(a, m, p); b = mad(b, m, p); c = mad(c, m, p); d = mad(d, m, p);
        e = mad(e, m, p); f = mad(f, m, p); g = mad(g, m, p); h = mad(h, m, p);
    }
    answers[id.x] = asuint(dot(a + b + c + d + e + f + g + h, 1));
}
[numthreads(256, 1, 1)]
void Whole(uint3 id : SV_DispatchThreadID) {
    uint x = id.x * 2654435761u + 1u;
    [loop] for (uint n = 0; n < 512; n++) { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x = x * 1664525u + 1013904223u; }
    answers[id.x] = x;
}
";

/// The same sum as `Whole`, done by the processor, to compare with.
fn right_answer(n: u32) -> u32 {
    let mut x = n.wrapping_mul(2_654_435_761).wrapping_add(1);
    for _ in 0..512 {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    }
    x
}

struct Graphics {
    device: Shared,
    context: Shared,
}

/// How a test of the graphics card went.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub card: String,
    /// Billions of sums a second, on numbers with a point.
    pub sums: f64,
    /// GB a second that it copies inside its own memory.
    pub memory: f64,
    /// Answers that were wrong. One is already too many.
    pub wrong: u64,
    pub checked: u64,
    /// Speed of each second, to see whether it had to slow down.
    pub seconds: Vec<f64>,
    /// The card stopped answering and Windows had to start it again.
    pub lost: bool,
}

/// The names of the cards, in the order Windows has them, without the one that is only software.
pub fn cards() -> Vec<String> {
    let mut names = Vec::new();
    each_card(|_, name| {
        names.push(name);
        false
    });
    names
}

fn each_card(mut each: impl FnMut(Shared, String) -> bool) {
    const I_FACTORY: Guid = Guid::new("770aae78-f26f-4dba-a829-253c83d1b387");
    // SAFETY: slots and forms are as documented. The description is 312 bytes and starts with the name.
    unsafe {
        let mut factory = null_mut();
        let Some(factory) = Shared::take(CreateDXGIFactory1(&I_FACTORY, &mut factory), factory) else { return };
        for n in 0..16u32 {
            let mut card = null_mut();
            let Some(card) = Shared::take(call!(factory.0, 12, (u32, *mut Object) -> i32, n, &mut card), card) else { break };
            let mut about = [0u32; 78];
            if call!(card.0, 10, (*mut u32) -> i32, about.as_mut_ptr()) < 0 {
                continue;
            }
            const SOFTWARE: u32 = 2;
            if about[76] & SOFTWARE != 0 {
                continue;
            }
            let name = super::text_in(std::slice::from_raw_parts(about.as_ptr().cast::<u16>(), 128)).trim().to_string();
            if each(card, name) {
                return;
            }
        }
    }
}

#[repr(C)]
struct Buffer {
    bytes: u32,
    usage: u32,
    bind: u32,
    cpu: u32,
    more: u32,
    stride: u32,
}

impl Graphics {
    fn new(card: &Shared) -> Option<Graphics> {
        let (mut device, mut context, level) = (null_mut(), null_mut(), 0xB000u32);
        // SAFETY: as documented: with a card of our own the kind has to be 0.
        unsafe {
            let result = D3D11CreateDevice(card.0, 0, null_mut(), 0, &level, 1, 7, &mut device, null_mut(), &mut context);
            Some(Graphics { device: Shared::take(result, device)?, context: Shared::take(result, context)? })
        }
    }

    fn program(&self, start: &std::ffi::CStr) -> Option<Shared> {
        let (mut code, mut errors, mut program) = (null_mut(), null_mut(), null_mut());
        // SAFETY: the text is passed with its length and the names end in 0. The code is copied before it is given back.
        unsafe {
            let result = D3DCompile(PROGRAM.as_ptr(), PROGRAM.len(), null(), null(), null(), start.as_ptr().cast(), c"cs_5_0".as_ptr().cast(), 1 << 15, 0, &mut code, &mut errors);
            drop(Shared::take(0, errors));
            let code = Shared::take(result, code)?;
            let at = call!(code.0, 3, () -> *const c_void,);
            let bytes = call!(code.0, 4, () -> usize,);
            let result = call!(self.device.0, 18, (*const c_void, usize, Object, *mut Object) -> i32, at, bytes, null_mut(), &mut program);
            Shared::take(result, program)
        }
    }

    fn buffer(&self, bytes: usize, to_read: bool) -> Option<Shared> {
        let about = Buffer { bytes: bytes as u32, usage: if to_read { 3 } else { 0 }, bind: if to_read { 0 } else { 0x80 }, cpu: if to_read { 0x20000 } else { 0 }, more: if to_read { 0 } else { 0x40 }, stride: if to_read { 0 } else { 4 } };
        let mut buffer = null_mut();
        // SAFETY: the description lives through the call, and nothing means that it starts without content.
        let result = unsafe { call!(self.device.0, 3, (*const Buffer, *const c_void, *mut Object) -> i32, &about, null(), &mut buffer) };
        Shared::take(result, buffer)
    }

    /// Waits until the card has done all it was given. False if it does not answer any more.
    fn finish(&self) -> bool {
        let (about, mut event) = ([0u32, 0], null_mut());
        // SAFETY: kind 0 is "is it done", and the answer is four bytes.
        unsafe {
            let Some(event) = Shared::take(call!(self.device.0, 24, (*const [u32; 2], *mut Object) -> i32, &about, &mut event), event) else { return false };
            call!(self.context.0, 28, (Object), event.0);
            call!(self.context.0, 111, (),);
            let since = Instant::now();
            loop {
                let mut done = 0i32;
                match call!(self.context.0, 29, (Object, *mut i32, u32, u32) -> i32, event.0, &mut done, 4, 0) {
                    0 if done != 0 => return true,
                    0 | 1 if since.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_micros(200)),
                    _ => return false,
                }
            }
        }
    }

    /// Runs a program so many times over all places.
    fn run(&self, program: &Shared, view: &Shared, times: u32) {
        // SAFETY: as documented. The view and the program live through it.
        unsafe {
            call!(self.context.0, 69, (Object, *const Object, u32), program.0, null(), 0);
            call!(self.context.0, 68, (u32, u32, *const Object, *const u32), 0, 1, &view.0, null());
            for _ in 0..times {
                call!(self.context.0, 41, (u32, u32, u32), (WIDE / 256) as u32, 1, 1);
            }
        }
    }

    fn copy(&self, to: &Shared, from: &Shared) {
        // SAFETY: both are buffers of the same size.
        unsafe { call!(self.context.0, 47, (Object, Object), to.0, from.0) };
    }

    fn read(&self, buffer: &Shared) -> Option<Vec<u32>> {
        #[repr(C)]
        struct Mapped(*const u32, u32, u32);
        let mut at = Mapped(null(), 0, 0);
        // SAFETY: the buffer was made to be read and has this size. It is given back right after.
        unsafe {
            if call!(self.context.0, 14, (Object, u32, u32, u32, *mut Mapped) -> i32, buffer.0, 0, 1, 0, &mut at) < 0 || at.0.is_null() {
                return None;
            }
            let all = std::slice::from_raw_parts(at.0, WIDE).to_vec();
            call!(self.context.0, 15, (Object, u32), buffer.0, 0);
            Some(all)
        }
    }
}

/// Tests the card with this name, or the first one. `goes_on` hears the speed of each second and may end it by saying no.
pub fn test(card: Option<&str>, time: Duration, mut goes_on: impl FnMut(f64) -> bool) -> Option<Drawn> {
    let mut chosen = None;
    each_card(|one, name| {
        if card.is_none_or(|c| c == name) {
            chosen = Some((one, name));
        }
        chosen.is_some()
    });
    let (card, name) = chosen?;
    let g = Graphics::new(&card)?;
    let (sums, whole) = (g.program(c"Sums")?, g.program(c"Whole")?);
    let (answers, to_read) = (g.buffer(WIDE * 4, false)?, g.buffer(WIDE * 4, true)?);
    let mut view = null_mut();
    // SAFETY: nothing means a view of all of it.
    let view = unsafe { Shared::take(call!(g.device.0, 8, (Object, *const c_void, *mut Object) -> i32, answers.0, null(), &mut view), view)? };
    let right: Vec<u32> = (0..WIDE as u32).map(right_answer).collect();
    let mut drawn = Drawn { card: name, ..Drawn::default() };

    // First find out how much it does in 20 ms, so that the screen never waits long for the card.
    let mut times = 1;
    loop {
        let since = Instant::now();
        g.run(&sums, &view, times);
        if !g.finish() {
            drawn.lost = true;
            return Some(drawn);
        }
        if since.elapsed() > Duration::from_millis(20) || times >= 4096 {
            break;
        }
        times *= 2;
    }
    const SUMS_EACH: f64 = (WIDE as f64) * ROUNDS as f64 * 8.0 * 4.0 * 2.0;
    let begin = Instant::now();
    while begin.elapsed() < time {
        let (second, mut count, mut busy) = (Instant::now(), 0u64, Duration::ZERO);
        while second.elapsed() < Duration::from_secs(1) {
            let since = Instant::now();
            g.run(&sums, &view, times);
            if !g.finish() {
                drawn.lost = true;
                return Some(drawn);
            }
            busy += since.elapsed();
            count += times as u64;
        }
        // Once a second the truth is checked.
        g.run(&whole, &view, 1);
        g.copy(&to_read, &answers);
        let Some(said) = g.read(&to_read) else {
            drawn.lost = true;
            return Some(drawn);
        };
        drawn.checked += WIDE as u64;
        drawn.wrong += said.iter().zip(&right).filter(|(a, b)| a != b).count() as u64;
        let speed = count as f64 * SUMS_EACH / busy.as_secs_f64() / 1e9;
        drawn.seconds.push(speed);
        if !goes_on(speed) {
            break;
        }
    }
    drawn.sums = drawn.seconds.iter().sum::<f64>() / drawn.seconds.len().max(1) as f64;

    const BLOCK: usize = 64 << 20;
    if let (Some(a), Some(b)) = (g.buffer(BLOCK, false), g.buffer(BLOCK, false)) {
        g.copy(&a, &b);
        g.finish();
        let (since, mut count) = (Instant::now(), 0);
        while since.elapsed() < Duration::from_millis(700) {
            for _ in 0..8 {
                g.copy(&a, &b);
            }
            if !g.finish() {
                drawn.lost = true;
                break;
            }
            count += 8;
        }
        // Each copy reads once and writes once.
        drawn.memory = (count * BLOCK * 2) as f64 / since.elapsed().as_secs_f64() / 1e9;
    }
    Some(drawn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_test() {
        println!("{:?}", cards());
        let drawn = test(None, Duration::from_secs(2), |_| true);
        println!("{drawn:?}");
        if let Some(d) = drawn {
            assert!(d.wrong == 0 && !d.lost && d.checked > 0 && d.sums > 1.0 && d.memory > 0.1);
        }
        assert_eq!(test(Some("no such card"), Duration::from_secs(1), |_| true), None);
    }
}
