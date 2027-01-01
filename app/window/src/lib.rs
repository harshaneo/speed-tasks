//! A window, its drawing and its text, shared by every Speed app.
//!
//! An app says what to draw and gets told what the person does. Everything that talks to Windows is in
//! `windows.rs`, so our own system can take its place later.

mod flow;
mod shape;
mod sky;
mod windows;

/// Whether this is a shape in the short notation the drawings are written in.
pub fn can_draw(path: &str) -> bool {
    shape::read(path).is_some()
}

pub use flow::{Cast, Drum, Flows, Row, Spring};
pub use shape::Step;
pub use sky::{Outline, sky};
pub use windows::{film_about, film_made_up, film_make, film_start, picture_about, picture_as, picture_seen, picture_small, many_pictures, Bell, Contrast, Paint, Picture, Pictures, Pointer, Want, Window, Words, contrast_wanted, extras_of, facts_of, seal_of, Shield, guards, unlisted_guard, virus_list_date, let_in_front, Copied, print_file, ask_admin, run_as_admin, run_with_right, copy_files, copy_text, dark_wanted, fonts_from, forget_files, has_files, has_picture, has_text, motion_wanted, open_window, Lies, Reach, leave, open_with, paste_files, paste_picture, paste_text, put_on_desktop, run_file, start_of_text, when_it_breaks};

/// What a picture is turned into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    Jpg,
    Png,
    /// A PNG that cannot be seen through, for a page of paper.
    Paper,
}

/// A picture as a file, and what is known of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Made {
    pub bytes: Vec<u8>,
    pub wide: u32,
    pub high: u32,
    /// So many pictures are in the file it comes from. A film of pictures (GIF) and a scan can have more.
    pub pages: u32,
    /// The colours it means (an ICC profile). Empty if they are the usual ones.
    pub colours: Vec<u8>,
}

/// A photo to be counted, not shown: its dots as blue, green and red, line by line from the top.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub wide: u32,
    pub high: u32,
    /// How big the photo really is.
    pub full: (u32, u32),
    pub dots: Vec<u8>,
}

/// What is known of a film or a song. Times are in tenths of a microsecond, as Windows counts them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Film {
    /// As it is seen. Zero if there are no pictures in it.
    pub wide: u32,
    pub high: u32,
    pub long: u64,
    pub sound: bool,
    /// So many bits a second for the pictures, if the file says so, and so many pictures a second.
    pub bits: u32,
    pub rate: f64,
    /// Its pictures can go into a new file just as they are.
    pub keeps: bool,
    /// Windows can read its pictures here.
    pub reads: bool,
}

/// Why it did not work with a film.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilmNo {
    /// Broken, or of a kind that this Windows cannot read.
    CannotRead,
    NoRoom,
    Stopped,
    Other(u32),
}

/// What happens to the pictures of a film.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shots {
    /// They go into the new one as they are. Then it can only start at certain pictures.
    Same,
    /// In this size, as it is seen, and with about so many bits a second.
    New { wide: u32, high: u32, bits: u32 },
    Gone,
}

/// And to its sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Same,
    New(u32),
    /// Only sound, as a file of its own, with up to so many bits a second.
    Mp3(u32),
    Gone,
}

/// How one film becomes another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    /// From here to there. None is all of it.
    pub part: Option<(u64, u64)>,
    pub seen: Shots,
    pub heard: Sound,
}

/// Something that Windows or another app adds to a right click.
#[derive(Clone, Debug, PartialEq)]
pub struct Extra {
    pub text: String,
    /// The one it belongs to, by its place in the list.
    pub inside: Option<usize>,
    /// It only leads to those that belong to it.
    pub opens: bool,
}

/// What Windows knows about a file, besides its name, size and dates.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub wide_high: Option<(u32, u32)>,
    /// How long a film or a song is, in tenths of a microsecond.
    pub long: Option<u64>,
    pub maker: Option<String>,
    pub camera: Option<String>,
    /// As Windows counts time.
    pub taken: Option<u64>,
    pub title: Option<String>,
    pub author: Option<String>,
    /// Who saved it the last time, and the app and the company it was made in.
    pub saved_by: Option<String>,
    pub app: Option<String>,
    pub company: Option<String>,
    pub owner: Option<String>,
    /// All who may change it.
    pub may: Vec<String>,
}

/// An antivirus program, as Windows knows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Guard {
    pub name: String,
    pub on: bool,
    /// Whether its list of viruses is new enough, as it says itself.
    pub fresh: bool,
}

/// Who put their name to a program, so that nobody can change it without that being seen.
#[derive(Clone, Debug, PartialEq)]
pub enum Seal {
    /// There is none, or it is kept somewhere else, as for most of Windows itself.
    None,
    /// It is whole, and Windows trusts whoever it is.
    Good(String),
    /// The file was changed after it was signed.
    Broken,
    /// Windows does not know them, or does not trust them any more.
    Doubtful(String),
}

/// A place on the screen. Sizes are the same on every screen; sharper screens just use more dots for them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    /// The part that both cover.
    pub fn within(&self, other: Rect) -> Rect {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        rect(x, y, (self.right().min(other.right()) - x).max(0.0), (self.bottom().min(other.bottom()) - y).max(0.0))
    }
}

/// Red, green and blue, as in 0xRRGGBB.
pub type Colour = u32;

/// How words look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font {
    pub size: f32,
    /// Space between letters, and height of a line, both as a part of the size.
    pub spacing: f32,
    pub line: f32,
}

/// Which part of the window a point is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Inside,
    /// Drags the window, as a title bar does.
    Bar,
    /// The button that makes the window fill the screen. Windows shows its layouts there.
    Maximise,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Move { x: f32, y: f32, held: Held },
    Leave,
    Down { x: f32, y: f32, button: Button, twice: bool, held: Held },
    /// The left button was let go.
    Up { x: f32, y: f32, held: Held },
    /// Windows took the mouse away while the button was down.
    Lost,
    /// Turned towards the person is positive. One click of a wheel is 1.
    Wheel { x: f32, y: f32, by: f32, held: Held },
    /// A key, by its Windows number.
    Key { key: u16, held: Held },
    KeyUp { key: u16, held: Held },
    /// One piece of typed text.
    Typed(u16),
    /// The person came to this window, or left it.
    Active(bool),
    /// Something rang the bell from another thread.
    Rang,
    /// The time asked for with `Window::wake_in` has passed.
    Woke,
    /// A drive came or went.
    Drives,
    /// Light, dark or another setting changed.
    Settings,
}

/// What something on the screen is, for people who hear the screen instead of seeing it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    /// Only words.
    #[default]
    Words,
    Button,
    /// One of a few, of which one is on.
    Choice,
    /// Something that can be ticked, whatever else is ticked.
    Tick,
    Tab,
    Row,
    /// A line of a menu.
    Line,
    /// Where words are typed.
    Field,
    /// These three only hold others.
    Tabs,
    List,
    Menu,
    /// It holds others too, and nothing else counts while it is there.
    Dialog,
}

/// Something on the screen, for people who hear the screen instead of seeing it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thing {
    /// Stays the same for as long as it is the same thing, wherever it is drawn. Never 0.
    pub id: u64,
    /// The thing that holds it, or 0 for the window itself.
    pub inside: u64,
    pub role: Role,
    pub name: String,
    /// What was typed in it.
    pub value: String,
    /// Heard after the name, if the person wants to know more.
    pub more: String,
    /// The keys that do the same.
    pub keys: String,
    pub place: Rect,
    /// Picked or chosen, if it can be.
    pub on: Option<bool>,
    /// "3 of 12".
    pub count: Option<(usize, usize)>,
}

/// Everything there is to hear in a window, in the order it is heard.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    pub things: Vec<Thing>,
    /// Where the keys go.
    pub focus: Option<u64>,
    /// Said aloud as soon as it changes.
    pub news: String,
}

/// What a person does through a program that reads the screen to them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Touch {
    Press,
    /// Bring the keys there.
    Focus,
    Pick { on: bool, only: bool },
    Fill(Vec<u16>),
}

pub trait App {
    /// Draws the whole window. True if something is still moving and it should be called again right away.
    fn draw(&mut self, paint: &mut Paint) -> bool;
    fn event(&mut self, event: Event);
    fn part(&self, x: f32, y: f32) -> Part;
    /// The person wants to close the window. False keeps it open, for example to ask something first.
    fn may_close(&mut self) -> bool {
        true
    }
    /// Files are held over this point. The answer is shown at the mouse, by whichever app they come from.
    fn load_over(&mut self, _load: &Load, _x: f32, _y: f32, _held: Held) -> Fate {
        Fate::Nothing
    }
    /// They were taken away again, or the person changed their mind.
    fn load_gone(&mut self) {}
    /// They were let go here.
    fn load_dropped(&mut self, _load: &Load, _x: f32, _y: f32, _held: Held) -> Fate {
        Fate::Nothing
    }
    /// What went out with `Window::take_out` was let go somewhere, also in this window, or nowhere.
    fn taken_out(&mut self, _dropped: bool) {}
    /// What there is to hear, as it was drawn last.
    fn heard(&self) -> Option<&Heard> {
        None
    }
    /// False if it is not there any more.
    fn touch(&mut self, _thing: u64, _how: Touch) -> bool {
        false
    }
    /// Whether files are still being worked on. Until then the app they came from keeps them as they are.
    fn is_busy(&self) -> bool {
        false
    }
}

/// Files that are dragged over the window, by this app itself or by another one.
#[derive(Clone, Debug, PartialEq)]
pub struct Load {
    pub files: Vec<Vec<u16>>,
    /// They came from this window, went out of it, and are back now.
    pub ours: bool,
    /// What the app they come from agrees to.
    pub may_copy: bool,
    pub may_move: bool,
    /// The other app would rather have them copied.
    pub rather_copy: bool,
}

impl Load {
    /// Whether they are copied, with these keys held down. Otherwise they move.
    pub fn is_copy(&self, held: Held) -> bool {
        match (self.may_copy, self.may_move) {
            (true, true) => held.ctrl || (self.rather_copy && !held.shift),
            (copy, _) => copy,
        }
    }
}

/// What happens to dragged files if they are let go right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Nothing,
    Copy,
    Move,
}

/// The key numbers apps use.
pub mod key {
    pub const BACKSPACE: u16 = 0x08;
    pub const TAB: u16 = 0x09;
    pub const ENTER: u16 = 0x0D;
    pub const ESCAPE: u16 = 0x1B;
    pub const PAGE_UP: u16 = 0x21;
    pub const PAGE_DOWN: u16 = 0x22;
    pub const END: u16 = 0x23;
    pub const HOME: u16 = 0x24;
    pub const LEFT: u16 = 0x25;
    pub const UP: u16 = 0x26;
    pub const RIGHT: u16 = 0x27;
    pub const DOWN: u16 = 0x28;
    pub const INSERT: u16 = 0x2D;
    pub const DELETE: u16 = 0x2E;
    pub const CTRL: u16 = 0x11;
    /// The one with a small list on it.
    pub const MENU: u16 = 0x5D;
    pub const F2: u16 = 0x71;
    pub const F3: u16 = 0x72;
    pub const F4: u16 = 0x73;
    pub const F10: u16 = 0x79;
    pub const F11: u16 = 0x7A;
    pub const F5: u16 = 0x74;
    pub const F6: u16 = 0x75;
}

/// Text the way Windows keeps it.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}
