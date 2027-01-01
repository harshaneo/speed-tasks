//! Movement: how a shape flows from one place to the next, and how the reel turns. Only numbers, nothing is drawn here.

use crate::Rect;
use std::collections::HashMap;

/// A longer step than this is made of several, so that a slow moment never makes a spring jump.
const STEP: f32 = 0.008;

fn steps(by: f32) -> impl Iterator<Item = f32> {
    // Never more than a second, so that no odd number can keep it busy.
    let by = if by.is_finite() { by.clamp(0.0, 1.0) } else { 0.0 };
    let count = (by / STEP).ceil().max(1.0);
    (0..count as usize).map(move |_| by / count)
}

/// One number that wants to be somewhere, and has weight on the way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring {
    pub at: f32,
    pub speed: f32,
}

impl Spring {
    /// `pull` is how strongly it is drawn to its goal, `brake` how much the way slows it down. True if it still moves.
    pub fn step(&mut self, goal: f32, pull: f32, brake: f32, by: f32, rest: f32) -> bool {
        for t in steps(by) {
            self.speed += ((goal - self.at) * pull - self.speed * brake) * t;
            self.at += self.speed * t;
        }
        if (goal - self.at).abs() <= rest && self.speed.abs() <= rest * 8.0 {
            *self = Spring { at: goal, speed: 0.0 };
            return false;
        }
        true
    }
}

/// A shape on its way: the edge in front leads, the one behind follows, so it gets longer while it moves.
#[derive(Clone, Copy, Debug)]
struct Flow {
    edges: [Spring; 4],
    place: u64,
    seen: bool,
}

/// Everything on the screen that flows, by a number of its own.
#[derive(Default)]
pub struct Flows {
    all: HashMap<u64, Flow>,
    by: f32,
    moving: bool,
}

impl Flows {
    /// Before a picture is drawn. `by` is the time since the last one.
    pub fn begin(&mut self, by: f32, motion: bool) {
        // After a rest the last picture is long ago, and that time does not count.
        self.by = if !motion { f32::INFINITY } else if self.moving { by.clamp(0.001, 0.05) } else { by.clamp(0.001, 0.016) };
        self.moving = false;
    }

    /// Where this shape is now on its way to `to`. In another `place`, such as another page, it is simply there.
    pub fn go(&mut self, key: u64, place: u64, to: Rect) -> Rect {
        let goal = [to.x, to.y, to.right(), to.bottom()];
        let by = self.by;
        let still = || Flow { edges: goal.map(|at| Spring { at, speed: 0.0 }), place, seen: true };
        let flow = self.all.entry(key).or_insert_with(still);
        // Without movement there are no steps to take: it is there at once.
        if flow.place != place || by.is_infinite() {
            *flow = still();
            return to;
        }
        flow.seen = true;
        for (n, edge) in flow.edges.iter_mut().enumerate() {
            let away = goal[n] - edge.at;
            // Left and top lead when they go back, right and bottom when they go on.
            let (pull, part) = if (away < 0.0) == (n < 2) { (430f32, 0.9) } else { (235f32, 1.0) };
            self.moving |= edge.step(goal[n], pull, 2.0 * part * pull.sqrt(), by, 0.2);
        }
        let [x, y, right, bottom] = flow.edges.map(|e| e.at);
        Rect { x, y, w: (right - x).max(0.0), h: (bottom - y).max(0.0) }
    }

    /// Turns or opens something: one number on its way.
    pub fn turn(&mut self, spring: &mut Spring, goal: f32, rest: f32) {
        if self.by.is_infinite() {
            *spring = Spring { at: goal, speed: 0.0 };
        } else {
            self.moving |= spring.step(goal, 190.0, 26.5, self.by, rest);
        }
    }

    /// After a picture is drawn. What was not in it is forgotten. True if something still moves.
    pub fn end(&mut self) -> bool {
        self.all.retain(|_, flow| std::mem::take(&mut flow.seen));
        self.moving
    }
}

/// So far apart two things on the reel are, as an angle.
const TURN: f32 = 0.87;

/// The reel: things on a drum, one of them in the frame, and the ones beside it turned away.
#[derive(Clone, Copy, Debug)]
pub struct Drum {
    /// The thing in the frame.
    pub card: Rect,
    /// From where one looks at it, as a part of the frame, 0 is the middle.
    pub lean: (f32, f32),
}

/// One thin row of a picture, and where it lands. In dots: left, top, right, bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub from: [f32; 4],
    pub to: [f32; 4],
}

impl Drum {
    /// How clear a thing is that stands `off` from the frame.
    pub fn clear(off: f32) -> f32 {
        let q = off.abs();
        if q < 0.5 { 1.0 } else if q < 1.0 { 1.0 - (q - 0.5) * 0.3 } else { (0.85 - (q - 1.0) * 1.5).max(0.0) }
    }

    /// The rows of a thing `off` steps from the frame, with its round corners left away. `scale` is dots for every unit.
    pub fn rows(&self, off: f32, scale: f32, round: f32) -> Vec<Row> {
        let (w, h) = (self.card.w * scale, self.card.h * scale);
        let round = (round * scale).min(w / 2.0).min(h / 2.0);
        let (mid_x, mid_y) = ((self.card.x + self.card.w / 2.0) * scale, (self.card.y + self.card.h / 2.0) * scale);
        let a = (off * TURN).clamp(-1.6, 1.6);
        let (sin, cos) = a.sin_cos();
        if h < 2.0 || w < 2.0 || cos <= 0.01 {
            return Vec::new();
        }
        let far = h * 4.5;
        let radius = (h / 2.0 + 26.0 * scale + h * 0.27) / TURN.sin();
        // The middle of the thing, and how deep it lies.
        let (up, deep) = (radius * sin, radius * (cos - 1.0));
        let (eye_x, eye_y) = (self.lean.0 * w, self.lean.1 * h);
        let seen = |y: f32| {
            let near = far / (far - (deep - y * sin));
            (eye_y + (up + y * cos - eye_y) * near, near)
        };
        let (top, bottom) = (seen(-h / 2.0).0 + mid_y, seen(h / 2.0).0 + mid_y);
        let (first, last) = (top.floor(), bottom.ceil());
        // Which place of the thing one sees at this height.
        let place = |at: f32| {
            let s = at - mid_y - eye_y;
            (s * (far - deep) - (up - eye_y) * far) / (cos * far - s * sin)
        };
        let mut rows = Vec::with_capacity((last - first).max(0.0) as usize);
        let mut at = first;
        while at < last {
            let (a, b) = (place(at.max(top)).clamp(-h / 2.0, h / 2.0), place((at + 1.0).min(bottom)).clamp(-h / 2.0, h / 2.0));
            let y = (a + b) / 2.0;
            let (_, near) = seen(y);
            // Near the top and the bottom its corners are round.
            let deep_in = (h / 2.0 - y.abs()).max(0.0);
            let cut = if deep_in < round { round - (round * round - (round - deep_in).powi(2)).max(0.0).sqrt() } else { 0.0 };
            let half = w / 2.0 - cut;
            let x = |x: f32| mid_x + eye_x + (x - eye_x) * near;
            if b > a && half > 0.5 {
                rows.push(Row { from: [w / 2.0 - half, a + h / 2.0, w / 2.0 + half, b + h / 2.0], to: [x(-half), at, x(half), at + 1.0] });
            }
            at += 1.0;
        }
        rows
    }
}

/// The dark that something casts, as it lies on the ground below it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cast {
    /// How far it reaches until it is gone, and how far down it falls.
    pub blur: f32,
    pub down: f32,
    pub colour: crate::Colour,
    pub part: f32,
    /// It falls into the shape from its edge, as into a frame.
    pub inside: bool,
}

/// How much of a dot `x`, `y` from the corner is inside a shape `w` by `h` with round corners.
fn covered(x: f32, y: f32, w: f32, h: f32, round: f32) -> f32 {
    let (dx, dy) = ((x - w / 2.0).abs() - w / 2.0 + round, (y - h / 2.0).abs() - h / 2.0 + round);
    let out = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - round;
    (0.5 - out).clamp(0.0, 1.0)
}

/// One pass over lines of `w` numbers: every one becomes the middle of its neighbours.
fn smear(from: &[f32], to: &mut [f32], w: usize, h: usize, reach: usize) {
    let all = (reach * 2 + 1) as f32;
    for (y, line) in from.chunks_exact(w).enumerate() {
        let mut sum: f32 = line[..reach.min(w)].iter().sum();
        for x in 0..w {
            sum += line.get(x + reach).copied().unwrap_or(0.0);
            // Turned on its side, so that twice the same does both ways.
            to[x * h + y] = sum / all;
            sum -= if x >= reach { line[x - reach] } else { 0.0 };
        }
    }
}

/// How dark every dot is around (or in) a shape of this size, in dots. Gives how wide and tall that is, and the air around
/// the shape.
pub(crate) fn shade(w: usize, h: usize, round: f32, blur: f32, down: f32, inside: bool) -> (usize, usize, usize, Vec<f32>) {
    let air = (blur * 1.5 + down.abs()).ceil() as usize + 2;
    let (all_w, all_h) = (w + air * 2, h + air * 2);
    let at = |x: usize, y: usize, down: f32| covered(x as f32 + 0.5 - air as f32, y as f32 + 0.5 - air as f32 - down, w as f32, h as f32, round);
    let mut dots: Vec<f32> = (0..all_w * all_h).map(|n| at(n % all_w, n / all_w, down)).collect();
    let mut other = vec![0.0; dots.len()];
    // Three times a plain middle is as good as the real curve.
    let reach = (blur / 4.0).round() as usize;
    for _ in 0..3 {
        smear(&dots, &mut other, all_w, all_h, reach);
        smear(&other, &mut dots, all_h, all_w, reach);
    }
    for (n, dot) in dots.iter_mut().enumerate() {
        let shape = at(n % all_w, n / all_w, 0.0);
        *dot = if inside { (1.0 - *dot) * shape } else { *dot * (1.0 - shape) };
    }
    (all_w, all_h, air, dots)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_flows_and_arrives() {
        let (a, b) = (Rect { x: 0.0, y: 0.0, w: 100.0, h: 20.0 }, Rect { x: 0.0, y: 200.0, w: 100.0, h: 20.0 });
        let mut flows = Flows::default();
        flows.begin(0.016, true);
        assert_eq!((flows.go(1, 7, a), flows.end()), (a, false));
        let (mut longest, mut count) = (0f32, 0);
        loop {
            flows.begin(0.016, true);
            let now = flows.go(1, 7, b);
            longest = longest.max(now.h);
            count += 1;
            assert!(now.y >= -1.0 && now.bottom() <= 236.0 && count < 200, "{now:?}");
            if !flows.end() {
                assert_eq!(now, b);
                break;
            }
        }
        // It gets longer on the way, and the way takes less than a second.
        assert!(longest > 40.0 && count < 60, "{longest} {count}");
        // On another page it is simply there, and so it is for whoever wants no movement.
        flows.begin(0.016, true);
        assert_eq!((flows.go(1, 8, a), flows.end()), (a, false));
        flows.begin(0.016, false);
        assert_eq!((flows.go(1, 8, b), flows.end()), (b, false));
        let mut odd = Spring::default();
        for by in [f32::INFINITY, f32::NAN, -1.0, 1e30] {
            odd.step(1.0, 430.0, 37.0, by, 0.2);
            assert!(odd.at.is_finite(), "{by}");
        }
    }

    #[test]
    fn the_reel_turns() {
        let drum = Drum { card: Rect { x: 10.0, y: 100.0, w: 200.0, h: 160.0 }, lean: (0.0, 0.0) };
        // In the frame it is exactly itself.
        let rows = drum.rows(0.0, 1.0, 0.0);
        assert_eq!((rows.len(), rows[0].to, rows[159].to), (160, [10.0, 100.0, 210.0, 101.0], [10.0, 259.0, 210.0, 260.0]));
        assert!(rows.iter().enumerate().all(|(n, r)| (r.from[1] - n as f32).abs() < 0.01));
        // The one before it stands above the frame, lower than it is, and narrower at the far end.
        let above = drum.rows(-1.0, 1.0, 0.0);
        let (top, bottom) = (above[0].to, above[above.len() - 1].to);
        assert!(bottom[3] < 100.0 && bottom[3] > 70.0 && above.len() > 40 && above.len() < 110, "{top:?} {bottom:?}");
        assert!(bottom[2] - bottom[0] > top[2] - top[0] + 10.0, "{top:?} {bottom:?}");
        // The one after it is the same the other way round.
        let below = drum.rows(1.0, 1.0, 0.0);
        assert!(below.len().abs_diff(above.len()) < 2 && below[0].to[1] > 260.0);
        // Every row goes on where the last one ended, and round corners make the first ones shorter.
        assert!(above.windows(2).all(|r| (r[0].from[3] - r[1].from[1]).abs() < 0.01 && r[0].to[3] == r[1].to[1]));
        assert!(drum.rows(0.0, 1.0, 20.0)[0].to[0] > 20.0);
        assert!(drum.rows(2.0, 1.0, 0.0).is_empty());
        assert_eq!([0.0, 0.5, 1.0, 1.6].map(Drum::clear), [1.0, 1.0, 0.85, 0.0]);
    }

    #[test]
    fn a_shadow_gets_lighter() {
        let (w, h, air, dots) = shade(60, 40, 10.0, 20.0, 6.0, false);
        let at = |x: usize, y: usize| dots[y * w + x];
        assert_eq!((w, h), (60 + air * 2, 40 + air * 2));
        // Nothing below the shape itself, more under it than over it, and nothing at the end.
        assert_eq!(at(w / 2, h / 2), 0.0);
        assert!(at(w / 2, air + 41) > at(w / 2, air - 2) && at(w / 2, air + 41) > 0.5);
        assert!(at(w / 2, 0) < 0.01 && at(0, h / 2) < 0.01 && at(w / 2, h - 1) < 0.01);
        let (w, _, air, dots) = shade(60, 40, 10.0, 8.0, 4.0, true);
        assert!(dots[(air + 1) * w + w / 2] > 0.5 && dots[(air + 20) * w + w / 2] < 0.05 && dots[w / 2] == 0.0);
    }
}
