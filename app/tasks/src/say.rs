//! Numbers in the words people use.

use speed_pc::clock;

fn short(n: f64) -> String {
    if n >= 99.95 || n == 0.0 { format!("{n:.0}") } else { format!("{n:.1}") }
}

pub fn size(bytes: f64) -> String {
    const NAMES: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    let (mut n, mut at) = (bytes.max(0.0), 0);
    while n >= 1000.0 && at < 4 {
        n /= 1024.0;
        at += 1;
    }
    if at < 2 { format!("{n:.0} {}", NAMES[at]) } else { format!("{} {}", short(n), NAMES[at]) }
}

pub fn speed(bytes: f64) -> String {
    if bytes < 1.0 { "0 KB/s".into() } else { format!("{}/s", size(bytes.max(103.0))) }
}

pub fn percent(n: f32) -> String {
    if n > 0.0 && n < 0.05 { "0 %".into() } else if n < 9.95 && n >= 0.05 { format!("{n:.1} %") } else { format!("{n:.0} %") }
}

pub fn count(n: usize) -> String {
    let text = n.to_string();
    let mut out = String::new();
    for (i, c) in text.chars().enumerate() {
        if i > 0 && (text.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn many(n: usize, one: &str) -> String {
    match n {
        0 => format!("no {one}s"),
        1 => format!("1 {one}"),
        n => format!("{} {one}s", count(n)),
    }
}

/// Seconds, as somebody would say it.
pub fn long(seconds: u64) -> String {
    let many = |n: u64, one: &str| many(n as usize, one);
    match seconds {
        0..60 => many(seconds, "second"),
        60..3600 => many(seconds / 60, "minute"),
        3600..86400 => format!("{} {}", many(seconds / 3600, "hour"), many(seconds % 3600 / 60, "minute")),
        _ => format!("{} {}", many(seconds / 86400, "day"), many(seconds % 86400 / 3600, "hour")),
    }
    .replace(" no minutes", "").replace(" no hours", "")
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// A time as Windows counts it.
pub fn when(time: u64, now: u64) -> String {
    let ([y, m, d, h, min, _], [ny, nm, nd, ..]) = (clock(time), clock(now));
    let hour = format!("{h}:{min:02}");
    if (y, m, d) == (ny, nm, nd) {
        return format!("today {hour}");
    }
    let day = format!("{d} {}", MONTHS[(m.clamp(1, 12) - 1) as usize]);
    if y == ny { format!("{day} {hour}") } else { format!("{day} {y}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_people_say_it() {
        assert_eq!([size(0.0), size(512.0), size(1536.0), size(1.5 * 1048576.0), size(8.0 * 1073741824.0)], ["0 bytes", "512 bytes", "2 KB", "1.5 MB", "8.0 GB"]);
        assert_eq!([percent(0.0), percent(0.01), percent(3.21), percent(47.6)], ["0 %", "0 %", "3.2 %", "48 %"]);
        assert_eq!([many(0, "task"), many(1, "task"), many(1234, "task")], ["no tasks", "1 task", "1,234 tasks"]);
        assert_eq!([long(1), long(3600), long(90061)], ["1 second", "1 hour", "1 day 1 hour"]);
    }
}
