//! Integration tests for the Layer 6 Tart + VNC iTerm2 runner (`rig/iterm2/run.sh`).

#[cfg(unix)]
mod arguments;
#[cfg(unix)]
mod fixture;
#[cfg(unix)]
mod mock_runs;
#[cfg(unix)]
mod python_suite;

use std::fs;
use std::path::{Path, PathBuf};

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("rig/probe must sit two levels below workspace root")
        .to_path_buf()
}

fn runner_script_path() -> PathBuf {
    repository_root().join("rig/iterm2/run.sh")
}

fn collect_files_recursively(directory: &Path, files: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(directory).expect("directory must be readable");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path
            .file_name()
            .is_some_and(|file_name| file_name == "__pycache__" || file_name == ".DS_Store")
        {
            continue;
        }
        if path.extension().is_some_and(|extension| extension == "pyc") {
            continue;
        }
        if path.is_dir() {
            collect_files_recursively(&path, files);
        } else {
            files.push(path);
        }
    }
}

#[test]
fn runner_files_and_justfile_exist_with_zero_forbidden_tokens() {
    let script_contents = fs::read_to_string(runner_script_path())
        .expect("rig/iterm2/run.sh must be readable from repository root");
    assert!(script_contents.starts_with("#!/usr/bin/env bash"));

    let justfile_text =
        fs::read_to_string(repository_root().join("justfile")).expect("justfile must exist");
    assert!(justfile_text.contains("iterm2 *args:"));
    assert!(justfile_text.contains("./rig/iterm2/run.sh \"$@\""));

    let forbidden_delay = concat!("sl", "eep");
    let mut files = Vec::new();
    collect_files_recursively(&repository_root().join("rig/iterm2"), &mut files);
    assert_ne!(files.first(), None, "expected iterm2 files");
    for file_path in files {
        let text = fs::read_to_string(&file_path)
            .unwrap_or_else(|_| panic!("expected UTF-8 text file at {}", file_path.display()));
        assert!(
            !text.contains(forbidden_delay),
            "forbidden fixed delay word in {}",
            file_path.display()
        );
        assert!(
            !text.contains('\u{2014}'),
            "em dash found in {}",
            file_path.display()
        );
    }
}
