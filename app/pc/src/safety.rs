//! How safe this PC is: what was looked at, what it means, and what to do about it. Only what could really be read counts.

use crate::windows::trust::Guard;
use crate::windows::{Hive, number, setting, subkeys, text};

/// What was found out. None means that Windows did not say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub guards: Option<Vec<Guard>>,
    /// At home, at work, in public.
    pub walls: Option<[bool; 3]>,
    pub build: u32,
    pub edition: String,
    /// Year, month and day.
    pub today: [u16; 3],
    pub asks_first: Option<bool>,
    pub accounts_guarded: Option<bool>,
    pub smart_screen: Option<bool>,
    pub secure_boot: Option<bool>,
    pub remote: Option<bool>,
    pub old_sharing: Option<bool>,
    pub signs_in_alone: bool,
    pub memory_guarded: Option<bool>,
    /// Programs that start by themselves and that nobody signed.
    pub unsigned_starts: Option<Vec<String>>,
    /// Programs that run and were changed after they were signed.
    pub broken: Vec<String>,
    /// Programs that run from a folder for throw-away files, unsigned.
    pub from_temp: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Good,
    /// Could be better.
    Weak,
    Bad,
    Unknown,
}

/// Where the way to a better state begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    None,
    /// A page of Windows' settings.
    Open(&'static str),
    Starts,
    Programs,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub id: &'static str,
    pub title: &'static str,
    /// What is so.
    pub is: String,
    /// What to do, empty if nothing.
    pub advice: &'static str,
    pub verdict: Verdict,
    /// How much it counts.
    pub weight: u32,
    pub way: Way,
    pub way_name: &'static str,
}

/// When Microsoft stops sending fixes for this Windows 11 or 10, for Home and Pro.
/// 24H2, 25H2 and later were looked up in December 2026 (learn.microsoft.com/lifecycle and digitalcitizen.life). The older
/// ones are from memory.
pub fn end_of_fixes(build: u32) -> Option<[u16; 3]> {
    Some(match build {
        0..19045 => [2023, 6, 13],
        19045 => [2025, 10, 14],
        22000 => [2023, 10, 10],
        22621 => [2024, 10, 8],
        22631 => [2025, 11, 11],
        26100 => [2026, 10, 13],
        26200 => [2027, 10, 12],
        28000 => [2028, 3, 14],
        _ => return None,
    })
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

pub fn date(d: [u16; 3]) -> String {
    format!("{} {} {}", d[2], MONTHS[(d[1].clamp(1, 12) - 1) as usize], d[0])
}

fn names(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} and {two}"),
        [one, two, rest @ ..] => format!("{one}, {two} and {} more", rest.len()),
    }
}

pub fn checks(f: &Facts) -> Vec<Check> {
    use Verdict::*;
    let mut all = Vec::new();
    let mut add = |id, title, weight, (verdict, is, advice): (Verdict, String, &'static str), way, way_name| {
        let good = matches!(verdict, Good | Unknown);
        all.push(Check { id, title, is, advice: if good { "" } else { advice }, verdict, weight, way: if good { Way::None } else { way }, way_name });
    };
    add("antivirus", "Antivirus", 25, match &f.guards {
        None => (Unknown, "Windows does not say.".into(), ""),
        Some(all) => {
            let on: Vec<&Guard> = all.iter().filter(|g| g.on).collect();
            match on.iter().find(|g| g.fresh) {
                Some(g) => (Good, format!("{} is on and up to date.", g.name), ""),
                None if !on.is_empty() => (Weak, format!("{} is on, but its list of viruses is old.", on[0].name), "Let it update itself."),
                None => (Bad, if all.is_empty() { "There is none.".into() } else { format!("{} is switched off.", all[0].name) }, "Switch one on. The one in Windows is free and good enough for most people."),
            }
        }
    }, Way::Open("windowsdefender://threat/"), "Open Windows Security");
    add("wall", "Firewall", 15, match f.walls {
        None => (Unknown, "Windows does not say.".into(), ""),
        Some([true, true, true]) => (Good, "On everywhere.".into(), ""),
        Some([false, false, false]) => (Bad, "Off.".into(), "Switch it on. Without it, anything on the same network can knock on every door of this PC."),
        Some(w) => (Weak, format!("Off {}.", names(&["at home", "at work", "in public places"].iter().zip(w).filter(|(_, on)| !on).map(|(n, _)| n.to_string()).collect::<Vec<_>>())), "Switch it on everywhere."),
    }, Way::Open("windowsdefender://network/"), "Open the firewall");
    add("fixes", "Fixes for Windows", 20, match end_of_fixes(f.build) {
        _ if f.build == 0 => (Unknown, "Windows does not say.".into(), ""),
        None => (Good, "This Windows still gets fixes, as far as is known.".into(), ""),
        Some(end) if end < f.today => (Bad, format!("Microsoft stopped sending fixes for this Windows (build {}) on {}.", f.build, date(end)), "Move to a newer Windows. New holes in this one stay open."),
        Some(end) => (Good, format!("This Windows gets fixes until {}.", date(end)), ""),
    }, Way::Open("ms-settings:windowsupdate"), "Open Windows Update");
    add("accounts", "Asking before big changes", 10, match (f.accounts_guarded, f.asks_first) {
        (None, _) => (Unknown, "Windows does not say.".into(), ""),
        (Some(false), _) => (Bad, "Every program may change everything, without asking.".into(), "Switch User Account Control on."),
        (_, Some(false)) => (Weak, "Windows lets programs become administrator without asking you.".into(), "Move the slider up, so that Windows asks first."),
        _ => (Good, "Windows asks you first.".into(), ""),
    }, Way::Open("UserAccountControlSettings.exe"), "Open that setting");
    add("broken", "Changed programs", 15, match f.broken.as_slice() {
        [] => (Good, "No running program was changed after it was signed.".into(), ""),
        all => (Bad, format!("{} was changed after its maker signed it.", names(all)), "Look at it in Programs and check it with VirusTotal. A virus does this, but so do some harmless mods."),
    }, Way::Programs, "Show programs");
    add("temp", "Programs in throw-away folders", 5, match f.from_temp.as_slice() {
        [] => (Good, "Nothing unsigned runs from there.".into(), ""),
        all => (Weak, format!("{} runs from a folder for temporary files, and nobody signed it.", names(all)), "Check it with VirusTotal, unless you just installed something."),
    }, Way::Programs, "Show programs");
    add("starts", "What starts by itself", 8, match &f.unsigned_starts {
        None => (Unknown, "Still looking.".into(), ""),
        Some(all) if all.is_empty() => (Good, "Everything that starts by itself is signed by its maker.".into(), ""),
        Some(all) => (Weak, format!("Nobody signed {}.", names(all)), "Make sure that you know it. Small makers often do not sign, so this alone is no proof."),
    }, Way::Starts, "Show them");
    add("smart", "SmartScreen", 5, match f.smart_screen {
        None => (Unknown, "Windows does not say.".into(), ""),
        Some(true) => (Good, "Windows warns before it opens unknown downloads.".into(), ""),
        Some(false) => (Weak, "Off. Unknown downloads open without a warning.".into(), "Switch it on."),
    }, Way::Open("windowsdefender://appbrowser/"), "Open that setting");
    add("boot", "Secure Boot", 7, match f.secure_boot {
        None => (Unknown, "This PC does not have it, or Windows does not say.".into(), ""),
        Some(true) => (Good, "On. Nothing can hide itself before Windows starts.".into(), ""),
        Some(false) => (Weak, "Off.".into(), "Switch it on in the BIOS, if your PC has it."),
    }, Way::None, "");
    add("memory", "Memory integrity", 5, match f.memory_guarded {
        None => (Unknown, "Windows does not say.".into(), ""),
        Some(true) => (Good, "On. Bad drivers stay out of the heart of Windows.".into(), ""),
        Some(false) => (Weak, "Off.".into(), "Switch it on, unless your processor is old and you need every frame."),
    }, Way::Open("windowsdefender://coreisolation/"), "Open that setting");
    add("remote", "Remote Desktop", 5, match f.remote {
        None => (Unknown, "Windows does not say.".into(), ""),
        Some(false) => (Good, "Off. Nobody can sign in from outside.".into(), ""),
        Some(true) => (Weak, "On. This PC can be controlled from another one.".into(), "Switch it off if you do not use it."),
    }, Way::Open("ms-settings:remotedesktop"), "Open that setting");
    add("sharing", "Old file sharing (SMB 1)", 5, match f.old_sharing {
        None => (Unknown, "Windows does not say.".into(), ""),
        Some(false) => (Good, "Off.".into(), ""),
        Some(true) => (Bad, "On. WannaCry spread through it.".into(), "Take it away under Windows features, unless an old printer needs it."),
    }, Way::Open("OptionalFeatures.exe"), "Open Windows features");
    add("alone", "Signing in", 5, if f.signs_in_alone { (Weak, "Windows signs in by itself, and the password lies in its settings.".into(), "Let Windows ask for your PIN.") } else { (Good, "Windows asks who you are.".into(), "") }, Way::Open("ms-settings:signinoptions"), "Open that setting");
    all
}

/// From 0 to 100. What Windows did not say does not count, and neither does what somebody chose on purpose.
pub fn score(checks: &[Check], on_purpose: &[String]) -> u32 {
    let (mut got, mut of) = (0, 0);
    for c in checks.iter().filter(|c| c.verdict != Verdict::Unknown && !on_purpose.iter().any(|p| p == c.id)) {
        of += c.weight * 2;
        got += c.weight * match c.verdict { Verdict::Good => 2, Verdict::Weak => 1, _ => 0 };
    }
    if of == 0 { 0 } else { (got * 100 + of / 2) / of }
}

pub fn in_words(score: u32) -> &'static str {
    match score { 90.. => "Your PC is well protected.", 75..90 => "Your PC is mostly safe.", 50..75 => "Your PC has some open doors.", _ => "Your PC needs help." }
}

/// Everything except the programs, which take longer to look at.
pub fn look() -> Facts {
    use Hive::Pc;
    const POLICIES: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System";
    const WALL: &str = r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy";
    const NT: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let wall = |profile: &str| {
        // Rules from a company count more.
        number(Pc, &format!(r"SOFTWARE\Policies\Microsoft\WindowsFirewall\{profile}"), "EnableFirewall").or_else(|| number(Pc, &format!(r"{WALL}\{profile}"), "EnableFirewall")).map(|n| n != 0)
    };
    let walls = || Some([wall("StandardProfile")?, wall("DomainProfile")?, wall("PublicProfile")?]);
    let now = crate::windows::clock(crate::windows::now());
    let old_server = number(Pc, r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters", "SMB1");
    let old_there = number(Pc, r"SYSTEM\CurrentControlSet\Services\mrxsmb10", "Start");
    Facts {
        guards: crate::windows::trust::guards(),
        walls: walls(),
        build: text(Pc, NT, "CurrentBuildNumber").and_then(|b| b.parse().ok()).unwrap_or(0),
        edition: text(Pc, NT, "EditionID").unwrap_or_default(),
        today: [now[0], now[1], now[2]],
        accounts_guarded: number(Pc, POLICIES, "EnableLUA").map(|n| n != 0),
        asks_first: number(Pc, POLICIES, "ConsentPromptBehaviorAdmin").map(|n| n != 0),
        smart_screen: number(Pc, r"SOFTWARE\Policies\Microsoft\Windows\System", "EnableSmartScreen").map(|n| n != 0).or_else(|| text(Pc, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer", "SmartScreenEnabled").map(|t| !t.eq_ignore_ascii_case("off"))),
        secure_boot: number(Pc, r"SYSTEM\CurrentControlSet\Control\SecureBoot\State", "UEFISecureBootEnabled").map(|n| n != 0),
        remote: number(Pc, r"SYSTEM\CurrentControlSet\Control\Terminal Server", "fDenyTSConnections").map(|n| n == 0),
        old_sharing: Some(old_server == Some(1) || old_there.is_some_and(|n| n != 4)),
        signs_in_alone: text(Pc, &format!(r"{NT}\Winlogon"), "AutoAdminLogon").as_deref() == Some("1") && setting(Pc, &format!(r"{NT}\Winlogon"), "DefaultPassword").is_some(),
        memory_guarded: subkeys(Pc, r"SYSTEM\CurrentControlSet\Control\DeviceGuard").iter().any(|k| k == "Scenarios").then(|| number(Pc, r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity", "Enabled") == Some(1)),
        ..Facts::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good() -> Facts {
        Facts {
            guards: Some(vec![Guard { name: "Made up".into(), on: true, fresh: true }]), walls: Some([true; 3]), build: 26200, today: [2026, 12, 29], asks_first: Some(true), accounts_guarded: Some(true),
            smart_screen: Some(true), secure_boot: Some(true), remote: Some(false), old_sharing: Some(false), memory_guarded: Some(true), unsigned_starts: Some(vec![]), ..Facts::default()
        }
    }

    #[test]
    fn best_and_worst() {
        assert_eq!(score(&checks(&good()), &[]), 100);
        let bad = Facts { guards: Some(vec![]), walls: Some([false; 3]), build: 19041, asks_first: Some(false), accounts_guarded: Some(false), smart_screen: Some(false), secure_boot: Some(false), remote: Some(true), old_sharing: Some(true), signs_in_alone: true, memory_guarded: Some(false), broken: vec!["a".into()], from_temp: vec!["b".into()], unsigned_starts: Some(vec!["c".into(), "d".into(), "e".into()]), ..good() };
        let all = checks(&bad);
        assert!(score(&all, &[]) < 20 && all.iter().all(|c| c.verdict != Verdict::Good && !c.advice.is_empty()), "{all:#?}");
        assert!(all.iter().any(|c| c.is == "Nobody signed c, d and 1 more."));
    }

    #[test]
    fn chosen_and_unknown_do_not_count() {
        let f = Facts { guards: Some(vec![]), ..good() };
        assert!(score(&checks(&f), &[]) < 90);
        assert_eq!(score(&checks(&f), &["antivirus".into()]), 100);
        let f = Facts { secure_boot: None, ..good() };
        assert_eq!(score(&checks(&f), &[]), 100);
        assert_eq!(score(&[], &[]), 0);
    }

    #[test]
    fn fixes_end() {
        let of = |build, today| checks(&Facts { build, today, ..good() }).into_iter().find(|c| c.id == "fixes").unwrap();
        assert_eq!(of(22000, [2026, 12, 29]).verdict, Verdict::Bad);
        assert_eq!(of(26100, [2026, 10, 12]).verdict, Verdict::Good);
        assert_eq!(of(26100, [2026, 12, 29]).verdict, Verdict::Bad);
    }

    #[test]
    fn this_pc() {
        let f = look();
        println!("{f:#?}");
        let all = checks(&f);
        all.iter().for_each(|c| println!("{:?} {}: {} {}", c.verdict, c.title, c.is, c.advice));
        println!("{}", score(&all, &[]));
        assert!(f.build > 10000);
    }
}
