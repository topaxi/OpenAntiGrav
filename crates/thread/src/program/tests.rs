use super::*;

fn library(bytes: usize) -> Module {
    Module {
        program: false,
        parts: vec![
            0x1000..0x1000 + bytes / 2,
            0x9000_0000..0x9000_0000 + bytes / 2,
        ],
    }
}

#[test]
fn a_big_library_is_left_alone_and_a_big_program_is_not() {
    let small = library(LIBRARY_MAX_BYTES);
    let program = Module {
        program: true,
        ..library(LIBRARY_MAX_BYTES * 8)
    };
    let modules = vec![
        small.clone(),
        library(LIBRARY_MAX_BYTES + 2),
        program.clone(),
    ];
    assert_eq!(wanted(modules).collect::<Vec<_>>(), [small, program]);
}

#[test]
fn the_system_lists_this_program_once_and_takes_the_request_for_all_of_it() {
    let programs: Vec<Module> = system::modules()
        .into_iter()
        .filter(|m| m.program)
        .collect();
    assert_eq!(programs.len(), 1);
    let bytes: usize = programs[0].parts.iter().map(Range::len).sum();
    assert!(bytes > 100_000, "a test program of {bytes} bytes");
    assert!(load() >= bytes);
}

/// The program's pages that are read and never written: how many bytes are mapped, and how many
/// of those this process has in memory.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn program_bytes() -> (usize, usize) {
    let program = std::env::current_exe().expect("a running program");
    let program = program.to_str().expect("a readable path");
    let smaps = std::fs::read_to_string("/proc/self/smaps").expect("the kernel's list");
    let (mut size, mut resident, mut counted) = (0, 0, false);
    for line in smaps.lines() {
        let mut words = line.split_whitespace();
        let (first, second) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
        match first {
            "Size:" if counted => size += second.parse::<usize>().expect("KiB") * 1024,
            "Rss:" if counted => resident += second.parse::<usize>().expect("KiB") * 1024,
            _ if first.contains('-') => {
                counted = line.ends_with(program) && second.starts_with("r-");
            }
            _ => {}
        }
    }
    (size, resident)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
#[test]
fn the_whole_program_is_in_memory_afterwards() {
    let (size, before) = program_bytes();
    assert!(before < size, "a program that just started is not all in");
    load();
    let (size, after) = program_bytes();
    // The loader makes a few pages read-only that the file has as written ones.
    assert!(
        after + 256 * 1024 >= size,
        "{after} of {size} bytes are in, {before} were before"
    );
}
