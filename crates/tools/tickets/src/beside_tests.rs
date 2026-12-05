//! What a write leaves alone: each way the registry's reading after a write can differ from the one
//! before it, other than by the fields asked for and the move appended, and the control that reads
//! the same.

use ticket_model::model::{Fields, Store};

use crate::beside::Held;
use crate::testkit::Scratch;

fn links(key: &str, values: &[&str]) -> Fields {
    Fields::from([(
        key.to_string(),
        values.iter().map(|v| (*v).to_string()).collect(),
    )])
}

/// A scratch holding `one` and `two`, its store, and the held rows of the store.
fn held() -> (Scratch, Store, Held) {
    let s = Scratch::new();
    s.add("One", &[("what", &["first"])]).unwrap();
    s.add("Two", &[("what", &["second"])]).unwrap();
    let store = crate::load(&s.root).unwrap();
    let held = Held::of(&store);
    (s, store, held)
}

/// The store with the file of `id` holding its text with `from` written as `to`.
fn edited(store: &Store, id: &str, from: &str, to: &str) -> Store {
    let file = store.tickets[id].file.clone();
    let text = store.text_of(&file).unwrap();
    assert!(text.contains(from), "{text}");
    store.with_text(&file, &text.replace(from, to)).unwrap()
}

fn said(held: &Held, after: &Store, ticket: &str, links: &Fields, moved: &str) -> String {
    held.kept_by(after, ticket, links, moved).unwrap_err()
}

#[test]
fn a_store_read_again_unchanged_is_kept() {
    let (_, store, held) = held();
    held.kept_by(&store, "one", &Fields::new(), "").unwrap();
}

#[test]
fn a_field_of_the_ticket_asked_for_may_change_and_one_not_asked_for_may_not() {
    let (_, store, held) = held();
    let after = edited(&store, "one", "what = \"first\"", "what = \"changed\"");
    held.kept_by(&after, "one", &links("what", &["changed"]), "")
        .unwrap();
    let err = said(&held, &after, "one", &links("tags", &["t"]), "");
    assert!(
        err.contains("the edit would change the `what` of `one`, which it was not asked to touch"),
        "{err}"
    );
}

#[test]
fn a_field_of_another_ticket_may_not_change_even_where_it_is_named_among_the_asked() {
    let (_, store, held) = held();
    let after = edited(&store, "two", "what = \"second\"", "what = \"changed\"");
    let err = said(&held, &after, "one", &links("what", &["first"]), "");
    assert!(err.contains("the `what` of `two`"), "{err}");
}

#[test]
fn a_field_added_to_another_ticket_is_a_change() {
    let (_, store, held) = held();
    let after = edited(
        &store,
        "two",
        "what = \"second\"",
        "what = \"second\"\ntags = [\"t\"]",
    );
    let err = said(&held, &after, "one", &Fields::new(), "");
    assert!(err.contains("the `tags` of `two`"), "{err}");
}

#[test]
fn a_row_the_registry_would_withhold_after_the_write_is_a_change() {
    let (_, store, held) = held();
    let after = edited(
        &store,
        "two",
        "what = \"second\"",
        "what = \"second\"\nrank = \"soon\"",
    );
    let err = said(&held, &after, "one", &Fields::new(), "");
    assert!(
        err.contains("`ticket::two`, which the registry would withhold"),
        "{err}"
    );
}

#[test]
fn a_row_withheld_before_and_still_withheld_is_kept() {
    let (s, ..) = held();
    s.withhold();
    let store = crate::load(&s.root).unwrap();
    let held = Held::of(&store);
    held.kept_by(&store, "one", &Fields::new(), "").unwrap();
}

#[test]
fn a_row_withheld_before_and_read_after_is_a_change() {
    let (s, ..) = held();
    s.withhold();
    let store = crate::load(&s.root).unwrap();
    let held = Held::of(&store);
    let file = store.tickets["one"].file.clone();
    let mended = s
        .read("ticket/items/withheld.toml")
        .replace("rank = \"soon\"", "rank = 4");
    let at = file.replace("one.toml", "withheld.toml");
    let after = store.with_text(&at, &mended).unwrap();
    assert!(after.withheld.is_empty(), "{:?}", after.withheld);
    let err = said(&held, &after, "one", &Fields::new(), "");
    assert!(
        err.contains("`ticket::withheld`, which the registry withholds"),
        "{err}"
    );
}

#[test]
fn a_row_gone_after_the_write_is_a_change() {
    let (_, store, held) = held();
    let after = edited(&store, "two", "[[ticket]]", "[[ticket_gone]]");
    let err = said(&held, &after, "one", &Fields::new(), "");
    assert!(
        err.contains("the row of `two`, which would be gone"),
        "{err}"
    );
}

#[test]
fn a_row_added_by_the_write_is_a_change() {
    let (_, store, held) = held();
    let file = store.tickets["two"].file.clone();
    let text = store.text_of(&file).unwrap();
    let added = format!("{text}\n[[ticket]]\nid = \"three\"\ntitle = \"Three\"\nkind = \"task\"\n");
    let after = store.with_text(&file, &added).unwrap();
    let err = said(&held, &after, "one", &Fields::new(), "");
    assert!(err.contains("with a row for `three` added"), "{err}");
}

#[test]
fn a_ticket_that_changes_its_file_is_a_change() {
    let (s, store, held) = held();
    let one = store.tickets["one"].file.clone();
    let text = store.text_of(&one).unwrap().to_string();
    let elsewhere = s
        .root
        .join("ticket/items/elsewhere.toml")
        .display()
        .to_string();
    // the row is read from another file, and the file it came from keeps its moves
    let (row, moves) = text.split_once("[[ticket_move]]").unwrap();
    let after = store
        .with_text(&one, &format!("[[ticket_move]]{moves}"))
        .unwrap()
        .with_text(&elsewhere, row)
        .unwrap();
    let err = said(&held, &after, "one", &Fields::new(), "");
    assert!(err.contains("the file of `one`"), "{err}");
}

#[test]
fn the_move_appended_is_kept_and_a_move_changed_or_gone_is_not() {
    let (s, store, held) = held();
    let file = store.tickets["one"].file.clone();
    let text = store.text_of(&file).unwrap().to_string();
    let appended = format!(
        "{text}\n[[ticket_move]]\nid = \"m_new\"\nticket = \"one\"\nto = \"doing\"\nby = \"tester\"\nat = \"2026-11-02T10:00:00Z\"\nholder = \"h\"\n"
    );
    let after = store.with_text(&file, &appended).unwrap();
    held.kept_by(&after, "one", &Fields::new(), "m_new")
        .unwrap();
    let err = said(&held, &after, "one", &Fields::new(), "");
    assert!(err.contains("the moves of the registry"), "{err}");
    let err = said(&held, &after, "one", &Fields::new(), "m_other");
    assert!(err.contains("the moves of the registry"), "{err}");
    let changed = edited(&store, "one", "by = \"tester\"", "by = \"someone\"");
    let err = said(&held, &changed, "one", &Fields::new(), "");
    assert!(err.contains("the moves of the registry"), "{err}");
    let dropped = store
        .with_text(&file, text.split_once("[[ticket_move]]").unwrap().0)
        .unwrap();
    let err = said(&held, &dropped, "one", &Fields::new(), "");
    assert!(err.contains("the moves of the registry"), "{err}");
    drop(s);
}
