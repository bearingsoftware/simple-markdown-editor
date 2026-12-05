//! Exact answers for the TOML lexer (MDEDIT-218).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::finishes_within;
use mdedit_language::{Language, SegmentKind, Token};
use mdedit_offsets::{ByteOffset, ByteSpan};
use mdedit_toml::{Toml, analyze, analyze_region};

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

fn render(source: &str, analysis: &mdedit_language::Analysis) -> String {
    let mut next = 0;
    for segment in &analysis.segments {
        let span = segment.span();
        assert_eq!(span.start().get(), next, "a gap or overlap in {source:?}");
        assert!(source.is_char_boundary(span.start().get()));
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
}

fn lexed(source: &str) -> String {
    let owned = source.to_owned();
    let analysis = finishes_within(move || analyze(&owned));
    render(source, &analysis)
}

fn region(source: &str, start: usize, end: usize) -> String {
    let owned = source.to_owned();
    let analysis = finishes_within(move || {
        analyze_region(
            &owned,
            ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)),
        )
    });
    let mut parts = Vec::new();
    for s in &analysis.segments {
        parts.push(format!(
            "{}{}..{}",
            code(s.kind()),
            s.span().start().get(),
            s.span().end().get()
        ));
    }
    let blocks: Vec<String> = analysis
        .blocks
        .iter()
        .map(|b| format!("{}..{}", b.span().start().get(), b.span().end().get()))
        .collect();
    format!("{} | {}", parts.join(" "), blocks.join(" "))
}

#[test]
fn a_table_and_its_entries_lex_to_exact_segments_finishes() {
    assert_eq!(
        lexed("[server]\nhost = \"localhost\"\nports = [80, 443]\n"),
        "P0..1 K1..7 P7..8 C8..9 K9..13 C13..14 P14..15 C15..16 S16..27 C27..28 K28..33 C33..34 \
         P34..35 C35..36 P36..37 N37..39 P39..40 C40..41 N41..44 P44..45 C45..46 | 0..9 9..28 28..46"
    );
    assert_eq!(
        lexed("[a.b]\n[[c]]\nk = 1\n"),
        "P0..1 K1..2 P2..3 K3..4 P4..5 C5..6 P6..8 K8..9 P9..11 C11..12 K12..13 C13..14 P14..15 \
         C15..16 N16..17 C17..18 | 0..6 6..12 12..18"
    );
    assert_eq!(
        lexed("a  =  1\n"),
        "K0..1 C1..3 P3..4 C4..6 N6..7 C7..8 | 0..8"
    );
}

#[test]
fn commas_equals_and_closers_inside_values_are_punctuation_finishes() {
    assert_eq!(
        lexed("x = {a = 1, b = 2}\n"),
        "K0..1 C1..2 P2..3 C3..4 P4..5 K5..6 C6..7 P7..8 C8..9 N9..10 P10..11 C11..12 K12..13 \
         C13..14 P14..15 C15..16 N16..17 P17..18 C18..19 | 0..19"
    );
}

#[test]
fn a_hash_ends_the_search_for_an_equals_finishes() {
    assert_eq!(lexed("key # c = 1\n"), "C0..4 M4..11 C11..12 | 0..12");
}

#[test]
fn lines_inside_an_open_array_are_values_not_new_entries_finishes() {
    assert_eq!(
        lexed("a = [\n  [1, 2],\n  [3, 4],\n]\n"),
        "K0..1 C1..2 P2..3 C3..4 P4..5 C5..8 P8..9 N9..10 P10..11 C11..12 N12..13 P13..15 \
         C15..18 P18..19 N19..20 P20..21 C21..22 N22..23 P23..25 C25..26 P26..27 C27..28 | 0..28"
    );
}

#[test]
fn only_a_digit_or_sign_makes_a_bare_word_a_number_finishes() {
    assert_eq!(
        lexed("a = abc\nb = 1\nc = -1\nd = +2\ne = x1\nf = 1x\n"),
        "K0..1 C1..2 P2..3 C3..8 K8..9 C9..10 P10..11 C11..12 N12..13 C13..14 K14..15 C15..16 \
         P16..17 C17..18 N18..20 C20..21 K21..22 C22..23 P23..24 C24..25 N25..27 C27..28 K28..29 \
         C29..30 P30..31 C31..35 K35..36 C36..37 P37..38 C38..39 N39..41 C41..42 \
         | 0..8 8..14 14..21 21..28 28..35 35..42"
    );
}

#[test]
fn a_multi_line_delimiter_that_closes_on_its_own_line_does_not_open_a_string_finishes() {
    assert_eq!(
        lexed("a = \"\"\"x\"\"\"\nb = 1\n"),
        "K0..1 C1..2 P2..3 C3..4 S4..11 C11..12 K12..13 C13..14 P14..15 C15..16 N16..17 C17..18 \
         | 0..12 12..18"
    );
    assert_eq!(
        lexed("a = '''x'''\nb = 1\n"),
        "K0..1 C1..2 P2..3 C3..4 S4..11 C11..12 K12..13 C13..14 P14..15 C15..16 N16..17 C17..18 \
         | 0..12 12..18"
    );
    assert_eq!(
        lexed("a = \"\"\n"),
        "K0..1 C1..2 P2..3 C3..4 S4..6 C6..7 | 0..7"
    );
    assert_eq!(
        lexed("a = \"\"\"xy\"\"\"\nb = 1\n"),
        "K0..1 C1..2 P2..3 C3..4 S4..12 C12..13 K13..14 C14..15 P15..16 C16..17 N17..18 C18..19 \
         | 0..13 13..19"
    );
    assert_eq!(
        lexed("a = '''xy''' # c\n"),
        "K0..1 C1..2 P2..3 C3..4 S4..12 C12..13 M13..16 C16..17 | 0..17"
    );
    assert_eq!(
        lexed("\"a=b\" = 1\n"),
        "K0..5 C5..6 P6..7 C7..8 N8..9 C9..10 | 0..10"
    );
}

#[test]
fn a_multi_line_string_runs_to_its_closer_and_the_line_resumes_there_finishes() {
    assert_eq!(
        lexed("a = \"\"\"\nline\n\"\"\"\nb = 2\n"),
        "K0..1 C1..2 P2..3 C3..4 S4..7 C7..8 S8..16 C16..17 K17..18 C18..19 P19..20 C20..21 \
         N21..22 C22..23 | 0..17 17..23"
    );
    assert_eq!(
        lexed("a = \"\"\"\nline\n\"\"\" # c\nb = 2\n"),
        "K0..1 C1..2 P2..3 C3..4 S4..7 C7..8 S8..16 C16..17 M17..20 C20..21 K21..22 C22..23 \
         P23..24 C24..25 N25..26 C26..27 | 0..21 21..27"
    );
}

#[test]
fn escapes_belong_to_basic_strings_only_finishes() {
    assert_eq!(
        lexed("\"a\\\"b\" = 1\n"),
        "K0..6 C6..7 P7..8 C8..9 N9..10 C10..11 | 0..11"
    );
    assert_eq!(
        lexed("a = \"x\\\"y\"\n"),
        "K0..1 C1..2 P2..3 C3..4 S4..10 C10..11 | 0..11"
    );
    assert_eq!(
        lexed("a = \"x\\\\\" # t\n"),
        "K0..1 C1..2 P2..3 C3..4 S4..9 C9..10 M10..13 C13..14 | 0..14"
    );
    assert_eq!(
        lexed("'a\\' = 1\n"),
        "K0..4 C4..5 P5..6 C6..7 N7..8 C8..9 | 0..9"
    );
    assert_eq!(
        lexed("a = 'C:\\'\n"),
        "K0..1 C1..2 P2..3 C3..4 S4..9 C9..10 | 0..10"
    );
    assert_eq!(
        lexed("a = 'x\\' 'y'\n"),
        "K0..1 C1..2 P2..3 C3..4 S4..8 C8..9 S9..12 C12..13 | 0..13"
    );
}

#[test]
fn a_run_stops_at_a_separator_only_after_its_first_character_finishes() {
    assert_eq!(lexed("a = \u{a0}1\n"), "K0..1 C1..2 P2..3 C3..8 | 0..8");
}

#[test]
fn a_region_that_ends_or_starts_inside_a_character_snaps_back_finishes() {
    assert_eq!(
        region("é=1\né=2\n", 1, 7),
        "K0..2 P2..3 N3..4 C4..7 | 0..5 5..7"
    );
    assert_eq!(region("é=1\né=2\n", 0, 6), "K0..2 P2..3 N3..4 C4..5 | 0..5");
    assert_eq!(
        region("é=1\né=2\n", 6, 20),
        "K5..7 P7..8 N8..9 C9..10 | 5..10"
    );
    assert_eq!(region("a=1\nb=2\n", 4, 8), "K4..5 P5..6 N6..7 C7..8 | 4..8");
    assert_eq!(region("a=1\nb=2\n", 99, 120), " | ");
    assert_eq!(region("é=1\né=2\n", 5, 3), " | ");
}

#[test]
fn the_trait_forwards_to_the_functions_finishes() {
    let source = "[a]\nb = [1, true]\n";
    let via_trait = finishes_within(move || Toml.analyze(source));
    assert_eq!(render(source, &via_trait), render(source, &analyze(source)));
    assert!(!via_trait.segments.is_empty());
    assert!(!via_trait.blocks.is_empty());
}
