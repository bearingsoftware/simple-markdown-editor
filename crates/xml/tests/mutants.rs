//! Exact answers for the XML lexer (MDEDIT-218).
//!
//! The existing tests ask whether the spans tile, which a lexer that moved every offset by one
//! would still pass. These pin each segment and block to its exact bytes. Every call runs behind
//! `finishes_within`, and every test is named `*_finishes`, because several of the mutants stop a
//! loop making progress and the sweep schedules only those names first.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::finishes_within;
use mdedit_language::{Language, SegmentKind, Token};
use mdedit_offsets::ByteOffset;
use mdedit_xml::{Xml, analyze};

fn code(kind: SegmentKind) -> &'static str {
    match kind {
        SegmentKind::Token(Token::Punctuation) => "P",
        SegmentKind::Token(Token::Tag) => "T",
        SegmentKind::Token(Token::Key) => "K",
        SegmentKind::Token(Token::String) => "S",
        SegmentKind::Token(Token::Literal) => "L",
        SegmentKind::Token(Token::Comment) => "M",
        SegmentKind::Content => "C",
        _ => "?",
    }
}

/// Every segment as `<kind><start>..<end>`, then `|`, then every block as `<start>..<end>`.
fn render(source: &'static str) -> String {
    finishes_within(move || {
        let analysis = analyze(source);
        let mut next = 0;
        for segment in &analysis.segments {
            let span = segment.span();
            assert_eq!(span.start().get(), next, "a gap or overlap in {source:?}");
            assert!(source.is_char_boundary(span.end().get()));
            next = span.end().get();
        }
        assert_eq!(next, source.len(), "the segments stop short of {source:?}");
        let segments: Vec<String> = analysis
            .segments
            .iter()
            .map(|s| {
                format!(
                    "{}{}..{}",
                    code(s.kind()),
                    s.span().start().get(),
                    s.span().end().get()
                )
            })
            .collect();
        let blocks: Vec<String> = analysis
            .blocks
            .iter()
            .map(|b| format!("{}..{}", b.span().start().get(), b.span().end().get()))
            .collect();
        format!("{} | {}", segments.join(" "), blocks.join(" "))
    })
}

fn check(source: &'static str, expected: &str) {
    assert_eq!(render(source), expected, "{source:?}");
}

#[test]
fn text_and_entities_finishes() {
    check(
        "a&amp;b &; c &#x41; &x",
        "C0..1 L1..6 C6..13 L13..19 C19..22 | ",
    );
    check("abc", "C0..3 | ");
}

#[test]
fn comments_finishes() {
    check("<!-- c --><a/>", "M0..10 P10..11 T11..12 P12..14 | ");
    check("<!-- c", "M0..6 | ");
}

#[test]
fn cdata_finishes() {
    check("<![CDATA[x<y]]>z", "P0..9 C9..12 P12..15 C15..16 | ");
    check("<![CDATA[x", "P0..9 C9..10 | ");
}

#[test]
fn declarations_finishes() {
    check(
        "<!DOCTYPE a [<!ELEMENT x>]><a/>",
        "P0..2 T2..9 C9..26 P26..28 T28..29 P29..31 | ",
    );
    check(
        "<!DOCTYPE a \"x>y\" 'p>'><b/>",
        "P0..2 T2..9 C9..12 S12..17 C17..18 S18..22 P22..24 T24..25 P25..27 | ",
    );
    check("<!>t", "P0..3 C3..4 | ");
    check("<!DOCTYPE a [", "P0..2 T2..9 C9..13 | ");
    check(
        "<!DOCTYPE a [ > ]>b",
        "P0..2 T2..9 C9..17 P17..18 C18..19 | ",
    );
}

#[test]
fn instructions_finishes() {
    check(
        "<?xml version=\"1.0\"?><a/>",
        "P0..2 T2..5 C5..6 K6..13 P13..14 S14..19 P19..22 T22..23 P23..25 | ",
    );
    check("<?x/>", "P0..2 T2..3 K3..4 P4..5 | ");
    check("<r ?>", "P0..1 T1..2 C2..3 K3..4 P4..5 | ");
    check("<?x?>", "P0..2 T2..3 P3..5 | ");
}

#[test]
fn tags_and_blocks_finishes() {
    check(
        "<r><a x=\"1\" y='2' z=3/><b>t</b></r>",
        "P0..1 T1..2 P2..4 T4..5 C5..6 K6..7 P7..8 S8..11 C11..12 K12..13 P13..14 S14..17 C17..18 K18..19 P19..20 S20..21 P21..24 T24..25 P25..26 C26..27 P27..29 T29..30 P30..33 T33..34 P34..35 | 3..23 23..31",
    );
    check(
        "<r><a/><b>x</b></r>",
        "P0..1 T1..2 P2..4 T4..5 P5..8 T8..9 P9..10 C10..11 P11..13 T13..14 P14..17 T17..18 P18..19 | 3..7 7..15",
    );
    check(
        "<r><a><b/></a></r>",
        "P0..1 T1..2 P2..4 T4..5 P5..7 T7..8 P8..12 T12..13 P13..16 T16..17 P17..18 | 3..14",
    );
    check("<a/><b>", "P0..1 T1..2 P2..5 T5..6 P6..7 | ");
    check("</a>", "P0..2 T2..3 P3..4 | ");
    check("<r></r>", "P0..1 T1..2 P2..5 T5..6 P6..7 | ");
}

#[test]
fn values_finishes() {
    check(
        "<a b=\"x&amp;y\">",
        "P0..1 T1..2 C2..3 K3..4 P4..5 S5..7 L7..12 S12..14 P14..15 | ",
    );
    check(
        "<a b=\"x\n>",
        "P0..1 T1..2 C2..3 K3..4 P4..5 S5..7 C7..8 P8..9 | ",
    );
    check(
        "<a b = c>",
        "P0..1 T1..2 C2..3 K3..4 C4..5 P5..6 C6..7 S7..8 P8..9 | ",
    );
    check(
        "<a \u{e9}=\u{fc}>",
        "P0..1 T1..2 C2..3 K3..5 P5..6 S6..8 P8..9 | ",
    );
}

#[test]
fn names_finishes() {
    check("a < b", "C0..5 | ");
    check("<1>", "C0..3 | ");
    check("<_a>", "P0..1 T1..3 P3..4 | ");
    check("<:a>", "P0..1 T1..3 P3..4 | ");
    check("<a>", "P0..1 T1..2 P2..3 | ");
}

#[test]
fn the_analysis_is_never_empty_and_a_region_is_never_offered_finishes() {
    let source = "<a>x</a>";
    let analysis = finishes_within(move || Xml.analyze(source));
    assert!(!analysis.segments.is_empty());
    assert_eq!(Xml.analyze_region(source, ByteOffset::new(0)), None);
}

#[test]
fn input_that_ends_inside_a_construct_finishes() {
    check("<!-->x", "M0..6 | ");
    check("<a b", "P0..1 T1..2 C2..3 K3..4 | ");
    check("<a bcd", "P0..1 T1..2 C2..3 K3..6 | ");
    check("<a ", "P0..1 T1..2 C2..3 | ");
    check("<?x ", "P0..2 T2..3 C3..4 | ");
    check("<a b=\"x", "P0..1 T1..2 C2..3 K3..4 P4..5 S5..7 | ");
    check("a&", "C0..2 | ");
    check("a&#", "C0..3 | ");
    check("<a <b>", "P0..1 T1..2 C2..3 P3..4 T4..5 P5..6 | ");
}
