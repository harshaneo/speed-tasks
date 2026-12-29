//! Who can watch or listen: which programs used the microphone, the camera, the place and the screen, and which ones
//! let somebody else control this PC.

use super::{Hive, Value, setting, subkeys};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sense {
    Microphone,
    Camera,
    Place,
    Screen,
}

impl Sense {
    pub const ALL: [Sense; 4] = [Sense::Microphone, Sense::Camera, Sense::Place, Sense::Screen];

    pub fn name(self) -> &'static str {
        match self { Sense::Microphone => "Microphone", Sense::Camera => "Camera", Sense::Place => "Where you are", Sense::Screen => "Your screen" }
    }
    fn keys(self) -> &'static [&'static str] {
        match self { Sense::Microphone => &["microphone"], Sense::Camera => &["webcam"], Sense::Place => &["location"], Sense::Screen => &["graphicsCaptureProgrammatic", "graphicsCaptureWithoutBorder"] }
    }
    /// The page in Windows' settings where it can be forbidden.
    pub fn page(self) -> &'static str {
        match self { Sense::Microphone => "ms-settings:privacy-microphone", Sense::Camera => "ms-settings:privacy-webcam", Sense::Place => "ms-settings:privacy-location", Sense::Screen => "ms-settings:privacy-graphicscaptureprogrammatic" }
    }
}

/// One program that used it.
#[derive(Clone, Debug, PartialEq)]
pub struct Use {
    pub sense: Sense,
    pub name: String,
    /// Empty for apps from the Store.
    pub path: String,
    /// As Windows counts time.
    pub from: u64,
    /// None: it is still at it.
    pub to: Option<u64>,
    pub allowed: bool,
}

/// What Windows wrote down. Programs with administrator rights can get around it.
pub fn uses() -> Vec<Use> {
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
    let time = |hive, key: &str, name: &str| match setting(hive, key, name) {
        Some(Value::Raw(11, b)) if b.len() == 8 => u64::from_le_bytes(b.try_into().expect("eight")),
        _ => 0,
    };
    let mut all = Vec::new();
    for sense in Sense::ALL {
        for (hive, what) in sense.keys().iter().flat_map(|k| [(Hive::Me, k), (Hive::Pc, k)]) {
            let key = format!(r"{KEY}\{what}");
            let mut add = |key: String, name: String, path: String| {
                let (from, to) = (time(hive, &key, "LastUsedTimeStart"), time(hive, &key, "LastUsedTimeStop"));
                if from > 0 {
                    let allowed = super::text(hive, &key, "Value").is_none_or(|v| v != "Deny");
                    all.push(Use { sense, name, path, from, to: (to != 0).then_some(to), allowed });
                }
            };
            for app in subkeys(hive, &key) {
                if app == "NonPackaged" {
                    for program in subkeys(hive, &format!(r"{key}\NonPackaged")) {
                        let path = program.replace('#', "\\");
                        let name = path.rsplit('\\').next().unwrap_or_default().to_string();
                        add(format!(r"{key}\NonPackaged\{program}"), name, path);
                    }
                } else {
                    // "Microsoft.WindowsCamera_8wekyb3d8bbwe"
                    let name = app.split('_').next().unwrap_or(&app).rsplit('.').next().unwrap_or(&app).to_string();
                    add(format!(r"{key}\{app}"), name, String::new());
                }
            }
        }
    }
    // Whoever is at it now, then the last ones.
    all.sort_by_key(|u| (u.to.is_some(), std::cmp::Reverse(u.to.unwrap_or(u.from))));
    all.dedup_by(|a, b| (a.sense, &a.name, &a.path) == (b.sense, &b.name, &b.path));
    all
}

/// Programs that show this screen to somebody else, or let them control it.
const FAR_HANDS: [(&str, &str); 24] = [
    ("anydesk", "AnyDesk"), ("teamviewer", "TeamViewer"), ("tv_w32", "TeamViewer"), ("tv_x64", "TeamViewer"), ("rustdesk", "RustDesk"), ("winvnc", "VNC"), ("vncserver", "VNC"), ("tvnserver", "TightVNC"), ("uvnc_service", "UltraVNC"), ("ultraviewer", "UltraViewer"),
    ("ammyy", "Ammyy Admin"), ("aa_v3", "Ammyy Admin"), ("supremo", "Supremo"), ("radmin", "Radmin"), ("rserver3", "Radmin"), ("remoting_host", "Chrome Remote Desktop"), ("screenconnect", "ScreenConnect"), ("logmein", "LogMeIn"), ("dwagsvc", "DWService"), ("splashtop", "Splashtop"),
    ("srserver", "Splashtop"), ("netsupport", "NetSupport"), ("client32", "NetSupport"), ("parsecd", "Parsec"),
];

pub fn far_hand(file: &str) -> Option<&'static str> {
    let file = file.to_lowercase();
    FAR_HANDS.iter().find(|f| file.starts_with(f.0)).map(|f| f.1)
}

/// What is known of a program that runs, to judge how odd it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shape<'a> {
    pub file: &'a str,
    pub path: &'a str,
    /// None: not looked at yet.
    pub signed: Option<bool>,
    pub broken: bool,
    pub window: bool,
    pub starts_alone: bool,
    /// With somebody outside of this house.
    pub talks: bool,
    pub admin: bool,
}

/// What is odd about it, the worst first, and how much. From 5 on it is worth a look, from 10 on it is bad.
/// One thing alone is never a proof: many small honest programs are not signed.
pub fn odd(s: Shape) -> (u32, Vec<&'static str>) {
    let (path, file) = (s.path.to_lowercase(), s.file.to_lowercase());
    let mut all: Vec<(u32, &'static str)> = Vec::new();
    if path.is_empty() {
        return (0, Vec::new());
    }
    const WINDOWS: [&str; 16] = ["svchost.exe", "lsass.exe", "csrss.exe", "smss.exe", "wininit.exe", "winlogon.exe", "services.exe", "spoolsv.exe", "taskhostw.exe", "dllhost.exe", "conhost.exe", "rundll32.exe", "sihost.exe", "ctfmon.exe", "fontdrvhost.exe", "explorer.exe"];
    let home = path.contains(r":\windows\");
    if WINDOWS.contains(&file.as_str()) && !home {
        all.push((12, "has the name of a part of Windows, but lies somewhere else"));
    }
    // One letter beside a name of Windows: svch0st, scvhost, lsasss.
    let near = |a: &str, b: &str| {
        let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
        let changed = a.len() == b.len() && { let d: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect(); d.len() == 1 || d.len() == 2 && d[1] == d[0] + 1 && a[d[0]] == b[d[1]] && a[d[1]] == b[d[0]] };
        let (long, short) = if a.len() > b.len() { (&a, &b) } else { (&b, &a) };
        changed || long.len() == short.len() + 1 && (0..long.len()).any(|i| long.iter().enumerate().filter(|(n, _)| *n != i).map(|x| x.1).eq(short.iter()))
    };
    if !home && !WINDOWS.contains(&file.as_str()) && WINDOWS[..8].iter().any(|w| near(&file, w)) {
        all.push((10, "is called almost like a part of Windows"));
    }
    if s.file.contains('\u{202E}') {
        all.push((12, "turns its name around so that the ending looks harmless"));
    }
    let stem = file.strip_suffix(".exe").unwrap_or(&file);
    if [".pdf", ".doc", ".docx", ".jpg", ".png", ".txt", ".mp4", ".xlsx"].iter().any(|e| stem.ends_with(e)) {
        all.push((10, "looks like a document by its name, but is a program"));
    }
    if s.broken {
        all.push((12, "was changed after it was signed"));
    }
    if s.signed == Some(false) && !s.broken {
        all.push((2, "nobody signed it"));
        if path.contains(r"\temp\") || path.contains(r"\tmp\") {
            all.push((3, "runs from a folder for throw-away files"));
        } else if path.contains(r"\appdata\") || path.contains(r"\programdata\") || path.contains(r"\users\public\") {
            all.push((1, "lies in a hidden folder"));
        }
        if !s.window {
            all.push((1, "has no window"));
        }
        if s.starts_alone {
            all.push((1, "starts by itself"));
        }
        if s.talks {
            all.push((1, "talks to the internet"));
        }
        if s.admin {
            all.push((1, "has administrator rights"));
        }
    }
    all.sort_by_key(|a| std::cmp::Reverse(a.0));
    (all.iter().map(|a| a.0).sum(), all.into_iter().map(|a| a.1).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_odd() {
        let good = Shape { file: "svchost.exe", path: r"C:\Windows\System32\svchost.exe", signed: Some(true), ..Shape::default() };
        assert_eq!(odd(good).0, 0);
        assert!(odd(Shape { path: r"C:\Users\me\svchost.exe", ..good }).0 >= 10);
        for name in ["scvhost.exe", "svch0st.exe", "svchosts.exe", "invoice.pdf.exe"] {
            assert!(odd(Shape { file: name, path: r"D:\x.exe", signed: Some(true), ..Shape::default() }).0 >= 10, "{name}");
        }
        // A small honest tool with a window is no reason to worry anybody.
        let tool = Shape { file: "tool.exe", path: r"D:\Tools\tool.exe", signed: Some(false), window: true, talks: true, ..Shape::default() };
        assert!(odd(tool).0 < 5);
        // The same without a window, from a throw-away folder, by itself, is.
        assert!(odd(Shape { path: r"C:\Users\me\AppData\Local\Temp\tool.exe", window: false, starts_alone: true, ..tool }).0 >= 5);
        assert_eq!((far_hand("AnyDesk.exe"), far_hand("notepad.exe")), (Some("AnyDesk"), None));
    }

    #[test]
    fn who_listened() {
        let all = uses();
        println!("{} uses, {} right now", all.len(), all.iter().filter(|u| u.to.is_none()).count());
        assert!(all.iter().all(|u| !u.name.is_empty() && u.from > 0));
    }
}
