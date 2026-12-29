//! Unpacks our web font into the plain one that goes into the apps. Run again only if it changes in `brand/fonts`:
//! `cargo run -p speed-window --example fonts`

fn main() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../brand/fonts/faculty-glyphic");
    let packed = std::fs::read(format!("{path}.woff2")).expect("the web font is not there");
    let font = speed_window::fonts_from(&packed).expect("this is not a web font");
    println!("{} bytes", font.len());
    std::fs::write(format!("{path}.ttf"), font).expect("could not write the font");
}
