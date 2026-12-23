//! Cutting named elements out of a screen file before it is read.
//!
//! One title's copy of a screen can hold widget groups its executable shows only
//! for another kind of race. The reader flattens containers, so a group has to go
//! before any reader of the text sees it (`docs/ui/endrace-screens.md`, "Omega's
//! widget groups").

/// `xml` without every element whose `name` attribute is in `names`, together with
/// everything inside it. Comments are kept, and are never read as tags.
#[must_use]
pub fn without_named_elements(xml: &str, names: &[&str]) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    // How many elements deep inside a cut one the scan is; `0` keeps the text.
    let mut cut = 0usize;
    while let Some(start) = rest.find('<') {
        let (before, tag_on) = rest.split_at(start);
        if cut == 0 {
            out.push_str(before);
        }
        let end = if tag_on.starts_with("<!--") {
            tag_on.find("-->").map(|at| at + 3)
        } else {
            tag_end(tag_on)
        };
        let Some(end) = end else {
            rest = tag_on;
            break;
        };
        let (tag, after) = tag_on.split_at(end);
        rest = after;
        let markup = tag.starts_with("<!") || tag.starts_with("<?");
        let closing = tag.starts_with("</");
        let empty = tag.ends_with("/>");
        if cut > 0 {
            if closing {
                cut -= 1;
            } else if !markup && !empty {
                cut += 1;
            }
        } else if !markup && !closing && name_of(tag).is_some_and(|name| names.contains(&name)) {
            cut = usize::from(!empty);
        } else {
            out.push_str(tag);
        }
    }
    if cut == 0 {
        out.push_str(rest);
    }
    out
}

/// One past the `>` closing the tag `text` opens with, ignoring any inside quotes.
///
/// A tag missing its `>` ends where the next one starts, as the screen reader takes it:
/// Omega's `RankIcon` authors `<Values ... RotY="-0.5"</Values>`.
fn tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    for (at, c) in text.char_indices() {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '>' => return Some(at + 1),
            None if c == '<' && at > 0 => return Some(at),
            None => {}
        }
    }
    None
}

/// The tag's own `name="..."` attribute.
fn name_of(tag: &str) -> Option<&str> {
    let at = tag.find(" name=\"")? + " name=\"".len();
    let value = &tag[at..];
    Some(&value[..value.find('"')?])
}

#[cfg(test)]
mod tests {
    use super::without_named_elements;

    #[test]
    fn a_named_element_goes_with_everything_inside_it_and_nothing_else_does() {
        let xml = concat!(
            "<Screen name=\"s\">",
            "<Item name=\"other\"><Item><Text name=\"a\"/></Item><!-- </Item> --></Item>",
            "<Item name=\"kept\"><Text name=\"b\" x=\">\"/></Item>",
            "<Block name=\"gone\"/>",
            "<Item name=\"other\"><Values y=\"1\"</Values></Item>",
            "</Screen>",
        );
        assert_eq!(
            without_named_elements(xml, &["other", "gone"]),
            "<Screen name=\"s\"><Item name=\"kept\"><Text name=\"b\" x=\">\"/></Item></Screen>"
        );
    }
}
