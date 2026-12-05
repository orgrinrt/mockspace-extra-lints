//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A tenet that leaves out its required `provenance` is withheld by the registry: what a consumer's
//! tools print of it, held as they print it.

use std::fs;

use mockspace_lint_rules::tool::Outcome;

mod consumer;
use consumer::{consumer, pack_for, run, write};

#[test]
fn a_tenet_with_no_provenance_is_no_tenet_to_the_canon_tool() {
    let root = consumer("no-provenance", "mock", "");
    write(
        &root,
        "mock/registry/tenet/ground.toml",
        "[[subject]]\nid = \"ground\"\nwhat = \"The ground and what lies on it.\"\n\n\
         [[tenet]]\nid = \"rain_wets_the_ground\"\nwhat = \"Rain wets the ground it falls on.\"\n\
         subject = \"ground\"\nstanding = \"ratified\"\n",
    );
    let pack = pack_for(Some(&root));
    let checked = run(&pack, &root, "canon", &["check", "rain_wets_the_ground"]);
    // The tool reads the rows the gate let through, which hold no withheld row and nothing of why it
    // was withheld, so the tenet is said as no tenet; the gate names the field it leaves out.
    match &checked.outcome {
        Outcome::Findings(found) => {
            let said: Vec<&str> = found.iter().map(|f| f.message.as_str()).collect();
            assert_eq!(said, [
                "`rain_wets_the_ground` is no tenet; `search <word> --rows` looks for one"
            ]);
        },
        other => panic!("{other:?} {}", checked.output),
    }
    let _ = fs::remove_dir_all(&root);
}
