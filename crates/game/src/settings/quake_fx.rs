//! `graphics.modern_quake` became `graphics.quake_fx`.

/// Renames a saved `[graphics] modern_quake` to `quake_fx`, so a player who had the setting on
/// still has it. One way: the old key is never written again, and a file that already holds
/// `quake_fx` keeps it (the spelling the player last saw on the menu).
pub(super) fn migrate_quake_fx(table: &mut toml::Table) {
    let Some(graphics) = table
        .get_mut("graphics")
        .and_then(toml::Value::as_table_mut)
    else {
        return;
    };
    if let Some(old) = graphics.remove("modern_quake") {
        graphics.entry("quake_fx").or_insert(old);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Settings, load_from};

    fn loaded(text: &str) -> Settings {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = oag_testdata::scratch::dir(&format!(
            "settings-quake-fx-{}",
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let file = dir.join("settings.toml");
        std::fs::write(&file, text).expect("write");
        load_from(&file).expect("loads")
    }

    #[test]
    fn a_file_with_modern_quake_on_loads_as_quake_fx_on() {
        let settings = loaded("[graphics]\nmodern_quake = true\n");
        assert!(settings.graphics.quake_fx);
        let written = toml::to_string_pretty(&settings).expect("serialise");
        assert!(written.contains("quake_fx = true"), "{written}");
        assert!(!written.contains("modern_quake"), "{written}");
    }

    #[test]
    fn the_new_key_wins_over_a_stale_old_one() {
        assert!(
            !loaded("[graphics]\nmodern_quake = true\nquake_fx = false\n")
                .graphics
                .quake_fx
        );
        assert!(loaded("[graphics]\nquake_fx = true\n").graphics.quake_fx);
        assert!(!loaded("[graphics]\n").graphics.quake_fx);
    }
}
