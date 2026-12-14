//! A downloadable pack's own strings: the team's name, its Team Selection description and a
//! league's or tournament's blurb, each kept beside the item it names
//! ([`oag_title::Title::pack_string_table`]; `docs/formats/pure-campaign.md`, "The packs").

use oag_tables::fexml::{self, Node};
use oag_ui::language::StringTable;

/// The manifest elements whose `location` may carry a string table. Skins are left out: they are not modelled, and their tables reuse team folder ids.
const ITEMS: [&str; 4] = ["PI_Team", "PI_Track", "PI_League", "PI_Tournament"];

/// The pack language every item states, filled in behind the chosen one.
const ENGLISH: &str = "English";

/// Each distinct `location` the mounted manifests name for an item, in mount order.
fn locations(manifests: &[String]) -> Vec<String> {
    fn walk(node: &Node, out: &mut Vec<String>) {
        if ITEMS.contains(&node.name.as_str())
            && let Some(location) = node
                .children_named("Values")
                .next()
                .and_then(|values| values.attr("location"))
            && !out.iter().any(|seen| seen.eq_ignore_ascii_case(location))
        {
            out.push(location.to_string());
        }
        for child in &node.children {
            walk(child, out);
        }
    }
    let mut out = Vec::new();
    for manifest in manifests {
        walk(&fexml::parse(manifest), &mut out);
    }
    out
}

/// Fills `strings` with what every mounted pack item says in `language`, and in English for the
/// ids that language leaves out. The disc's own entries win a collision. An item without the
/// file says nothing (a pack circuit has none).
pub(super) fn fill(
    archives: &mut oag_assets::Archives,
    file: &str,
    language: &str,
    strings: &mut StringTable,
    report: &mut Vec<String>,
) {
    let mut read = 0;
    for location in locations(&archives.manifests) {
        let Ok(blob) = archives.read_name(&format!(r"{location}\{file}")) else {
            continue;
        };
        match super::expand(&blob) {
            Ok(xml) => {
                strings.fill(StringTable::section(&xml, language));
                strings.fill(StringTable::section(&xml, ENGLISH));
                read += 1;
            }
            Err(error) => report.push(format!(r"{location}\{file}: {error}")),
        }
    }
    if read > 0 {
        report.push(format!("dlc: {read} pack item string table(s)"));
    }
}
