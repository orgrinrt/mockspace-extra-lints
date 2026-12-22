use super::masked;

/// Every blanked byte is a space and every newline stays, so what a reading finds in the masked
/// text is at the same offset and line in the source.
fn holds_its_shape(source: &str) -> String {
    let out = masked(source);
    assert_eq!(out.len(), source.len(), "{out:?}");
    assert_eq!(out.lines().count(), source.lines().count(), "{out:?}");
    out
}

#[test]
fn the_mask_keeps_every_offset_and_line() {
    let out = holds_its_shape("let s = \"a // b\"; // c\nlet é = 'é';\n");
    assert!(out.starts_with("let s = \"      \";"), "{out}");
}

#[test]
fn a_comment_goes_whole_and_the_code_after_it_stays() {
    let out = holds_its_shape("a /* one /* two */ three */ b // four\nc /* five\nsix */ d\n");
    let words: Vec<&str> = out.split_whitespace().collect();
    assert_eq!(words, ["a", "b", "c", "d"]);
}

#[test]
fn a_lifetime_or_a_label_opens_no_literal() {
    for source in [
        "fn f<'a>(x: u32) {}",
        "fn f<'de>(x: Seen<'de>) -> u32 {}",
        "fn f<'a,'b>(x: &'a u32, y: &'b u32) {}",
        "fn f(x: Seen<'_>) {}",
        "fn f() { 'outer: loop { break 'outer; } }",
    ] {
        assert_eq!(masked(source), source);
    }
}

#[test]
fn a_character_literal_loses_its_inside_and_keeps_its_quotes() {
    let out = holds_its_shape("('x', '\"', '\\'', '\\\\', 'é', b'y', '\\u{41}')");
    assert_eq!(out, "(' ', ' ', '  ', '  ', '  ', b' ', '      ')");
}

#[test]
fn a_string_loses_its_inside_across_lines_and_the_code_after_it_stays() {
    let out = holds_its_shape("let a = \"one\ntwo\\\" three\"; let b: u32;\n");
    assert!(out.ends_with("\"; let b: u32;\n"), "{out:?}");
    assert!(!out.contains("two"), "{out:?}");
}

#[test]
fn a_raw_string_of_any_prefix_closes_on_its_own_hashes() {
    for prefix in ["r", "br", "cr"] {
        let source = format!("{prefix}#\"a \" u32 \\\"#; x");
        let out = holds_its_shape(&source);
        assert!(!out.contains("u32"), "{out:?}");
        assert!(out.ends_with("\"#; x"), "{out:?}");
    }
}

#[test]
fn a_name_ending_in_r_opens_no_raw_string() {
    let source = "let r#type = our; br_(x)";
    assert_eq!(masked(source), source);
}

#[test]
fn what_never_closes_is_blanked_to_the_end() {
    for source in ["a \"u32", "a /* u32", "a r#\"u32\""] {
        assert!(!holds_its_shape(source).contains("u32"), "{source}");
    }
}
