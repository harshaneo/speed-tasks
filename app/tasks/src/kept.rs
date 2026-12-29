//! What is kept between two starts: the look, what was chosen on purpose, the tests, and how everything was before.

use speed_pc::tweaks::Before;
use std::collections::BTreeMap;
use std::path::PathBuf;

pub fn path_of(name: &str) -> Option<PathBuf> {
    place(name)
}

fn place(name: &str) -> Option<PathBuf> {
    // A test never reads or writes what belongs to the person.
    let test = cfg!(debug_assertions).then(|| std::env::var_os("SPEED_TEST_KEPT")).flatten();
    Some(test.or_else(|| std::env::var_os("LOCALAPPDATA")).map(PathBuf::from)?.join("Speed Tasks").join(name))
}

pub fn read(name: &str) -> Option<String> {
    std::fs::read_to_string(place(name)?).ok()
}

/// All of it or nothing: a new file takes the place of the old one only when it is whole.
pub fn write(name: &str, text: &str) -> bool {
    write_bytes(name, text.as_bytes())
}

pub fn write_bytes(name: &str, text: &[u8]) -> bool {
    let Some(to) = place(name) else { return false };
    let Some(folder) = to.parent() else { return false };
    let half = to.with_extension("new");
    std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&half, text)).and_then(|()| std::fs::rename(&half, &to)).is_ok()
}

const WISHES: &str = "Speed Tasks.txt";
const BEFORE: &str = "Speed Tasks before.txt";
const POWER: &str = "Speed Tasks power before.txt";
const TESTS: &str = "Speed Tasks tests.txt";

/// Lines of a name and a value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lines(pub BTreeMap<String, String>);

impl Lines {
    fn read(text: &str) -> Lines {
        Lines(text.lines().filter_map(|l| l.split_once('=')).map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).collect())
    }
    fn write(&self) -> String {
        self.0.iter().map(|(a, b)| format!("{a}={b}\n")).collect()
    }
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }
}

pub fn wishes() -> Lines {
    Lines::read(&read(WISHES).unwrap_or_default())
}

pub fn keep_wishes(wishes: &Lines) {
    write(WISHES, &wishes.write());
}

pub fn before() -> Before {
    Before::read(&read(BEFORE).unwrap_or_default())
}

pub fn keep_before(before: &Before) -> bool {
    write(BEFORE, &before.write())
}

/// What each dial of each plan said before it was turned here for the first time.
pub fn power_before() -> Lines {
    Lines::read(&read(POWER).unwrap_or_default())
}

pub fn keep_power_before(before: &Lines) -> bool {
    write(POWER, &before.write())
}

/// One run of a test: when, of what, and its numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub at: u64,
    pub of: String,
    pub numbers: Vec<f64>,
}

pub fn tests() -> Vec<Run> {
    let one = |l: &str| {
        let mut parts = l.split('\t');
        Some(Run { at: parts.next()?.parse().ok()?, of: parts.next()?.to_string(), numbers: parts.map(|p| p.parse().ok()).collect::<Option<_>>()? })
    };
    read(TESTS).unwrap_or_default().lines().filter_map(one).collect()
}

pub fn keep_tests(tests: &[Run]) {
    let last = &tests[tests.len().saturating_sub(200)..];
    write(TESTS, &last.iter().map(|r| format!("{}\t{}{}\n", r.at, r.of, r.numbers.iter().map(|n| format!("\t{n:.3}")).collect::<String>())).collect::<String>());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_come_back() {
        let mut lines = Lines::default();
        lines.0.insert("look".into(), "night".into());
        lines.0.insert("plan 1".into(), "a=b".into());
        assert_eq!(Lines::read(&lines.write()), lines);
    }
}
