//! What everything on the screen is drawn with: colours, letters, buttons, signs. The look is that of Speed Files.

use crate::Act;
use crate::Look;
use crate::drawings::{self, Drawing};
use crate::field::Field;
use speed_window::{Cast, Colour, Contrast, Flows, Font, Outline, Paint, Picture, Rect, Role, Thing, Want, Words, rect, sky, wide};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::Instant;

pub const CROSS: &str = "M4.85 3.15L10 8.3L15.15 3.15L16.85 4.85L11.7 10L16.85 15.15L15.15 16.85L10 11.7L4.85 16.85L3.15 15.15L8.3 10L3.15 4.85z";
pub const EDGE: f32 = 24.0;
/// How tall a line of buttons is.
pub const TALL: f32 = 44.0;
/// After this many milliseconds the typing mark stops blinking, so a window at rest does nothing at all.
pub const CALM: u128 = 530 * 10;

pub const PLAIN: Font = Font { size: 17.0, spacing: 0.0, line: 1.3 };
pub const SMALL: Font = Font { size: 15.0, spacing: 0.0, line: 1.3 };
/// For names that lead.

/// The title of a page.
pub const TITLE: Font = Font { size: 31.0, spacing: -0.02, line: 1.15 };
/// A number that leads.
pub const BIG: Font = Font { size: 30.0, spacing: 0.0, line: 1.2 };
/// What stands over a group.
pub const HEAD: Font = Font { size: 18.5, spacing: 0.0, line: 1.3 };

#[derive(Clone, Copy)]
pub struct Colours {
    pub ground: Colour,
    pub ink: Colour,
    /// Words that only add something.
    pub soft: Colour,
    /// The top of the window, the words on it, and the row below it.
    pub band: Colour,
    pub on_band: Colour,
    /// The panel on the left and the line at the bottom.
    pub panel: Colour,
    /// What the mouse is on, and what is not filled of a bar.
    pub hover: Colour,
    pub rest: Colour,
    /// What is in your hand, and the words on it.
    pub hand: Colour,
    pub on: Colour,
    /// The signposts and the frame around every preview.
    pub sign: Colour,
    pub sign_ink: Colour,
    /// A thin line at the top that has to be seen, such as below the field for finding.
    pub glow: Colour,
    /// What lies behind marked words.
    pub mark: Colour,
    /// Where something is typed, and inside the frame, it is white like paper in every look.
    pub paper: Colour,
    pub paper_ink: Colour,
    pub paper_soft: Colour,
    /// What lies behind the whole window, from the back to the front. Words on it are `on_band`.
    pub sky: [Colour; 5],
    /// Glass over it, and how much of it there is: for the panel, for the bar at the top and what is known of a thing, and
    /// for the buttons on those.
    pub glass: (Colour, f32),
    pub thin: (Colour, f32),
    pub cap: (Colour, f32),
    /// The light on the upper edge of glass, and the dark below what floats.
    pub shine: f32,
    pub cast: Colour,
    /// A contrast theme has too few colours to show the parts of the window by them, so they get lines.
    pub edges: bool,
}

const SKY: Colours = Colours {
    ground: 0xFFFFFF, ink: 0x0B1F44, soft: 0x44587F, band: 0x1466F0, on_band: 0xFFFFFF, panel: 0xD3E6FF, hover: 0xE8F1FF, rest: 0xC3D6F2,
    hand: 0x1466F0, on: 0xFFFFFF, sign: 0xFFC61A, sign_ink: 0x0B1F44, glow: 0xFFC61A, mark: 0xFFC61A, paper: 0xFFFFFF, paper_ink: 0x0B1F44, paper_soft: 0x44587F, edges: false,
    sky: [0x0A44C4, 0x0D50D4, 0x0B3AA8, 0x12A5F5, 0x082C86], glass: (0xEAF2FF, 0.84), thin: (0xFFFFFF, 0.18), cap: (0x051F6B, 0.62), shine: 0.55, cast: 0x04184A,
};
const FIELD: Colours = Colours { ink: 0x08301A, soft: 0x37604A, band: 0x0B7A3B, panel: 0xD2F3D3, hover: 0xE6F8E6, rest: 0xB7DDBC, hand: 0x0B7A3B, sign_ink: 0x08301A, sky: [0x096933, 0x076933, 0x085628, 0x3CC46A, 0x063F1D], glass: (0xEAF8EA, 0.84), cap: (0x04361A, 0.62), cast: 0x04260F, ..SKY };
const EVENING: Colours = Colours { ink: 0x33070E, soft: 0x744048, band: 0xC8102E, panel: 0xFFDDD3, hover: 0xFFF0EB, rest: 0xEDC3B8, hand: 0xC8102E, sign_ink: 0x33070E, sky: [0xB00D28, 0xBC0F2B, 0x8E0A20, 0xFF7A3D, 0x6B0617], glass: (0xFFF0EB, 0.84), cap: (0x4F0511, 0.62), cast: 0x3A040C, ..SKY };
/// For the dark, also when Windows is dark.
const NIGHT: Colours = Colours { ground: 0x000000, ink: 0xFFFFFF, soft: 0xB4C7EC, panel: 0x0A2560, hover: 0x14264A, rest: 0x33507F, mark: 0x0D4FC4, sky: [0x071A4D, 0x0B2A78, 0x05123A, 0x1466F0, 0x030B24], glass: (0x0A1C47, 0.84), cap: (0x020B2A, 0.62), shine: 0.22, cast: 0x000000, ..SKY };
/// The lighter ones: pale at the top with dark words on it. What is in your hand stays strong, so it is still seen at once.
const LIGHT_SKY: Colours = Colours { band: 0xC2DDFF, on_band: 0x0B1F44, panel: 0xECF4FF, hover: 0xF2F7FF, rest: 0xD3E4FB, glow: 0x0D4FC4, sky: [0xC2DDFF, 0xD3E6FF, 0xA4CBFF, 0x7CC4FF, 0x94BFF8], glass: (0xFFFFFF, 0.72), thin: (0xFFFFFF, 0.42), cap: (0xFFFFFF, 0.62), cast: 0x1F4C8F, ..SKY };
const LIGHT_FIELD: Colours = Colours { band: 0xC2EDC5, on_band: 0x08301A, panel: 0xEEFAEE, hover: 0xF3FCF3, rest: 0xCFECD2, glow: 0x0B7A3B, sky: [0xC2EDC5, 0xD6F5D6, 0xA0DEA8, 0x7FD98F, 0x92D49C], glass: (0xFFFFFF, 0.72), thin: (0xFFFFFF, 0.42), cap: (0xFFFFFF, 0.62), cast: 0x1E5A31, ..FIELD };
const LIGHT_EVENING: Colours = Colours { band: 0xFFD2CA, on_band: 0x33070E, panel: 0xFFF2EE, hover: 0xFFF7F5, rest: 0xF8DAD2, glow: 0xC8102E, sky: [0xFFD2CA, 0xFFE0D8, 0xFFB5AA, 0xFFC46B, 0xFFA89B], glass: (0xFFFFFF, 0.72), thin: (0xFFFFFF, 0.42), cap: (0xFFFFFF, 0.62), cast: 0x8A2B33, ..EVENING };
/// Dark, but not black.
const DUSK: Colours = Colours { ground: 0x17335F, soft: 0xC6D6F5, band: 0x2F6FD0, panel: 0x23488A, hover: 0x234577, rest: 0x5478B4, sky: [0x1F4E9C, 0x2557A8, 0x1B4488, 0x4A9BF0, 0x163A75], glass: (0x1D3F78, 0.84), cap: (0x0A1F47, 0.62), cast: 0x081630, ..NIGHT };

impl Colours {
    pub fn look(look: Look, dark: bool) -> Colours {
        match look {
            Look::Field => FIELD,
            Look::Evening => EVENING,
            Look::Night => NIGHT,
            Look::LightSky => LIGHT_SKY,
            Look::LightField => LIGHT_FIELD,
            Look::LightEvening => LIGHT_EVENING,
            Look::Dusk => DUSK,
            Look::Windows if dark => NIGHT,
            Look::Windows | Look::Sky => SKY,
        }
    }

    /// The colours the person chose for everything on their PC, and nothing else.
    pub fn of(theme: Contrast) -> Colours {
        let Contrast { ground, ink, chosen, chosen_ink } = theme;
        Colours {
            ground, ink, soft: ink, band: ground, on_band: ink, panel: ground, hover: ground, rest: ground, hand: chosen, on: chosen_ink,
            sign: chosen, sign_ink: chosen_ink, glow: chosen, mark: ground, paper: ground, paper_ink: ink, paper_soft: ink, edges: true,
            sky: [ground; 5], glass: (ground, 1.0), thin: (ground, 1.0), cap: (ground, 1.0), shine: 0.0, cast: ground,
        }
    }

    /// The same, for words that stand on the sky, or on thin glass over it.
    pub fn on_sky(self) -> Colours {
        if self.edges { self } else { Colours { ink: self.on_band, soft: mix(self.on_band, self.sky[1], 0.86), ..self } }
    }

    /// The same, for what lies under the shape of what was picked: its words are light, and so is all else on it.
    pub fn lit(self) -> Colours {
        let over = |part| mix(self.on, self.hand, part);
        Colours { ground: self.hand, ink: self.on, soft: self.on, panel: over(0.2), hover: over(0.2), rest: over(0.34), hand: self.on, on: self.hand, ..self }
    }

    /// The same, for what stands on paper.
    pub fn on_paper(self) -> Colours {
        Colours { ground: self.paper, ink: self.paper_ink, soft: self.paper_soft, mark: if self.edges { self.mark } else { self.sign }, ..self }
    }
}

/// A number for a thing on the screen that stays the same while other things come and go.
pub fn number(of: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    hasher.finish().max(1)
}

/// `part` of the first colour over the second.
pub fn mix(over: Colour, under: Colour, part: f32) -> Colour {
    let one = |shift: u32| {
        let (a, b) = (((over >> shift) & 255) as f32, ((under >> shift) & 255) as f32);
        ((a * part + b * (1.0 - part)).round() as u32) << shift
    };
    one(16) | one(8) | one(0)
}

/// Fast at first, then it settles.
pub fn ease(since: Instant, takes: f32, motion: bool) -> f32 {
    if !motion {
        return 1.0;
    }
    let t = (since.elapsed().as_secs_f32() / takes).min(1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Everything one frame needs while it is drawn.
pub struct Scene<'a, 'p> {
    pub p: &'a mut Paint<'p>,
    pub c: Colours,
    /// What words and lines are drawn with right now.
    pub pen: Colour,
    pub spots: Vec<(Rect, Act)>,
    /// The same for people who hear the screen, and the words between.
    pub heard: Vec<(Option<Act>, Thing)>,
    /// What everything heard from here on is in, or 0.
    pub inside: u64,
    /// What the mouse is on, and what the keys are on if it should be shown.
    pub over: Option<Act>,
    pub focus: Option<Act>,
    pub motion: bool,
    pub caret: bool,
    /// The field that is being typed in.
    pub typing_in: Option<Act>,
    pub more: bool,
    pub pressed: Option<Act>,
    /// Presses only count inside this.
    pub room: Rect,
    pub wants: Vec<Want>,
    pub pictures: &'a speed_window::Pictures,
    /// What flows from one place to the next.
    pub flows: &'a mut Flows,
    /// Only to be looked at: nothing drawn now can be pressed or heard.
    pub mute: bool,
    /// Buttons stand on the sky now, and not on a page.
    pub on_sky: bool,
    /// Everything that can be picked on this page, in its order, and where it is.
    pub list: Vec<(u64, Rect)>,
    /// The page as it is now. What flows on it does not come from another one.
    pub place: u64,
    /// A shape for what the mouse is on was drawn already.
    pub in_rows: bool,
}

/// What is between two buttons, how tall one is, and what is around its words with and without a sign.
pub const GAP: f32 = 8.0;
pub const PLATE: f32 = 36.0;
const SIGNED: f32 = 58.0;
const UNSIGNED: f32 = 32.0;

/// The air around the parts of the window, and how round the largest of them are.
pub const AIR: f32 = 12.0;
pub const SHEET: f32 = 22.0;

impl Scene<'_, '_> {
    pub fn spot(&mut self, r: Rect, act: Act) {
        let r = r.within(self.room);
        if r.w > 0.0 && r.h > 0.0 && !self.mute {
            self.spots.push((r, act));
        }
    }

    /// Puts something in the list of what there is to hear.
    pub fn hear(&mut self, r: Rect, act: Option<Act>, mut id: u64, thing: Thing) -> u64 {
        if self.mute {
            return 0;
        }
        let place = r.within(self.room);
        // Two things may be called the same.
        while self.heard.iter().any(|h| h.1.id == id) {
            id = id.wrapping_add(1).max(1);
        }
        if place.w > 0.0 && place.h > 0.0 {
            self.heard.push((act, Thing { id, inside: self.inside, place, ..thing }));
        }
        id
    }

    /// Something that can be pressed.
    pub fn hear_button(&mut self, r: Rect, act: Act, name: String, on: bool) {
        let name = if on { format!("{name}, on") } else { name };
        self.hear(r, Some(act), number(act), Thing { role: Role::Button, name, ..Thing::default() });
    }

    pub fn hear_words(&mut self, r: Rect, name: &str) {
        self.hear(r, None, number(name), Thing { name: name.into(), ..Thing::default() });
    }

    pub fn is_pressed(&self, act: Act) -> bool {
        self.pressed == Some(act) && self.over == Some(act)
    }

    pub fn show_focus(&mut self, r: Rect, act: Act, ink: Colour) {
        if self.focus == Some(act) {
            self.p.ring(r, 15f32.min(r.h / 2.0), 3.0, ink);
        }
    }

    /// A level line with round ends.
    pub fn stripe(&mut self, r: Rect, c: Colour) {
        self.p.round(r, r.h / 2.0, c);
    }

    /// What is drawn from here on is so much paler. Gives what `faint` needs to end that.
    pub fn fade(&mut self, part: f32) -> f32 {
        let was = self.p.faint(1.0);
        self.p.faint(was * part);
        was
    }

    /// The same, standing.
    pub fn stripe_up(&mut self, r: Rect, c: Colour) {
        self.p.round(r, r.w / 2.0, c);
    }

    /// Where something is on its way to here. What belongs to another `place` does not come from there.
    pub fn glide(&mut self, what: impl Hash, place: u64, to: Rect) -> Rect {
        self.flows.go(number(what), place, to)
    }

    /// A solid place with round corners. Where colours cannot show it, it gets a line around it.
    pub fn slab(&mut self, r: Rect, round: f32, c: Colour) {
        self.p.round(r, round, c);
        if self.c.edges {
            self.p.ring(r, round, 2.0, self.c.ink);
        }
    }

    /// The same of glass, with light on its upper edge.
    pub fn pane(&mut self, r: Rect, round: f32, (c, part): (Colour, f32)) {
        let was = self.fade(part);
        self.p.round(r, round, c);
        self.p.faint(was);
        if self.c.edges {
            self.p.ring(r, round, 2.0, self.c.ink);
        } else if self.c.shine > 0.0 {
            self.p.clip(rect(r.x, r.y, r.w, round * 0.55));
            let was = self.fade(self.c.shine);
            self.p.ring(r, round, 1.25, 0xFFFFFF);
            self.p.faint(was);
            self.p.unclip();
        }
    }

    /// The dark below something that floats: close to it, and far around it.
    pub fn float(&mut self, r: Rect, round: f32) {
        if !self.c.edges {
            for (blur, down, part) in [(6.0, 2.5, 0.22), (42.0, 17.0, 0.42)] {
                self.p.cast(r, round, Cast { blur, down, colour: self.c.cast, part, inside: false });
            }
        }
    }

    /// Such a page, with whatever is on it drawn later.
    pub fn sheet(&mut self, r: Rect) {
        self.float(r, SHEET);
        self.slab(r, SHEET, self.c.ground);
        if !self.c.edges && self.c.ground == NIGHT.ground {
            let was = self.fade(0.15);
            self.p.ring(r, SHEET, 1.25, 0xFFFFFF);
            self.p.faint(was);
        }
    }

    pub fn width(&self, text: &str) -> f32 {
        self.p.words(&wide(text), PLAIN, None).w
    }

    /// Words with their top left corner here. Gives how wide and tall they are.
    pub fn say(&mut self, x: f32, y: f32, text: &str, font: Font, ink: Colour, limit: Option<(f32, u32)>) -> (f32, f32) {
        let words = self.p.words(&wide(text), font, limit);
        self.p.write(&words, x, y, ink);
        self.hear_words(rect(x, y, words.w, words.h), text);
        (words.w, words.h)
    }

    /// The same without being heard, because the row it is in says it already.
    pub fn put(&mut self, x: f32, y: f32, text: &str, font: Font, ink: Colour, most: f32) -> f32 {
        let words = self.p.words(&wide(text), font, Some((most.max(1.0), 1)));
        self.p.write(&words, x, y, ink);
        words.w
    }

    /// Ends at `right`.
    pub fn put_right(&mut self, right: f32, y: f32, text: &str, font: Font, ink: Colour) -> f32 {
        let words = self.p.words(&wide(text), font, None);
        self.p.write(&words, right - words.w, y, ink);
        words.w
    }

    /// Words that can be pressed, in the middle of a row of height `h`. Gives how wide they are.
    #[expect(clippy::too_many_arguments)]
    pub fn button(&mut self, x: f32, y: f32, h: f32, text: &str, act: Act, on: bool, most: f32) -> f32 {
        let words = self.p.words(&wide(text), PLAIN, Some((most, 1)));
        // It gives a little under the finger.
        let down = if self.is_pressed(act) { 1.5 } else { 0.0 };
        let top = y + (h - words.h) / 2.0 + down;
        self.p.write(&words, x, top, self.pen);
        let under = rect(x, top + words.baseline + 5.0, words.w, if on { 3.5 } else { 2.0 });
        // The line below what was chosen goes over to what is chosen now.
        let group = match act {
            Act::Sort(_) | Act::Tree => Some(0),
            Act::Which(_) => Some(1),
            _ => None,
        };
        if on && let Some(group) = group {
            let place = self.place;
            let to = self.glide(("under", group), place, rect(under.x, 0.0, under.w, under.h));
            self.stripe(rect(to.x, under.y, to.w, under.h), if self.c.edges { self.pen } else { self.c.hand });
        } else if on || self.over == Some(act) {
            self.stripe(under, self.pen);
        }
        let wide_as = words.w.max(44.0);
        let r = rect(x - (wide_as - words.w) / 2.0, y, wide_as, h);
        self.show_focus(rect(x - 7.0, y + 4.0, words.w + 14.0, h - 8.0), act, self.pen);
        self.spot(r, act);
        self.hear_button(r, act, text.into(), on);
        words.w
    }

    /// How wide a button with this on it is.
    pub fn plate_width(&self, text: &str, sign: Option<Drawing>) -> f32 {
        self.width(text) + if sign.is_some() { SIGNED } else { UNSIGNED }
    }

    /// A button that looks like one: words and a sign on a ground of their own. It stands in the middle of a row of height
    /// `h`. Gives how wide it is.
    #[expect(clippy::too_many_arguments)]
    pub fn plate(&mut self, x: f32, y: f32, h: f32, text: &str, sign: Option<Drawing>, act: Act, on: bool, most: f32) -> f32 {
        let around = if sign.is_some() { SIGNED } else { UNSIGNED };
        let words = self.p.words(&wide(text), PLAIN, Some((most - around, 1)));
        let r = rect(x, y + (h - PLATE) / 2.0, words.w + around, PLATE);
        let over = self.over == Some(act);
        let ground = self.c.panel;
        // It gives a little under the finger.
        let shown = if self.pressed == Some(act) && over { rect(r.x + 2.0, r.y + 1.5, r.w - 4.0, r.h - 3.0) } else { r };
        let on_sky = self.on_sky && !self.c.edges;
        let ground = if on { self.c.hand } else if on_sky { self.c.cap.0 } else if over { mix(self.c.hand, ground, 0.16) } else { ground };
        let was = self.fade(if on_sky && !on { if over { 0.9 } else { self.c.cap.1 } } else { 1.0 });
        self.p.round(shown, PLATE / 2.0, ground);
        self.p.faint(was);
        if self.c.edges {
            self.p.ring(shown, PLATE / 2.0, if over { 3.0 } else { 2.0 }, self.c.ink);
        }
        let mut left = r.x + 16.0;
        if let Some(sign) = sign {
            let at = rect(r.x + 12.0, r.y + (PLATE - 20.0) / 2.0, 20.0, 20.0);
            // Its colours need a light ground behind them.
            if on || on_sky {
                self.p.round(rect(at.x - 6.0, at.y - 4.0, 30.0, 28.0), 14.0, if on { self.c.ground } else { self.c.glass.0 });
            }
            self.sign(sign, at.x - if on || on_sky { 1.0 } else { 0.0 }, at.y, 20.0, false);
            left = at.right() + 10.0;
        }
        let ink = if on { self.c.on } else if on_sky { self.c.on_band } else { self.c.ink };
        self.p.write(&words, left, r.y + (PLATE - words.h) / 2.0, ink);
        if self.focus == Some(act) {
            self.p.ring(rect(r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0), PLATE / 2.0 + 4.0, 3.0, if on_sky { self.c.glow } else { self.c.ink });
        }
        self.spot(rect(r.x, y, r.w, h), act);
        self.hear_button(r, act, text.into(), on);
        r.w
    }

    /// Buttons next to each other, on as many lines as they need. Gives where the line below them starts.
    pub fn flow(&mut self, buttons: &[(String, Option<Drawing>, Act, bool)], x0: f32, y: f32, right: f32) -> f32 {
        let (mut x, mut y) = (x0, y);
        for (text, sign, act, on) in buttons {
            if x > x0 && x + self.plate_width(text, *sign) > right {
                (x, y) = (x0, y + TALL);
            }
            x += self.plate(x, y, TALL, text, *sign, *act, *on, right - x0) + GAP;
        }
        if buttons.is_empty() { y } else { y + TALL }
    }

    pub fn shape64(&mut self, drawing: Drawing, x: f32, y: f32, size: f32) {
        for (colour, path) in drawing {
            self.p.shape(path, rect(0.0, 0.0, 64.0, 64.0), rect(x, y, size, size), true, *colour);
        }
    }

    /// The small sign beside something that can be done. Paler if it cannot be done now.
    pub fn sign(&mut self, sign: Drawing, x: f32, y: f32, size: f32, pale: bool) {
        // On a dark ground the deeper colours are too close to it.
        let dusk = self.c.ground == DUSK.ground;
        let light = |colour| match colour {
            0x1466F0 if dusk => 0x7DB2FF,
            0x8DB9FF if dusk => 0xE3EEFF,
            0x1466F0 => 0x3F8BFF,
            0x53688F if dusk => 0xA9BDE2,
            0x53688F => 0x7F97C4,
            other => other,
        };
        for (n, (colour, path)) in sign.iter().enumerate() {
            // Where everything has the same colour, a gap around each part keeps it apart from the one below.
            if self.c.edges && n > 0 && *colour != 0xFFFFFF {
                for (a, b) in [(-1.0, -1.0), (0.0, -1.4), (1.0, -1.0), (1.4, 0.0), (1.0, 1.0), (0.0, 1.4), (-1.0, 1.0), (-1.4, 0.0)] {
                    self.p.shape(path, rect(0.0, 0.0, 24.0, 24.0), rect(x + a, y + b, size, size), true, self.c.ground);
                }
            }
            let colour = &if dusk || self.c.ground == NIGHT.ground { light(*colour) } else { *colour };
            // In a contrast theme what is drawn in white stays open, or it could not be told apart.
            let colour = if self.c.edges { if *colour == 0xFFFFFF { self.c.ground } else { self.c.ink } } else if pale { mix(*colour, self.c.panel, 0.4) } else { *colour };
            self.p.shape(path, rect(0.0, 0.0, 24.0, 24.0), rect(x, y, size, size), true, colour);
        }
    }

    /// How full something is.
    pub fn bar(&mut self, r: Rect, part: f32, (rest, fill): (Colour, Colour)) {
        let round = r.h / 2.0;
        self.p.round(r, round, rest);
        if part > 0.0 {
            // Even a little of it is a whole round end.
            self.p.round(rect(r.x, r.y, (r.w * part.min(1.0)).max(r.h), r.h), round, fill);
        }
        if self.c.edges {
            self.p.ring(r, round, 2.0, self.c.ink);
        }
    }

    /// The colour a program shines with, if its sign is there already.
    pub fn glow(&self, path: &str) -> Option<Colour> {
        [32, 48, 256].into_iter().find_map(|size| self.pictures.get(&Want { path: wide(path), time: 0, size, page: None }).flatten()).map(|p| p.glow())
    }

    /// The sign that Windows shows for a program, or our own until it is there.
    pub fn program(&mut self, path: &str, x: f32, y: f32, size: f32) {
        // This one only carries services and has no sign of its own.
        if path.to_ascii_lowercase().ends_with(r"\svchost.exe") {
            return self.sign(drawings::sign::GEAR, x, y, size, false);
        }
        if !path.is_empty() {
            let dots = if size * self.p.scale() <= 34.0 { 32 } else if size * self.p.scale() <= 50.0 { 48 } else { 256 };
            let want = Want { path: wide(path), time: 0, size: dots, page: None };
            let picture: Option<Option<Arc<Picture>>> = self.pictures.get(&want);
            if let Some(Some(picture)) = picture {
                return self.p.picture(&picture, rect(x, y, size, size));
            }
            if picture.is_none() {
                self.wants.push(want);
                return;
            }
        }
        self.shape64(drawings::APP, x, y, size);
    }

    /// How something went over time, the newest on the right. `top` is what the whole height stands for.
    pub fn hills(&mut self, r: Rect, values: impl ExactSizeIterator<Item = f32>, all: usize, top: f32, ground: Colour, ink: Colour) {
        let round = 14f32.min(r.h / 4.0);
        self.p.round(r, round, ground);
        self.curve(rect(r.x, r.y, r.w, r.h), values, all, top, ink, round);
        if self.c.edges {
            self.p.ring(r, round, 2.0, self.c.ink);
        }
    }

    /// The curve alone, on whatever is there. `round` is how round the lower corners are.
    pub fn curve(&mut self, r: Rect, values: impl ExactSizeIterator<Item = f32>, all: usize, top: f32, ink: Colour, round: f32) {
        let (count, step) = (values.len(), r.w / (all.max(2) - 1) as f32);
        if count < 2 {
            return;
        }
        let from = r.right() - (count - 1) as f32 * step;
        // Every point is a little like the ones beside it, so that one look at the PC is not a needle.
        let raw: Vec<f32> = values.map(|v| (v / top).clamp(0.0, 1.0)).collect();
        let near = |n: usize| (raw[n.saturating_sub(1)] + raw[n] * 2.0 + raw[(n + 1).min(count - 1)]) / 4.0;
        let points: Vec<[f32; 2]> = (0..count).map(|n| [from + n as f32 * step, r.bottom() - (near(n) * r.h * 0.96).max(1.5)]).collect();
        let slope = |n: usize| (points[(n + 1).min(count - 1)][1] - points[n.saturating_sub(1)][1]) / 6.0;
        let low = r.bottom();
        let mut line = if from <= r.x + 0.5 { Outline::at(from + round, low).round(from, low - round, true) } else { Outline::at(from, low) }.line(from, points[0][1].min(low - round));
        for n in 1..count {
            let (a, b) = (points[n - 1], points[n]);
            line = line.curve([a[0] + step / 3.0, a[1] + slope(n - 1)], [b[0] - step / 3.0, b[1] - slope(n)], b);
        }
        line = line.line(r.right(), low - round).round(r.right() - round, low, false);
        self.p.clip(r);
        self.p.hill(&line, (r.y, low), ink, if self.c.edges { (1.0, 1.0) } else { (1.0, 0.62) });
        self.p.unclip();
    }

    /// The marked part of words being typed, the words, and the mark where the next letter goes.
    pub fn typing(&mut self, words: &Words, field: &Field, x: f32, y: f32, ground: Colour) {
        let marked = field.marked();
        if !marked.is_empty() {
            let (left, top, tall) = words.caret(marked.start);
            let (right, ..) = words.caret(marked.end);
            self.p.fill(rect(x + left, y + top + tall * 0.08, right - left, tall * 0.84), mix(self.pen, ground, 0.25));
        }
        self.p.write(words, x, y, self.pen);
        if self.caret {
            let (left, top, tall) = words.caret(field.caret());
            self.p.fill(rect(x + left - 1.0, y + top + tall * 0.08, 2.0, tall * 0.84), self.pen);
        }
    }

    /// The same, with the mark only if this is the field that is being typed in.
    pub fn typing_if(&mut self, words: &Words, field: &Field, x: f32, y: f32, act: Act) {
        let caret = self.caret;
        self.caret = caret && self.typing_in == Some(act);
        let ground = self.c.ground;
        self.typing(words, field, x, y, ground);
        self.caret = caret;
    }

    /// A sign that says how something is. It keeps its colour everywhere.
    pub fn shape_sign(&mut self, drawing: Drawing, x: f32, y: f32, size: f32) {
        self.sign(drawing, x, y, size, false);
    }

    /// The mark beside what is chosen.
    pub fn tick(&mut self, x: f32, y: f32, size: f32, ink: Colour) {
        self.p.shape("M1 13l4-4 5 5L20 3l4 4L10 22z", rect(0.0, 0.0, 24.0, 24.0), rect(x, y, size, size), true, ink);
    }

    /// The name of a group with a line below it, as wide as the page. Gives where its content starts.
    pub fn head(&mut self, x: f32, y: f32, w: f32, text: &str, more: &str) -> f32 {
        self.head_with(None, x, y, w, text, more)
    }

    /// The same with a sign in front, for a part whose lines have none.
    pub fn head_with(&mut self, sign: Option<Drawing>, x: f32, y: f32, w: f32, text: &str, more: &str) -> f32 {
        let left = if let Some(sign) = sign {
            self.sign(sign, x, y + 2.0, 22.0, false);
            32.0
        } else {
            0.0
        };
        let (wide_as, tall) = self.say(x + left, y, text, HEAD, self.c.ink, Some((w - left, 1)));
        let wide_as = wide_as + left;
        if !more.is_empty() {
            self.say(x + wide_as + 10.0, y + 4.0, more, SMALL, self.c.soft, Some(((w - wide_as - 10.0).max(1.0), 1)));
        }
        self.stripe(rect(x, y + tall + 7.0, w, 2.5), if self.c.edges { self.c.ink } else { self.c.hand });
        y + tall + 14.0
    }
}

/// The handle of a scroll bar, and where it can be pressed.
pub fn scroll_bar(s: &mut Scene, act: Act, x: f32, top: f32, tall: f32, press: Rect) {
    let hover = s.over == Some(act) || s.is_pressed(act);
    let colour = if s.c.edges { s.c.ink } else if hover { s.c.hand } else { s.c.rest };
    let thick = if hover { 9.0 } else { 7.0 };
    s.p.round(rect(x + 4.0 - thick / 2.0, top + 3.0, thick, tall - 6.0), thick / 2.0, colour);
    s.spot(press, act);
}

/// What is behind everything. It is drawn once, and then only shown.
pub fn behind(s: &mut Scene, r: Rect, part: f32) {
    if s.c.edges {
        return s.p.fill(r, s.c.ground);
    }
    if s.p.aside_begin(1, number(s.c.sky), (r.w, r.h)) {
        sky(s.p, r, &s.c.sky);
        s.p.aside_end();
    }
    if s.p.has_aside(1) {
        let was = s.fade(part);
        s.p.show_aside(1, (r.x, r.y), r);
        s.p.faint(was);
    } else {
        sky(s.p, r, &s.c.sky);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How well one colour can be read on the other. 4.5 is what small words need.
    fn reads(a: Colour, b: Colour) -> f32 {
        let light = |c: Colour| {
            let one = |shift: u32| {
                let v = ((c >> shift) & 255) as f32 / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * one(16) + 0.7152 * one(8) + 0.0722 * one(0) + 0.05
        };
        (light(a) / light(b)).max(light(b) / light(a))
    }

    #[test]
    fn all_words_can_be_read() {
        for look in crate::Look::ALL {
            let name = look.name();
            let c = Colours::look(look, false);
            assert!(reads(c.hand, c.on) >= 4.5 && c.hand != c.ground, "{name}, hand");
            let paper = c.on_paper();
            let all = [
                ("page", c.ink, c.ground), ("soft", c.soft, c.ground), ("mouse on it", c.ink, c.hover), ("soft, mouse on it", c.soft, c.hover), ("panel", c.ink, c.panel), ("not now", c.soft, c.panel),
                ("band", c.on_band, c.band), ("hand", c.on, c.hand), ("signpost", c.sign_ink, c.sign), ("mark", c.ink, c.mark),
                ("paper", paper.ink, paper.ground), ("soft on paper", paper.soft, paper.ground), ("mark on paper", paper.ink, paper.mark),
            ];
            // On the sky, and on glass over it, wherever the bright shape is not.
            for (n, sky) in c.sky.into_iter().enumerate().filter(|s| s.0 != 3) {
                let (thin, cap) = (mix(c.thin.0, sky, c.thin.1), mix(c.cap.0, sky, c.cap.1));
                for (what, ink, under) in [("sky", c.on_band, sky), ("thin glass", c.on_band, thin), ("button on the sky", c.on_band, cap), ("soft on the sky", c.on_sky().soft, sky)] {
                    assert!(reads(ink, under) >= 4.5, "{name}, {what} {n}: {}", reads(ink, under));
                }
            }
            for (n, sky) in c.sky.into_iter().enumerate() {
                let glass = mix(c.glass.0, sky, c.glass.1);
                assert!(reads(c.ink, glass) >= 4.5, "{name}, glass {n}: {}", reads(c.ink, glass));
            }
            for (what, ink, under) in all {
                assert!(reads(ink, under) >= 4.5, "{name}, {what}: {}", reads(ink, under));
            }
        }
    }
}
