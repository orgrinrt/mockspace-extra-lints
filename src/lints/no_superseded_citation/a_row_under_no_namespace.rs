//! A row the view files under no namespace is not read as superseded.
//!
//! The registry refuses such an id where it loads the row, in its own words, so a run never hands
//! one over. This pins that the lint adds nothing of its own for one, and reads the rows beside it.

use super::tests::{configured, dir, registry, run_with, write};

#[test]
fn a_row_whose_id_is_no_reference_is_not_read_and_the_rows_beside_it_are() {
    let d = dir("unfiled");
    let reg = registry(&[
        ("tenet::Lost_Rule", &[("superseded_by", "new_rule")]),
        ("tenet::old_rule", &[("superseded_by", "new_rule")]),
        ("tenet::new_rule", &[]),
    ]);
    assert_eq!(reg.len(), 3, "the view holds the row");
    assert_eq!(reg.rows_in("tenet"), ["tenet::new_rule", "tenet::old_rule"], "and files it nowhere");
    write(d.path(), "mock/DESIGN.md.tmpl", "After `Lost_Rule`.\n\nAfter `old_rule`.\n");
    let found = run_with(&configured("superseded_by"), &reg, d.path(), &[]);
    assert_eq!(found.iter().map(|e| e.line).collect::<Vec<_>>(), [3], "{found:?}");
}
