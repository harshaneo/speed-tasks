//! What lies behind the whole window: large shapes with clean edges, drawn once for every size of it.

use crate::{Colour, Paint, Rect, Step};

const VIEW: Rect = Rect { x: 0.0, y: 0.0, w: 1280.0, h: 800.0 };
/// The shapes from the back to the front, and which of the five colours each has. The bright one at the left ends behind
/// the page, so the words at the bottom always stand on a deep colour.
const SHAPES: [(usize, &str); 8] = [
    (1, "M0 0H760C640 90 700 190 520 260S190 300 0 470z"),
    (2, "M1280 0V80C1180 110 1120 60 1030 80S860 60 800 0z"),
    (3, "M1280 130V300C1210 330 1160 270 1100 290S1000 330 960 250 1020 130 1100 150 1220 170 1280 130z"),
    (1, "M1280 210V420C1190 380 1130 300 1040 330S900 250 860 180 1010 60 1090 92 1200 130 1280 96z"),
    (2, "M1280 420V800H640C700 640 860 690 960 560S1150 470 1280 420z"),
    (4, "M1280 610V800H860C930 720 1030 750 1110 690S1220 640 1280 610z"),
    (3, "M0 560C70 540 120 590 180 660S250 740 330 768H0z"),
    (2, "M0 645C60 635 110 680 150 715S215 762 340 766V800H0z"),
];

/// Fills `to` with it. The first colour is what lies behind all shapes.
pub fn sky(p: &mut Paint, to: Rect, colours: &[Colour; 5]) {
    p.fill(to, colours[0]);
    for (colour, shape) in SHAPES {
        p.shape(shape, VIEW, to, false, colours[colour]);
    }
}

/// How far along a quarter of a circle a curve is drawn towards its corner.
const BEND: f32 = 0.552_284_8;

/// Draws an outline piece by piece, with round corners.
pub struct Outline(Vec<Step>, [f32; 2]);

impl Outline {
    pub fn at(x: f32, y: f32) -> Outline {
        Outline(vec![Step::Start([x, y])], [x, y])
    }

    pub fn line(mut self, x: f32, y: f32) -> Outline {
        self.0.push(Step::Line([x, y]));
        self.1 = [x, y];
        self
    }

    /// A quarter of a circle to here. `level` is whether it leaves the last point to the side, and not up or down.
    pub fn round(mut self, x: f32, y: f32, level: bool) -> Outline {
        let [a, b] = self.1;
        let (one, two) = if level { ([a + (x - a) * BEND, b], [x, y - (y - b) * BEND]) } else { ([a, b + (y - b) * BEND], [x - (x - a) * BEND, y]) };
        self.0.push(Step::Curve(one, two, [x, y]));
        self.1 = [x, y];
        self
    }

    /// A curve to here, which leaves towards `a` and arrives from `b`.
    pub fn curve(mut self, a: [f32; 2], b: [f32; 2], to: [f32; 2]) -> Outline {
        self.0.push(Step::Curve(a, b, to));
        self.1 = to;
        self
    }

    pub fn steps(&self) -> &[Step] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_shape_can_be_drawn() {
        assert!(super::SHAPES.iter().all(|(n, shape)| *n < 5 && crate::shape::read(shape).is_some_and(|steps| steps.len() > 4)));
    }
}
