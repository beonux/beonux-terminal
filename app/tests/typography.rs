// SPDX-License-Identifier: MIT OR Apache-2.0
//! Every letter and every space around it has a golden size, and every letter is one of ours.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::path::Path;

const STYLE: &str = include_str!("../src/style.css");
/// Sums of golden steps, and the one after the shared list. A finger needs 44: 34 with 5 above and
/// below. The cross has 34 with 5 at its right side only. The question before closing is 233 wide.
const SUMS: [&str; 3] = ["39", "44", "233"];

#[test]
fn every_size_is_a_golden_step() {
    assert!(STYLE.matches("px").count() > 50, "the sheet is read");
    let mut uneven = beonux_look::style::uneven(STYLE);
    uneven.retain(|size| !SUMS.contains(size));
    assert_eq!(uneven, [""; 0]);
}

#[test]
fn every_font_size_is_a_golden_step() {
    let sizes: Vec<_> = STYLE.split("font-size:").skip(1).collect();
    assert!(sizes.len() > 5, "the sheet is read");
    for size in sizes {
        let size = size.split(';').next().unwrap_or_default().trim();
        assert!(["11px", "13px", "18px", "21px"].contains(&size), "{size}");
    }
}

#[test]
fn every_font_in_the_code_is_ours() {
    let (mut folders, mut found) = (vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")], 0);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|end| end == "rs") {
                let code = std::fs::read_to_string(&path).unwrap();
                for call in code.split("FontDescription::from_string(").skip(1) {
                    // What a person has chosen comes first in the shell, and is ours without a choice.
                    let is_ours = ["\"Beonux Sans", "&format!(\"{}, monospace\", settings.font"];
                    let is_ours = is_ours
                        .iter()
                        .any(|start| call.trim_start().starts_with(start));
                    assert!(is_ours, "{}", path.display());
                    found += 1;
                }
            }
        }
    }
    assert!(found > 2, "the code is read");
}
