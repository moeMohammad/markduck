//! What every document in `fixtures/` looks like. After a change on purpose, run
//! with `INSTA_UPDATE=always` and read the difference.

mod common;

use std::fmt::Write;

#[test]
fn fixtures() {
    for (name, bytes) in common::documents("") {
        let rendered = common::rendered(&bytes, false);
        let mut summary = String::new();
        writeln!(summary, "title: {:?}", rendered.title).unwrap();
        writeln!(summary, "remote images: {}", rendered.remote_images).unwrap();
        writeln!(
            summary,
            "math: {}, mermaid: {}",
            rendered.has_math, rendered.has_mermaid
        )
        .unwrap();
        writeln!(summary, "notices: {:?}", rendered.notices).unwrap();
        for heading in &rendered.outline {
            let indent = "  ".repeat(heading.level.into());
            writeln!(summary, "{indent}{} #{}", heading.text, heading.id).unwrap();
        }
        // A long text adds nothing that the others do not show.
        if name != "long" {
            write!(summary, "\n{}", rendered.html).unwrap();
        }
        insta::with_settings!({ omit_expression => true, prepend_module_to_snapshot => false }, {
            insta::assert_snapshot!(name, summary);
        });
    }
}

/// Live reload compares pages, so the same document must give the same page.
#[test]
fn output_is_stable() {
    for (name, bytes) in common::documents("") {
        let first = common::rendered(&bytes, false);
        for _ in 0..5 {
            assert_eq!(first, common::rendered(&bytes, false), "{name}");
        }
    }
}
