//! A destination that decodes must finish, and a scheme is exactly what the rule says (MDEDIT-218).
//!
//! `percent_decode` advances an index by hand, so a mutant that stops it advancing loops for ever
//! and grows a buffer while it does. Every call here runs behind `finishes_within`, and the tests
//! that can reach that loop end in `_finishes` so the sweep schedules them first.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::finishes_within;
use mdedit_image::{Refused, resolve};

fn beside_a_cat() -> tempfile::TempDir {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::write(dir.path().join("cat.png"), b"x").unwrap();
    std::fs::write(dir.path().join("ab.png"), b"x").unwrap();
    dir
}

#[test]
fn a_plain_destination_resolves_and_finishes() {
    let dir = beside_a_cat();
    let beside = dir.path().to_path_buf();
    let resolved = finishes_within(move || resolve("cat.png", Some(&beside))).unwrap();
    assert_eq!(resolved, dir.path().join("cat.png"));
}

#[test]
fn an_escape_in_the_first_position_resolves_and_finishes() {
    let dir = beside_a_cat();
    let beside = dir.path().to_path_buf();
    let resolved = finishes_within(move || resolve("%63at.png", Some(&beside))).unwrap();
    assert_eq!(resolved, dir.path().join("cat.png"));
}

#[test]
fn an_escape_after_other_characters_is_decoded_in_place_and_finishes() {
    let dir = beside_a_cat();
    let beside = dir.path().to_path_buf();
    let resolved = finishes_within(move || resolve("a%62.png", Some(&beside))).unwrap();
    assert_eq!(resolved, dir.path().join("ab.png"));
}

#[test]
fn a_malformed_escape_is_kept_as_written_and_finishes() {
    let dir = beside_a_cat();
    let beside = dir.path().to_path_buf();
    let refused = finishes_within(move || resolve("%zz", Some(&beside))).unwrap_err();
    assert_eq!(refused, Refused::NotAFile(dir.path().join("%zz")));
}

/// Two characters is the shortest scheme, because one is a drive letter.
#[test]
fn a_two_letter_scheme_is_a_url() {
    let dir = beside_a_cat();
    let refused = resolve("ab:cat.png", Some(dir.path())).unwrap_err();
    assert_eq!(refused, Refused::Remote("ab".to_owned()));
}

/// A scheme starts with a letter **and** continues in letters, digits, `+`, `-` and `.`: failing
/// either half means the text before the colon is a file name.
#[test]
fn something_before_a_colon_that_is_not_a_scheme_is_not_refused_as_remote() {
    let dir = beside_a_cat();
    for destination in ["1a:cat.png", "a_b:cat.png", "-x:cat.png", "a b:cat.png"] {
        let refused = resolve(destination, Some(dir.path())).unwrap_err();
        assert!(
            !matches!(refused, Refused::Remote(_)),
            "{destination} was read as a scheme: {refused:?}"
        );
    }
}

#[test]
fn every_character_a_scheme_may_contain_is_accepted() {
    let dir = beside_a_cat();
    for (destination, scheme) in [("a1+b-c.d:rest", "a1+b-c.d"), ("Ab:rest", "Ab")] {
        let refused = resolve(destination, Some(dir.path())).unwrap_err();
        assert_eq!(refused, Refused::Remote(scheme.to_owned()));
    }
}
