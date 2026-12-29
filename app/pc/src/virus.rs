//! Asks VirusTotal about a file, with the person's own key. Only the number of the file is sent, never the file.

use crate::windows::net;

pub const HOST: &str = "www.virustotal.com";

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// Nobody ever showed it to them.
    Unknown,
    /// So many scanners say it is bad, of so many that looked.
    Known { bad: u32, of: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No {
    WrongKey,
    /// Free keys may ask 4 times a minute and 500 times a day.
    TooMany,
    Failed(u32),
}

impl No {
    pub fn says(self) -> String {
        match self {
            No::WrongKey => "VirusTotal does not know this key.".into(),
            No::TooMany => "VirusTotal wants a break: a free key can ask 4 times a minute and 500 times a day.".into(),
            No::Failed(error) if error > 1000 && error < 1300 || error < 100 => crate::windows::why(error),
            No::Failed(_) => "VirusTotal could not be reached.".into(),
        }
    }
}

pub fn page(sha: &str) -> String {
    format!("https://{HOST}/gui/file/{sha}")
}

/// A key is 64 letters and digits.
pub fn is_key(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

fn read(text: &str) -> Option<Answer> {
    let stats = text.split_once("\"last_analysis_stats\"")?.1;
    let stats = &stats[..stats.find('}')?];
    let number = |name: &str| -> u32 { stats.split_once(&format!("\"{name}\"")).and_then(|s| s.1.trim_start_matches([':', ' ', '\n']).split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).unwrap_or(0) };
    let (bad, odd) = (number("malicious"), number("suspicious"));
    Some(Answer::Known { bad: bad + odd, of: bad + odd + number("undetected") + number("harmless") })
}

pub fn ask(key: &str, sha: &str) -> Result<Answer, No> {
    // Neither can have anything in it that would change the question.
    if !is_key(key) {
        return Err(No::WrongKey);
    }
    if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(No::Failed(87));
    }
    match net::fetch(HOST, &format!("/api/v3/files/{sha}"), &format!("x-apikey: {key}"), 8 << 20, |_, _| true) {
        Ok((200, all)) => read(&String::from_utf8_lossy(&all)).ok_or(No::Failed(13)),
        Ok((404, _)) => Ok(Answer::Unknown),
        Ok((401 | 403, _)) => Err(No::WrongKey),
        Ok((429, _)) => Err(No::TooMany),
        Ok((other, _)) => Err(No::Failed(other)),
        Err(error) => Err(No::Failed(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_answer() {
        let made_up = r#"{"data":{"attributes":{"last_analysis_stats": {"malicious": 3, "suspicious": 1, "undetected": 60,"harmless": 0,"timeout": 0}, "x": {"malicious": 99}}}}"#;
        assert_eq!(read(made_up), Some(Answer::Known { bad: 4, of: 64 }));
        assert_eq!(read("{}"), None);
    }

    #[test]
    fn nothing_odd_is_sent() {
        assert_eq!(ask("short", &"a".repeat(64)), Err(No::WrongKey));
        assert_eq!(ask(&"a".repeat(64), "../users/me"), Err(No::Failed(87)));
        assert!(!is_key(&"g".repeat(64)));
    }
}
