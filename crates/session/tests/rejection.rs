//! What the user is told when a command-line path cannot be opened.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

use mdedit_session::PathRejected;
use mdedit_session::path::{partition, rejection_message};

fn missing(path: &str) -> PathRejected {
    PathRejected::NotAFile(PathBuf::from(path))
}

const HINT: &str = "wsl.localhost";

#[test]
fn nothing_rejected_says_nothing() {
    assert_eq!(rejection_message(&[]), None);
}

#[test]
fn one_failure_names_its_path_and_reason() {
    let text = rejection_message(&[missing(r"C:\nope\a.md")]).unwrap();
    assert!(
        text.contains(r"C:\nope\a.md is not an existing file"),
        "{text}"
    );
}

#[test]
fn several_failures_are_all_listed_in_order() {
    let text = rejection_message(&[missing(r"C:\one.md"), missing(r"C:\two.md")]).unwrap();
    let first = text.find(r"C:\one.md").unwrap();
    let second = text.find(r"C:\two.md").unwrap();
    assert!(first < second, "{text}");
}

#[test]
fn a_long_list_is_cut_at_ten_and_counts_the_rest() {
    let all: Vec<_> = (0..13)
        .map(|n| missing(&format!(r"C:\f{n:02}.md")))
        .collect();
    let text = rejection_message(&all).unwrap();
    assert!(text.contains(r"C:\f09.md"), "{text}");
    assert!(!text.contains(r"C:\f10.md"), "{text}");
    assert!(text.contains("and 3 more"), "{text}");
}

#[test]
fn exactly_ten_is_not_cut() {
    let all: Vec<_> = (0..10)
        .map(|n| missing(&format!(r"C:\f{n:02}.md")))
        .collect();
    let text = rejection_message(&all).unwrap();
    assert!(text.contains(r"C:\f09.md"), "{text}");
    assert!(!text.contains("more"), "{text}");
}

#[test]
fn a_wsl_looking_path_gets_the_hint() {
    let text = rejection_message(&[missing("/home/x/a.md")]).unwrap();
    assert!(text.contains(HINT), "{text}");
}

#[test]
fn other_missing_paths_do_not_get_the_hint() {
    for path in [r"C:\x", r"\\server\x", "//x", "relative.md"] {
        let text = rejection_message(&[missing(path)]).unwrap();
        assert!(!text.contains(HINT), "{path}: {text}");
    }
}

#[test]
fn the_hint_appears_once_for_several_wsl_paths() {
    let text = rejection_message(&[missing("/a.md"), missing("/b.md"), missing("/c.md")]).unwrap();
    assert_eq!(text.matches("Paths inside WSL").count(), 1, "{text}");
}

#[test]
fn partition_separates_good_from_bad_and_keeps_order() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.md");
    let b = dir.path().join("b.md");
    std::fs::write(&a, "a").unwrap();
    std::fs::write(&b, "b").unwrap();
    let gone1 = dir.path().join("gone1.md");
    let gone2 = dir.path().join("gone2.md");

    let (good, bad) = partition(&[a.clone(), gone1.clone(), b.clone(), gone2.clone()]);

    assert_eq!(good.len(), 2);
    assert!(
        good[0].ends_with("a.md") && good[1].ends_with("b.md"),
        "{good:?}"
    );
    assert_eq!(
        bad,
        vec![PathRejected::NotAFile(gone1), PathRejected::NotAFile(gone2)]
    );
}

#[test]
fn eleven_paths_says_one_more() {
    let all: Vec<_> = (0..11)
        .map(|n| missing(&format!(r"C:\f{n:02}.md")))
        .collect();
    let text = rejection_message(&all).unwrap();
    assert!(text.contains("and 1 more"), "{text}");
    assert!(!text.contains(r"C:\f10.md"), "{text}");
}

#[test]
fn one_wsl_path_among_others_still_gets_the_hint() {
    let text = rejection_message(&[missing(r"C:\x.md"), missing("/home/x/a.md")]).unwrap();
    assert!(text.contains(HINT), "{text}");
}

#[test]
fn the_message_opens_with_its_header() {
    let text = rejection_message(&[missing("a.md")]).unwrap();
    assert!(text.starts_with("These could not be opened:\n"), "{text}");
}

#[test]
fn an_enormous_path_is_cut_with_an_ellipsis_and_a_normal_one_is_not() {
    let long = format!(r"C:\{}", "x".repeat(1000));
    let text = rejection_message(&[missing(&long), missing(r"C:\short.md")]).unwrap();
    let line = text.lines().find(|l| l.starts_with(r"C:\xxx")).unwrap();
    assert_eq!(line.chars().count(), 261, "{line}");
    assert!(line.ends_with('…'), "{line}");
    assert!(
        text.contains(r"C:\short.md is not an existing file"),
        "{text}"
    );
}
