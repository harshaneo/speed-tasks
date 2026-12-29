//! A small plate that lies over games and shows how many frames they make. The mouse goes through it.

use super::{Handle, ended};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex, mpsc};

#[repr(C)]
struct Class {
    bytes: u32,
    style: u32,
    hears: unsafe extern "system" fn(Handle, u32, usize, isize) -> isize,
    extra: [i32; 2],
    instance: Handle,
    icon: Handle,
    pointer: Handle,
    ground: Handle,
    menu: *const u16,
    name: *const u16,
    small: Handle,
}

#[repr(C)]
#[derive(Default)]
struct Painting {
    dc: usize,
    erase: i32,
    r: [i32; 4],
    rest: [u32; 12],
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassExW(class: *const Class) -> u16;
    fn CreateWindowExW(more: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Handle, menu: Handle, instance: Handle, data: *const c_void) -> Handle;
    fn DefWindowProcW(window: Handle, what: u32, a: usize, b: isize) -> isize;
    fn SetLayeredWindowAttributes(window: Handle, key: u32, solid: u8, how: u32) -> i32;
    fn SetWindowPos(window: Handle, after: Handle, x: i32, y: i32, w: i32, h: i32, how: u32) -> i32;
    fn GetMessageW(message: *mut [usize; 6], window: Handle, from: u32, to: u32) -> i32;
    fn DispatchMessageW(message: *const [usize; 6]) -> isize;
    fn PostMessageW(window: Handle, what: u32, a: usize, b: isize) -> i32;
    fn PostQuitMessage(code: i32);
    fn DestroyWindow(window: Handle) -> i32;
    fn GetWindowRect(window: Handle, r: *mut [i32; 4]) -> i32;
    fn InvalidateRect(window: Handle, r: *const [i32; 4], erase: i32) -> i32;
    fn BeginPaint(window: Handle, into: *mut Painting) -> Handle;
    fn EndPaint(window: Handle, what: *const Painting) -> i32;
    fn FillRect(dc: Handle, r: *const [i32; 4], brush: Handle) -> i32;
    fn SetWindowLongPtrW(window: Handle, what: i32, value: isize) -> isize;
    fn GetWindowLongPtrW(window: Handle, what: i32) -> isize;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateFontW(h: i32, w: i32, a: i32, b: i32, weight: i32, italic: u32, under: u32, strike: u32, set: u32, out: u32, clip: u32, quality: u32, family: u32, name: *const u16) -> Handle;
    fn CreateSolidBrush(colour: u32) -> Handle;
    fn SelectObject(dc: Handle, what: Handle) -> Handle;
    fn DeleteObject(what: Handle) -> i32;
    fn SetTextColor(dc: Handle, colour: u32) -> u32;
    fn SetBkMode(dc: Handle, how: i32) -> i32;
    fn GetTextExtentPoint32W(dc: Handle, text: *const u16, long: i32, size: *mut [i32; 2]) -> i32;
    fn TextOutW(dc: Handle, x: i32, y: i32, text: *const u16, long: i32) -> i32;
    fn AddFontMemResourceEx(font: *const u8, bytes: u32, none: Handle, count: *mut u32) -> Handle;
}

static FONT: &[u8] = include_bytes!("../../../../brand/fonts/faculty-glyphic.ttf");
const SIZE: [i32; 2] = [212, 76];
const AGAIN: u32 = 0x8001;
const END: u32 = 0x8002;

/// The big words and the small ones.
type Words = Arc<Mutex<(String, String)>>;

/// It is there for as long as this is.
pub struct Overlay {
    window: usize,
    words: Words,
}

unsafe extern "system" fn hears(window: Handle, what: u32, a: usize, b: isize) -> isize {
    // SAFETY: called by Windows for our window only. The words behind the number live until the window's thread has ended.
    unsafe {
        match what {
            AGAIN => {
                InvalidateRect(window, null(), 0);
                // Games put themselves in front, so it goes back on top each time. 0x13: same size and place, not active.
                SetWindowPos(window, -1isize as Handle, 0, 0, 0, 0, 0x13);
                0
            }
            END => DestroyWindow(window) as isize,
            2 => {
                PostQuitMessage(0);
                0
            }
            15 => {
                let mut painting = Painting::default();
                let dc = BeginPaint(window, &mut painting);
                let words = GetWindowLongPtrW(window, -21) as *const Mutex<(String, String)>;
                let (big, small) = words.as_ref().map(|w| w.lock().unwrap_or_else(|e| e.into_inner()).clone()).unwrap_or_default();
                let plain = |r: [i32; 4], colour: u32| {
                    let brush = CreateSolidBrush(colour);
                    FillRect(dc, &r, brush);
                    DeleteObject(brush);
                };
                // Blue, green and red, in this order. Our darkest blue, and the yellow of the frame.
                plain([0, 0, 4000, SIZE[1]], 0x44_1F_0B);
                let mut wide = 0;
                plain([0, 0, 6, SIZE[1]], 0x1A_C6_FF);
                SetBkMode(dc, 1);
                for (text, size, y, colour) in [(&big, 38, 2, 0x1A_C6_FF), (&small, 19, 46, 0xFF_FF_FF)] {
                    let font = CreateFontW(-size, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, ended("Faculty Glyphic").as_ptr());
                    let before = SelectObject(dc, font);
                    SetTextColor(dc, colour);
                    let text: Vec<u16> = text.encode_utf16().collect();
                    TextOutW(dc, 18, y, text.as_ptr(), text.len() as i32);
                    let mut size = [0; 2];
                    GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32, &mut size);
                    wide = wide.max(18 + size[0] + 18);
                    SelectObject(dc, before);
                    DeleteObject(font);
                }
                EndPaint(window, &painting);
                // As wide as its words. It only grows, so that it does not tremble with every number. 0x16: nothing but the size.
                let mut r = [0; 4];
                GetWindowRect(window, &mut r);
                if wide > r[2] - r[0] {
                    SetWindowPos(window, null_mut(), 0, 0, wide, SIZE[1], 0x16);
                    InvalidateRect(window, null(), 0);
                }
                0
            }
            _ => DefWindowProcW(window, what, a, b),
        }
    }
}

impl Overlay {
    pub fn show() -> Option<Overlay> {
        let words: Words = Arc::default();
        let (tell, told) = mpsc::channel();
        let own = words.clone();
        std::thread::spawn(move || {
            // SAFETY: the class and the window belong to this thread, which ends when the window is gone. Texts end in 0.
            unsafe {
                let mut count = 0;
                AddFontMemResourceEx(FONT.as_ptr(), FONT.len() as u32, null_mut(), &mut count);
                let name = ended("speed.exe frames");
                // A second one finds the class there already, which is fine.
                RegisterClassExW(&Class { bytes: size_of::<Class>() as u32, style: 0, hears, extra: [0; 2], instance: null_mut(), icon: null_mut(), pointer: null_mut(), ground: null_mut(), menu: null(), name: name.as_ptr(), small: null_mut() });
                // Layered, the mouse goes through, on top, not in the taskbar, never active.
                let window = CreateWindowExW(0x0808_00A8, name.as_ptr(), name.as_ptr(), 0x8000_0000, 16, 16, SIZE[0], SIZE[1], null_mut(), null_mut(), null_mut(), null());
                if window.is_null() {
                    return;
                }
                SetWindowLongPtrW(window, -21, Arc::as_ptr(&own) as isize);
                SetLayeredWindowAttributes(window, 0, 255, 2);
                SetWindowPos(window, -1isize as Handle, 0, 0, 0, 0, 0x53);
                let _ = tell.send(window as usize);
                let mut message = [0; 6];
                while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                    DispatchMessageW(&message);
                }
            }
            drop(own);
        });
        told.recv().ok().map(|window| Overlay { window, words })
    }

    pub fn say(&self, big: String, small: String) {
        *self.words.lock().unwrap_or_else(|e| e.into_inner()) = (big, small);
        // SAFETY: a message to a window that is gone does nothing.
        unsafe { PostMessageW(self.window as Handle, AGAIN, 0, 0) };
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        // SAFETY: as above.
        unsafe { PostMessageW(self.window as Handle, END, 0, 0) };
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn comes_and_goes() {
        let plate = super::Overlay::show().expect("a window");
        plate.say("1240".into(), "average 1180   1 % low 1016".into());
        std::thread::sleep(std::time::Duration::from_millis(400));
        let mut r = [0; 4];
        // SAFETY: four numbers are written.
        unsafe { super::GetWindowRect(plate.window as super::Handle, &mut r) };
        assert!(r[2] - r[0] > super::SIZE[0] && r[3] - r[1] == super::SIZE[1], "it makes room for long words: {r:?}");
        #[cfg(debug_assertions)]
        if let Ok(file) = std::env::var("SPEED_TEST_PLATE") {
            assert!(crate::frames::tryout::picture("speed.exe frames", &file));
        }
    }
}
