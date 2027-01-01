//! Every drawing, all our own: real things in solid colour, with a light and a shaded side.
//! The big ones stand on a box of 64, the small signs beside what you can do on one of 24.

use speed_window::Colour;

pub type Drawing = &'static [(Colour, &'static str)];

const WHITE: Colour = 0xFFFFFF;

const BLUE: Colour = 0x1466F0;
const PALE: Colour = 0x8DB9FF;
const SKY: Colour = 0x38B6FF;
const DEEP: Colour = 0x0B1F44;
const YELLOW: Colour = 0xFFC61A;
const AMBER: Colour = 0xE08A00;
const GREEN: Colour = 0x12A150;
const LEAF: Colour = 0x5FD68C;
const RED: Colour = 0xE5261F;
const PINK: Colour = 0xD4148A;
const VIOLET: Colour = 0x5B2BE0;
const ORANGE: Colour = 0xF07800;
const STEEL: Colour = 0x8EA4C8;
const SILVER: Colour = 0xDCE6F7;
const SLATE: Colour = 0x53688F;

// ---------- Folders, and what lies on them ----------

// ---------- The PC and what is on it ----------

// ---------- Files ----------
pub const APP: Drawing = &[(BLUE, "M4 8h56v48H4z"), (DEEP, "M4 8h56v10H4z"), (WHITE, "M9 11h5v4H9zM17 11h5v4h-5z"), (YELLOW, "M13 25h16v11H13z"), (PALE, "M35 25h16v11H35zM13 41h16v9H13z"), (LEAF, "M35 41h16v9H35z")];

// ---------- Signs, on a box of 24 ----------
pub mod sign {
    use super::*;

    pub const LOCK: Drawing = &[(STEEL, "M6 11V7.5a6 6 0 0 1 12 0V11h-3.5V7.5a2.5 2.5 0 0 0-5 0V11z"), (BLUE, "M3 10h18v13H3z"), (YELLOW, "M10.5 14h3v5h-3z")];
    pub const DELETE: Drawing = &[(RED, "M4 8h16l-2 15H6z"), (0xA31510, "M2 3h7V1h6v2h7v4H2z")];
    pub const PICK: Drawing = &[(GREEN, "M1 13l4-4 5 5L20 4l4 4-14 14z")];
    pub const FOLDER: Drawing = &[(AMBER, "M2 4h7l2 3h11v3H2z"), (YELLOW, "M2 9h20v12H2z"), (GREEN, "M15 12h4v4h4v4h-4v4h-4v-4h-4v-4h4z")];
    pub const BIG: Drawing = &[(LEAF, "M2 14h5v8H2z"), (GREEN, "M9.5 8h5v14h-5z"), (BLUE, "M17 2h5v20h-5z")];
    pub const UNDO: Drawing = &[(ORANGE, "M10 1v6h5a7.5 7.5 0 0 1 0 15H6v-4.5h9a3 3 0 0 0 0-6h-5v6L1 9z")];

    // ---------- On the strong colour at the very top, and what the looks are called after ----------
    pub const LOOKS: Drawing = &[(PALE, "M0.5 12a11.5 11.5 0 1 1 23 0a11.5 11.5 0 1 1-23 0zM13 17.5a3 3 0 1 1 6 0a3 3 0 1 1-6 0z"), (RED, "M3.5 14a3 3 0 1 1 6 0a3 3 0 1 1-6 0z"), (GREEN, "M6 6.5a3 3 0 1 1 6 0a3 3 0 1 1-6 0z"), (ORANGE, "M13.5 8a3 3 0 1 1 6 0a3 3 0 1 1-6 0z")];
    pub const AS_WINDOWS: Drawing = &[(WHITE, "M3 4h18v12.5H3zM10 16.5h4v2.5h-4zM7 19h10v2H7z"), (DEEP, "M12 6h7v8.5h-7z")];
    pub const SKY_LOOK: Drawing = &[(YELLOW, "M11.5 8a4.5 4.5 0 1 1 9 0a4.5 4.5 0 1 1-9 0z"), (WHITE, "M6.5 20a4 4 0 0 1 0-8a5 5 0 0 1 9.5-1a4.5 4.5 0 0 1 1.5 9z")];
    pub const FIELD_LOOK: Drawing = &[(WHITE, "M11 11h2v11h-2z"), (0xC9F5B8, "M12 17A10 10 0 0 1 2 7A10 10 0 0 1 12 17z"), (YELLOW, "M12 12A10 10 0 0 1 22 2A10 10 0 0 1 12 12z")];
    pub const EVENING_LOOK: Drawing = &[(YELLOW, "M4.5 15a7.5 7.5 0 0 1 15 0z"), (WHITE, "M2.5 16.5h19v2h-19zM6 20h12v2H6z")];
    pub const NIGHT_LOOK: Drawing = &[(YELLOW, "M13.5 3a9.5 9.5 0 1 0 7.5 13.5A9 9 0 0 1 13.5 3z"), (WHITE, "M18.5 4l1.2 2.8L22.5 8l-2.8 1.2L18.5 12l-1.2-2.8L14.5 8l2.8-1.2z")];

    // ---------- To begin and to end ----------
    pub const START: Drawing = &[(GREEN, "M4 1l18 11L4 23z")];
    pub const STOP: Drawing = &[(RED, "M3 3h18v18H3z")];
    pub const PAUSE: Drawing = &[(ORANGE, "M3 2h7v20H3zM14 2h7v20h-7z")];
    pub const ONCE: Drawing = &[(BLUE, "M2 2l13 10L2 22zM17 2h4.5v20H17z")];
    /// A window with its cross: it closes by itself.
    pub const CLOSE_KIND: Drawing = &[(BLUE, "M1 2h22v5H1z"), (PALE, "M1 7h22v14H1z"), (RED, "M8 9l4 3.5L16 9l2 2-4 3.5 4 3.5-2 2-4-3.5L8 20l-2-2 4-3.5L6 11z")];
    pub const PREVIOUS: Drawing = &[(BLUE, "M16 1l4 4-7 7 7 7-4 4L5 12z")];
    pub const NEXT: Drawing = &[(BLUE, "M8 1l11 11L8 23l-4-4 7-7-7-7z")];
    pub const REPEAT: Drawing = &[(BLUE, "M12 4a9.5 9.5 0 1 0 9.5 9.5h-4A5.5 5.5 0 1 1 12 8v4l7-6-7-6z")];
    pub const PLUS: Drawing = &[(GREEN, "M9.5 2h5v7.5H22v5h-7.5V22h-5v-7.5H2v-5h7.5z")];

    // ---------- To look at something, and to know more ----------
    pub const ASK: Drawing = &[(ORANGE, "M1 12a11 11 0 1 1 22 0a11 11 0 1 1-22 0z"), (WHITE, "M7.5 5h9v8h-3v2.5h-3v-5h3V8h-6zM10.5 17h3v3h-3z")];
    pub const EYE: Drawing = &[(BLUE, "M0 12L6 5h12l6 7-6 7H6z"), (WHITE, "M7.5 12a4.5 4.5 0 1 1 9 0a4.5 4.5 0 1 1-9 0z"), (DEEP, "M9.7 12a2.3 2.3 0 1 1 4.6 0a2.3 2.3 0 1 1-4.6 0z")];
    pub const GLOBE: Drawing = &[(SKY, "M1 12a11 11 0 1 1 22 0a11 11 0 1 1-22 0z"), (GREEN, "M4.5 4.5L11 2.5l2.5 5-3.5 3-1 5-4.5-2-2.5-5zM14 12l7-1 .5 3-4.5 7-3.5-3z")];
    pub const SHIELD: Drawing = &[(GREEN, "M12 0l10 3.5V12l-3 7-7 5-7-5-3-7V3.5z"), (WHITE, "M5.5 11.5l2.5-2.5 2.8 2.8L16 6.5 18.5 9l-7.7 7.7z")];
    pub const ADMIN: Drawing = &[(BLUE, "M12 0l10 3.5V12l-3 7-7 5-7-5-3-7V3.5z"), (YELLOW, "M12 0l10 3.5V12H12zM12 12v12l-7-5-3-7z")];
    pub const NUMBER: Drawing = &[(0x7C4DFF, "M6 2h3.5v20H6zM14.5 2H18v20h-3.5z"), (0x7C4DFF, "M1 6.5h22V10H1zM1 14h22v3.5H1z")];

    // ---------- Windows, addresses and other apps ----------
    pub const APPS: Drawing = &[(BLUE, "M1 1h10v10H1z"), (GREEN, "M13 1h10v10H13z"), (YELLOW, "M1 13h10v10H1z"), (RED, "M13 13h10v10H13z")];

    // ---------- Words that are typed ----------

    // ---------- On the side, hidden, or with a colour ----------

    // ---------- Photos, films and papers ----------

    // ---------- Folders and drives ----------
    pub const HAPPENED: Drawing = &[(PALE, "M1 5h22v18H1z"), (RED, "M1 3h22v6H1z"), (SLATE, "M5 0h3v5H5zM16 0h3v5h-3z"), (GREEN, "M4 11.5h4v4H4z"), (BLUE, "M10 11.5h4v4h-4z"), (ORANGE, "M16 17h4v4h-4z")];

    // ---------- With a pen ----------

    // ---------- To copy and to type ----------
    pub const COPY: Drawing = &[(PALE, "M2 1h13v16H2z"), (BLUE, "M9 7h13v16H9z")];
    pub const CUT: Drawing = &[(STEEL, "M4.5 1h3.5l9 14-2.5 1.8z"), (SLATE, "M19.5 1H16L7 15l2.5 1.8z"), (RED, "M1.5 18.5a4.5 4.5 0 1 1 9 0a4.5 4.5 0 1 1-9 0zM4 18.5a2 2 0 1 0 4 0a2 2 0 1 0-4 0z"), (RED, "M13.5 18.5a4.5 4.5 0 1 1 9 0a4.5 4.5 0 1 1-9 0zM16 18.5a2 2 0 1 0 4 0a2 2 0 1 0-4 0z")];
    pub const PASTE: Drawing = &[(AMBER, "M2 3h20v20H2z"), (WHITE, "M5 7h14v13H5z"), (SLATE, "M7 0h10v6H7z"), (BLUE, "M7.5 9.5h9v2.5h-9zM7.5 14.5h9V17h-9z")];
    pub const FIND: Drawing = &[(BLUE, "M1 9.5a8.5 8.5 0 1 1 17 0a8.5 8.5 0 1 1-17 0zM5 9.5a4.5 4.5 0 1 1 9 0a4.5 4.5 0 1 1-9 0z"), (AMBER, "M13.5 16.5l3-3 7 7-3 3z")];
    pub const MARK: Drawing = &[(BLUE, "M0 4h24v16H0z"), (WHITE, "M4 8h13v2.5H4zM4 13.5h9V16H4z")];
    pub const LABEL: Drawing = &[(PINK, "M1 4h13l9 8-9 8H1z"), (WHITE, "M4 10.3h3.4v3.4H4z")];
    pub const UNLOCK: Drawing = &[(STEEL, "M6 10V6.5a6 6 0 0 1 12 0h-3.5a2.5 2.5 0 0 0-5 0V10z"), (BLUE, "M3 10h18v13H3z"), (YELLOW, "M10.5 14h3v5h-3z")];
    pub const STICK: Drawing = &[(STEEL, "M7 0h10v8H7z"), (SLATE, "M9 3h2v2.5H9zM13 3h2v2.5h-2z"), (BLUE, "M4 8h16v16H4z"), (WHITE, "M8.5 12h7v3h-7z")];

    // ---------- What a line is about ----------
    pub const REPORT: Drawing = &[(PALE, "M3 1h13v22H3z"), (BLUE, "M6 5h7v2.5H6zM6 10h5v2.5H6z"), (RED, "M17 6l6 7h-4v8h-4v-8h-4z")];
    pub const LOUD: Drawing = &[(SLATE, "M4 15h5l2 8H6z"), (ORANGE, "M2 8h7L20 2v19L9 16H2z"), (YELLOW, "M21 8h3v7h-3z")];
    pub const RING: Drawing = &[(SKY, "M1 12a11 11 0 1 1 22 0a11 11 0 1 1-22 0zM5 12a7 7 0 1 0 14 0a7 7 0 1 0-14 0z"), (BLUE, "M9 12a3 3 0 1 1 6 0a3 3 0 1 1-6 0z")];
    pub const CLOCK: Drawing = &[(BLUE, "M1 12a11 11 0 1 1 22 0a11 11 0 1 1-22 0z"), (WHITE, "M4 12a8 8 0 1 1 16 0a8 8 0 1 1-16 0z"), (RED, "M10.7 6h2.6v5l4 3-1.6 2.2-5-3.7z")];
    pub const KEYS: Drawing = &[(SLATE, "M0 5h24v15H0z"), (WHITE, "M3 8h3v3H3zM8 8h3v3H8zM13 8h3v3h-3zM18 8h3v3h-3zM6 14h12v3H6z")];
    pub const VOICE: Drawing = &[(SLATE, "M4 10h2.5v1a5.5 5.5 0 0 0 11 0v-1H20v1a8 8 0 0 1-6.7 7.9V21H17v2.5H7V21h3.7v-2.1A8 8 0 0 1 4 11z"), (RED, "M8 5a4 4 0 0 1 8 0v6a4 4 0 0 1-8 0z")];
    pub const TALK: Drawing = &[(GREEN, "M1 2h22v15H11l-6 6v-6H1z"), (WHITE, "M5 6h14v2.5H5zM5 11h9v2.5H5z")];
    pub const LIST: Drawing = &[(PALE, "M3 1h18v22H3z"), (GREEN, "M6 5h3v3H6zM6 10.5h3v3H6zM6 16h3v3H6z"), (BLUE, "M11 5.5h7v2h-7zM11 11h7v2h-7zM11 16.5h7v2h-7z")];
    pub const CRASH: Drawing = &[(BLUE, "M1 2h22v5H1z"), (PALE, "M1 7h22v14H1z"), (RED, "M13.5 7l-6 8h4l-2 8 7.5-10H13l3-6z")];
    pub const SHARE: Drawing = &[(BLUE, "M1 5h13V1l9 6-9 6V9.5H1z"), (GREEN, "M23 14.5H10V11l-9 6 9 6v-4h13z")];
    pub const PLACE: Drawing = &[(RED, "M3.5 9a8.5 8.5 0 0 1 17 0a8.5 8.5 0 0 1-2 5.5L12 23.5 5.5 14.5A8.5 8.5 0 0 1 3.5 9z"), (WHITE, "M8.5 9a3.5 3.5 0 1 1 7 0a3.5 3.5 0 1 1-7 0z")];
    pub const CAMERA: Drawing = &[(SLATE, "M1 6h5l2-3h8l2 3h5v15H1z"), (WHITE, "M6 13a6 6 0 1 1 12 0a6 6 0 1 1-12 0z"), (BLUE, "M8 13a4 4 0 1 1 8 0a4 4 0 1 1-8 0z")];
    pub const CLOUD: Drawing = &[(SKY, "M6 20a5.5 5.5 0 0 1-0.5-11A7 7 0 0 1 19 10a5 5 0 0 1-1 10z"), (WHITE, "M12 8.5l4.5 5h-3V20h-3v-6.5h-3z")];
    pub const NEWS: Drawing = &[(PALE, "M1 3h22v18H1z"), (RED, "M4 6h16v3H4z"), (BLUE, "M4 11h7v7H4z"), (SLATE, "M13 11h7v2h-7zM13 15h7v2h-7z")];
    pub const SPARK: Drawing = &[(PINK, "M10 3l2.5 7.5L20 13l-7.5 2.5L10 23l-2.5-7.5L0 13l7.500-2.5z"), (ORANGE, "M19 0l1.300 3.700L24 5l-3.700 1.300L19 10l-1.300-3.700L14 5l3.700-1.300z")];
    pub const PAD: Drawing = &[(VIOLET, "M6 5h12a6 6 0 0 1 6 6v8h-4l-4-4H8l-4 4H0v-8a6 6 0 0 1 6-6z"), (WHITE, "M5 7.5h2.5v2H9.500V12H7.500v2H5v-2H3V9.500h2z"), (YELLOW, "M15 10a2 2 0 1 1 4 0a2 2 0 1 1-4 0z")];
    pub const RECORD: Drawing = &[(SLATE, "M1 4h22v16H1z"), (RED, "M7 12a5 5 0 1 1 10 0a5 5 0 1 1-10 0z")];
    pub const MOUSE: Drawing = &[(STEEL, "M5 8a7 7 0 0 1 14 0v8a7 7 0 0 1-14 0z"), (BLUE, "M5 8a7 7 0 0 1 7-7v9H5z"), (YELLOW, "M10.7 4h2.600v6h-2.600z")];
    pub const CARD: Drawing = &[(STEEL, "M0 2h3v20H0z"), (RED, "M3 5h21v13H3z"), (DEEP, "M8 11.5a5 5 0 1 1 10 0a5 5 0 1 1-10 0z"), (SILVER, "M10.5 11.5a2.5 2.5 0 1 1 5 0a2.5 2.5 0 1 1-5 0z"), (YELLOW, "M6 18h10v3H6z")];
    pub const FAST: Drawing = &[(PALE, "M0 19a12 12 0 0 1 24 0z"), (RED, "M10 17L21 8l-7.500 12z")];
    pub const SLOW: Drawing = &[(PALE, "M0 19a12 12 0 0 1 24 0z"), (GREEN, "M14 17L3 8l7.500 12z")];
    pub const SUN: Drawing = &[(ORANGE, "M6 16a6 6 0 0 1 12 0zM11 2h2v5.500h-2zM2.500 7L4 5.500 7.500 9 6 10.500zM21.500 7L20 5.500 16.500 9l1.500 1.500z"), (BLUE, "M1 17.5h22v3H1z")];
    pub const MENU: Drawing = &[(PALE, "M2 1h20v22H2z"), (BLUE, "M2 4h20v5H2z"), (SLATE, "M5 12h14v2H5zM5 17h14v2H5z")];
    pub const GLASS: Drawing = &[(BLUE, "M1 1h15v15H1z"), (PALE, "M8 8h15v15H8z")];
    pub const OFF: Drawing = &[(RED, "M1 12a11 11 0 1 1 22 0a11 11 0 1 1-22 0z"), (WHITE, "M10.7 4h2.600v8h-2.600zM7.5 6.500l1.600 2A4.500 4.500 0 1 0 14.900 8.500l1.600-2A7 7 0 1 1 7.500 6.500z")];
    pub const CHIP: Drawing = &[(STEEL, "M6 0h3v24H6zM15 0h3v24h-3zM0 6h24v3H0zM0 15h24v3H0z"), (GREEN, "M3.5 3.5h17v17h-17z"), (YELLOW, "M13.5 5L7 13h4l-1 6 7-9h-4.500z")];
    pub const WINNER: Drawing = &[(STEEL, "M0 12h8v11H0z"), (ORANGE, "M16 15h8v8h-8z"), (YELLOW, "M8 5h8v18H8z"), (DEEP, "M11 9h2.500v8H11z")];
    pub const MEMORY: Drawing = &[(GREEN, "M0 5h24v13H0z"), (DEEP, "M3 8h4v6.500H3zM10 8h4v6.500h-4zM17 8h4v6.500h-4z"), (AMBER, "M1 18h9v3H1zM14 18h9v3h-9z")];
    pub const DRIVE: Drawing = &[(PALE, "M5 4h14l4 9H1z"), (SLATE, "M1 13h22v8H1z"), (LEAF, "M17 15.500h3.500V18H17z")];
    pub const BOLT: Drawing = &[(ORANGE, "M14 0L3 14h7l-3 10L21 9h-8z")];
    pub const GREENER: Drawing = &[(GREEN, "M2 14A12 12 0 0 1 14 2h8v8a12 12 0 0 1-12 12H2z"), (LEAF, "M2 19.500L15.500 6l2.500 2.500L4.500 22H2z")];
    pub const SCALES: Drawing = &[(SLATE, "M11 1h2v20h5v2H6v-2h5zM3 4h18v2H3zM4 6h1v8H4zM19 6h1v8h-1z"), (ORANGE, "M0 13h9a4.500 4.500 0 0 1-9 0z"), (BLUE, "M15 13h9a4.500 4.500 0 0 1-9 0z")];
    pub const ROCKET: Drawing = &[(RED, "M7 11l-5 5v5l5-2zM17 11l5 5v5l-5-2z"), (PALE, "M12 0l5 7v12H7V7z"), (BLUE, "M10 8h4v4h-4z"), (ORANGE, "M9 20h6l-3 4z")];
    pub const HEAT: Drawing = &[(STEEL, "M8.500 4a3.500 3.500 0 0 1 7 0v8.500a6.200 6.200 0 1 1-7 0z"), (RED, "M10.800 7h2.400v7.300a3.500 3.500 0 1 1-2.400 0z")];
    pub const DARK: Drawing = &[(SLATE, "M0 2h24v16H0zM6 20.500h12V23H6z"), (YELLOW, "M13 4.500a5.500 5.500 0 1 0 5 8A5.500 5.500 0 0 1 13 4.500z")];
    pub const MOON: Drawing = &[(AMBER, "M14 1a11 11 0 1 0 9 15A11 11 0 0 1 14 1z")];
    pub const FAN: Drawing = &[(SLATE, "M1 12a11 11 0 1 1 22 0a11 11 0 1 1-22 0z"), (WHITE, "M12 12V3a9 9 0 0 1 6 2.500zM12 12h9a9 9 0 0 1-2.500 6zM12 12v9a9 9 0 0 1-6-2.500zM12 12H3a9 9 0 0 1 2.500-6z"), (YELLOW, "M9.500 12a2.500 2.500 0 1 1 5 0a2.500 2.500 0 1 1-5 0z")];
    pub const PLUG: Drawing = &[(SLATE, "M6 0h3v7H6zM15 0h3v7h-3z"), (BLUE, "M3 6h18v5a9 9 0 0 1-7 8.500V24h-4v-4.500A9 9 0 0 1 3 11z")];
    pub const GEAR: Drawing = &[(SLATE, "M10 0h4v3.500l2.600 1.100L19 2l3 3-2.600 2.400L20.500 10H24v4h-3.500l-1.100 2.600L22 19l-3 3-2.400-2.600L14 20.500V24h-4v-3.500l-2.600-1.100L5 22l-3-3 2.600-2.400L3.500 14H0v-4h3.500l1.100-2.600L2 5l3-3 2.400 2.600L10 3.500z"), (YELLOW, "M8 12a4 4 0 1 1 8 0a4 4 0 1 1-8 0z")];
    pub const BELL: Drawing = &[(ORANGE, "M12 1a7 7 0 0 1 7 7v6l3 4H2l3-4V8a7 7 0 0 1 7-7z"), (SLATE, "M8.500 19.500h7a3.500 3.500 0 0 1-7 0z")];
    pub const MAIL: Drawing = &[(BLUE, "M0 4h24v16H0z"), (PALE, "M0 4h24L12 14z")];
    /// How many of the five bars are full: how important a program is.
    pub const RANKS: [Drawing; 5] = [&[(GREEN, "M1 15.6h3.4V22h-3.4z"), (STEEL, "M5.6 12.2h3.4V22h-3.4zM10.2 8.8h3.4V22h-3.4zM14.7 5.4h3.4V22h-3.4zM19.4 2h3.4V22h-3.4z")], &[(GREEN, "M1 15.6h3.4V22h-3.4zM5.6 12.2h3.4V22h-3.4z"), (STEEL, "M10.2 8.8h3.4V22h-3.4zM14.7 5.4h3.4V22h-3.4zM19.4 2h3.4V22h-3.4z")], &[(GREEN, "M1 15.6h3.4V22h-3.4zM5.6 12.2h3.4V22h-3.4zM10.2 8.8h3.4V22h-3.4z"), (STEEL, "M14.7 5.4h3.4V22h-3.4zM19.4 2h3.4V22h-3.4z")], &[(GREEN, "M1 15.6h3.4V22h-3.4zM5.6 12.2h3.4V22h-3.4zM10.2 8.8h3.4V22h-3.4zM14.7 5.4h3.4V22h-3.4z"), (STEEL, "M19.4 2h3.4V22h-3.4z")], &[(GREEN, "M1 15.6h3.4V22h-3.4zM5.6 12.2h3.4V22h-3.4zM10.2 8.8h3.4V22h-3.4zM14.7 5.4h3.4V22h-3.4zM19.4 2h3.4V22h-3.4z")]];
}

// ---------- The places of Speed Tasks, on a box of 64 ----------
/// A heart's line on a screen.
pub const NOW: Drawing = &[(DEEP, "M3 7h58v41H3z"), (SKY, "M7 11h50v33H7z"), (0x8AD8FF, "M7 11h26L17 44H7z"), (WHITE, "M7 27h13l5-10h4l6 17 4-9h18v5H42l-6 12h-4L27 25l-4 7H7z"), (SLATE, "M26 48h12v6H26z"), (STEEL, "M16 54h32v6H16z")];
pub const PROGRAMS: Drawing = &[(PALE, "M2 6h42v34H2z"), (DEEP, "M2 6h42v9H2z"), (BLUE, "M16 20h46v38H16z"), (DEEP, "M16 20h46v10H16z"), (WHITE, "M22 36h16v16H22zM43 36h13v4H43zM43 43h13v4H43z"), (YELLOW, "M20 23h4v4h-4zM27 23h4v4h-4z")];
/// A wheel with teeth, and a small one.
pub const SERVICES: Drawing = &[(SLATE, "M22 4h9v7l6 2.5 5-5 6.5 6.5-5 5L46 26h7v9h-7l-2.5 6 5 5-6.5 6.5-5-5-6 2.5v7h-9v-7l-6-2.5-5 5L4.5 46l5-5L7 35H0v-9h7l2.5-6-5-5L11 8.500l5 5L22 11z"), (WHITE, "M17.5 30.500a9 9 0 1 0 18 0a9 9 0 1 0-18 0z"), (YELLOW, "M46 40h7v4.500l3.5 1.5 3-3 4.5 4.5-3 3V54H64v7h-4l-3 3H44l-3-3v-7l2-4.5 3-1z"), (WHITE, "M46.5 54a4.5 4.5 0 1 0 9 0a4.5 4.5 0 1 0-9 0z")];
/// The sun comes up over a clock face.
pub const STARTS: Drawing = &[(YELLOW, "M30 2h4v9h-4zM8.6 12.600l2.9-2.9 6.3 6.3-2.9 2.900zM52.5 9.700l2.9 2.9-6.3 6.3-2.9-2.900zM1 31h9v4H1zM54 31h9v4h-9z"), (ORANGE, "M14 40a18 18 0 0 1 36 0z"), (YELLOW, "M14 40a18 18 0 0 1 18-18v18z"), (BLUE, "M2 40h60v7H2z"), (GREEN, "M20 47h24L32 62z")];
/// A processor with its legs, and lightning on it.
/// The world, with lines from one place to others.
pub const WORLD: Drawing = &[(SKY, "M4 32a28 28 0 1 1 56 0a28 28 0 1 1-56 0z"), (LEAF, "M14 12l14-6 8 4-5 8-9 2-4 9-9 1a28 28 0 0 1 5-18zM26 30l12 2 5 8-9 16-7-10zM46 14l9 3a28 28 0 0 1 4 14l-9 3-7-8z"), (DEEP, "M17 23l27-7 1.500 4-24 6.200 14 16.300-3 2.600z"), (YELLOW, "M10 23.500a7.500 7.500 0 1 0 15 0a7.500 7.500 0 1 0-15 0zM38 17a6.500 6.500 0 1 0 13 0a6.500 6.500 0 1 0-13 0z"), (RED, "M27 44a6.500 6.500 0 1 0 13 0a6.500 6.500 0 1 0-13 0z")];
/// Somebody behind a hat and glasses, and a magnifier that finds them.
pub const MASK: Drawing = &[(SLATE, "M14 20L19 4h20l5 16z"), (DEEP, "M4 20h50v6H4z"), (0xFFD9B0, "M13 26h32v12l-6 12H19l-6-12z"), (DEEP, "M12 29h14v8H15zM32 29h14l-3 8H32zM26 30h6v3h-6z"), (SLATE, "M6 62V54l13-6 10 6 10-6 8 4v10z"), (PALE, "M34 44a11 11 0 1 0 22 0a11 11 0 1 0-22 0z"), (WHITE, "M37.500 44a7.500 7.500 0 1 0 15 0a7.500 7.500 0 1 0-15 0z"), (BLUE, "M53 50l10 9-4 4.500-10-9z")];
pub const POWER: Drawing = &[(STEEL, "M16 2h5v60h-5zM29.5 2h5v60h-5zM43 2h5v60h-5zM2 16h60v5H2zM2 29.500h60v5H2zM2 43h60v5H2z"), (DEEP, "M9 9h46v46H9z"), (GREEN, "M14 14h36v36H14z"), (LEAF, "M14 14h18L14 40z"), (YELLOW, "M35 17L21 35h9l-3 13 15-19h-9z")];
/// A graphics card with its fan.
pub const CARD: Drawing = &[(STEEL, "M1 8h7v50H1z"), (RED, "M8 14h54v32H8z"), (0xA31510, "M8 14h54v6H8z"), (DEEP, "M21 33a13 13 0 1 1 26 0a13 13 0 1 1-26 0z"), (SILVER, "M34 33V21a12 12 0 0 1 8 4zM34 33h12a12 12 0 0 1-4 8zM34 33v12a12 12 0 0 1-8-4zM34 33H22a12 12 0 0 1 4-8z"), (YELLOW, "M14 46h26v7H14z"), (DEEP, "M31 33a3 3 0 1 1 6 0a3 3 0 1 1-6 0z")];
/// Something to play with in two hands.
pub const GAMES: Drawing = &[(VIOLET, "M16 14h32a14 14 0 0 1 14 12l2 20a7 7 0 0 1-13 4l-6-9H19l-6 9a7 7 0 0 1-13-4l2-20a14 14 0 0 1 14-12z"), (0xA48BFF, "M16 14h32a14 14 0 0 1 13 9H3a14 14 0 0 1 13-9z"), (WHITE, "M16 21h5v5h5v5h-5v5h-5v-5h-5v-5h5z"), (YELLOW, "M43 22a3.5 3.5 0 1 1 7 0a3.5 3.5 0 1 1-7 0z"), (RED, "M43 34a3.5 3.5 0 1 1 7 0a3.5 3.5 0 1 1-7 0z"), (LEAF, "M37 28a3.5 3.5 0 1 1 7 0a3.5 3.5 0 1 1-7 0z"), (SKY, "M49 28a3.5 3.5 0 1 1 7 0a3.5 3.5 0 1 1-7 0z")];
/// An eye behind a curtain.
pub const PRIVACY: Drawing = &[(SILVER, "M4 10h56v48H4z"), (WHITE, "M10 34l12-13h20l12 13-12 13H22z"), (BLUE, "M21 34a11 11 0 1 1 22 0a11 11 0 1 1-22 0z"), (DEEP, "M27 34a5 5 0 1 1 10 0a5 5 0 1 1-10 0z"), (PINK, "M4 8h33l-5 13 3 13-4 12 2 14H4z"), (0xFF9BD3, "M8 8h5l-2 52H6zM20 8h5l-3 26 2 26h-5z"), (AMBER, "M1 3h62v6H1z")];
/// A watch that is held while something runs.
pub const BENCH: Drawing = &[(SLATE, "M26 0h12v7H26zM51 9l6 6-5 5-6-6z"), (ORANGE, "M6 35a26 26 0 1 1 52 0a26 26 0 1 1-52 0z"), (WHITE, "M12 35a20 20 0 1 1 40 0a20 20 0 1 1-40 0z"), (LEAF, "M32 35V15a20 20 0 0 1 20 20z"), (DEEP, "M29.5 18h5v14h1v6h-7v-6h1z")];
pub const SAFETY: Drawing = &[(GREEN, "M32 2l26 9v20a34 34 0 0 1-26 31A34 34 0 0 1 6 31V11z"), (LEAF, "M32 2v60A34 34 0 0 1 6 31V11z"), (WHITE, "M17 32l6-6 7 7 14-16 6 5-20 23z")];

/// Good, could be better, bad, not known: each has its own form, so nobody has to know the colours.
pub mod verdict {
    use super::*;
    pub const GOOD: Drawing = &[(GREEN, "M1 12a11 11 0 1 1 22 0a11 11 0 1 1-22 0z"), (WHITE, "M5.5 12.500l2.7-2.7 2.8 2.8 5-5.6 2.7 2.4-7.5 8.600z")];
    pub const WEAK: Drawing = &[(YELLOW, "M12 1l12 21H0z"), (DEEP, "M10.5 8h3v7h-3zM10.5 16.500h3v3h-3z")];
    pub const BAD: Drawing = &[(RED, "M7 1h10l6 6v10l-6 6H7l-6-6V7z"), (WHITE, "M7 9l2-2 3 3 3-3 2 2-3 3 3 3-2 2-3-3-3 3-2-2 3-3z")];
    pub const UNKNOWN: Drawing = &[(STEEL, "M1 12a11 11 0 1 1 22 0a11 11 0 1 1-22 0z"), (WHITE, "M6 10.500h12v3H6z")];
}

#[cfg(test)]
mod tests {
    /// A shape that cannot be read is left out without a word, so each one is read here.
    #[test]
    fn every_drawing_can_be_read() {
        let shapes: Vec<&str> = include_str!("drawings.rs").split('"').filter(|t| t.starts_with('M') && t.as_bytes().get(1).is_some_and(|c| c.is_ascii_digit())).collect();
        assert!(shapes.len() > 100, "{}", shapes.len());
        for shape in shapes {
            assert!(speed_window::can_draw(shape), "{shape}");
        }
    }
}
