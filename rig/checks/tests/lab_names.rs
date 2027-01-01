//! Labs are found from their files, so nothing outside them names one.

use std::fs;
use std::path::{Path, PathBuf};

use rig_checks::repository_root;

/// Where each driver looks for the file of a laboratory.
const LAB_DIRECTORIES: &[&str] = &[
    "rig/xterm/src/labs",
    "rig/orca/labs",
    "rig/iterm2/driver/labs",
];

/// What starts, drives or schedules a laboratory. The probe and these checks
/// are not among it: they are about one program each.
const SCANNED_PATHS: &[&str] = &[
    ".github/workflows",
    "justfile",
    "rig/iterm2",
    "rig/linux",
    "rig/orca",
    "rig/tmux",
    "rig/windows",
    "rig/xterm",
    "scripts",
];

/// Lab files name their laboratory, and tests may use one as a sample. The
/// rest holds what tools leave behind, as in `m0_docs_invariants.rs`.
const SKIPPED_DIRECTORIES: &[&str] = &[
    "labs",
    "test",
    "tests",
    "node_modules",
    "__pycache__",
    "target",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
];

/// Compiled files, images and editor swap files, and the macOS folder file.
const SKIPPED_FILE_EXTENSIONS: &[&str] = &["pyc", "pyo", "png", "swp"];
const SKIPPED_FILE_NAME: &str = ".DS_Store";

fn read_lab_names() -> Vec<String> {
    let mut lab_names: Vec<String> = LAB_DIRECTORIES
        .iter()
        .flat_map(|directory| list_entries(&repository_root().join(directory)))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "mjs" || extension == "py")
        })
        .filter_map(|path| path.file_stem()?.to_str().map(str::to_owned))
        .filter(|name| name != "__init__")
        .collect();
    lab_names.sort();
    lab_names.dedup();
    lab_names
}

fn list_entries(directory: &Path) -> Vec<PathBuf> {
    fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("failed to list {}: {error}", directory.display()))
        .map(|entry| entry.expect("directory entry").path())
        .collect()
}

fn is_skipped_file(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name == SKIPPED_FILE_NAME)
        || path.extension().is_some_and(|extension| {
            SKIPPED_FILE_EXTENSIONS
                .iter()
                .any(|skipped| extension.eq_ignore_ascii_case(skipped))
        })
}

fn collect_files(path: PathBuf, files: &mut Vec<PathBuf>) {
    if !path.is_dir() {
        if !is_skipped_file(&path) {
            files.push(path);
        }
        return;
    }
    let is_skipped = path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| SKIPPED_DIRECTORIES.contains(&name));
    if !is_skipped {
        for entry in list_entries(&path) {
            collect_files(entry, files);
        }
    }
}

#[test]
fn nothing_outside_the_lab_directories_names_a_lab() {
    let lab_names = read_lab_names();
    assert!(lab_names.len() >= 2, "expected lab files: {lab_names:?}");
    let mut files = Vec::new();
    for scanned_path in SCANNED_PATHS {
        collect_files(repository_root().join(scanned_path), &mut files);
    }
    let mut offenders = Vec::new();
    for file_path in files {
        let contents = String::from_utf8_lossy(
            &fs::read(&file_path)
                .unwrap_or_else(|error| panic!("failed to read {}: {error}", file_path.display())),
        )
        .into_owned();
        for lab_name in lab_names.iter().filter(|name| contents.contains(*name)) {
            offenders.push(format!("{}: {lab_name}", file_path.display()));
        }
    }
    assert_eq!(offenders, Vec::<String>::new());
}
