//! The refusals of the write path that come from reading the edited file again: a link the registry
//! reads as something else, a row the edit leaves withheld or missing, a file that no longer reads,
//! and a write that changes what it was not asked to. Each is shown with the file as it was.

use crate::testkit::Scratch;

const AT: &str = "2026-11-02T11:00:00Z";

fn path(id: &str) -> String {
    format!("ticket/items/{id}.toml")
}

/// The refusal says `message`, and the ticket's file is the text it was before.
fn refused(s: &Scratch, id: &str, before: &str, got: Result<String, String>, message: &str) {
    let err = got.unwrap_err();
    assert!(err.contains(message), "{err}");
    assert_eq!(s.read(&path(id)), before, "a refusal writes nothing");
}

/// The file of `id` with `from` written as `to`, and whether it changed.
fn rewritten(s: &Scratch, id: &str, from: &str, to: &str) -> String {
    let text = s.read(&path(id));
    assert!(text.contains(from), "{text}");
    let text = text.replace(from, to);
    std::fs::write(s.root.join(path(id)), &text).expect("a file");
    text
}

#[test]
fn a_link_the_registry_reads_as_another_value_is_refused() {
    let s = Scratch::new();
    let id = s.add("Work", &[]).unwrap();
    let before = s.read(&path(&id));
    // an empty value is left out of the row, so the row would read none and not the one asked
    let got = s.links(&id, "", None, &[("branch", &[""])]);
    refused(
        &s,
        &id,
        &before,
        got,
        "the row's `branch` would read [] and not [\"\"], so nothing is written",
    );
    // THE CONTROL: a value that reads as asked is written
    s.links(&id, "", None, &[("branch", &["work/work"])])
        .unwrap();
    let store = crate::load(&s.root).unwrap();
    assert_eq!(store.tickets[&id].one("branch"), "work/work");
}

#[test]
fn a_line_inside_a_text_is_not_taken_for_the_field_and_the_row_not_reading_as_asked_is_refused() {
    let s = Scratch::new();
    let id = s.add("Work", &[("what", &["x"])]).unwrap();
    rewritten(
        &s,
        &id,
        "what = \"x\"",
        "what = \"\"\"\nneeds = [\"a\"]\n\"\"\"",
    );
    let before = s.read(&path(&id));
    let dep = s.add("Dep", &[]).unwrap();
    let got = s.links(&id, "", None, &[("needs", &[&dep])]);
    refused(
        &s,
        &id,
        &before,
        got,
        "the row's `needs` would read [] and not [\"dep\"], so nothing is written",
    );
}

#[test]
fn an_edit_that_leaves_the_row_withheld_is_refused_with_the_registry_sentence() {
    let s = Scratch::new();
    let id = s.add("Work", &[]).unwrap();
    let before = s.read(&path(&id));
    let got = s.links(&id, "", None, &[("title", &[""])]);
    refused(
        &s,
        &id,
        &before,
        got,
        "`ticket::work` is withheld by the registry: `ticket::work` leaves out its required field `title`",
    );
    let got = s.links(&id, "", None, &[("rank", &["soon"])]);
    refused(
        &s,
        &id,
        &before,
        got,
        "`ticket::work` is withheld by the registry: `ticket::work` holds `\"soon\"` in its `integer` field `rank`",
    );
    // THE CONTROL: a rank that is a whole number is written
    s.links(&id, "", None, &[("rank", &["3"])]).unwrap();
    assert!(s.read(&path(&id)).contains("rank = 3"));
}

#[test]
fn an_edit_that_leaves_no_row_for_the_ticket_is_refused() {
    let s = Scratch::new();
    let id = s.add("Work", &[]).unwrap();
    let before = s.read(&path(&id));
    // the id is renamed, so the ticket asked about has no row once the file is read again
    let got = s.links(&id, "", None, &[("id", &["other"])]);
    refused(
        &s,
        &id,
        &before,
        got,
        "`work` was let through with no ticket row",
    );
}

#[test]
fn a_member_row_that_leaves_the_file_unreadable_is_refused() {
    let s = Scratch::new().with_spans();
    let id = s.add("Work", &[]).unwrap();
    let member = |core: &str| {
        format!(
            "\n[[member]]\nid = \"pm1\"\nticket = \"{id}\"\nspan = \"plan\"\ncore = {core}\nat = \"2026-11-01T10:00:00Z\"\nby = \"x\"\n"
        )
    };
    // a standing that no bare word reads, which the next row would copy as it stands
    s.append(&path(&id), &member("\"oops\""));
    let before = s.read(&path(&id));
    let got = s.member(&id, Some("fixes"), None, AT);
    refused(
        &s,
        &id,
        &before,
        got,
        "the edited file does not read, so nothing is written",
    );
    // THE CONTROL: the same call over a standing that is a boolean is written
    let t = Scratch::new().with_spans();
    let id = t.add("Work", &[]).unwrap();
    t.append(&path(&id), &member("true"));
    t.member(&id, Some("fixes"), None, AT).unwrap();
    assert_eq!(t.read(&path(&id)).matches("[[member]]").count(), 2);
}

#[test]
fn an_edit_that_changes_a_field_it_was_not_asked_for_is_refused_though_the_asked_ones_read_as_asked()
 {
    let s = Scratch::new();
    let dep = s.add("Dep", &[]).unwrap();
    let id = s
        .add("Work", &[("what", &["x"]), ("needs", &[&dep])])
        .unwrap();
    // a line of the text that reads like the field comes before the field itself
    rewritten(
        &s,
        &id,
        "what = \"x\"",
        "what = \"\"\"\nneeds = [\"zzz\"]\n\"\"\"",
    );
    let before = s.read(&path(&id));
    // the needs asked are the needs the row holds, so they read as asked whichever line is edited
    let got = s.links(&id, "", None, &[("needs", &[&dep])]);
    refused(
        &s,
        &id,
        &before,
        got,
        "the edit would change the `what` of `work`, which it was not asked to touch",
    );
}

#[test]
fn an_edit_that_lands_in_another_ticket_of_the_file_is_refused() {
    let s = Scratch::new();
    s.add("Other", &[("what", &["x"])]).unwrap();
    let id = s.add("Work", &[("tags", &["t"])]).unwrap();
    // the text of the first ticket holds a line that opens a ticket of the second one's id
    let fake = "what = \"\"\"\n[[ticket]]\nid = \"work\"\n\"\"\"";
    rewritten(&s, "other", "what = \"x\"", fake);
    let shared = format!("{}\n{}", s.read(&path("other")), s.read(&path(&id)));
    std::fs::write(s.root.join(path("other")), &shared).expect("a file");
    std::fs::remove_file(s.root.join(path(&id))).expect("a file");
    let before = s.read(&path("other"));
    // the tags asked are the tags the ticket holds, so the row reads as asked wherever the edit lands
    let got = s.links(&id, "", None, &[("tags", &["t"])]);
    refused(
        &s,
        "other",
        &before,
        got,
        "the edit would change the `tags` of `other`, which it was not asked to touch",
    );
}
