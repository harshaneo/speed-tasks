//! What makes the look smooth: see-through shapes, pictures with round corners, shadows, light, and small screens beside
//! the window that are drawn once and shown many times.

use super::*;
use crate::flow::{Cast, Row, shade};

/// A screen beside the window.
pub(super) struct Aside {
    target: Shared,
    picture: Shared,
    size: [u32; 2],
    /// What it shows. Nothing is drawn again while that stays the same.
    shows: u64,
}

/// What is put away while a small screen is drawn on: its name, the window, and how everything stood there.
pub(super) type Outer = (u32, Aside, [f32; 2], Vec<Rect>, [f32; 6], f32);

/// A shadow that was made once: its picture, how big it is, and the air around the shape in it.
pub(super) struct Shade(Shared, [f32; 2], f32);

/// The parts of a shadow along one way: from, to, and where that lies on the screen.
type Parts = Vec<[f32; 4]>;

/// So many shadows are kept.
const SHADES: usize = 80;

fn upload(target: Object, size: [u32; 2], dots: &[u8]) -> Option<Shared> {
    assert!(dots.len() == size[0] as usize * size[1] as usize * 4);
    let settings = ([87i32, 1i32], [96f32, 96f32]); // as for every picture
    let mut bitmap = null_mut();
    // SAFETY: slot and form as documented, and there are four bytes for every dot.
    unsafe {
        let result = call!(target, 4, ([u32; 2], *const u8, u32, *const c_void, *mut Object) -> i32, size, dots.as_ptr(), size[0] * 4, (&raw const settings).cast(), &mut bitmap);
        Shared::take(result, bitmap)
    }
}

/// Colours on their way from one to the next. Each has its place from 0 to 1.
fn stops(target: Object, all: &[(f32, Colour, f32)]) -> Option<Shared> {
    #[repr(C)]
    struct Stop(f32, [f32; 4]);
    let all: Vec<Stop> = all.iter().map(|&(at, c, part)| Stop(at, { let [r, g, b, _] = colour(c); [r, g, b, part] })).collect();
    let mut stops = null_mut();
    // SAFETY: slot and form as documented. The two zeros mean colours as the screen has them, and no repeating.
    unsafe {
        let result = call!(target, 9, (*const Stop, u32, i32, i32, *mut Object) -> i32, all.as_ptr(), all.len() as u32, 0, 0, &mut stops);
        Shared::take(result, stops)
    }
}

impl Paint<'_> {
    /// Everything drawn from here on is see-through by this much: 1 is solid. Gives what it was before.
    pub fn faint(&mut self, part: f32) -> f32 {
        std::mem::replace(&mut self.part, part.clamp(0.0, 1.0))
    }

    /// Fills an outline.
    pub fn outline(&mut self, outline: &crate::Outline, c: Colour) {
        let Some(shape) = self.drawer.make_steps(outline.steps(), [self.scale; 2], false) else { return };
        let brush = self.brush(c);
        // SAFETY: all objects are alive during a frame.
        unsafe { call!(self.target(), 23, (Object, Object, Object), shape.0, brush, null_mut()) };
    }

    /// Fills the area between these points, with a colour that gets fainter from `top` to `bottom`.
    pub fn hill(&mut self, outline: &crate::Outline, (top, bottom): (f32, f32), c: Colour, (from, to): (f32, f32)) {
        let Some(shape) = self.drawer.make_steps(outline.steps(), [self.scale; 2], false) else { return };
        let (s, target, mut brush) = (self.scale, self.target(), null_mut());
        let Some(stops) = stops(target, &[(0.0, c, from * self.part), (1.0, c, to * self.part)]) else { return };
        let way = [[0.0, top * s], [0.0, bottom * s]];
        // SAFETY: slots and forms as documented, everything is alive until it is drawn.
        unsafe {
            let result = call!(target, 10, (*const [[f32; 2]; 2], *const c_void, Object, *mut Object) -> i32, &way, null(), stops.0, &mut brush);
            if let Some(brush) = Shared::take(result, brush) {
                call!(target, 23, (Object, Object, Object), shape.0, brush.0, null_mut());
            }
        }
    }

    /// Light that is strongest in the middle of `r` and gone at its edge. It is a small soft picture that is drawn large.
    pub fn light(&mut self, r: Rect, c: Colour, part: f32) {
        const DOTS: usize = 128;
        let (to, part) = (self.dots(r), part * self.part);
        if part <= 0.004 || r.w < 2.0 || r.h < 2.0 {
            return;
        }
        let object = self.target();
        let Some(target) = &mut self.drawer.target else { return };
        let key = [0, 0, 0, 0, 0, c];
        if !target.shades.contains_key(&key) {
            if target.shades.len() >= SHADES {
                target.shades.clear();
            }
            let [red, green, blue, _] = colour(c);
            let mut dots = Vec::with_capacity(DOTS * DOTS * 4);
            for y in 0..DOTS {
                for x in 0..DOTS {
                    let from = |n: usize| (n as f32 + 0.5) / DOTS as f32 * 2.0 - 1.0;
                    // It fades out before its own edge, so that nobody can see where it ends.
                    let near = (1.0 - from(x).powi(2) - from(y).powi(2)).max(0.0);
                    let a = 0.85 * near * near * (1.5 - 0.5 * near);
                    dots.extend([blue * a, green * a, red * a, a].map(|n| (n * 255.0 + 0.5) as u8));
                }
            }
            let Some(picture) = upload(object, [DOTS as u32; 2], &dots) else { return };
            target.shades.insert(key, Shade(picture, [DOTS as f32; 2], 0.0));
        }
        let from = Box4 { left: 0.0, top: 0.0, right: DOTS as f32, bottom: DOTS as f32 };
        // SAFETY: both are alive during a frame. 1 is "smooth between dots".
        unsafe { call!(object, 26, (Object, *const Box4<f32>, f32, i32, *const Box4<f32>), target.shades[&key].0.0, &to, part, 1, &from) };
    }

    /// Fills `to` with the picture, as `picture` does, but with round corners.
    pub fn picture_round(&mut self, picture: &Picture, to: Rect, round: f32) {
        #[repr(C)]
        struct How([i32; 3]);
        #[repr(C)]
        struct Seen(f32, [f32; 6]);
        let to = self.dots(to);
        let Some(bitmap) = self.bitmap(picture) else { return };
        let (w, h) = (to.right - to.left, to.bottom - to.top);
        let (pw, ph) = (picture.width as f32, picture.height as f32);
        let fit = (w / pw).max(h / ph);
        let at = [to.left + (w - pw * fit) / 2.0, to.top + (h - ph * fit) / 2.0];
        let (target, round, mut brush) = (self.target(), round * self.scale, null_mut());
        // SAFETY: slots and forms as documented, everything is alive until it is drawn. 1 is "smooth between dots".
        unsafe {
            let result = call!(target, 7, (Object, *const How, *const Seen, *mut Object) -> i32, bitmap, &How([0, 0, 1]), &Seen(self.part, [fit, 0.0, 0.0, fit, at[0], at[1]]), &mut brush);
            if let Some(brush) = Shared::take(result, brush) {
                call!(target, 19, (*const Rounded, Object), &Rounded(to, round, round), brush.0);
            }
        }
    }

    /// The shadow of a place with round corners. The place itself stays as it is, or only it gets one if it falls inside.
    pub fn cast(&mut self, r: Rect, round: f32, cast: Cast) {
        let (s, place) = (self.scale, self.dots(r));
        let size = [place.right - place.left, place.bottom - place.top];
        if size[0] < 2.0 || size[1] < 2.0 || cast.part * self.part <= 0.0 {
            return;
        }
        let (round, blur, down) = ((round * s).min(size[0] / 2.0).min(size[1] / 2.0), cast.blur * s, cast.down * s);
        // Only its corners are made, and what is between them is drawn out. A small one is made whole.
        let corner = (round + blur * 1.5 + down.abs()).ceil() + 2.0;
        let made = size.map(|n| n.min(corner * 2.0 + 1.0) as usize);
        let key = [made[0] as u32, made[1] as u32, round.to_bits(), blur.to_bits(), down.to_bits(), cast.colour | (cast.inside as u32) << 24];
        let object = self.target();
        let Some(target) = &mut self.drawer.target else { return };
        if !target.shades.contains_key(&key) {
            if target.shades.len() >= SHADES {
                target.shades.clear();
            }
            let (w, h, air, dark) = shade(made[0], made[1], round, blur, down, cast.inside);
            let [red, green, blue, _] = colour(cast.colour);
            let dots: Vec<u8> = dark.iter().flat_map(|a| [blue * a, green * a, red * a, *a].map(|n| (n * 255.0 + 0.5) as u8)).collect();
            let Some(picture) = upload(object, [w as u32, h as u32], &dots) else { return };
            target.shades.insert(key, Shade(picture, [w as f32, h as f32], air as f32));
        }
        let Shade(picture, whole, air) = &target.shades[&key];
        let parts = |n: usize, start: f32| -> Parts {
            if size[n] <= corner * 2.0 + 1.0 {
                return vec![[0.0, whole[n], start - air, start - air + whole[n]]];
            }
            let (end, edge) = (start + size[n], air + corner);
            vec![[0.0, edge, start - air, start + corner], [edge, edge + 1.0, start + corner, end - corner], [edge + 1.0, whole[n], end - corner, end + air]]
        };
        let (across, down) = (parts(0, place.left), parts(1, place.top));
        for (i, x) in across.iter().enumerate() {
            for (k, y) in down.iter().enumerate() {
                if i == 1 && k == 1 {
                    continue; // the middle of a large one has none
                }
                let (from, to) = (Box4 { left: x[0], top: y[0], right: x[1], bottom: y[1] }, Box4 { left: x[2], top: y[2], right: x[3], bottom: y[3] });
                // SAFETY: both are alive during a frame. 0 is "every dot as it is", so the parts fit together.
                unsafe { call!(object, 26, (Object, *const Box4<f32>, f32, i32, *const Box4<f32>), picture.0, &to, cast.part * self.part, 0, &from) };
            }
        }
    }

    /// From here on everything is drawn on a small screen beside the window, from its top left corner, until `aside_end`.
    /// False if it `shows` this already, or cannot be made: then there is nothing to draw and nothing to end. 0 is drawn
    /// every time. It is solid, so letters are as sharp as on the window.
    pub fn aside_begin(&mut self, name: u32, shows: u64, (w, h): (f32, f32)) -> bool {
        let need = [(w * self.scale).ceil().max(1.0) as u32, (h * self.scale).ceil().max(1.0) as u32];
        let shows = if shows == 0 { 0 } else { let mut all = DefaultHasher::new(); (shows, need).hash(&mut all); all.finish().max(1) };
        let object = self.target();
        if self.outer.is_some() {
            return false; // one at a time
        }
        let Some(target) = &mut self.drawer.target else { return false };
        let fits = target.asides.get(&name).filter(|a| a.size[0] >= need[0] && a.size[1] >= need[1] && a.size[0] <= need[0] * 2 + 128 && a.size[1] <= need[1] * 2 + 128);
        if fits.is_some_and(|a| shows != 0 && a.shows == shows) {
            return false;
        }
        if fits.is_none() {
            // A little larger, so that not every step of something that grows needs a new one.
            let size = need.map(|n| n.next_multiple_of(64));
            let (mut aside, mut picture) = (null_mut(), null_mut());
            // SAFETY: slots and forms as documented. 3 is "never see-through".
            let made = unsafe {
                let result = call!(object, 12, (*const [f32; 2], *const [u32; 2], *const [i32; 2], i32, *mut Object) -> i32, &size.map(|n| n as f32), &size, &[87, 3], 0, &mut aside);
                Shared::take(result, aside).and_then(|aside| {
                    let result = call!(aside.0, 57, (*mut Object) -> i32, &mut picture);
                    Shared::take(result, picture).map(|picture| (aside, picture))
                })
            };
            target.asides.remove(&name);
            let Some((aside, picture)) = made else { return false };
            target.asides.insert(name, Aside { target: aside, picture, size, shows: 0 });
        }
        let Some(mut aside) = target.asides.remove(&name) else { return false };
        // While it is drawn on, it takes the place of the window.
        std::mem::swap(&mut target.target, &mut aside.target);
        aside.shows = shows;
        // SAFETY: the screen is alive, and `aside_end` ends what begins here.
        unsafe { call!(self.target(), 48, (),) };
        self.outer = Some((name, aside, std::mem::replace(&mut self.size, need.map(|n| n as f32)), std::mem::take(&mut self.clips), self.turned, self.faint(1.0)));
        self.level();
        true
    }

    /// Goes back to the window.
    pub fn aside_end(&mut self) {
        let Some((name, mut aside, size, clips, turned, part)) = self.outer.take() else { return };
        debug_assert!(self.clips.is_empty());
        // SAFETY: it was begun in `aside_begin`.
        let result = unsafe { call!(self.target(), 49, (*mut u64, *mut u64) -> i32, null_mut(), null_mut()) };
        (self.size, self.clips, self.turned, self.part) = (size, clips, turned, part);
        if let Some(target) = &mut self.drawer.target {
            std::mem::swap(&mut target.target, &mut aside.target);
            if result >= 0 {
                target.asides.insert(name, aside);
            }
        }
    }

    pub fn has_aside(&self, name: u32) -> bool {
        self.drawer.target.as_ref().is_some_and(|t| t.asides.contains_key(&name))
    }

    /// Shows a part of such a screen here, dot for dot.
    pub fn show_aside(&mut self, name: u32, from: (f32, f32), to: Rect) {
        let (s, to) = (self.scale, self.dots(to));
        let (x, y) = ((from.0 * s).round(), (from.1 * s).round());
        let from = Box4 { left: x, top: y, right: x + to.right - to.left, bottom: y + to.bottom - to.top };
        let Some(aside) = self.drawer.target.as_ref().and_then(|t| t.asides.get(&name)) else { return };
        // SAFETY: both are alive during a frame. 0 is "every dot as it is".
        unsafe { call!(self.target(), 26, (Object, *const Box4<f32>, f32, i32, *const Box4<f32>), aside.picture.0, &to, self.part, 0, &from) };
    }

    /// Shows such a screen row by row, as it looks on the reel.
    pub fn show_rows(&mut self, name: u32, rows: &[Row]) {
        let Some(aside) = self.drawer.target.as_ref().and_then(|t| t.asides.get(&name)) else { return };
        let boxed = |[left, top, right, bottom]: [f32; 4]| Box4 { left, top, right, bottom };
        for row in rows {
            // SAFETY: as above. 1 is "smooth between dots".
            unsafe { call!(self.target(), 26, (Object, *const Box4<f32>, f32, i32, *const Box4<f32>), aside.picture.0, &boxed(row.to), self.part, 1, &boxed(row.from)) };
        }
    }
}

impl Picture {
    /// The colour of the light this picture gives: its strong colours count more than its grey ones.
    pub fn glow(&self) -> Colour {
        let step = (self.dots.len() / 4 / 900).max(1);
        let mut sum = [0f32; 4];
        for dot in self.dots.chunks_exact(4).step_by(step) {
            let [b, g, r] = [dot[0], dot[1], dot[2]].map(f32::from);
            let (most, least) = (r.max(g).max(b), r.min(g).min(b));
            let weight = 0.05 + (most - least) / 255.0 * (most / 255.0);
            sum = [sum[0] + r * weight, sum[1] + g * weight, sum[2] + b * weight, sum[3] + weight];
        }
        let [r, g, b] = [sum[0], sum[1], sum[2]].map(|n| (n / sum[3].max(0.001)) as u32);
        r.min(255) << 16 | g.min(255) << 8 | b.min(255)
    }
}
