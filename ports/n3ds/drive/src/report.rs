//! The report a port keeps in memory while it runs. It gains a line or two every second, so
//! only its first and last lines are held.

/// How many of the first lines stay: what the program started with.
const FIRST: usize = 100;

/// How many of the last lines stay: about two minutes of a race.
const LAST: usize = 200;

/// Drops the lines between the first and the last, leaving one line that says how many went.
/// `left_out` is that count, kept by the caller from one call to the next.
pub fn keep_ends(lines: &mut Vec<String>, left_out: &mut usize) {
    keep(lines, left_out, FIRST, LAST);
}

/// [`keep_ends`] with the caller's own counts.
pub fn keep(lines: &mut Vec<String>, left_out: &mut usize, first: usize, last: usize) {
    // The marker's own place.
    let marked = usize::from(*left_out > 0);
    if lines.len() <= first + marked + last {
        return;
    }
    let drop = lines.len() - first - marked - last;
    *left_out += drop;
    let marker = format!("... {left_out} lines left out here");
    lines.splice(first..first + marked + drop, [marker]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_run_keeps_its_first_and_last_lines_and_no_more() {
        let mut lines = Vec::new();
        let mut left_out = 0;
        for at in 0..10_000 {
            lines.push(at.to_string());
            keep_ends(&mut lines, &mut left_out);
        }
        assert_eq!(lines.len(), FIRST + 1 + LAST);
        assert_eq!((lines[0].as_str(), lines[FIRST - 1].as_str()), ("0", "99"));
        assert_eq!(lines[FIRST], "... 9700 lines left out here");
        assert_eq!(lines[FIRST + 1], "9800");
        assert_eq!(lines.last().map(String::as_str), Some("9999"));
    }

    #[test]
    fn a_short_run_keeps_every_line() {
        let mut lines: Vec<String> = (0..FIRST + LAST).map(|at| at.to_string()).collect();
        let whole = lines.clone();
        let mut left_out = 0;
        keep_ends(&mut lines, &mut left_out);
        assert_eq!((lines, left_out), (whole, 0));
    }
}
