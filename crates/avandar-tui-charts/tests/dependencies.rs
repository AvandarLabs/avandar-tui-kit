//! What an app compiles when it takes this crate.

use std::process::Command;

/// The names `cargo tree` lists under this crate, without the crate itself.
fn list_dependencies(extra_arguments: &[&str]) -> Vec<String> {
    let output = Command::new(env!("CARGO"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "tree", "--locked", "--edges", "normal", "--prefix", "none", "--format", "{lib}",
        ])
        .args(extra_arguments)
        .output()
        .expect("cargo runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let names = String::from_utf8(output.stdout).expect("names are text");
    names.lines().skip(1).map(str::to_owned).collect()
}

#[test]
fn only_ratatui_and_the_shared_styles_are_direct_dependencies() {
    let mut names = list_dependencies(&["--depth", "1"]);
    names.sort();
    assert_eq!(names, ["avandar_tui_widgets", "ratatui"]);
}

#[test]
fn nothing_heavy_comes_along() {
    let names = list_dependencies(&[]);
    for heavy in [
        "vt100",
        "tui_term",
        "portable_pty",
        "tokio",
        "pulldown_cmark",
        "clap",
    ] {
        assert!(
            !names.iter().any(|name| name == heavy),
            "{heavy}: {names:?}"
        );
    }
}
