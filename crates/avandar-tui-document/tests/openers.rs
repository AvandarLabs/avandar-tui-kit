//! What would be run to open a target, for every platform and on every
//! platform. Nothing is started here.

use std::path::{Path, PathBuf};

use avandar_tui_document::{
    CommandLine, DocumentError, EditorCommand, Opener, Platform, RevealAction, RevealOpener,
    Target, TmuxWindowOpener,
};

fn create_tmux_command_line(arguments: &[&str]) -> CommandLine {
    CommandLine::new("tmux", arguments.iter().copied())
}

#[test]
fn an_editor_gets_its_arguments_the_line_and_the_path() {
    let path = Path::new("/work/it's a file.rs");
    let editor = EditorCommand::new("emacs").with_argument("-nw");
    assert_eq!(
        editor.to_command_line(path, Some(12)),
        CommandLine::new("emacs", ["-nw", "+12", "/work/it's a file.rs"])
    );
    assert_eq!(
        editor.to_command_line(path, None),
        CommandLine::new("emacs", ["-nw", "/work/it's a file.rs"])
    );
    let editor = editor.without_line_argument();
    assert_eq!(
        editor.to_command_line(path, Some(12)),
        CommandLine::new("emacs", ["-nw", "/work/it's a file.rs"])
    );
}

#[test]
fn a_path_is_never_an_option_of_the_editor() {
    let editor = EditorCommand::new("vim");
    for name in ["-c", "+!touch", "+12"] {
        let command = editor.to_command_line(Path::new(name), None);
        let expected = Path::new(".").join(name);
        assert_eq!(command, CommandLine::new("vim", [expected]));
    }
}

#[test]
fn the_editor_of_the_environment_is_the_first_that_is_not_blank() {
    let read = EditorCommand::from_environment_values;
    let vim = || Some(EditorCommand::new("vim"));
    assert_eq!(read(Some("vim"), Some("nano")), vim());
    assert_eq!(read(Some("  "), Some("vim")), vim());
    assert_eq!(read(None, Some(" vim ")), vim());
    assert_eq!(read(None, None), None);
    assert_eq!(read(Some(""), Some("\t")), None);
    let expected = EditorCommand::new("code")
        .with_argument("--wait")
        .with_argument("-n");
    assert_eq!(read(Some("code --wait  -n"), None), Some(expected));
}

#[test]
fn a_tmux_window_is_given_no_directory() {
    let editor = EditorCommand::new("nvim");
    for path in ["/work/my notes/it's.md", "a.md"] {
        assert_eq!(
            CommandLine::from_tmux_window(&editor, Path::new(path), Some(3)),
            create_tmux_command_line(&["new-window", "--", "nvim", "+3", path])
        );
    }
}

#[test]
fn what_tmux_would_read_itself_is_escaped() {
    let editor = EditorCommand::new("vim").with_argument("a;b;");
    let command = CommandLine::from_tmux_window(&editor, Path::new("/c#/d;/e#f;"), None);
    assert_eq!(
        command,
        create_tmux_command_line(&["new-window", "--", "vim", "a;b\\;", "/c#/d;/e#f\\;"])
    );
}

#[test]
fn each_platform_reveals_a_file_its_own_way() {
    let path = Path::new("/work/my notes/a.md");
    let reveal = |platform| RevealAction::from_path(platform, path);
    assert_eq!(
        reveal(Platform::MacOs),
        RevealAction::Run(CommandLine::new("open", ["-R", "/work/my notes/a.md"]))
    );
    assert_eq!(
        reveal(Platform::Linux),
        RevealAction::OpenDirectory(PathBuf::from("/work/my notes"))
    );
    // The value alone: that Explorer selects the file is not proven.
    assert_eq!(
        reveal(Platform::Windows),
        RevealAction::Run(CommandLine::new(
            "explorer.exe",
            ["/select,", r"\work\my notes\a.md"]
        ))
    );
}

#[test]
fn a_directory_without_a_parent_is_opened() {
    let root = Path::new("/");
    for platform in [Platform::MacOs, Platform::Linux, Platform::Windows] {
        assert_eq!(
            RevealAction::from_path(platform, root),
            RevealAction::OpenDirectory(root.to_owned())
        );
    }
}

#[test]
fn a_bare_name_is_revealed_in_the_working_directory() {
    let reveal = |platform| RevealAction::from_path(platform, Path::new("-a.md"));
    let name = Path::new(".").join("-a.md").into_os_string();
    assert_eq!(
        reveal(Platform::MacOs),
        RevealAction::Run(CommandLine::new("open", ["-R".into(), name]))
    );
    assert_eq!(
        reveal(Platform::Linux),
        RevealAction::OpenDirectory(PathBuf::from("."))
    );
}

#[test]
fn a_name_like_an_address_is_revealed_as_a_path() {
    let name = Path::new("mailto:a@b.com");
    let expected = Path::new(".").join(name).into_os_string();
    assert_eq!(
        RevealAction::from_path(Platform::MacOs, name),
        RevealAction::Run(CommandLine::new("open", ["-R".into(), expected]))
    );
}

#[test]
fn an_address_is_for_the_system_handler_only() {
    let target = Target::Url("https://example.com".to_owned());
    let tmux = TmuxWindowOpener::new(EditorCommand::new("vim"));
    // Nothing is revealed on Windows yet.
    let reveal_phrase = if cfg!(windows) {
        "revealing a file on Windows"
    } else {
        "revealing an address"
    };
    for (opener, expected) in [
        (&RevealOpener as &dyn Opener, reveal_phrase),
        (&tmux, "opening an address in an editor"),
    ] {
        let error = opener.open(&target).unwrap_err();
        assert!(matches!(error, DocumentError::Unsupported { what } if what == expected));
    }
}

#[test]
fn the_platform_is_the_one_this_was_built_for() {
    let expected = if cfg!(windows) {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::MacOs
    } else {
        Platform::Linux
    };
    assert_eq!(Platform::current(), expected);
}
