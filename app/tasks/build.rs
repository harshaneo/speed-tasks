//! Puts our icon and name into the program file, so Windows can show them. Written by hand, so that building needs
//! nothing but Rust: this makes an object file with one part in it, called `.rsrc`.

use std::path::PathBuf;

const ICON: &str = "../../brand/icon.ico";

/// It starts with the rights of whoever opens it. For a deed that needs an administrator, Windows asks.
const NEEDS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>
"#;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    let ico = std::fs::read(ICON).expect("our icon is in the brand folder");
    let word = |at: usize| u16::from_le_bytes([ico[at], ico[at + 1]]);
    let long = |at: usize| u32::from_le_bytes([ico[at], ico[at + 1], ico[at + 2], ico[at + 3]]) as usize;

    // An .ico file is a list and then the pictures. In a program, the list gives numbers in place of places.
    let (mut pictures, mut list) = (Vec::new(), ico[..6].to_vec());
    for n in 0..word(4) {
        let at = 6 + n as usize * 16;
        list.extend(&ico[at..at + 12]);
        list.extend((n + 1).to_le_bytes());
        let (bytes, from) = (long(at + 8), long(at + 12));
        pictures.push((n as u32 + 1, ico[from..from + bytes].to_vec()));
    }
    // 3 is a picture, 14 the list of them, 16 the name and version, 24 what it needs to run.
    let object = object(&[(3, pictures), (14, vec![(1, list)]), (16, vec![(1, about())]), (24, vec![(1, NEEDS.into())])]);
    let to = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("about.o");
    std::fs::write(&to, object).unwrap();
    println!("cargo:rustc-link-arg-bins={}", to.display());
}

type Numbered = (u32, Vec<u8>);

/// Three levels of lists: the kind of thing, its number, its language. Then the things.
fn object(kinds: &[(u32, Vec<Numbered>)]) -> Vec<u8> {
    let things: usize = kinds.iter().map(|k| k.1.len()).sum();
    let numbers_at = 16 + kinds.len() * 8;
    let languages_at = numbers_at + kinds.len() * 16 + things * 8;
    let entries_at = languages_at + things * 24;
    let mut data_at = entries_at + things * 16;

    let head = |count: usize| [&[0; 14][..], &(count as u16).to_le_bytes()].concat();
    let pair = |a: u32, b: usize| [a.to_le_bytes(), (b as u32).to_le_bytes()].concat();
    let deeper = 0x8000_0000;
    let (mut first, mut numbers, mut languages, mut entries, mut data, mut fix) = (head(kinds.len()), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (kind, list) in kinds {
        first.extend(pair(*kind, (numbers_at + numbers.len()) | deeper));
        numbers.extend(head(list.len()));
        for (number, bytes) in list {
            numbers.extend(pair(*number, (languages_at + languages.len()) | deeper));
            languages.extend(head(1));
            languages.extend(pair(1033, entries_at + entries.len()));
            fix.push((entries_at + entries.len()) as u32); // the linker adds where this part ends up
            entries.extend(pair(data_at as u32, bytes.len()));
            entries.extend([0; 8]);
            data.extend(bytes);
            data.resize(data.len().next_multiple_of(8), 0);
            data_at += bytes.len().next_multiple_of(8);
        }
    }
    let part = [first, numbers, languages, entries, data].concat();

    let mut out = Vec::new();
    let mut put = |bytes: &[u8]| out.extend(bytes);
    let fix_at = 60 + part.len() as u32;
    put(&0x8664u16.to_le_bytes()); // 64 bit
    put(&1u16.to_le_bytes()); // one part
    put(&[0; 4]);
    put(&(fix_at + fix.len() as u32 * 10).to_le_bytes());
    put(&1u32.to_le_bytes()); // one name
    put(&[0; 4]);
    put(b".rsrc\0\0\0");
    put(&[0; 8]);
    put(&(part.len() as u32).to_le_bytes());
    put(&60u32.to_le_bytes());
    put(&fix_at.to_le_bytes());
    put(&[0; 4]);
    put(&(fix.len() as u16).to_le_bytes());
    put(&[0; 2]);
    put(&0x4030_0040u32.to_le_bytes()); // can be read, holds data, starts on 4 bytes
    put(&part);
    for at in fix {
        put(&at.to_le_bytes());
        put(&[0; 4]);
        put(&3u16.to_le_bytes()); // counted from the start of the program
    }
    put(b".rsrc\0\0\0");
    put(&[0, 0, 0, 0, 1, 0, 0, 0, 3, 0]);
    put(&4u32.to_le_bytes());
    out
}

/// What Windows shows under Details, and as the name of the program.
fn about() -> Vec<u8> {
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let part = |n: usize| version.split('.').nth(n).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    let number = [part(0) << 16 | part(1), part(2) << 16];
    let fixed: Vec<u8> = [0xFEEF_04BD, 0x1_0000, number[0], number[1], number[0], number[1], 0x3F, 0, 0x4_0004, 1, 0, 0, 0].iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
    let texts = [("CompanyName", "speed.exe"), ("FileDescription", "Speed Tasks"), ("ProductName", "Speed Tasks"), ("FileVersion", &version), ("ProductVersion", &version), ("OriginalFilename", "speed-tasks.exe")];
    let texts = texts.map(|(key, text)| {
        let text = wide(text);
        block(key, &text, text.len() / 2, 1, &[])
    });
    let table = block("040904B0", &[], 0, 1, &texts);
    let language = block("Translation", &[0x09, 0x04, 0xB0, 0x04], 4, 0, &[]);
    block("VS_VERSION_INFO", &fixed, fixed.len(), 0, &[block("StringFileInfo", &[], 0, 1, &[table]), block("VarFileInfo", &[], 0, 1, &[language])])
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn block(key: &str, value: &[u8], value_len: usize, is_text: u16, inside: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0, 0];
    out.extend((value_len as u16).to_le_bytes());
    out.extend(is_text.to_le_bytes());
    out.extend(wide(key));
    for piece in std::iter::once(value).chain(inside.iter().map(Vec::as_slice)).filter(|p| !p.is_empty()) {
        out.resize(out.len().next_multiple_of(4), 0);
        out.extend(piece);
    }
    let len = (out.len() as u16).to_le_bytes();
    out[..2].copy_from_slice(&len);
    out
}
