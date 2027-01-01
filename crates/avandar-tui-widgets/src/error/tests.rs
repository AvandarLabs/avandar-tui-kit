//! Tests for the error sentences and causes.

use super::*;

#[test]
fn errors_without_a_cause_read_as_one_sentence_without_typed_words() {
    let not_found = WidgetsError::CommandPathNotFound { num_words_found: 2 };
    assert_eq!(
        not_found.to_string(),
        "no command at this path: 2 of its words were found"
    );
    assert_eq!(
        WidgetsError::TabIdsExhausted.to_string(),
        "every tab id has been given out"
    );
    assert!(not_found.source().is_none());
    assert!(WidgetsError::TabIdsExhausted.source().is_none());
}

#[test]
fn a_failed_walk_names_the_path_and_keeps_the_cause() {
    let error = WidgetsError::WalkFailed {
        path: PathBuf::from("notes/closed"),
        source: io::Error::from(io::ErrorKind::PermissionDenied),
    };
    assert_eq!(
        error.to_string(),
        format!("could not read {}", PathBuf::from("notes/closed").display())
    );
    let cause = error.source().expect("a cause");
    assert_eq!(cause.to_string(), "permission denied");
}
