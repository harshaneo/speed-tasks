//! Settings of Windows for privacy and for games, each with what it does, what it costs, and a way back.
//!
//! What was there before is written down first, so taking one back gives exactly the old state and not a guess.

use crate::windows::{Done, Hive, Value, set, setting};
use std::collections::HashMap;
use Hive::{Me, Pc};
use Set::{N, T};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Set {
    N(u32),
    T(&'static str),
}

impl Set {
    pub fn value(self) -> Value {
        match self { N(n) => Value::Number(n), T(t) => Value::Text(t.into()) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Privacy,
    Speed,
}

/// When it counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    Nothing,
    SignOut,
    Restart,
}

/// Whether most people should.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Nothing is lost.
    Good,
    /// Something is lost that some people use.
    Depends,
    /// Makes the PC less safe.
    Risky,
}

pub struct Line {
    pub hive: Hive,
    pub key: &'static str,
    pub name: &'static str,
    pub on: Set,
    /// What Windows has if nobody changed anything. None: it is not there.
    pub usual: Option<Set>,
}

pub struct Tweak {
    pub id: &'static str,
    pub kind: Kind,
    pub title: &'static str,
    pub what: &'static str,
    /// What it brings, honestly.
    pub brings: &'static str,
    pub costs: &'static str,
    pub fit: Fit,
    pub needs: Needs,
    /// The first build of Windows that knows it.
    pub since: u32,
    pub lines: &'static [Line],
}

const fn line(hive: Hive, key: &'static str, name: &'static str, on: Set, usual: Option<Set>) -> Line {
    Line { hive, key, name, on, usual }
}

const DATA: &str = r"SOFTWARE\Policies\Microsoft\Windows\DataCollection";
const SYSTEM: &str = r"SOFTWARE\Policies\Microsoft\Windows\System";
const SEARCH: &str = r"SOFTWARE\Policies\Microsoft\Windows\Windows Search";
const OFFERS: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const MEDIA: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile";
const GAMES: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games";
const MOUSE: &str = r"Control Panel\Mouse";
const STORE: &str = r"System\GameConfigStore";

pub static ALL: &[Tweak] = &[
    Tweak {
        id: "telemetry", kind: Kind::Privacy, title: "Send Microsoft as little as possible about this PC", fit: Fit::Good, needs: Needs::Nothing, since: 0,
        what: "Windows reports how it is used and what goes wrong.", brings: "Only the part that Windows Home and Pro always send is left.", costs: "Nothing you would notice.",
        lines: &[line(Pc, DATA, "AllowTelemetry", N(0), None), line(Pc, DATA, "LimitDiagnosticLogCollection", N(1), None), line(Pc, DATA, "DisableOneSettingsDownloads", N(1), None)],
    },
    Tweak {
        id: "diagtrack", kind: Kind::Privacy, title: "Switch off the service that sends those reports", fit: Fit::Good, needs: Needs::Restart, since: 0,
        what: "It is called Connected User Experiences and Telemetry and always runs.", brings: "Nothing collects reports in the background, and one program less runs.", costs: "Support from Microsoft sees less if you ask for help.",
        lines: &[line(Pc, r"SYSTEM\CurrentControlSet\Services\DiagTrack", "Start", N(4), Some(N(2)))],
    },
    Tweak {
        id: "ads-id", kind: Kind::Privacy, title: "No advertising number for apps", fit: Fit::Good, needs: Needs::Nothing, since: 0,
        what: "Windows gives apps a number that belongs to you, so that ads can follow you.", brings: "Apps cannot use it to know you again.", costs: "You see as many ads, only less fitting ones.",
        lines: &[line(Pc, r"SOFTWARE\Policies\Microsoft\Windows\AdvertisingInfo", "DisabledByGroupPolicy", N(1), None), line(Me, r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", N(0), Some(N(1)))],
    },
    Tweak {
        id: "offers", kind: Kind::Privacy, title: "No suggested apps, tips and offers", fit: Fit::Good, needs: Needs::SignOut, since: 0,
        what: "Windows shows ads in Start and Settings, and installs some apps by itself.", brings: "Start and Settings show only what is yours.", costs: "No tips about new things in Windows.",
        lines: &[
            line(Me, OFFERS, "SilentInstalledAppsEnabled", N(0), Some(N(1))), line(Me, OFFERS, "SystemPaneSuggestionsEnabled", N(0), Some(N(1))), line(Me, OFFERS, "SoftLandingEnabled", N(0), Some(N(1))),
            line(Me, OFFERS, "SubscribedContent-310093Enabled", N(0), Some(N(1))), line(Me, OFFERS, "SubscribedContent-338388Enabled", N(0), Some(N(1))), line(Me, OFFERS, "SubscribedContent-338389Enabled", N(0), Some(N(1))),
            line(Me, OFFERS, "SubscribedContent-338393Enabled", N(0), Some(N(1))), line(Me, OFFERS, "SubscribedContent-353694Enabled", N(0), Some(N(1))), line(Me, OFFERS, "SubscribedContent-353696Enabled", N(0), Some(N(1))),
            line(Pc, r"SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableWindowsConsumerFeatures", N(1), None), line(Pc, r"SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableSoftLanding", N(1), None),
        ],
    },
    Tweak {
        id: "tailored", kind: Kind::Privacy, title: "Do not use my reports to show me offers", fit: Fit::Good, needs: Needs::Nothing, since: 0,
        what: "Microsoft may use what Windows reports to choose tips and ads for you.", brings: "Reports are not used for that.", costs: "Nothing.",
        lines: &[line(Me, r"Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", N(0), Some(N(1)))],
    },
    Tweak {
        id: "web-search", kind: Kind::Privacy, title: "Search in Start only looks on this PC", fit: Fit::Good, needs: Needs::SignOut, since: 0,
        what: "What you type in Start is sent to Bing.", brings: "Nothing you type leaves the PC, and results come faster.", costs: "No results from the web in Start.",
        lines: &[line(Me, r"Software\Microsoft\Windows\CurrentVersion\Search", "BingSearchEnabled", N(0), None), line(Pc, SEARCH, "DisableWebSearch", N(1), None), line(Pc, SEARCH, "ConnectedSearchUseWeb", N(0), None)],
    },
    Tweak {
        id: "cortana", kind: Kind::Privacy, title: "Switch Cortana off", fit: Fit::Good, needs: Needs::SignOut, since: 0,
        what: "The old voice helper listens for its name if it was allowed to.", brings: "It does not run and does not listen.", costs: "No Cortana. Microsoft has given it up anyway.",
        lines: &[line(Pc, SEARCH, "AllowCortana", N(0), None)],
    },
    Tweak {
        id: "history", kind: Kind::Privacy, title: "Keep no history of what I open", fit: Fit::Good, needs: Needs::Nothing, since: 0,
        what: "Windows writes down which files and websites you open, and can send it to your account.", brings: "It writes nothing down and sends nothing.", costs: "You cannot carry on with something on another PC.",
        lines: &[line(Pc, SYSTEM, "EnableActivityFeed", N(0), None), line(Pc, SYSTEM, "PublishUserActivities", N(0), None), line(Pc, SYSTEM, "UploadUserActivities", N(0), None)],
    },
    Tweak {
        id: "started", kind: Kind::Privacy, title: "Do not count which programs I start", fit: Fit::Depends, needs: Needs::Nothing, since: 0,
        what: "Start keeps a list of what you use most.", brings: "The list is not kept.", costs: "Start cannot show your most used programs.",
        lines: &[line(Me, ADVANCED, "Start_TrackProgs", N(0), Some(N(1)))],
    },
    Tweak {
        id: "typing", kind: Kind::Privacy, title: "Do not learn from what I type and write", fit: Fit::Depends, needs: Needs::Nothing, since: 0,
        what: "Windows collects words you type and write by hand, to guess better.", brings: "Your words are not collected.", costs: "Guesses for the next word are worse.",
        lines: &[
            line(Me, r"Software\Microsoft\InputPersonalization", "RestrictImplicitTextCollection", N(1), Some(N(0))), line(Me, r"Software\Microsoft\InputPersonalization", "RestrictImplicitInkCollection", N(1), Some(N(0))),
            line(Me, r"Software\Microsoft\Input\TIPC", "Enabled", N(0), None),
        ],
    },
    Tweak {
        id: "speech", kind: Kind::Privacy, title: "Do not send my voice to Microsoft", fit: Fit::Depends, needs: Needs::Nothing, since: 0,
        what: "Speech is turned into text on Microsoft's computers.", brings: "Your voice stays here.", costs: "Voice typing (Windows + H) stops working.",
        lines: &[line(Me, r"Software\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy", "HasAccepted", N(0), None)],
    },
    Tweak {
        id: "clipboard", kind: Kind::Privacy, title: "Keep what I copy on this PC", fit: Fit::Good, needs: Needs::Nothing, since: 0,
        what: "Windows can send what you copy to your other devices, passwords too.", brings: "What you copy never leaves the PC.", costs: "No copying here and pasting on another PC.",
        lines: &[line(Pc, SYSTEM, "AllowCrossDeviceClipboard", N(0), None)],
    },
    Tweak {
        id: "language", kind: Kind::Privacy, title: "Do not tell websites my languages", fit: Fit::Good, needs: Needs::Nothing, since: 0,
        what: "Websites can read the list of languages of Windows.", brings: "One thing less to know you by.", costs: "Some pages may open in English first.",
        lines: &[line(Me, r"Control Panel\International\User Profile", "HttpAcceptLanguageOptOut", N(1), None)],
    },
    Tweak {
        id: "feedback", kind: Kind::Privacy, title: "Never ask me what I think of Windows", fit: Fit::Good, needs: Needs::Nothing, since: 0,
        what: "Windows asks for your opinion now and then.", brings: "It stops asking.", costs: "Nothing.",
        lines: &[line(Pc, DATA, "DoNotShowFeedbackNotifications", N(1), None), line(Me, r"Software\Microsoft\Siuf\Rules", "NumberOfSIUFInPeriod", N(0), None)],
    },
    Tweak {
        id: "inventory", kind: Kind::Privacy, title: "Do not make lists of my programs for Microsoft", fit: Fit::Good, needs: Needs::Nothing, since: 0,
        what: "Windows collects which programs and drivers are installed, and sends the list.", brings: "The list is not sent, and a task that makes old PCs slow has less to do.", costs: "Windows may warn less about old programs before a big update.",
        lines: &[line(Pc, r"SOFTWARE\Policies\Microsoft\Windows\AppCompat", "DisableInventory", N(1), None), line(Pc, r"SOFTWARE\Policies\Microsoft\Windows\AppCompat", "AITEnable", N(0), None)],
    },
    Tweak {
        id: "errors", kind: Kind::Privacy, title: "Do not send reports when a program crashes", fit: Fit::Depends, needs: Needs::Nothing, since: 0,
        what: "A crash report can contain a piece of what you were working on.", brings: "Nothing is sent after a crash.", costs: "Makers of programs learn less about what goes wrong.",
        lines: &[line(Pc, r"SOFTWARE\Policies\Microsoft\Windows\Windows Error Reporting", "Disabled", N(1), None)],
    },
    Tweak {
        id: "sharing-updates", kind: Kind::Privacy, title: "Do not send updates to other people's PCs", fit: Fit::Good, needs: Needs::Nothing, since: 0,
        what: "Windows uses your internet to pass updates on to others.", brings: "Your upload is yours, which also helps online games.", costs: "Nothing.",
        lines: &[line(Pc, r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization", "DODownloadMode", N(0), None)],
    },
    Tweak {
        id: "location", kind: Kind::Privacy, title: "Do not tell any app where I am", fit: Fit::Depends, needs: Needs::Nothing, since: 0,
        what: "Apps can ask Windows where the PC is.", brings: "No app gets an answer.", costs: "Weather, maps and Find my device do not know where you are.",
        lines: &[line(Pc, r"SOFTWARE\Policies\Microsoft\Windows\LocationAndSensors", "DisableLocation", N(1), None)],
    },
    Tweak {
        id: "lock-camera", kind: Kind::Privacy, title: "No camera on the lock screen", fit: Fit::Good, needs: Needs::Nothing, since: 0,
        what: "The camera can be opened without signing in.", brings: "Nobody can use it while the PC is locked.", costs: "Nothing on most PCs.",
        lines: &[line(Pc, r"SOFTWARE\Policies\Microsoft\Windows\Personalization", "NoLockScreenCamera", N(1), None)],
    },
    Tweak {
        id: "sync", kind: Kind::Privacy, title: "Do not copy my settings to my Microsoft account", fit: Fit::Depends, needs: Needs::Nothing, since: 0,
        what: "Windows sends colours, passwords of Wi-Fi and more to your account.", brings: "They stay here.", costs: "A new PC does not get them by itself.",
        lines: &[line(Pc, r"SOFTWARE\Policies\Microsoft\Windows\SettingSync", "DisableSettingSync", N(2), None), line(Pc, r"SOFTWARE\Policies\Microsoft\Windows\SettingSync", "DisableSettingSyncUserOverride", N(1), None)],
    },
    Tweak {
        id: "widgets", kind: Kind::Privacy, title: "Switch the news and widgets off", fit: Fit::Depends, needs: Needs::SignOut, since: 22000,
        what: "The widgets load news and ads, also when nobody looks.", brings: "They are gone from the taskbar and use no memory.", costs: "No weather in the taskbar.",
        lines: &[line(Pc, r"SOFTWARE\Policies\Microsoft\Dsh", "AllowNewsAndInterests", N(0), None)],
    },
    Tweak {
        id: "copilot", kind: Kind::Privacy, title: "Switch Copilot and Recall off", fit: Fit::Depends, needs: Needs::SignOut, since: 22621,
        what: "Copilot is a helper in Windows. Recall takes pictures of your screen on newer PCs.", brings: "Neither of them runs.", costs: "Neither of them helps.",
        lines: &[line(Pc, r"SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot", N(1), None), line(Pc, r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "DisableAIDataAnalysis", N(1), None)],
    },
    Tweak {
        id: "game-mode", kind: Kind::Speed, title: "Game Mode on", fit: Fit::Good, needs: Needs::Nothing, since: 0,
        what: "Windows does not install updates or show messages while a game runs.", brings: "Fewer sudden stops. More frames only if the PC is busy with other things.", costs: "Nothing.",
        lines: &[line(Me, r"Software\Microsoft\GameBar", "AutoGameModeEnabled", N(1), None)],
    },
    Tweak {
        id: "recording", kind: Kind::Speed, title: "No recording of games in the background", fit: Fit::Good, needs: Needs::SignOut, since: 0,
        what: "The Xbox Game Bar can film all the time, to save the last seconds.", brings: "A few percent more frames if it was filming. This is one of the few that you can measure.", costs: "No saving of the last moments with the Game Bar.",
        lines: &[line(Me, STORE, "GameDVR_Enabled", N(0), Some(N(1))), line(Me, r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled", N(0), Some(N(1))), line(Pc, r"SOFTWARE\Policies\Microsoft\Windows\GameDVR", "AllowGameDVR", N(0), None)],
    },
    Tweak {
        id: "mouse", kind: Kind::Speed, title: "The mouse moves exactly as my hand does", fit: Fit::Good, needs: Needs::SignOut, since: 0,
        what: "Windows makes the pointer go further when you move faster.", brings: "Aiming is the same every time. No more frames.", costs: "The pointer feels slower at first.",
        lines: &[line(Me, MOUSE, "MouseSpeed", T("0"), Some(T("1"))), line(Me, MOUSE, "MouseThreshold1", T("0"), Some(T("6"))), line(Me, MOUSE, "MouseThreshold2", T("0"), Some(T("10")))],
    },
    Tweak {
        id: "sticky", kind: Kind::Speed, title: "Pressing Shift five times opens nothing", fit: Fit::Good, needs: Needs::SignOut, since: 0,
        what: "Windows asks about Sticky Keys and takes you out of the game.", brings: "You stay in the game.", costs: "Sticky Keys must be switched on in Settings.",
        lines: &[line(Me, r"Control Panel\Accessibility\StickyKeys", "Flags", T("506"), Some(T("510")))],
    },
    Tweak {
        id: "gpu-schedule", kind: Kind::Speed, title: "Let the graphics card plan its own work", fit: Fit::Depends, needs: Needs::Restart, since: 19041,
        what: "Newer cards can take that off the processor.", brings: "A little less delay on a slow processor. Needed for frame generation.", costs: "Only cards from about 2019 on know it. Older ones ignore it.",
        lines: &[line(Pc, r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode", N(2), None)],
    },
    Tweak {
        id: "throttling", kind: Kind::Speed, title: "Never slow down programs in the background", fit: Fit::Depends, needs: Needs::Restart, since: 16299,
        what: "Windows runs what is not in front at a lower speed to save power.", brings: "Useful if you stream or record beside a game.", costs: "More power used, so less time on a battery.",
        lines: &[line(Pc, r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling", "PowerThrottlingOff", N(1), None)],
    },
    Tweak {
        id: "background-apps", kind: Kind::Speed, title: "No Store apps in the background", fit: Fit::Depends, needs: Needs::SignOut, since: 0,
        what: "Apps from the Store may run although you closed them.", brings: "Some memory is free again.", costs: "No messages from Mail, WhatsApp and others while they are closed.",
        lines: &[line(Pc, r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy", "LetAppsRunInBackground", N(2), None)],
    },
    Tweak {
        id: "startup-wait", kind: Kind::Speed, title: "Start my programs without waiting", fit: Fit::Good, needs: Needs::SignOut, since: 0,
        what: "Windows waits a few seconds after you sign in before it starts them.", brings: "They are there sooner.", costs: "On a slow drive the first seconds are busier.",
        lines: &[line(Me, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize", "StartupDelayInMSec", N(0), None)],
    },
    Tweak {
        id: "menus", kind: Kind::Speed, title: "Menus open at once", fit: Fit::Good, needs: Needs::SignOut, since: 0,
        what: "Windows waits almost half a second before it opens a menu inside a menu.", brings: "It feels quicker. Nothing else changes.", costs: "Nothing.",
        lines: &[line(Me, r"Control Panel\Desktop", "MenuShowDelay", T("50"), Some(T("400")))],
    },
    Tweak {
        id: "see-through", kind: Kind::Speed, title: "No see-through windows", fit: Fit::Depends, needs: Needs::Nothing, since: 0,
        what: "The taskbar and menus let the background shine through.", brings: "Helps a very weak graphics card a little.", costs: "It looks plainer.",
        lines: &[line(Me, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency", N(0), Some(N(1)))],
    },
    Tweak {
        id: "fast-startup", kind: Kind::Speed, title: "Shut down completely", fit: Fit::Depends, needs: Needs::Nothing, since: 0,
        what: "Windows keeps a part of itself on the drive when you shut down, so old problems come back.", brings: "Every start is a fresh one.", costs: "Starting takes a little longer, above all from a hard disk.",
        lines: &[line(Pc, r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", "HiberbootEnabled", N(0), Some(N(1)))],
    },
    Tweak {
        id: "media-share", kind: Kind::Speed, title: "Leave more of the processor to games", fit: Fit::Depends, needs: Needs::Restart, since: 0,
        what: "Windows keeps a fifth of the time for other work while sound or a game plays, and slows the network then.", brings: "On most PCs nobody can measure it. It is here because many guides name it.", costs: "Sound may crackle on a slow PC.",
        lines: &[line(Pc, MEDIA, "SystemResponsiveness", N(10), Some(N(20))), line(Pc, MEDIA, "NetworkThrottlingIndex", N(u32::MAX), Some(N(10)))],
    },
    Tweak {
        id: "game-rank", kind: Kind::Speed, title: "Games before other programs", fit: Fit::Depends, needs: Needs::Restart, since: 0,
        what: "Raises the rank of games that ask Windows for it.", brings: "Mostly nothing: few games ask. It is here because many guides name it.", costs: "Nothing.",
        lines: &[line(Pc, GAMES, "GPU Priority", N(8), Some(N(8))), line(Pc, GAMES, "Priority", N(6), Some(N(2))), line(Pc, GAMES, "Scheduling Category", T("High"), Some(T("Medium")))],
    },
    Tweak {
        id: "memory-integrity", kind: Kind::Speed, title: "Switch memory integrity off", fit: Fit::Risky, needs: Needs::Restart, since: 0,
        what: "It keeps bad drivers out of the heart of Windows, and costs speed on processors from before about 2018.", brings: "Often 5 to 10 percent more frames on an old processor, next to nothing on a new one.", costs: "Your PC is less safe: a bad driver can take over everything.",
        lines: &[line(Pc, r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity", "Enabled", N(0), None)],
    },
];

pub fn find(id: &str) -> Option<&'static Tweak> {
    ALL.iter().find(|t| t.id == id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    On,
    Off,
    /// Only some of its lines are as they would have to be.
    Partly,
}

impl Tweak {
    pub fn state(&self) -> State {
        let on = self.lines.iter().filter(|l| {
            let now = setting(l.hive, l.key, l.name);
            now == Some(l.on.value()) || now.is_none() && l.usual == Some(l.on)
        }).count();
        // Lines that are like that on every PC say nothing about whether somebody switched it.
        let always = self.lines.iter().filter(|l| l.usual == Some(l.on)).count();
        if on == self.lines.len() { State::On } else if on <= always { State::Off } else { State::Partly }
    }

    pub fn needs_admin(&self) -> bool {
        self.lines.iter().any(|l| l.hive == Pc)
    }
}

/// What was there before, for everything that was ever changed here. A name for each line, and the value or nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Before(pub HashMap<String, Option<Value>>);

fn name_of(line: &Line) -> String {
    format!("{}\\{}\\{}", line.hive.name(), line.key, line.name)
}

impl Before {
    pub fn read(text: &str) -> Before {
        Before(text.lines().filter_map(|l| {
            let (name, value) = l.split_once('\t')?;
            Some((name.to_string(), if value == "-" { None } else { Some(Value::from_code(value)?) }))
        }).collect())
    }

    pub fn write(&self) -> String {
        let mut all: Vec<String> = self.0.iter().map(|(name, value)| format!("{name}\t{}\n", value.as_ref().map_or("-".into(), Value::code))).collect();
        all.sort();
        all.concat()
    }

    /// Writes down how it is now, unless it was written down before: the first state is the one to go back to.
    pub fn keep(&mut self, tweak: &Tweak) {
        for line in tweak.lines {
            self.0.entry(name_of(line)).or_insert_with(|| setting(line.hive, line.key, line.name));
        }
    }

    /// What each line of it has to become. When it goes off again after somebody else switched it on, Windows' own state.
    pub fn values(&self, tweak: &Tweak, on: bool) -> Vec<Option<Value>> {
        tweak.lines.iter().map(|l| {
            if on {
                return Some(l.on.value());
            }
            match self.0.get(&name_of(l)) {
                Some(old) if *old != Some(l.on.value()) => old.clone(),
                _ => l.usual.map(Set::value),
            }
        }).collect()
    }
}

/// Sets the lines of one place. The other place needs other rights, so it is done by itself.
pub fn apply(tweak: &Tweak, hive: Hive, values: &[Option<Value>]) -> Done {
    tweak.lines.iter().zip(values).filter(|(l, _)| l.hive == hive).try_for_each(|(l, v)| set(l.hive, l.key, l.name, v.as_ref()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_sound() {
        let mut ids: Vec<_> = ALL.iter().map(|t| t.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), ALL.len());
        for t in ALL {
            assert!(!t.lines.is_empty() && t.what.ends_with('.') && t.brings.ends_with('.') && t.costs.ends_with('.') && !t.title.ends_with('.'), "{}", t.id);
            println!("{:?} {} {:?}", t.state(), t.id, t.kind);
        }
    }

    /// On a key of our own, so nothing of Windows changes.
    #[test]
    fn on_and_back_again() {
        static LINES: [Line; 2] = [line(Me, r"Software\Speed Tasks test tweak", "a", N(1), None), line(Me, r"Software\Speed Tasks test tweak", "b", T("x"), Some(T("y")))];
        let t = Tweak { id: "test", kind: Kind::Speed, title: "", what: "", brings: "", costs: "", fit: Fit::Good, needs: Needs::Nothing, since: 0, lines: &LINES };
        let key = LINES[0].key;
        set(Me, key, "b", Some(&Value::Text("mine".into()))).unwrap();
        assert_eq!(t.state(), State::Off);
        let mut before = Before::default();
        before.keep(&t);
        apply(&t, Me, &before.values(&t, true)).unwrap();
        assert_eq!(t.state(), State::On);
        before.keep(&t);
        // It also survives being written to a file.
        let before = Before::read(&before.write());
        apply(&t, Me, &before.values(&t, false)).unwrap();
        assert_eq!((setting(Me, key, "a"), setting(Me, key, "b")), (None, Some(Value::Text("mine".into()))));
        // If it was on before we came, off means what Windows has.
        apply(&t, Me, &before.values(&t, true)).unwrap();
        let mut later = Before::default();
        later.keep(&t);
        assert_eq!(later.values(&t, false), [None, Some(Value::Text("y".into()))]);
        std::process::Command::new("reg").args(["delete", &format!(r"HKCU\{key}"), "/f"]).output().unwrap();
    }
}
