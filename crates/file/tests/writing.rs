//! Writing a buffer that was never on disk, and what a loaded file reports about itself.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mdedit_file::{Newline, load, save_new};
use tempfile::TempDir;

#[test]
fn a_new_file_is_written_as_utf8() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("fresh.md");

    save_new(&path, "héllo\n").unwrap();

    assert_eq!(std::fs::read(&path).unwrap(), "héllo\n".as_bytes());
}

#[test]
fn a_new_file_does_not_touch_an_unrelated_sibling_named_like_a_temporary() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("notes.md");
    let sibling = dir.path().join("xyzzy");
    std::fs::write(&sibling, "keep").unwrap();

    save_new(&path, "new\n").unwrap();

    assert_eq!(std::fs::read_to_string(&sibling).unwrap(), "keep");
}

#[test]
fn the_original_bytes_are_the_ones_that_were_read() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("notes.md");
    std::fs::write(&path, "café\r\n").unwrap();

    let file = load(&path).unwrap();

    assert_eq!(file.original_bytes(), "café\r\n".as_bytes());
}

#[test]
fn recording_a_newline_style_is_what_the_format_reports() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("notes.md");
    std::fs::write(&path, "one\ntwo\n").unwrap();

    let mut file = load(&path).unwrap();
    file.set_newline(Newline::CrLf);

    assert_eq!(file.format().newline(), Newline::CrLf);
}
