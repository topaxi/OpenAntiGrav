use super::*;

fn headed(body: &str) -> String {
    format!("{}\n{body}", oag_schema::inline(KIND, 1))
}

#[test]
fn a_full_file_is_taken() {
    let (info, problems) = parse(&headed(
        "name = \"Night Run\"\nauthor = \"A N Other\"\ndescription = \"Dark.\"\n\
         team = \"Feisar\"\nmodes = [\"eliminator\"]\n",
    ));

    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(info.name.as_deref(), Some("Night Run"));
    assert_eq!(info.author.as_deref(), Some("A N Other"));
    assert_eq!(info.team.as_deref(), Some("Feisar"));
    assert!(!info.fits(Mode::TimeTrial, true));
    assert!(info.fits(Mode::Eliminator, true));
}

#[test]
fn a_bad_field_is_named_and_the_rest_is_kept() {
    let long = "a".repeat(33);
    let (info, problems) = parse(&headed(&format!(
        "name = \"{long}\"\nauthor = \"ok\"\nspeed = 9\ndescription = \"a\\nb\"\n\
         modes = [\"zone\"]\n"
    )));

    assert_eq!(info.name, None);
    assert_eq!(info.author.as_deref(), Some("ok"));
    assert_eq!(info.description, None);
    assert!(info.normal && !info.eliminator, "zone alone is the default");
    for field in ["name:", "speed:", "description:", "modes:"] {
        assert!(
            problems.iter().any(|line| line.starts_with(field)),
            "{field} {problems:?}"
        );
    }
}

#[test]
fn a_missing_header_is_said_and_the_fields_still_read() {
    let (info, problems) = parse("author = \"ok\"\nmodes = [\"all\"]\n");

    assert_eq!(info.author.as_deref(), Some("ok"));
    assert!(info.normal && info.eliminator);
    assert_eq!(problems.len(), 1, "{problems:?}");
}

#[test]
fn what_is_not_toml_gives_the_defaults() {
    let (info, problems) = parse("\u{1}\u{2}=");

    assert_eq!(info, Info::default());
    assert_eq!(problems.len(), 1);
}
