use super::*;

#[test]
fn the_break_moves_within_the_heap_and_back() {
    let brk = AtomicUsize::new(0);
    assert_eq!(sbrk(&brk, 0x1000, 0x2000, 0x100), Some(0x1000));
    assert_eq!(sbrk(&brk, 0x1000, 0x2000, 0), Some(0x1100));
    assert_eq!(sbrk(&brk, 0x1000, 0x2000, -0x80), Some(0x1100));
    assert_eq!(sbrk(&brk, 0x1000, 0x2000, 0), Some(0x1080));
}

#[test]
fn a_heap_without_room_refuses_and_keeps_the_break() {
    let brk = AtomicUsize::new(0);
    assert_eq!(sbrk(&brk, 0x1000, 0x2000, 0x1000), Some(0x1000));
    assert_eq!(sbrk(&brk, 0x1000, 0x2000, 1), None);
    assert_eq!(sbrk(&brk, 0x1000, 0x2000, -0x1001), None);
    assert_eq!(sbrk(&brk, 0x1000, 0x2000, isize::MIN), None);
    assert_eq!(sbrk(&brk, 0x1000, 0x2000, 0), Some(0x2000));
}

#[test]
fn the_break_starts_where_the_heap_does_when_first_asked() {
    let brk = AtomicUsize::new(0);
    assert_eq!(sbrk(&brk, 0x1400, 0x2000, 8), Some(0x1400));
}
