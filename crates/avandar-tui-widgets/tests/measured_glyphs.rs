//! The crate's list of measured glyphs and its portable forms, compared with
//! what thirteen terminal configurations answered.
//!
//! The answers are in `rig/` of the repository, so this test is not part of
//! the published package.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use avandar_tui_widgets::style::glyph::find_unmeasured_glyph;
use avandar_tui_widgets::style::width::{cell_width, text_to_portable};
use serde_json::Value;

/// Two letters that make a flag take 4 cells in the Windows console and 2
/// elsewhere. They are left alone, and `docs/widgets.md` names the limit.
const NOT_CLAIMED: [&str; 1] = ["regional_flag_us"];

struct Sample {
    name: String,
    text: String,
    /// The cells it took in each configuration.
    cells: BTreeSet<u64>,
}

fn rig_path(relative_path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../rig")
        .join(relative_path)
}

fn read_json(path: &Path) -> Value {
    let text = fs::read_to_string(path).expect("a readable file");
    serde_json::from_str(&text).expect("valid JSON")
}

fn parse_code_points(sample: &Value) -> String {
    let code_points = sample["code_points"].as_array().expect("code points");
    code_points
        .iter()
        .map(|code_point| {
            let digits = code_point.as_str().expect("a code point");
            let number = u32::from_str_radix(digits, 16).expect("a hexadecimal number");
            char::from_u32(number).expect("a character")
        })
        .collect()
}

/// Every sample of the probe, by its text.
fn read_samples() -> BTreeMap<String, Sample> {
    let baselines: Vec<Value> = fs::read_dir(rig_path("expected"))
        .expect("the expected answers")
        .map(|entry| read_json(&entry.expect("a file").path()))
        .collect();
    let samples = read_json(&rig_path("width-samples.json"));
    let samples = samples.as_array().expect("a list of samples");
    samples
        .iter()
        .map(|sample| {
            let name = sample["name"].as_str().expect("a name").to_owned();
            let text = parse_code_points(sample);
            let cells = baselines
                .iter()
                .map(|baseline| {
                    let cells = &baseline["widths"]["samples"][&name];
                    cells.as_u64().expect("a measured sample")
                })
                .collect();
            (text.clone(), Sample { name, text, cells })
        })
        .collect()
}

#[test]
fn a_character_is_covered_exactly_when_it_was_measured_as_one_cell() {
    let samples = read_samples();
    for character in '\0'..=char::MAX {
        let text = character.to_string();
        let is_measured = samples
            .get(&text)
            .is_some_and(|sample| sample.cells == BTreeSet::from([1]));
        let is_expected = matches!(character, ' '..='~') || is_measured;
        let is_covered = find_unmeasured_glyph(&text).is_none();
        assert_eq!(is_covered, is_expected, "U+{:04X}", u32::from(character));
    }
}

#[test]
fn a_family_is_drawn_as_its_first_person_in_two_cells() {
    let samples = read_samples();
    let find = |name: &str| {
        let mut all = samples.values();
        all.find(|sample| sample.name == name).expect("the sample")
    };
    let first_person = find("family_first_person");
    assert_eq!(
        text_to_portable(&find("family_zwj").text),
        first_person.text
    );
    assert_eq!(first_person.cells, BTreeSet::from([2]));
}

#[test]
fn portable_text_is_as_wide_as_every_terminal_draws_it() {
    let samples = read_samples();
    for sample in samples.values() {
        let portable = text_to_portable(&sample.text);
        if portable.is_empty() || NOT_CLAIMED.contains(&sample.name.as_str()) {
            continue;
        }
        let measured = samples
            .get(&*portable)
            .unwrap_or_else(|| panic!("no sample for the portable form of {}", sample.name));
        let width = u64::try_from(cell_width(&portable)).expect("a short text");
        assert_eq!(measured.cells, BTreeSet::from([width]), "{}", sample.name);
    }
}
