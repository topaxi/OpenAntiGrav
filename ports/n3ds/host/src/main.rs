//! The desktop side of the comparison: prints what the console writes to its card.

fn main() {
    let start = std::time::Instant::now();
    let clock = || start.elapsed().as_secs_f64();
    let out = &mut |line: &str| println!("{line}");
    n3ds_scenario::facts(out);
    n3ds_scenario::committed_rows(out, &clock);
    let run = n3ds_scenario::race(out, &clock);
    println!(
        "# against the hashes built into the programs: {} (last {:016x}, every tick {:016x})",
        if run.matches_desktop() {
            "MATCH"
        } else {
            "DIFFERS"
        },
        run.final_hash,
        run.every_tick
    );
}
