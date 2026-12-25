use oag_texture::replacer::Files;

use super::*;

struct Empty;

impl Files for Empty {
    fn read(&self, _: &str) -> Option<Vec<u8>> {
        None
    }
}

fn pack(name: &str) -> Arc<Replacements> {
    Arc::new(Replacements::pcsx2(name, "SCES-54607", [], Box::new(Empty)))
}

fn only() -> Arc<Replacements> {
    let stack = replacer::active().expect("a pack on");
    assert_eq!(stack.packs().len(), 1);
    Arc::clone(&stack.packs()[0])
}

#[test]
fn a_kept_pack_stays_and_a_dropped_load_puts_the_front_ends_back() {
    switch_to(vec![pack("front")]).keep();
    let front = only();
    {
        // A load that opened the same pack again uses the one already read.
        let _load = switch_to(vec![pack("front")]);
        assert!(Arc::ptr_eq(&only(), &front));
    }
    {
        // A load for another source, or one without mods, then restores.
        let _load = switch_to(Vec::new());
        assert!(replacer::active().is_none());
    }
    assert!(Arc::ptr_eq(&only(), &front));
    switch_to(Vec::new()).keep();
    assert!(replacer::active().is_none(), "switched off");
}
