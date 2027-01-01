//! `src/style` needs nothing else of this crate, so it can move out whole.

use std::fs;
use std::path::{Path, PathBuf};

/// Crates and tools the style files may name.
const ALLOWED_CRATES: [&str; 4] = ["std", "ratatui", "unicode_segmentation", "rustfmt"];

/// Types with paths of their own, such as `char::MAX`.
const PRIMITIVES: [&str; 8] = ["char", "str", "u8", "u16", "u32", "u64", "usize", "f64"];

/// The first two names of a path in the code, and its line.
struct PathStart<'a> {
    line_number: usize,
    head: &'a str,
    second: &'a str,
}

/// `source` without comments and without what is between quotes. Lines keep
/// their numbers.
fn strip_comments_and_quotes(source: &str) -> String {
    let mut code = String::new();
    let mut rest = source;
    while let Some(character) = rest.chars().next() {
        let num_left_out = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            rest.find("*/").map_or(rest.len(), |end| end + 2)
        } else if character == '"' || opens_character(rest) {
            count_quoted_bytes(rest, character)
        } else {
            code.push(character);
            rest = &rest[character.len_utf8()..];
            continue;
        };
        let (left_out, remaining) = rest.split_at(num_left_out);
        code.extend(left_out.matches('\n'));
        rest = remaining;
    }
    code
}

/// Whether `text` starts with a quoted character, and not with a lifetime.
fn opens_character(text: &str) -> bool {
    let mut characters = text.chars();
    characters.next() == Some('\'')
        && (characters.next() == Some('\\') || characters.next() == Some('\''))
}

/// The bytes of a quoted text with its quotes, past escaped characters.
fn count_quoted_bytes(text: &str, quote: char) -> usize {
    let mut characters = text.char_indices().skip(1);
    while let Some((position, character)) = characters.next() {
        if character == '\\' {
            characters.next();
        } else if character == quote {
            return position + 1;
        }
    }
    text.len()
}

const fn is_name_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

fn last_name(text: &str) -> &str {
    let start = text
        .rfind(|character| !is_name_character(character))
        .map_or(0, |position| position + 1);
    &text[start..]
}

fn first_name(text: &str) -> &str {
    let end = text
        .find(|character| !is_name_character(character))
        .unwrap_or(text.len());
    &text[..end]
}

fn find_path_starts(code: &str) -> Vec<PathStart<'_>> {
    let mut starts = Vec::new();
    for (index, line) in code.lines().enumerate() {
        for (position, separator) in line.match_indices("::") {
            let head = last_name(&line[..position]);
            if !line[..position - head.len()].ends_with(separator) {
                starts.push(PathStart {
                    line_number: index + 1,
                    head,
                    second: first_name(&line[position + separator.len()..]),
                });
            }
        }
    }
    starts
}

/// What is wrong with a path in the style file `file_name`, if anything.
fn find_fault(file_name: &str, code: &str, path: &PathStart<'_>) -> Option<&'static str> {
    let leaves_folder = match path.head {
        "crate" => path.second != "style",
        "super" => path.second == "super" || file_name == "mod.rs",
        _ => false,
    };
    if leaves_folder {
        return Some("leaves the style folder");
    }
    let head = path.head;
    let is_known = matches!(head, "" | "crate" | "super" | "self")
        || head.starts_with(|character: char| character.is_uppercase())
        || ALLOWED_CRATES.contains(&head)
        || PRIMITIVES.contains(&head)
        // A module the file declares, or one it imports by name.
        || code.contains(&format!("mod {head};"))
        || code.contains(&format!("::{head};"));
    (!is_known).then_some("names another crate")
}

fn find_faults(file_name: &str, source: &str) -> Vec<String> {
    let code = strip_comments_and_quotes(source);
    find_path_starts(&code)
        .iter()
        .filter_map(|path| {
            let fault = find_fault(file_name, &code, path)?;
            let (line, head, second) = (path.line_number, path.head, path.second);
            Some(format!("{file_name}:{line}: {head}::{second} {fault}"))
        })
        .collect()
}

fn list_rust_files(directory: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory).expect("the style folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            files.extend(list_rust_files(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    files
}

#[test]
fn style_names_nothing_outside_its_folder() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/style");
    let files = list_rust_files(&folder);
    assert!(files.contains(&folder.join("mod.rs")));
    let faults: Vec<String> = files
        .iter()
        .flat_map(|path| {
            let relative_path = path.strip_prefix(&folder).expect("a file in the folder");
            let source = fs::read_to_string(path).expect("a readable file");
            find_faults(&relative_path.to_string_lossy(), &source)
        })
        .collect();
    assert_eq!(faults.join("\n"), "");
}

#[test]
fn every_way_out_of_the_folder_is_found() {
    let source = concat!(
        "//! crate::layout in a comment\n",
        "use crate::style::theme::Theme;\n",
        "use crate::error::WidgetsError;\n",
        "/* super::super::a\n */ use super::super::command;\n",
        "const TEXT: &str = \"crossterm::event\";\n",
        "fn read<'a>(key: &'a crossterm::event::KeyEvent) -> char { char::from(b'a') }\n",
        "const QUOTE: char = '\"'; use std::fmt; fn show(_: fmt::Error) {}\n",
    );
    assert_eq!(
        find_faults("theme.rs", source),
        [
            "theme.rs:3: crate::error leaves the style folder",
            "theme.rs:5: super::super leaves the style folder",
            "theme.rs:7: crossterm::event names another crate",
        ]
    );
    assert_eq!(
        find_faults(
            "mod.rs",
            "mod width;\npub use width::cell_width;\nuse super::draw;\n"
        ),
        ["mod.rs:3: super::draw leaves the style folder"]
    );
}
