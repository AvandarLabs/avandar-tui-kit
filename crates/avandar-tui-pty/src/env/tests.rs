use super::*;

const MARKER: &str = "zebra-marker";

fn pairs(variables: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    variables
        .iter()
        .map(|(name, value)| (OsString::from(name), OsString::from(value)))
        .collect()
}

fn resolve(
    environment: &PaneEnvironment,
    platform: &PlatformVariables,
    parent: &[(&str, &str)],
) -> Vec<String> {
    environment
        .resolve_on(platform, pairs(parent))
        .into_iter()
        .map(|(name, value)| format!("{}={}", name.display(), value.display()))
        .collect()
}

#[test]
fn a_cleared_environment_has_the_default_names_and_nothing_else() {
    let parent = [
        ("SECRET_TOKEN", "x"),
        ("PATH", "/bin"),
        ("HOME", "/h"),
        ("LC_ALL", "C"),
        ("LC", "no"),
        ("TERM", "dumb"),
    ];

    assert_eq!(
        resolve(&PaneEnvironment::cleared(), &defaults::UNIX, &parent),
        ["HOME=/h", "LC_ALL=C", "PATH=/bin", "TERM=xterm-256color"]
    );
}

#[test]
fn names_and_prefixes_let_more_through() {
    let environment = PaneEnvironment::cleared()
        .with_allowed_names(["EDITOR"])
        .with_allowed_prefixes(["XDG_", ""]);
    let parent = [
        ("EDITOR", "vi"),
        ("EDITORS", "no"),
        ("XDG_DATA_HOME", "/d"),
        ("OTHER", "no"),
    ];

    assert_eq!(
        resolve(&environment, &defaults::UNIX, &parent),
        ["EDITOR=vi", "TERM=xterm-256color", "XDG_DATA_HOME=/d"]
    );
}

#[test]
fn an_inherited_environment_has_all_but_the_excluded_names_and_the_apps_terminal() {
    let environment = PaneEnvironment::inherited().with_excluded_names(["GIT_DIR"]);
    let parent = [("GIT_DIR", "x"), ("ANY", "1"), ("TERM", "tmux-256color")];

    assert_eq!(
        resolve(&environment, &defaults::UNIX, &parent),
        ["ANY=1", "TERM=xterm-256color"]
    );
}

#[test]
fn exclusion_wins_over_permission_and_covers_the_terminal_name() {
    let environment = PaneEnvironment::cleared()
        .with_allowed_names(["KEPT", "PATH"])
        .with_excluded_names(["PATH", "TERM"]);

    assert_eq!(
        resolve(
            &environment,
            &defaults::UNIX,
            &[("KEPT", "1"), ("PATH", "/bin")]
        ),
        ["KEPT=1"]
    );
}

#[test]
fn a_variable_wins_over_everything_and_the_last_value_wins() {
    let environment = PaneEnvironment::inherited()
        .with_excluded_names(["COLOR"])
        .with_variable("COLOR", "first")
        .with_variable("COLOR", "last")
        .with_variable("TERM", "xterm");

    assert_eq!(
        resolve(&environment, &defaults::UNIX, &[("COLOR", "parent")]),
        ["COLOR=last", "TERM=xterm"]
    );
}

#[test]
fn windows_compares_names_without_case_and_sets_no_terminal_name() {
    let environment = PaneEnvironment::cleared()
        .with_allowed_prefixes(["my_"])
        .with_excluded_names(["temp"])
        .with_variable("path", "C:\\new");
    let parent = [
        ("Path", "C:\\old"),
        ("SYSTEMROOT", "C:\\Windows"),
        ("Temp", "no"),
        ("MY_TOOL", "1"),
        ("Term", "cygwin"),
        ("SHELL", "no"),
    ];

    assert_eq!(
        resolve(&environment, &defaults::WINDOWS, &parent),
        ["MY_TOOL=1", "path=C:\\new", "SYSTEMROOT=C:\\Windows"]
    );
}

#[test]
fn unix_compares_names_exactly() {
    let parent = [("PATH", "/bin"), ("path", "no"), ("lc_token", "no")];

    assert_eq!(
        resolve(&PaneEnvironment::cleared(), &defaults::UNIX, &parent),
        ["PATH=/bin", "TERM=xterm-256color"]
    );
}

#[test]
fn the_apps_terminal_name_never_passes_even_when_allowed() {
    let environments = [
        PaneEnvironment::inherited(),
        PaneEnvironment::cleared().with_allowed_names(["TERM"]),
        PaneEnvironment::cleared().with_allowed_prefixes(["TE"]),
    ];

    for environment in environments {
        let on_unix = resolve(&environment, &defaults::UNIX, &[("TERM", "dumb")]);
        let on_windows = resolve(&environment, &defaults::WINDOWS, &[("Term", "cygwin")]);

        assert_eq!(on_unix, ["TERM=xterm-256color"]);
        assert!(on_windows.is_empty(), "{on_windows:?}");
    }
}

#[test]
fn names_no_program_could_be_given_are_left_out() {
    let parent = [("=C:", "C:\\"), ("", "empty"), ("A", "1")];

    assert_eq!(
        resolve(&PaneEnvironment::inherited(), &defaults::WINDOWS, &parent),
        ["A=1"]
    );
}

#[test]
fn the_public_lists_are_this_platforms() {
    let has_shell = DEFAULT_ENVIRONMENT_NAMES.contains(&"SHELL");

    assert!(DEFAULT_ENVIRONMENT_NAMES.contains(&"PATH"));
    assert_eq!(has_shell, cfg!(not(windows)));
    assert_eq!(
        DEFAULT_ENVIRONMENT_PREFIXES.contains(&"LC_"),
        cfg!(not(windows))
    );
    assert_eq!(PaneEnvironment::default(), PaneEnvironment::cleared());
}

#[test]
fn resolving_uses_the_list_of_this_platform() {
    let resolved = PaneEnvironment::cleared().resolve(pairs(&[("PATH", "p"), ("OTHER", "o")]));

    assert!(resolved.contains(&(OsString::from("PATH"), OsString::from("p"))));
    assert!(resolved.iter().all(|(name, _)| name != "OTHER"));
}

#[test]
fn debug_shows_counts_and_no_names_or_values() {
    let environment = PaneEnvironment::inherited()
        .with_allowed_names([MARKER])
        .with_allowed_prefixes([MARKER])
        .with_excluded_names([MARKER])
        .with_variable(MARKER, MARKER);

    let shown = format!("{environment:?} {environment:#?}");

    assert!(!shown.contains(MARKER), "{shown}");
    assert!(shown.contains("num_variables: 1"), "{shown}");
}
