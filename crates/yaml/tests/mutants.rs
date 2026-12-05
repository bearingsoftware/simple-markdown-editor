//! Exact answers for the YAML lexer (MDEDIT-218).
//!
//! The existing tests ask whether a given token appears somewhere in the output, which a lexer that
//! was off by one on every offset would still satisfy. These pin each segment and block to its
//! exact bytes. Every lexer call runs behind `finishes_within`, because several of the mutants stop
//! a loop making progress and a test that only hangs fails the whole run.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]

mod common;

use common::finishes_within;
use mdedit_language::{Analysis, Language, SegmentKind, Token};
use mdedit_offsets::{ByteOffset, ByteSpan};
use mdedit_yaml::{Yaml, analyze, analyze_region};

fn code(kind: SegmentKind) -> &'static str {
    match kind {
        SegmentKind::Token(Token::Punctuation) => "P",
        SegmentKind::Token(Token::Key) => "K",
        SegmentKind::Token(Token::String) => "S",
        SegmentKind::Token(Token::Number) => "N",
        SegmentKind::Token(Token::Literal) => "L",
        SegmentKind::Token(Token::Comment) => "M",
        SegmentKind::Content => "C",
        _ => "?",
    }
}

fn describe(analysis: &Analysis) -> String {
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
}

/// Segments tile `source` on character boundaries, in order.
fn assert_tiles(source: &str, analysis: &Analysis) {
    let mut next = 0;
    for segment in &analysis.segments {
        let span = segment.span();
        assert_eq!(span.start().get(), next, "a gap or overlap in {source:?}");
        assert!(source.is_char_boundary(span.start().get()));
        assert!(source.is_char_boundary(span.end().get()));
        next = span.end().get();
    }
    assert_eq!(next, source.len(), "the segments stop short of {source:?}");
}

fn lexed(source: &str) -> String {
    let owned = source.to_owned();
    let analysis = finishes_within(move || analyze(&owned));
    assert_tiles(source, &analysis);
    describe(&analysis)
}

fn region(source: &str, start: usize, end: usize) -> String {
    let owned = source.to_owned();
    let analysis = finishes_within(move || {
        analyze_region(
            &owned,
            ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)),
        )
    });
    describe(&analysis)
}

#[test]
fn documents_lex_to_exact_segments_and_blocks_finishes() {
    for (source, expected) in [
        (
            "a: 1\nb: two\n",
            "K0..1 P1..2 C2..3 N3..4 C4..5 K5..6 P6..7 C7..12 | 0..5 5..12",
        ),
        ("k: \"q: x\"\n", "K0..1 P1..2 C2..3 S3..9 C9..10 | 0..10"),
        (
            "- a\n- - b\n-\n",
            "P0..1 C1..4 P4..5 C5..6 P6..7 C7..10 P10..11 C11..12 | 0..4 4..10 10..12",
        ),
        (
            "list: [a, b, \"c, d\"]\n",
            "K0..4 P4..5 C5..6 P6..7 C7..8 P8..9 C9..11 P11..12 C12..13 S13..19 P19..20 C20..21 | 0..21",
        ),
        (
            "m: {a: 1, b: [x, y]}\n",
            "K0..1 P1..2 C2..3 P3..4 K4..5 P5..6 C6..7 N7..8 P8..9 C9..10 K10..11 P11..12 C12..13 P13..14 C14..15 P15..16 C16..18 P18..20 C20..21 | 0..21",
        ),
        (
            "x: [x, :y]\n",
            "K0..1 P1..2 C2..3 P3..4 C4..5 P5..6 C6..9 P9..10 C10..11 | 0..11",
        ),
        (
            "x: [#a]\n",
            "K0..1 P1..2 C2..3 P3..4 C4..6 P6..7 C7..8 | 0..8",
        ),
        (
            "x: [a #c\n",
            "K0..1 P1..2 C2..3 P3..4 C4..6 M6..8 C8..9 | 0..9",
        ),
        (
            "x: [a, b #c\n",
            "K0..1 P1..2 C2..3 P3..4 C4..5 P5..6 C6..9 M9..11 C11..12 | 0..12",
        ),
        (
            "k: |\n  text # no\n  more\nz: 1\n",
            "K0..1 P1..2 C2..3 P3..4 C4..24 K24..25 P25..26 C26..27 N27..28 C28..29 | 0..24 24..29",
        ),
        (
            "  k: |-\n    t\n  j: 2\n",
            "C0..2 K2..3 P3..4 C4..5 P5..7 C7..16 K16..17 P17..18 C18..19 N19..20 C20..21 | ",
        ),
        ("k: >2+\n  t\n", "K0..1 P1..2 C2..3 P3..6 C6..11 | 0..11"),
        (
            "---\na: 1\n...\n--- text\n",
            "P0..3 C3..4 K4..5 P5..6 C6..7 N7..8 C8..9 P9..12 C12..13 P13..16 C16..22 | 0..4 4..9 9..13 13..22",
        ),
        (
            "a: !!str 5\nb: &x y\nc: *x\n",
            "K0..1 P1..2 C2..3 L3..8 C8..9 N9..10 C10..11 K11..12 P12..13 C13..14 L14..16 C16..19 K19..20 P20..21 C21..22 L22..24 C24..25 | 0..11 11..19 19..25",
        ),
        ("a: 'it''s'\n", "K0..1 P1..2 C2..3 S3..10 C10..11 | 0..11"),
        (
            "a: \"esc \\\" q\"\n",
            "K0..1 P1..2 C2..3 S3..13 C13..14 | 0..14",
        ),
        (
            "a: \"x\"\n'b': 'y'\n",
            "K0..1 P1..2 C2..3 S3..6 C6..7 K7..10 P10..11 C11..12 S12..15 C15..16 | 0..7 7..16",
        ),
        (
            "k: 0x1F\nn: -1.5e+3\nt: true\nm: ~\ns: -a\nu: 1_0\n",
            "K0..1 P1..2 C2..8 K8..9 P9..10 C10..11 N11..18 C18..19 K19..20 P20..21 C21..22 L22..26 C26..27 K27..28 P28..29 C29..30 L30..31 C31..32 K32..33 P33..34 C34..38 K38..39 P39..40 C40..45 | 0..8 8..19 19..27 27..32 32..38 38..45",
        ),
        (
            "# c\na: b # c2\n  \n",
            "M0..3 C3..4 K4..5 P5..6 C6..9 M9..13 C13..17 | 0..4 4..14",
        ),
        ("é: ü\n", "K0..2 P2..3 C3..7 | 0..7"),
        (
            "'k: x': v\n\"k\\\": x\": 1\n",
            "K0..6 P6..7 C7..10 K10..18 P18..19 C19..20 N20..21 C21..22 | 0..10 10..22",
        ),
        (
            "a:b: c\nu: v:w\n",
            "K0..3 P3..4 C4..7 K7..8 P8..9 C9..10 K10..11 P11..12 C12..14 | 0..7 7..14",
        ),
        (
            "a: x # c\nb: 'x' # c\n",
            "K0..1 P1..2 C2..5 M5..8 C8..9 K9..10 P10..11 C11..12 S12..15 C15..16 M16..19 C19..20 | 0..9 9..20",
        ),
        ("- é\n", "P0..1 C1..5 | 0..5"),
        ("key:\n", "K0..3 P3..4 C4..5 | 0..5"),
        (
            "a:\n b: 1\n",
            "K0..1 P1..2 C2..4 K4..5 P5..6 C6..7 N7..8 C8..9 | 0..9",
        ),
        (
            "a: 1\r\nb: 2\r\n",
            "K0..1 P1..2 C2..3 N3..4 C4..6 K6..7 P7..8 C8..9 N9..10 C10..12 | 0..6 6..12",
        ),
        (
            "a: [1, 2]\n",
            "K0..1 P1..2 C2..3 P3..4 N4..5 P5..6 C6..7 N7..8 P8..9 C9..10 | 0..10",
        ),
        (
            "a: [ 1 ,\t2 ]\n",
            "K0..1 P1..2 C2..3 P3..4 C4..5 N5..6 C6..7 P7..8 C8..9 N9..10 C10..11 P11..12 C12..13 | 0..13",
        ),
        (
            "a: [\"x, y\", 'z: w', *r, &s t, !!int 5]\n",
            "K0..1 P1..2 C2..3 P3..4 S4..10 P10..11 C11..12 S12..18 P18..19 C19..20 L20..22 P22..23 C23..24 L24..26 C26..28 P28..29 C29..30 L30..35 C35..36 N36..37 P37..38 C38..39 | 0..39",
        ),
        (
            "a: {k: v, \"q\": 'w'}\n",
            "K0..1 P1..2 C2..3 P3..4 K4..5 P5..6 C6..8 P8..9 C9..10 K10..13 P13..14 C14..15 S15..18 P18..19 C19..20 | 0..20",
        ),
        (
            "a: [x#y, p #q]\n",
            "K0..1 P1..2 C2..3 P3..4 C4..7 P7..8 C8..11 M11..14 C14..15 | 0..15",
        ),
        ("a: x#y\n", "K0..1 P1..2 C2..7 | 0..7"),
        (
            "a: \"unterminated\n",
            "K0..1 P1..2 C2..3 S3..16 C16..17 | 0..17",
        ),
        (
            "a: [\"é\", 'ü']\n",
            "K0..1 P1..2 C2..3 P3..4 S4..8 P8..9 C9..10 S10..14 P14..15 C15..16 | 0..16",
        ),
        (
            "a: [é, ü]\n",
            "K0..1 P1..2 C2..3 P3..4 C4..6 P6..7 C7..10 P10..11 C11..12 | 0..12",
        ),
        (
            "a: [é#, 5]\n",
            "K0..1 P1..2 C2..3 P3..4 C4..7 P7..8 C8..9 N9..10 P10..11 C11..12 | 0..12",
        ),
        ("a: &é b\n", "K0..1 P1..2 C2..3 L3..6 C6..9 | 0..9"),
        (
            "a: [1-2, 3e4, 0o7, 5.5, -, e, x]\n",
            "K0..1 P1..2 C2..3 P3..4 N4..7 P7..8 C8..9 N9..12 P12..13 C13..14 N14..17 P17..18 C18..19 N19..22 P22..23 C23..24 N24..25 P25..26 C26..28 P28..29 C29..31 P31..32 C32..33 | 0..33",
        ),
        (
            "a: -\nb: 1-\nc: x1\n",
            "K0..1 P1..2 C2..3 N3..4 C4..5 K5..6 P6..7 C7..8 N8..10 C10..11 K11..12 P12..13 C13..17 | 0..5 5..11 11..17",
        ),
        (
            "a: [b,c]\n",
            "K0..1 P1..2 C2..3 P3..4 C4..5 P5..6 C6..7 P7..8 C8..9 | 0..9",
        ),
        (
            "a: [b: c]\n",
            "K0..1 P1..2 C2..3 P3..4 K4..5 P5..6 C6..8 P8..9 C9..10 | 0..10",
        ),
        (
            "a: [  ]\n",
            "K0..1 P1..2 C2..3 P3..4 C4..6 P6..7 C7..8 | 0..8",
        ),
        ("?\n", "C0..2 | 0..2"),
        ("a: ' x'\n", "K0..1 P1..2 C2..3 S3..7 C7..8 | 0..8"),
        (
            "a: yes\nb: No\nc: on\nd: off\ne: Null\nf: True\n",
            "K0..1 P1..2 C2..3 L3..6 C6..7 K7..8 P8..9 C9..13 K13..14 P14..15 C15..16 L16..18 C18..19 K19..20 P20..21 C21..22 L22..25 C25..26 K26..27 P27..28 C28..29 L29..33 C33..34 K34..35 P35..36 C36..37 L37..41 C41..42 | 0..7 7..13 13..19 19..26 26..34 34..42",
        ),
        ("\tk: 1\n", "C0..1 K1..2 P2..3 C3..4 N4..5 C5..6 | "),
        (
            "a: |\n  x\n\n  y\nb: >\n z\n  w\nc: 1\n",
            "K0..1 P1..2 C2..3 P3..4 C4..14 K14..15 P15..16 C16..17 P17..18 C18..26 K26..27 P27..28 C28..29 N29..30 C30..31 | 0..14 14..26 26..31",
        ),
        (
            "a: | # c\n  t\n",
            "K0..1 P1..2 C2..3 P3..4 C4..5 M5..8 C8..13 | 0..13",
        ),
        (
            "a: |2\n   t\nb: 1\n",
            "K0..1 P1..2 C2..3 P3..5 C5..11 K11..12 P12..13 C13..14 N14..15 C15..16 | 0..11 11..16",
        ),
    ] {
        assert_eq!(lexed(source), expected, "for {source:?}");
    }
}

#[test]
fn a_region_is_lexed_in_the_coordinates_of_the_whole_finishes() {
    for (source, start, end, expected) in [
        (
            "é: 1\nb: 2\n",
            1,
            8,
            "K0..2 P2..3 C3..4 N4..5 C5..6 K6..7 P7..8 | 0..6 6..8",
        ),
        ("a: 1\nb: é\n", 5, 10, "K5..6 P6..7 C7..10 | 5..10"),
        ("a: 1\nb: é\n", 5, 11, "K5..6 P6..7 C7..11 | 5..11"),
        (
            "a: 1\nb: 2\n",
            5,
            10,
            "K5..6 P6..7 C7..8 N8..9 C9..10 | 5..10",
        ),
        (
            "a: 1\nb: 2\n",
            0,
            99,
            "K0..1 P1..2 C2..3 N3..4 C4..5 K5..6 P6..7 C7..8 N8..9 C9..10 | 0..5 5..10",
        ),
        ("a: 1\nb: 2\n", 99, 120, " | "),
        (
            "aé: 1\nb: 2\n",
            2,
            12,
            "K1..3 P3..4 C4..5 N5..6 C6..7 K7..8 P8..9 C9..10 N10..11 C11..12 | 1..7 7..12",
        ),
    ] {
        assert_eq!(
            region(source, start, end),
            expected,
            "for {source:?} {start}..{end}"
        );
    }
}

#[test]
fn the_trait_forwards_to_the_functions_finishes() {
    let source = "a: 1
b: [x, y]
";
    let via_trait = finishes_within(move || Yaml.analyze(source));
    assert_eq!(describe(&via_trait), describe(&analyze(source)));
    assert!(!via_trait.segments.is_empty());
    assert!(!via_trait.blocks.is_empty());

    let at = Yaml
        .analyze_region(
            "a: 1
",
            ByteOffset::new(5),
        )
        .expect("YAML can lex a region");
    assert_eq!(describe(&at), "K5..6 P6..7 C7..8 N8..9 C9..10 | 5..10");
}

#[test]
fn quoting_indentation_and_comments_are_measured_from_the_right_place_finishes() {
    for (source, expected) in [
        ("\"abc\": 1\n", "K0..5 P5..6 C6..7 N7..8 C8..9 | 0..9"),
        ("'a\\': b\n", "K0..4 P4..5 C5..8 | 0..8"),
        (
            "x: 1\n  k: |\n    # c\n    a: b\n  j: 2\n",
            "K0..1 P1..2 C2..3 N3..4 C4..7 K7..8 P8..9 C9..10 P10..11 C11..31 K31..32 P32..33 C33..34 N34..35 C35..36 | 0..36",
        ),
        (
            "k: |\n  # c\n  a: b\nj: 2\n",
            "K0..1 P1..2 C2..3 P3..4 C4..18 K18..19 P19..20 C20..21 N21..22 C22..23 | 0..18 18..23",
        ),
        ("\"a\" x: 1\n", "K0..5 P5..6 C6..7 N7..8 C8..9 | 0..9"),
        ("'a\\' x: 1\n", "K0..6 P6..7 C7..8 N8..9 C9..10 | 0..10"),
        (
            "- #x: 1\n",
            "P0..1 C1..2 K2..4 P4..5 C5..6 N6..7 C7..8 | 0..8",
        ),
        ("- # c\n", "P0..1 C1..2 M2..5 C5..6 | 0..6"),
        ("'ab': 1\n", "K0..4 P4..5 C5..6 N6..7 C7..8 | 0..8"),
        ("\"a\\\"b\": 1\n", "K0..6 P6..7 C7..8 N8..9 C9..10 | 0..10"),
        ("a#b: 1\n", "K0..3 P3..4 C4..5 N5..6 C6..7 | 0..7"),
        ("x #c: 1\n", "C0..2 M2..7 C7..8 | 0..8"),
        (
            "x: 1\nk: |\n t\nz: 2\n",
            "K0..1 P1..2 C2..3 N3..4 C4..5 K5..6 P6..7 C7..8 P8..9 C9..13 K13..14 P14..15 C15..16 N16..17 C17..18 | 0..5 5..13 13..18",
        ),
        (
            "x: 1\n  k: |-\n    t\n  j: 2\n",
            "K0..1 P1..2 C2..3 N3..4 C4..7 K7..8 P8..9 C9..10 P10..12 C12..21 K21..22 P22..23 C23..24 N24..25 C25..26 | 0..26",
        ),
        (
            "x: 1\n  k: |\n    t\n   u\n  j: 2\n",
            "K0..1 P1..2 C2..3 N3..4 C4..7 K7..8 P8..9 C9..10 P10..11 C11..25 K25..26 P26..27 C27..28 N28..29 C29..30 | 0..30",
        ),
        (
            "a: [xy #c\n",
            "K0..1 P1..2 C2..3 P3..4 C4..7 M7..9 C9..10 | 0..10",
        ),
        (
            "a: [foo bar #c\n",
            "K0..1 P1..2 C2..3 P3..4 C4..12 M12..14 C14..15 | 0..15",
        ),
        (
            "a: [x, yz #c\n",
            "K0..1 P1..2 C2..3 P3..4 C4..5 P5..6 C6..10 M10..12 C12..13 | 0..13",
        ),
        (
            "a: [\u{a0}x]\n",
            "K0..1 P1..2 C2..3 P3..4 C4..7 P7..8 C8..9 | 0..9",
        ),
        (
            "a: [\u{a0}]\n",
            "K0..1 P1..2 C2..3 P3..4 C4..6 P6..7 C7..8 | 0..8",
        ),
        (
            "a: [x, \u{a0}\u{a0}]\n",
            "K0..1 P1..2 C2..3 P3..4 C4..5 P5..6 C6..11 P11..12 C12..13 | 0..13",
        ),
        (
            "a: [x,\u{a0}]\n",
            "K0..1 P1..2 C2..3 P3..4 C4..5 P5..6 C6..8 P8..9 C9..10 | 0..10",
        ),
    ] {
        assert_eq!(lexed(source), expected, "for {source:?}");
    }
}
