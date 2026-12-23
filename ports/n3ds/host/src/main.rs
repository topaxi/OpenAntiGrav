//! The desktop side of the comparison: prints what the console writes to its card.

fn main() {
    let start = std::time::Instant::now();
    n3ds_scenario::run(&mut |line| println!("{line}"), &|| {
        start.elapsed().as_secs_f64()
    });
}
