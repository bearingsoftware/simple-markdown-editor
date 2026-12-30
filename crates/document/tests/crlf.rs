//! A selection never ends between the `\r` and the `\n` of a CRLF (MDEDIT-244).

#![allow(clippy::unwrap_used)]

use mdedit_document::{Document, Selection};
use mdedit_offsets::{ByteOffset, ByteSpan};

fn ends(document: &Document) -> (usize, usize) {
    let selection = document.selection();
    (selection.anchor().get(), selection.head().get())
}

#[test]
fn both_ends_of_a_selection_move_out_of_a_crlf() {
    let mut document = Document::from("a\r\nb\r\n");
    for (given, kept) in [(0, 0), (1, 1), (2, 1), (3, 3), (5, 4), (6, 6)] {
        document.set_selection(Selection::new(
            ByteOffset::new(given),
            ByteOffset::new(given),
        ));
        assert_eq!(ends(&document), (kept, kept), "given {given}");
    }
    document.set_selection(Selection::new(ByteOffset::new(2), ByteOffset::new(5)));
    assert_eq!(ends(&document), (1, 4));
}

/// Only the pair is one ending: the other way round is two, and there is room between them.
#[test]
fn a_caret_may_stand_between_two_endings() {
    for text in ["a\n\rb", "a\r\rb", "a\n\nb"] {
        let mut document = Document::from(text);
        document.set_selection(Selection::caret(ByteOffset::new(2)));
        assert_eq!(ends(&document), (2, 2), "{text:?}");
    }
}

#[test]
fn an_edit_that_makes_a_crlf_leaves_the_caret_before_it() {
    let mut document = Document::from("a\rX\nb");
    document
        .delete(ByteSpan::new(ByteOffset::new(2), ByteOffset::new(3)))
        .unwrap();
    assert_eq!(ends(&document), (1, 1));
}
