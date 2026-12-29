//! Only in test builds: shows pictures at a speed that we know, and lets the counter count them. Needs administrator rights.

use super::*;
use crate::windows::{Object, Shared};
use std::ptr::null_mut;
use std::time::{Duration, Instant};

#[link(name = "user32")]
unsafe extern "system" {
    fn CreateWindowExW(more: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Handle, menu: Handle, instance: Handle, data: *const c_void) -> Handle;
    fn DestroyWindow(window: Handle) -> i32;
    fn PeekMessageW(message: *mut [usize; 6], window: Handle, from: u32, to: u32, how: u32) -> i32;
    fn DispatchMessageW(message: *const [usize; 6]) -> isize;
    fn GetDC(window: Handle) -> Handle;
    fn ReleaseDC(window: Handle, dc: Handle) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn ChoosePixelFormat(dc: Handle, about: *const [u8; 40]) -> i32;
    fn SetPixelFormat(dc: Handle, which: i32, about: *const [u8; 40]) -> i32;
    fn SwapBuffers(dc: Handle) -> i32;
}

late! { "d3d11.dll":
    fn D3D11CreateDeviceAndSwapChain(card: Object, kind: u32, software: *mut c_void, flags: u32, levels: *const u32, count: u32, version: u32, about: *const Chain, chain: *mut Object, device: *mut Object, level: *mut u32, context: *mut Object) -> i32, or -1;
}

late! { "d3d9.dll":
    fn Direct3DCreate9(version: u32) -> Object, or null_mut();
}

late! { "opengl32.dll":
    fn wglCreateContext(dc: Handle) -> Handle, or null_mut();
    fn wglMakeCurrent(dc: Handle, context: Handle) -> i32, or 0;
    fn wglDeleteContext(context: Handle) -> i32, or 0;
}

#[repr(C)]
struct Chain {
    buffer: [u32; 7],
    sample: [u32; 2],
    usage: u32,
    count: u32,
    window: Handle,
    windowed: u32,
    swap: u32,
    flags: u32,
}

#[repr(C)]
struct Nine {
    buffer: [u32; 7],
    window: Handle,
    rest: [u32; 6],
}

const _: () = assert!(size_of::<Chain>() == 72 && size_of::<Nine>() == 64);

/// The way that a picture takes to the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// DirectX 11 and 12, new windows.
    Flip,
    /// DirectX 11, older windows.
    Copy,
    Nine,
    Gl,
}

/// Shows pictures until `next` says no. `wait` is for how many turns of the screen each one stays; `next` hears how many
/// there were and may sleep. Gives when each one was shown.
pub fn show(way: Way, wait: u32, mut next: impl FnMut(usize) -> bool) -> Result<VecDeque<i64>, String> {
    let class = ended("STATIC");
    let mut times = VecDeque::new();
    // SAFETY: the window belongs to this thread and lives longer than what draws in it. Forms and slots are as documented.
    unsafe {
        // On top, never active, not in the taskbar.
        let window = CreateWindowExW(0x0800_0088, class.as_ptr(), class.as_ptr(), 0x9000_0000, 40, 300, 240, 160, null_mut(), null_mut(), null_mut(), null());
        let (mut chain, mut device, mut context) = (null_mut(), null_mut(), null_mut());
        let mut run = |present: &mut dyn FnMut() -> i32| {
            while next(times.len()) {
                let mut message = [0; 6];
                while PeekMessageW(&mut message, null_mut(), 0, 0, 1) != 0 {
                    DispatchMessageW(&message);
                }
                times.push_back(crate::windows::now() as i64);
                let result = present();
                if result < 0 {
                    return Err(format!("present {result:#x}"));
                }
            }
            Ok(())
        };
        let result = match way {
            Way::Flip | Way::Copy => {
                let flip = way == Way::Flip;
                let about = Chain { buffer: [240, 160, 0, 1, 28, 0, 0], sample: [1, 0], usage: 0x20, count: if flip { 3 } else { 1 }, window, windowed: 1, swap: if flip { 4 } else { 0 }, flags: 0 };
                let made = D3D11CreateDeviceAndSwapChain(null_mut(), 1, null_mut(), 0, null(), 0, 7, &about, &mut chain, &mut device, null_mut(), &mut context);
                let all = (Shared::take(made, chain), Shared::take(made, device), Shared::take(made, context));
                match &all.0 {
                    Some(chain) => run(&mut || call!(chain.0, 8, (u32, u32) -> i32, wait, 0)),
                    None => Err(format!("no device {made:#x}")),
                }
            }
            Way::Nine => match Shared::take(0, Direct3DCreate9(32)) {
                Some(nine) => {
                    let mut about = Nine { buffer: [240, 160, 0, 1, 0, 0, 1], window, rest: [1, 0, 0, 0, 0, if wait == 0 { 0x8000_0000 } else { wait }] };
                    let made = call!(nine.0, 16, (u32, u32, Handle, u32, *mut Nine, *mut Object) -> i32, 0, 1, window, 0x20, &mut about, &mut device);
                    match Shared::take(made, device) {
                        Some(device) => run(&mut || call!(device.0, 17, (*const c_void, *const c_void, Handle, *const c_void) -> i32, null(), null(), null_mut(), null())),
                        None => Err(format!("no device {made:#x}")),
                    }
                }
                None => Err("no DirectX 9".into()),
            },
            Way::Gl => {
                let dc = GetDC(window);
                let mut about = [0u8; 40];
                (about[0], about[2], about[4], about[9]) = (40, 1, 0x25, 32);
                SetPixelFormat(dc, ChoosePixelFormat(dc, &about), &about);
                let gl = wglCreateContext(dc);
                let result = if gl.is_null() { Err("no OpenGL".into()) } else {
                    wglMakeCurrent(dc, gl);
                    run(&mut || SwapBuffers(dc) - 1)
                };
                wglMakeCurrent(null_mut(), null_mut());
                wglDeleteContext(gl);
                ReleaseDC(window, dc);
                result
            }
        };
        DestroyWindow(window);
        result.map(|()| times)
    }
}

/// A hundred a second, and every fiftieth takes 60 ms: something with a stutter that we know.
pub fn uneven(n: usize) {
    std::thread::sleep(Duration::from_millis(if n % 50 == 49 { 60 } else { 9 }));
}

/// Tries every way, and says what was shown and what was counted.
pub fn all() -> String {
    let mut said = format!("admin {}\n", crate::windows::is_admin());
    let me = std::process::id();
    let scenes = [
        (Way::Flip, 1, "each turn of the screen"), (Way::Flip, 2, "every second turn"), (Way::Flip, 0, "uneven"), (Way::Flip, 0, "free"),
        (Way::Copy, 1, "each turn of the screen"), (Way::Copy, 0, "uneven"), (Way::Nine, 1, "each turn of the screen"), (Way::Nine, 0, "uneven"),
        (Way::Gl, 1, "as it comes"), (Way::Gl, 0, "uneven"),
        (Way::Flip, 1, "two windows"), (Way::Gl, 1, "two windows"),
    ];
    for (way, wait, how) in scenes {
        said += &format!("\n{way:?}, {how}\n");
        // Two windows at once, of the same speed: that is still only this speed.
        let second = (how == "two windows").then(|| std::thread::spawn(move || { let since = Instant::now(); show(way, wait, |_| since.elapsed() < Duration::from_secs(5)) }));
        let counter = Counter::start();
        std::thread::sleep(Duration::from_millis(300));
        KINDS.lock().unwrap().clear();
        let since = Instant::now();
        let shown = show(way, wait, |n| {
            if how == "uneven" {
                uneven(n);
            }
            since.elapsed() < Duration::from_secs(5)
        });
        if let Some(second) = second {
            let _ = second.join();
        }
        // The last ones come up to a second later.
        std::thread::sleep(Duration::from_millis(1300));
        let line = |all: Option<&VecDeque<i64>>| match all {
            Some(all) => {
                let p = pace(me, all, all.back().copied().unwrap_or(0)).unwrap_or_default();
                format!("{} pictures, now {:.1}, average {:.1}, low {:.1?}", all.len(), p.now, p.average, p.low)
            }
            None => "nothing".into(),
        };
        let mine = |all: &HashMap<(u32, u64), VecDeque<i64>>| all.iter().filter(|a| a.0.0 == me).map(|a| line(Some(a.1))).collect::<Vec<_>>().join(" | ");
        match &shown {
            Ok(times) => said += &format!("  shown   {}\n", line(Some(times))),
            Err(error) => said += &format!("  not shown: {error}\n"),
        }
        // Without the rights this still tells whether the pictures themselves work.
        let counter = match &counter { Ok(c) => c, Err(error) => { said += &format!("  no counter: {error}\n"); continue } };
        let seen = counter.seen.lock().unwrap();
        said += &format!("  own     {}\n  kernel  {}\n", mine(&seen.own), mine(&seen.kernel));
        drop(seen);
        let mut about = session();
        // SAFETY: asks about the session that runs, and has room for its name.
        unsafe { ControlTraceW(counter.session, null(), &mut about, 0) };
        said += &format!("  lost {} {} {}, answers {:?}\n", about.rest[2], about.rest[4], about.rest[5], counter.answers);
        said += &format!("  kinds {:?}\n", KINDS.lock().unwrap());
    }
    // Without the filter, to see what else Windows would say about OpenGL.
    if let Ok(counter) = Counter::begin(false) {
        std::thread::sleep(Duration::from_millis(300));
        KINDS.lock().unwrap().clear();
        let since = Instant::now();
        let shown = show(Way::Gl, 0, |n| { uneven(n); since.elapsed() < Duration::from_secs(3) });
        std::thread::sleep(Duration::from_millis(1300));
        said += &format!("\nOpenGL without a filter: {} shown, kinds {:?}\n", shown.map_or(0, |s| s.len()), KINDS.lock().unwrap());
        drop(counter);
    }
    said
}

#[link(name = "user32")]
unsafe extern "system" {
    fn FindWindowExW(parent: Handle, after: Handle, class: *const u16, title: *const u16) -> Handle;
    fn GetWindowThreadProcessId(window: Handle, pid: *mut u32) -> u32;
    fn GetWindowRect(window: Handle, r: *mut [i32; 4]) -> i32;
    fn PrintWindow(window: Handle, dc: Handle, how: u32) -> i32;
    fn PostMessageW(window: Handle, what: u32, a: usize, b: isize) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: Handle) -> Handle;
    fn CreateDIBSection(dc: Handle, about: *const [u32; 10], how: u32, bits: *mut *mut u8, section: Handle, at: u32) -> Handle;
    fn SelectObject(dc: Handle, what: Handle) -> Handle;
    fn DeleteObject(what: Handle) -> i32;
    fn DeleteDC(dc: Handle) -> i32;
}

/// Our own window with this title. Nobody else's is ever looked at.
fn own_window(title: &str) -> Option<Handle> {
    let title = ended(title);
    let mut window = null_mut();
    loop {
        let mut pid = 0;
        // SAFETY: the title ends in 0, and four bytes are written.
        unsafe {
            window = FindWindowExW(null_mut(), window, null(), title.as_ptr());
            GetWindowThreadProcessId(window, &mut pid);
        }
        if window.is_null() {
            return None;
        }
        if pid == std::process::id() {
            return Some(window);
        }
    }
}

/// Windows does not let others make a picture of an administrator's window, so it makes one of itself.
pub fn picture(title: &str, file: &str) -> bool {
    let Some(window) = own_window(title) else { return false };
    let mut r = [0; 4];
    let mut bits = null_mut();
    // SAFETY: the picture has four bytes for each point, and all of it is read before it is given back.
    unsafe {
        GetWindowRect(window, &mut r);
        let (w, h) = ((r[2] - r[0]) as u32, (r[3] - r[1]) as u32);
        let about = [40, w, h, 1 | 32 << 16, 0, w * h * 4, 0, 0, 0, 0];
        let dc = CreateCompatibleDC(null_mut());
        let map = CreateDIBSection(dc, &about, 0, &mut bits, null_mut(), 0);
        if map.is_null() {
            return false;
        }
        let before = SelectObject(dc, map);
        let ok = PrintWindow(window, dc, 2) != 0;
        let mut all = b"BM".to_vec();
        for n in [54 + w * h * 4, 0, 54].iter().chain(&about) {
            all.extend(n.to_le_bytes());
        }
        all.extend(std::slice::from_raw_parts(bits, (w * h * 4) as usize));
        SelectObject(dc, before);
        DeleteObject(map);
        DeleteDC(dc);
        ok && std::fs::write(file, all).is_ok()
    }
}

/// Closes our window the way that a person does.
pub fn close(title: &str) {
    if let Some(window) = own_window(title) {
        // SAFETY: a message to our own window.
        unsafe { PostMessageW(window, 0x10, 0, 0) };
    }
}
