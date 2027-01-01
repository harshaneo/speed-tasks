//! Reads the short notation our icons are written in: the same one web pages use for shapes.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Start([f32; 2]),
    Line([f32; 2]),
    /// To here, along a circle this big.
    Arc { to: [f32; 2], radius: [f32; 2], large: bool, clockwise: bool },
    /// To here, drawn towards two other points on the way.
    Curve([f32; 2], [f32; 2], [f32; 2]),
    Close,
}

/// None if the text is not a shape we can draw. Our own icons are all checked by a test in the app that has them.
pub fn read(text: &str) -> Option<Vec<Step>> {
    let mut steps = Vec::new();
    let (mut at, mut start) = ([0f32; 2], [0f32; 2]);
    let mut rest = text.trim_start();
    let mut command = None;
    while let Some(c) = rest.chars().next() {
        if c.is_ascii_alphabetic() {
            command = Some(c);
            rest = &rest[1..];
        }
        let now = command?;
        let from = if now.is_ascii_lowercase() { at } else { [0.0; 2] };
        match now.to_ascii_uppercase() {
            'M' | 'L' => {
                at = [from[0] + number(&mut rest)?, from[1] + number(&mut rest)?];
                if now.eq_ignore_ascii_case(&'m') {
                    start = at;
                    steps.push(Step::Start(at));
                    command = Some(if now == 'm' { 'l' } else { 'L' }); // more points after the first are lines
                } else {
                    steps.push(Step::Line(at));
                }
            }
            'H' => {
                at[0] = from[0] + number(&mut rest)?;
                steps.push(Step::Line(at));
            }
            'V' => {
                at[1] = from[1] + number(&mut rest)?;
                steps.push(Step::Line(at));
            }
            'A' => {
                let radius = [number(&mut rest)?, number(&mut rest)?];
                number(&mut rest)?;
                let (large, clockwise) = (flag(&mut rest)?, flag(&mut rest)?);
                at = [from[0] + number(&mut rest)?, from[1] + number(&mut rest)?];
                steps.push(Step::Arc { to: at, radius, large, clockwise });
            }
            'C' | 'S' => {
                let mut point = || Some([from[0] + number(&mut rest)?, from[1] + number(&mut rest)?]);
                // The short form goes on as the last curve ended.
                let one = if now.eq_ignore_ascii_case(&'c') { point()? } else if let Some(Step::Curve(_, last, to)) = steps.last() { [to[0] * 2.0 - last[0], to[1] * 2.0 - last[1]] } else { at };
                let two = point()?;
                at = point()?;
                steps.push(Step::Curve(one, two, at));
            }
            'Z' => {
                at = start;
                steps.push(Step::Close);
                command = None;
            }
            _ => return None,
        }
        rest = rest.trim_start_matches([' ', ',']);
    }
    Some(steps)
}

fn number(rest: &mut &str) -> Option<f32> {
    let text = rest.trim_start_matches([' ', ',']);
    let mut dot = false;
    let end = text.char_indices().find(|&(i, c)| {
        let ok = c.is_ascii_digit() || (c == '-' && i == 0) || (c == '.' && !dot);
        dot |= c == '.';
        !ok
    });
    let (number, after) = text.split_at(end.map_or(text.len(), |(i, _)| i));
    *rest = after;
    number.parse().ok()
}

fn flag(rest: &mut &str) -> Option<bool> {
    let text = rest.trim_start_matches([' ', ',']);
    let answer = match text.as_bytes().first()? {
        b'0' => false,
        b'1' => true,
        _ => return None,
    };
    *rest = &text[1..];
    Some(answer)
}

#[cfg(test)]
mod tests {
    use super::{Step::*, read};

    #[test]
    fn reads_shapes() {
        assert_eq!(read("M4 7h18l7 7V-2.5z").unwrap(), [Start([4.0, 7.0]), Line([22.0, 7.0]), Line([29.0, 14.0]), Line([29.0, -2.5]), Close]);
        let arc = |to| Arc { to, radius: [4.0, 4.0], large: true, clockwise: true };
        assert_eq!(read("M10 10a4 4 0 1 1-3-3.9V2").unwrap(), [Start([10.0, 10.0]), arc([7.0, 6.1]), Line([7.0, 2.0])]);
        assert_eq!(read("m1 1 2 2").unwrap(), [Start([1.0, 1.0]), Line([3.0, 3.0])]);
        assert_eq!(read("M0 0C1 1 2 2 4 2S6 3 7 3").unwrap(), [Start([0.0, 0.0]), Curve([1.0, 1.0], [2.0, 2.0], [4.0, 2.0]), Curve([6.0, 2.0], [6.0, 3.0], [7.0, 3.0])]);
        assert_eq!((read("M4"), read("4 4"), read("M1 1q2 2 3 3")), (None, None, None));
    }
}
