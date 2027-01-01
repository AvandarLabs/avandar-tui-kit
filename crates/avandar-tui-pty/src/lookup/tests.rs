use std::collections::HashMap;

use super::*;

/// A made-up disk under one absolute root, so the same cases run everywhere.
struct Disk {
    root: PathBuf,
    files: HashMap<PathBuf, FileKind>,
}

impl Disk {
    fn new(files: &[(&str, FileKind)]) -> Self {
        let root = PathBuf::from(if cfg!(windows) { "C:\\" } else { "/" });
        let files = files
            .iter()
            .map(|(name, kind)| (root.join(name), *kind))
            .collect();
        Self { root, files }
    }

    fn find(&self, program: &str, search: &[&str], extensions: &[&str]) -> Option<String> {
        let directories = search.iter().map(|directory| {
            if directory.starts_with('.') || directory.is_empty() {
                PathBuf::from(directory)
            } else {
                self.root.join(directory)
            }
        });
        let search_path = std::env::join_paths(directories).expect("plain names");
        let extensions: Vec<OsString> = extensions.iter().map(OsString::from).collect();
        let found = ProgramSearch {
            directory: &self.root.join("work"),
            search_path: Some(&search_path),
            extensions: &extensions,
        }
        .find(OsStr::new(program), |path| {
            assert!(path.is_absolute(), "{} was looked at", path.display());
            self.files.get(path).copied().unwrap_or(FileKind::Missing)
        })?;
        let relative = found.strip_prefix(&self.root).expect("an absolute path");
        Some(relative.to_string_lossy().replace('\\', "/"))
    }
}

use FileKind::{Executable, File};

#[test]
fn a_name_is_looked_up_in_order_and_only_programs_count() {
    let disk = Disk::new(&[
        // A directory.
        ("zero/tool", FileKind::Missing),
        ("one/tool", File),
        ("two/tool", Executable),
        ("three/tool", Executable),
    ]);

    assert_eq!(
        disk.find("tool", &["zero", "one", "two", "three"], &[])
            .as_deref(),
        Some("two/tool")
    );
    assert_eq!(disk.find("other", &["one", "two"], &[]), None);
    assert_eq!(disk.find("", &["one"], &[]), None);
}

#[test]
fn empty_and_relative_entries_are_skipped() {
    let disk = Disk::new(&[("work/tool", Executable), ("bin/tool", Executable)]);

    assert_eq!(
        disk.find("tool", &["", ".", "./work", "bin"], &[])
            .as_deref(),
        Some("bin/tool")
    );
}

#[test]
fn a_path_starts_at_the_childs_directory_and_is_not_looked_up() {
    let disk = Disk::new(&[
        ("work/bin/tool", File),
        ("elsewhere/tool", Executable),
        ("elsewhere/bin/other", Executable),
    ]);

    assert_eq!(
        disk.find("bin/tool", &["elsewhere"], &[]).as_deref(),
        Some("work/bin/tool")
    );
    assert_eq!(disk.find("bin/other", &["elsewhere"], &[]), None);

    let absolute = disk.root.join("elsewhere").join("tool");
    let absolute = absolute.to_str().expect("a plain path");
    assert_eq!(
        disk.find(absolute, &[], &[]).as_deref(),
        Some("elsewhere/tool")
    );
}

#[test]
fn extensions_are_tried_in_order_in_each_directory() {
    let disk = Disk::new(&[
        ("one/tool", Executable),
        ("one/tool.CMD", Executable),
        ("two/tool.EXE", Executable),
        ("two/tool.CMD", Executable),
    ]);
    let extensions = [".EXE", ".CMD"];

    assert_eq!(
        disk.find("tool", &["one", "two"], &extensions).as_deref(),
        Some("one/tool.CMD")
    );
    assert_eq!(
        disk.find("tool", &["two"], &extensions).as_deref(),
        Some("two/tool.EXE")
    );
    assert_eq!(
        disk.find("tool.CMD", &["two"], &extensions).as_deref(),
        Some("two/tool.CMD")
    );
}

#[test]
fn a_name_with_another_ending_still_gets_an_extension() {
    let disk = Disk::new(&[("bin/tool.v2.EXE", Executable)]);

    assert_eq!(
        disk.find("tool.v2", &["bin"], &[".EXE"]).as_deref(),
        Some("bin/tool.v2.EXE")
    );
}

#[cfg(windows)]
#[test]
fn a_backslash_is_a_separator_too() {
    let disk = Disk::new(&[("work/bin/tool.EXE", Executable)]);

    assert_eq!(
        disk.find("bin\\tool", &[], &[".EXE"]).as_deref(),
        Some("work/bin/tool.EXE")
    );
}

#[cfg(windows)]
#[test]
fn a_name_relative_to_a_drive_is_not_found() {
    // Joined to a directory, such a name replaces it.
    let disk = Disk::new(&[
        ("C:tool.EXE", Executable),
        ("C:bin\\tool.EXE", Executable),
        ("bin/tool.EXE", Executable),
    ]);

    assert_eq!(disk.find("C:tool", &["bin"], &[".EXE"]), None);
    assert_eq!(disk.find("C:bin\\tool", &["bin"], &[".EXE"]), None);
}

#[cfg(unix)]
#[test]
fn a_colon_is_part_of_a_name_where_there_are_no_drives() {
    let disk = Disk::new(&[("bin/C:tool", Executable)]);

    assert_eq!(
        disk.find("C:tool", &["bin"], &[]).as_deref(),
        Some("bin/C:tool")
    );
}
