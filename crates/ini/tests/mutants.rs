//! Exact answers for the INI lexer (MDEDIT-218).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::finishes_within;
use mdedit_ini::{Ini, analyze, analyze_region};
use mdedit_language::{Language, SegmentKind, Token};
use mdedit_offsets::{ByteOffset, ByteSpan};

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
fn sections_keys_and_values_lex_to_exact_segments_finishes() {
    assert_eq!(
        lexed("; c\n[server]\nhost = localhost\nport: 8080\n"),
        "M0..3 C3..4 P4..5 K5..11 P11..12 C12..13 K13..17 C17..18 P18..19 C19..30 K30..34 \
         P34..35 C35..36 N36..40 C40..41 | 0..4 4..13 13..30 30..41"
    );
    assert_eq!(
        lexed("a = true\nb = \"q\"\n"),
        "K0..1 C1..2 P2..3 C3..4 L4..8 C8..9 K9..10 C10..11 P11..12 C12..13 S13..16 C16..17 \
         | 0..9 9..17"
    );
    assert_eq!(
        lexed("é = 1\n  more\n"),
        "K0..2 C2..3 P3..4 C4..5 N5..6 C6..14 | 0..14"
    );
}

#[test]
fn only_a_digit_or_sign_then_word_characters_make_a_value_a_number_finishes() {
    assert_eq!(
        lexed(
            "a = abc\nb = 1\nc = -1\nd = +2\ne = x1\nf = 1x\ng = 2.5.1\nh = a_b\ni = 1_0\n\
             j = 1+2\nk = 1-2\nl = 1.5\n"
        ),
        "K0..1 C1..2 P2..3 C3..8 K8..9 C9..10 P10..11 C11..12 N12..13 C13..14 K14..15 C15..16 \
         P16..17 C17..18 N18..20 C20..21 K21..22 C22..23 P23..24 C24..25 N25..27 C27..28 K28..29 \
         C29..30 P30..31 C31..35 K35..36 C36..37 P37..38 C38..39 N39..41 C41..42 K42..43 C43..44 \
         P44..45 C45..46 N46..51 C51..52 K52..53 C53..54 P54..55 C55..60 K60..61 C61..62 P62..63 \
         C63..64 N64..67 C67..68 K68..69 C69..70 P70..71 C71..72 N72..75 C75..76 K76..77 C77..78 \
         P78..79 C79..80 N80..83 C83..84 K84..85 C85..86 P86..87 C87..88 N88..91 C91..92 \
         | 0..8 8..14 14..21 21..28 28..35 35..42 42..52 52..60 60..68 68..76 76..84 84..92"
    );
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
    let source = "[a]\nb = 1\n";
    let via_trait = finishes_within(move || Ini.analyze(source));
    assert_eq!(render(source, &via_trait), render(source, &analyze(source)));
    assert!(!via_trait.segments.is_empty());
    assert!(!via_trait.blocks.is_empty());
}
