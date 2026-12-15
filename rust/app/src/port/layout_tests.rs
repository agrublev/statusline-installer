use super::*;

#[test]
fn the_starter_file_has_no_mistakes_and_is_the_default() {
    let starter = parse(STARTER);
    assert_eq!(starter.mistakes, Vec::<String>::new());
    assert_eq!(starter, Layout::default_layout());
}

#[test]
fn the_starter_lists_every_other_item_as_unused() {
    let root: Value = serde_json::from_str(STARTER).unwrap();
    let listed: Vec<&str> = root["unused"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["show"].as_str())
        .collect();
    assert_eq!(parse(STARTER).unshown(), listed);
}

#[test]
fn a_file_that_is_not_json_gives_the_default_and_a_mistake() {
    let layout = parse("{ nope");
    assert!(layout.mistakes[0].starts_with("not valid JSON"));
    assert_eq!(layout.pieces, Layout::default_layout().pieces);
    assert_eq!(
        parse("[]").mistakes,
        vec!["the file is not a JSON object { ... }"]
    );
}

#[test]
fn a_bad_entry_is_left_out_and_named() {
    let layout = parse(
        r#"{"items":[{"show":"model"},{"show":"modle"},{"show":"cost","color":"grren"},7,{}]}"#,
    );
    assert_eq!(layout.pieces.len(), 1);
    assert_eq!(layout.mistakes.len(), 4);
    assert!(layout.mistakes[0].starts_with("items[1].show: unknown item \"modle\""));
    assert!(layout.mistakes[1].starts_with("items[2].color: unknown \"grren\""));
}

#[test]
fn small_mistakes_keep_the_entry() {
    let layout = parse(r#"{"items":[{"show":"model","colour":"red","before":5}]}"#);
    assert_eq!(layout.pieces.len(), 1);
    assert!(
        layout
            .mistakes
            .iter()
            .any(|m| m.starts_with("items[0].colour: unknown key"))
    );
    assert!(
        layout
            .mistakes
            .iter()
            .any(|m| m == "items[0].before: use text in quotes")
    );
}

#[test]
fn unused_entries_are_checked_but_not_shown() {
    let layout = parse(r#"{"items":[],"unused":[{"show":"nope"}]}"#);
    assert!(layout.pieces.is_empty());
    assert!(layout.mistakes[0].starts_with("unused[0].show"));
}

#[test]
fn items_default_their_before_and_after() {
    let layout = parse(r#"{"items":[{"show":"effort"}]}"#);
    let Piece::Item { before, after, .. } = &layout.pieces[0] else {
        panic!()
    };
    assert_eq!((before.as_str(), after.as_str()), ("Effort: ", ""));
}

#[test]
fn an_extension_is_shown_like_an_item() {
    let layout = parse(
        r#"{"extensions":{"day":{"command":"date +%a"}},
            "items":[{"show":"model"},{"show":"day","before":"on "}],"unused":[{"show":"day"}]}"#,
    );
    assert_eq!(layout.mistakes, Vec::<String>::new());
    let Piece::Item { name, before, .. } = &layout.pieces[1] else {
        panic!()
    };
    assert_eq!((name.as_str(), before.as_str()), ("day", "on "));
    assert_eq!(layout.shown_extensions()[0].command, "date +%a");
    assert!(!layout.unshown().contains(&"day"));
}

#[test]
fn an_unknown_item_lists_the_extensions_too() {
    let layout = parse(r#"{"extensions":{"day":{"command":"x"}},"items":[{"show":"dya"}]}"#);
    assert!(layout.mistakes[0].ends_with("output_style, day)"));
    assert_eq!(layout.unshown().last(), Some(&"day"));
    assert!(layout.shown_extensions().is_empty());
}
