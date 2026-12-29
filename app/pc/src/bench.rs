//! The test of the processor: real work with a known right answer, on one core and on all of them.

use crate::number::Number;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Everything in units that can be compared with other PCs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tested {
    /// MB a second of SHA-256, which is work with whole numbers.
    pub whole_one: f64,
    pub whole_all: f64,
    /// Billions of sums a second with numbers with a point (multiplying two tables).
    pub sums_one: f64,
    pub sums_all: f64,
    /// GB a second copied in memory.
    pub memory: f64,
    /// Speed of all cores in each second of the long part.
    pub seconds: Vec<f64>,
    /// Answers that were not right. A healthy processor never has one.
    pub wrong: u64,
    pub checked: u64,
}

const BLOCK: usize = 1 << 16;

fn block() -> Vec<u8> {
    (0..BLOCK as u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 24) as u8).collect()
}

fn whole(block: &[u8]) -> [u8; 32] {
    let mut number = Number::default();
    (0..16).for_each(|_| number.add(block));
    number.done()
}

const SIDE: usize = 128;

/// Multiplies two tables of whole numbers kept as numbers with a point, so that the answer is exact on every PC.
fn sums(a: &[f64], b: &[f64], c: &mut [f64]) {
    c.fill(0.0);
    for i in 0..SIDE {
        let row: &mut [f64; SIDE] = (&mut c[i * SIDE..(i + 1) * SIDE]).try_into().expect("a row");
        for k in 0..SIDE {
            let (x, other): (f64, &[f64; SIDE]) = (a[i * SIDE + k], b[k * SIDE..(k + 1) * SIDE].try_into().expect("a row"));
            for j in 0..SIDE {
                row[j] += x * other[j];
            }
        }
    }
}

fn tables() -> (Vec<f64>, Vec<f64>) {
    let make = |by: u32| (0..(SIDE * SIDE) as u32).map(|n| (n.wrapping_mul(by) >> 20) as f64).collect();
    (make(2_654_435_761), make(1_664_525))
}

/// Works on so many cores for so long. Gives how many rounds a second were done.
fn on_cores(cores: usize, time: Duration, stop: &AtomicBool, work: impl Fn() -> Box<dyn FnMut() -> bool + Send> + Sync, checked: &AtomicU64, wrong: &AtomicU64, mut second: impl FnMut(f64)) -> f64 {
    let rounds = AtomicU64::new(0);
    let since = Instant::now();
    std::thread::scope(|all| {
        for _ in 0..cores {
            all.spawn(|| {
                let mut one = work();
                while since.elapsed() < time && !stop.load(Relaxed) {
                    let right = one();
                    checked.fetch_add(1, Relaxed);
                    wrong.fetch_add(u64::from(!right), Relaxed);
                    rounds.fetch_add(1, Relaxed);
                }
            });
        }
        let (mut last, mut before) = (Instant::now(), 0);
        while since.elapsed() < time && !stop.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(50));
            if last.elapsed() >= Duration::from_secs(1) {
                let now = rounds.load(Relaxed);
                second((now - before) as f64 / last.elapsed().as_secs_f64());
                (last, before) = (Instant::now(), now);
            }
        }
    });
    rounds.load(Relaxed) as f64 / since.elapsed().as_secs_f64()
}

/// Which part is running, from 0 to 1, and the speed of the last second in the long part.
pub fn test(long: Duration, stop: &AtomicBool, mut far: impl FnMut(&str, Option<f64>)) -> Option<Tested> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let (checked, wrong) = (AtomicU64::new(0), AtomicU64::new(0));
    let block = block();
    let right = whole(&block);
    let (a, b) = tables();
    let mut answer = vec![0.0; SIDE * SIDE];
    sums(&a, &b, &mut answer);
    let short = Duration::from_millis(1500);
    let whole_work = || -> Box<dyn FnMut() -> bool + Send> {
        let block = block.clone();
        Box::new(move || whole(&block) == right)
    };
    let sums_work = || -> Box<dyn FnMut() -> bool + Send> {
        let (a, b, answer, mut c) = (a.clone(), b.clone(), answer.clone(), vec![0.0; SIDE * SIDE]);
        Box::new(move || {
            sums(std::hint::black_box(&a), &b, &mut c);
            c == answer
        })
    };
    let (mb, billions) = ((16 * BLOCK) as f64 / 1e6, (2 * SIDE * SIDE * SIDE) as f64 / 1e9);
    let mut tested = Tested::default();
    let run = |cores, time, work: &(dyn Fn() -> Box<dyn FnMut() -> bool + Send> + Sync), second: &mut dyn FnMut(f64)| on_cores(cores, time, stop, work, &checked, &wrong, second);
    far("One core, whole numbers", None);
    tested.whole_one = run(1, short, &whole_work, &mut |_| ()) * mb;
    far("One core, numbers with a point", None);
    tested.sums_one = run(1, short, &sums_work, &mut |_| ()) * billions;
    far("All cores, whole numbers", None);
    tested.whole_all = run(cores, short, &whole_work, &mut |_| ()) * mb;
    far("All cores, for longer", None);
    let mut seconds = Vec::new();
    tested.sums_all = run(cores, long, &sums_work, &mut |n| {
        seconds.push(n * billions);
        far("All cores, for longer", Some(n * billions));
    }) * billions;
    tested.seconds = seconds;
    far("Memory", None);
    tested.memory = memory(stop);
    (tested.checked, tested.wrong) = (checked.into_inner(), wrong.into_inner());
    (!stop.load(Relaxed)).then_some(tested)
}

/// Copies much more than fits into the processor itself.
fn memory(stop: &AtomicBool) -> f64 {
    const BIG: usize = 64 << 20;
    let (from, mut to) = (vec![1u64; BIG / 8], vec![0u64; BIG / 8]);
    let (since, mut rounds) = (Instant::now(), 0);
    while since.elapsed() < Duration::from_millis(800) && !stop.load(Relaxed) {
        to.copy_from_slice(std::hint::black_box(&from));
        std::hint::black_box(&mut to);
        rounds += 1;
    }
    (rounds * BIG * 2) as f64 / since.elapsed().as_secs_f64() / 1e9
}

/// How much slower the last third was than the first, from 0 to 1. More than a few hundredths means that it got too hot or
/// did not get enough power.
pub fn slowed(seconds: &[f64]) -> Option<f64> {
    let third = seconds.len() / 3;
    let middle = |part: &[f64]| {
        let mut part = part.to_vec();
        part.sort_by(f64::total_cmp);
        part[part.len() / 2]
    };
    (third > 0).then(|| (1.0 - middle(&seconds[seconds.len() - third..]) / middle(&seconds[..third])).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_test() {
        let mut parts = Vec::new();
        let t = test(Duration::from_secs(3), &AtomicBool::new(false), |part, _| parts.push(part.to_string())).unwrap();
        println!("{t:?}");
        assert!(t.wrong == 0 && t.checked > 10 && t.whole_one > 20.0 && t.whole_all > t.whole_one && t.sums_all > t.sums_one && t.memory > 0.5);
        assert!(parts.len() >= 5);
        assert!(test(Duration::from_secs(9), &AtomicBool::new(true), |_, _| ()).is_none());
    }

    #[test]
    fn heat_shows() {
        assert_eq!(slowed(&[10.0; 9]), Some(0.0));
        assert!((slowed(&[10.0, 10.0, 10.0, 9.0, 9.0, 9.0, 8.0, 8.0, 8.0]).unwrap() - 0.2).abs() < 1e-9);
        assert_eq!(slowed(&[1.0]), None);
    }
}
