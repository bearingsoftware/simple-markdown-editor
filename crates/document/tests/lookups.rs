//! The lookups that answer "what is at this offset", pinned at their edges: the offset one past a
//! block, a block inside a block, a link beside a link, and a word on a line that is not the first.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mdedit_document::{Document, Selection};
use mdedit_language::BlockKind;
use mdedit_offsets::{Affinity, ByteOffset, ByteSpan};

fn at(offset: usize) -> ByteOffset {
    ByteOffset::new(offset)
}

fn span_of(text: &str, needle: &str) -> ByteSpan {
    let start = text.find(needle).expect("the needle is in the text");
    ByteSpan::from(start..start + needle.len())
}

#[test]
fn a_block_does_not_contain_the_offset_where_it_ends() {
    let doc = Document::from("abc");
    assert_eq!(
        doc.block_at(at(2)).map(mdedit_language::Block::kind),
        Some(BlockKind::Paragraph)
    );
    assert!(doc.block_at(at(3)).is_none());
}

#[test]
fn a_code_block_does_not_contain_the_offset_where_it_ends() {
    let doc = Document::from("```\ncode\n```");
    assert!(doc.in_code_block(at(5)));
    assert!(doc.in_code_block(at(11)));
    assert!(!doc.in_code_block(at(12)));
}

#[test]
fn the_innermost_block_wins() {
    let doc = Document::from("> quoted\n");
    let block = doc.block_at(at(3)).unwrap();
    assert_eq!(block.kind(), BlockKind::Paragraph);
    assert_eq!(block.depth(), 1);
}

/// The paragraph before the gap has ended and is nested; the walk back must go on past it to the
/// quote that still holds the offset.
#[test]
fn a_blank_quoted_line_is_in_the_quote() {
    let text = "> a\n>\n> b\n";
    let doc = Document::from(text);
    let block = doc.block_at(at(text.find(">\n>").unwrap() + 1)).unwrap();
    assert_eq!(block.kind(), BlockKind::BlockQuote);
}

#[test]
fn a_code_block_inside_a_quote_is_found() {
    let text = "> ```\n> code\n> ```\n";
    let doc = Document::from(text);
    assert!(doc.in_code_block(at(text.find("code").unwrap())));
    assert!(!doc.in_code_block(at(0)));
}

#[test]
fn a_selection_remembers_its_anchor_and_its_affinity() {
    let selection = Selection::new(at(7), at(3));
    assert_eq!(selection.anchor(), at(7));
    assert_eq!(selection.affinity(), Affinity::Downstream);

    let upstream = selection.with_affinity(Affinity::Upstream);
    assert_eq!(upstream.affinity(), Affinity::Upstream);
    assert_eq!(upstream.anchor(), at(7));
    assert_eq!(upstream.head(), at(3));
    assert_ne!(upstream, selection);
}

#[test]
fn setting_the_language_reports_whether_it_changed() {
    let mut doc = Document::from("{\"a\": 1}\n");
    let revision = doc.revision();
    assert!(!doc.set_language(doc.language()));
    assert_eq!(doc.revision(), revision);

    assert!(doc.set_language(&mdedit_json::JSON));
    assert!(doc.revision() > revision);
    assert!(!doc.set_language(&mdedit_json::JSON));
}

#[test]
fn a_link_pairs_with_its_own_other_end() {
    let text = "see [the docs](https://x.example) here";
    let doc = Document::from(text);
    let open = span_of(text, "[");
    let close = span_of(text, "](https://x.example)");

    assert_eq!(doc.paired_marker(open), Some(close));
    assert_eq!(doc.paired_marker(close), Some(open));
}

#[test]
fn two_links_do_not_pair_across_each_other() {
    let text = "[a](u) and [b](v)";
    let doc = Document::from(text);
    let first_open = ByteSpan::from(0..1);
    let first_close = span_of(text, "](u)");
    let second_open = span_of(&text[10..], "[");
    let second_open = ByteSpan::from(second_open.start().get() + 10..second_open.end().get() + 10);
    let second_close = span_of(text, "](v)");

    assert_eq!(doc.paired_marker(first_open), Some(first_close));
    assert_eq!(doc.paired_marker(first_close), Some(first_open));
    assert_eq!(doc.paired_marker(second_open), Some(second_close));
    assert_eq!(doc.paired_marker(second_close), Some(second_open));
}

#[test]
fn a_link_nested_in_another_kind_of_construct_has_no_pair() {
    let text = "[**a**](u)";
    let doc = Document::from(text);
    assert_eq!(doc.paired_marker(ByteSpan::from(0..1)), None);
}

#[test]
fn only_links_and_images_pair() {
    let text = "**bold** [a](u)";
    let doc = Document::from(text);
    assert_eq!(doc.paired_marker(ByteSpan::from(0..2)), None);
    assert_eq!(doc.paired_marker(ByteSpan::from(1..4)), None);
}

#[test]
fn an_image_pairs_with_its_own_kind() {
    let text = "![alt](img.png) [b](v)";
    let doc = Document::from(text);
    let open = ByteSpan::from(0..2);
    let close = span_of(text, "](img.png)");
    assert_eq!(doc.paired_marker(open), Some(close));
    assert_eq!(doc.paired_marker(close), Some(open));
}

/// Every position on a later line, so a line start that is not zero is exercised.
#[test]
fn a_word_on_a_later_line_is_found_at_every_position() {
    let text = "xx\nab, cd---ef\n";
    let expected = [
        (0, "xx"),
        (1, "xx"),
        (2, "\n"),
        (3, "ab"),
        (4, "ab"),
        (5, ", "),
        (6, ", "),
        (7, "cd"),
        (8, "cd"),
        (9, "---"),
        (10, "---"),
        (11, "---"),
        (12, "ef"),
        (13, "ef"),
        (14, "\n"),
        (15, ""),
    ];
    let doc = Document::from(text);
    for (offset, word) in expected {
        assert_eq!(
            doc.word_at(at(offset)).slice(text),
            word,
            "word_at({offset}) in {text:?}"
        );
    }
}

#[test]
fn adjacent_sites_are_all_replaced() {
    let mut doc = Document::from("aaaa");
    let sites: Vec<ByteSpan> = (0..4).map(|n| ByteSpan::from(n..n + 1)).collect();
    assert_eq!(doc.replace_all(&sites, "b"), 4);
    assert_eq!(doc.to_string(), "bbbb");
    assert!(doc.undo());
    assert_eq!(doc.to_string(), "aaaa");
}
