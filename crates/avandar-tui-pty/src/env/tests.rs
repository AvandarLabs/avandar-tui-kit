use super::*;

const MARKER: &str = "zebra-marker";

/// The names a child gets by default on macOS and Linux, sorted.
const UNIX_NAMES: [&str; 20] = [
    "HOME",
    "LANG",
    "LC_ADDRESS",
    "LC_ALL",
    "LC_COLLATE",
    "LC_CTYPE",
    "LC_IDENTIFICATION",
    "LC_MEASUREMENT",
    "LC_MESSAGES",
    "LC_MONETARY",
    "LC_NAME",
    "LC_NUMERIC",
    "LC_PAPER",
    "LC_TELEPHONE",
    "LC_TIME",
    "PATH",
    "SHELL",
    "TERM",
    "TMPDIR",
    "USER",
];

/// The names a child gets by default on Windows, sorted without case.
const WINDOWS_NAMES: [&str; 10] = [
    "APPDATA",
    "COMSPEC",
    "LOCALAPPDATA",
    "PATH",
    "PATHEXT",
    "SystemRoot",
    "TEMP",
    "TMP",
    "USERNAME",
    "USERPROFILE",
];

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

/// The names a child gets by default when the app has `names` and secrets.
fn resolve_names_beside_secrets(platform: &PlatformVariables, names: &[&str]) -> Vec<String> {
    let secrets = [
        "API_KEY",
        "AWS_SECRET_ACCESS_KEY",
        "GITHUB_TOKEN",
        "NPM_TOKEN",
        "SSH_AUTH_SOCK",
    ];
    let parent = names
        .iter()
        .chain(&secrets)
        .map(|name| (OsString::from(name), OsString::from(MARKER)));

    PaneEnvironment::cleared()
        .resolve_on(platform, parent)
        .into_iter()
        .map(|(name, _)| name.display().to_string())
        .collect()
}

#[test]
fn unix_lets_through_exactly_the_names_in_the_spec() {
    let names = resolve_names_beside_secrets(&defaults::UNIX, &UNIX_NAMES);

    assert_eq!(names, UNIX_NAMES);
    // The table itself, so that a name the parent above lacks is seen too.
    let mut listed = [defaults::UNIX.names, &["TERM"]].concat();
    listed.sort_unstable();
    assert_eq!(listed, UNIX_NAMES);
}

#[test]
fn windows_lets_through_exactly_the_names_in_the_spec() {
    let names = resolve_names_beside_secrets(&defaults::WINDOWS, &WINDOWS_NAMES);

    assert_eq!(names, WINDOWS_NAMES);
    let mut listed = defaults::WINDOWS.names.to_vec();
    listed.sort_by_key(|name| name.to_ascii_uppercase());
    assert_eq!(listed, WINDOWS_NAMES);
}

#[test]
fn only_the_standard_locale_names_pass_by_default() {
    let parent = [
        ("LC_ALL", "C"),
        ("LC_TERMINAL", "no"),
        ("LC_TERMINAL_VERSION", "no"),
        ("LC_API_TOKEN", "no"),
    ];

    assert_eq!(
        resolve(&PaneEnvironment::cleared(), &defaults::UNIX, &parent),
        ["LC_ALL=C", "TERM=xterm-256color"]
    );
}

#[test]
fn a_cleared_environment_has_the_default_names_and_nothing_else() {
    let parent = [
        ("SECRET_TOKEN", "x"),
        ("PATH", "/bin"),
        ("HOME", "/h"),
        ("LC_ALL", "C"),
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
        ("_", "no"),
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
        .with_variable("TERM", "xterm")
        .with_excluded_names(["TERM"]);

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
    let environment = PaneEnvironment::cleared().with_allowed_prefixes(["XDG_"]);
    let parent = [("PATH", "/bin"), ("path", "no"), ("xdg_token", "no")];

    assert_eq!(
        resolve(&environment, &defaults::UNIX, &parent),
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
    assert_eq!(DEFAULT_ENVIRONMENT_PREFIXES, [""; 0]);
}

#[test]
fn the_default_environment_is_the_cleared_one() {
    assert_eq!(PaneEnvironment::default(), PaneEnvironment::cleared());
}

#[test]
fn resolving_uses_the_list_of_this_platform() {
    let parent = pairs(&[
        ("OTHER", "o"),
        ("PATH", "p"),
        ("SHELL", "s"),
        ("SYSTEMROOT", "r"),
    ]);

    let resolved = PaneEnvironment::cleared().resolve(parent);

    let names: Vec<_> = resolved.iter().map(|(name, _)| name.clone()).collect();
    let expected: &[&str] = if cfg!(windows) {
        &["PATH", "SYSTEMROOT"]
    } else {
        &["PATH", "SHELL", "TERM"]
    };
    assert!(resolved.contains(&(OsString::from("PATH"), OsString::from("p"))));
    assert_eq!(names, expected);
}

#[test]
fn debug_shows_counts_and_no_names_or_values() {
    let environment = PaneEnvironment::inherited()
        .with_allowed_names([MARKER])
        .with_allowed_prefixes([MARKER; 2])
        .with_excluded_names([MARKER; 3])
        .with_variable(MARKER, MARKER)
        .with_variable(MARKER, MARKER)
        .with_variable(MARKER, MARKER)
        .with_variable(MARKER, MARKER);

    let shown = format!("{environment:?}");

    assert!(
        !format!("{shown} {environment:#?}").contains(MARKER),
        "{shown}"
    );
    assert_eq!(
        shown,
        "PaneEnvironment { is_inherited: true, num_allowed_names: 1, \
         num_allowed_prefixes: 2, num_excluded_names: 3, num_variables: 4 }"
    );
}
