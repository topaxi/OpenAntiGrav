use super::*;

#[test]
fn a_source_row_says_on_and_off_as_the_disc_does() {
    let mut strings = oag_ui::strings::project_table(Some("German"));
    strings.merge(
        [("FE_ON", "Ein"), ("FE_OFF", "Aus")]
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .into_iter()
            .collect(),
    );
    let row = SourceRow {
        id: "folder".to_string(),
        label: "Folder".to_string(),
        detail: None,
        enabled: true,
        status: SourceStatus::Ready(1),
    };
    let labels: Vec<String> = choices(&row, &strings)
        .into_iter()
        .map(|choice| choice.label)
        .collect();
    assert_eq!(labels, ["Ein", "Aus"]);
}
