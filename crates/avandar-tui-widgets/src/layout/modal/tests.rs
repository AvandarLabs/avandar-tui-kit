//! Tests for the one open modal.

use super::*;

#[test]
fn a_second_modal_is_given_back_and_the_first_stays() {
    let mut host = ModalHost::default();
    assert!(!host.is_open());
    assert_eq!(host.open("help"), Ok(()));
    assert_eq!(host.open("rename"), Err("rename"));
    assert_eq!(host.modal(), Some(&"help"));
}

#[test]
fn replacing_returns_what_was_open() {
    let mut host = ModalHost::new();
    assert_eq!(host.replace("help"), None);
    assert_eq!(host.replace("rename"), Some("help"));
    assert_eq!(host.close(), Some("rename"));
    assert_eq!(host.close(), None);
}

#[test]
fn an_open_modal_can_be_changed_and_put_back() {
    let mut host = ModalHost::new();
    host.replace(vec![1]);
    host.modal_mut().expect("it is open").push(2);
    let mut taken = host.close().expect("it is open");
    assert!(host.modal_mut().is_none());
    taken.push(3);
    host.replace(taken);
    assert_eq!(host.modal(), Some(&vec![1, 2, 3]));
}
