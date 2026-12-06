//! Exact answers for the vocabulary types and the trait's defaults (MDEDIT-218).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mdedit_language::{Block, BlockKind, Language, Marker, PLAIN, Segment, SegmentKind, Token};
use mdedit_offsets::{BlockId, ByteOffset, ByteSpan};

fn span(start: usize, end: usize) -> ByteSpan {
    ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end))
}

#[test]
fn a_segment_reports_the_span_it_was_built_with() {
    let segment = Segment::new(span(3, 9), SegmentKind::Content);
    assert_eq!(segment.span(), span(3, 9));
}

#[test]
fn only_a_marker_segment_is_a_marker() {
    let kinds = [
        (SegmentKind::Marker(Marker::Emphasis), true),
        (SegmentKind::Content, false),
        (SegmentKind::Token(Token::Key), false),
    ];
    for (kind, expected) in kinds {
        assert_eq!(
            Segment::new(span(0, 1), kind).is_marker(),
            expected,
            "{kind:?}"
        );
    }
}

#[test]
fn a_block_reports_its_span_and_depth() {
    for depth in [0, 1, 2, 7] {
        let block = Block::new(BlockId::new(4), BlockKind::Paragraph, span(5, 20), depth);
        assert_eq!(block.span(), span(5, 20));
        assert_eq!(block.depth(), depth);
    }
}

#[test]
fn block_markers_are_block_and_inline_ones_are_not() {
    let block = [
        Marker::CodeBlock,
        Marker::Heading,
        Marker::BlockQuote,
        Marker::ListItem,
        Marker::ThematicBreak,
        Marker::TaskMarker,
        Marker::DefinitionList,
        Marker::Table,
    ];
    let inline = [
        Marker::Emphasis,
        Marker::Strong,
        Marker::Strikethrough,
        Marker::CodeSpan,
        Marker::Link,
        Marker::Image,
        Marker::Escape,
        Marker::HardBreak,
        Marker::Footnote,
    ];
    for marker in block {
        assert!(marker.is_block(), "{marker:?}");
    }
    for marker in inline {
        assert!(!marker.is_block(), "{marker:?}");
    }
}

#[test]
fn plain_text_is_named_and_conceals_nothing() {
    assert_eq!(PLAIN.name(), "Plain Text");
    assert!(!PLAIN.conceals());
}

#[test]
fn the_defaults_neither_validate_nor_reformat() {
    assert!(PLAIN.validate("{\"a\":").is_empty());
    assert!(PLAIN.format("a  b\n").is_none());
}
