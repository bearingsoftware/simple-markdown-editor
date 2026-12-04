//! Exact answers for the JSON lexer, the strict check and the formatter (MDEDIT-218).
//!
//! The first sweep that could finish found these three modules' arithmetic and boundary tests
//! holding almost nothing: the existing tests ask whether the spans tile, which a lexer that moved
//! every offset by one would still pass. These pin each segment, block and diagnostic to its exact
//! bytes. Every lexer call runs behind `finishes_within`, because several of the mutants stop a
//! loop making progress and a test that only hangs is a test that fails the whole run.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::finishes_within;
use mdedit_json::{Json, analyze, analyze_region, format, meaningful_bytes, validate};
use mdedit_language::{Language, SegmentKind, Token};
use mdedit_offsets::{ByteOffset, ByteSpan};

fn code(kind: SegmentKind) -> &'static str {
    match kind {
        SegmentKind::Token(Token::Punctuation) => "P",
        SegmentKind::Token(Token::Key) => "K",
        SegmentKind::Token(Token::String) => "S",
        SegmentKind::Token(Token::Number) => "N",
        SegmentKind::Token(Token::Literal) => "L",
        SegmentKind::Content => "C",
        _ => "?",
    }
}

/// Every segment as `<kind><start>..<end>`, then `|`, then every block as `<start>..<end>`. Asserts
/// the segments tile the source on character boundaries on the way.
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
fn an_object_lexes_to_exact_segments_and_members_finishes() {
    assert_eq!(lexed(r#"{"a":1}"#), "P0..1 K1..4 P4..5 N5..6 P6..7 | 1..6");
    assert_eq!(
        lexed(r#"{"a": 1, "b": [true, null], "c": "x"}"#),
        "P0..1 K1..4 P4..5 C5..6 N6..7 P7..8 C8..9 K9..12 P12..13 C13..14 P14..15 L15..19 P19..20 \
         C20..21 L21..25 P25..27 C27..28 K28..31 P31..32 C32..33 S33..36 P36..37 | 1..7 9..19 28..36"
    );
    assert_eq!(
        lexed(r#"{"k" : -1.5e+3}"#),
        "P0..1 K1..4 C4..5 P5..6 C6..7 N7..14 P14..15 | 1..14"
    );
    assert_eq!(
        lexed("{\"a\"\n :1}"),
        "P0..1 K1..4 C4..6 P6..7 N7..8 P8..9 | 1..8"
    );
}

#[test]
fn a_colon_is_punctuation_and_does_not_begin_a_member_finishes() {
    assert_eq!(lexed(":"), "P0..1 | ");
    assert_eq!(lexed("{:1}"), "P0..2 N2..3 P3..4 | 2..3");
}

#[test]
fn members_end_before_the_comma_and_before_the_closer_finishes() {
    assert_eq!(
        lexed("[1,2,3]"),
        "P0..1 N1..2 P2..3 N3..4 P4..5 N5..6 P6..7 | 1..2 3..4 5..6"
    );
    assert_eq!(
        lexed(r#"{"a":{"b":1},"c":2}"#),
        "P0..1 K1..4 P4..6 K6..9 P9..10 N10..11 P11..13 K13..16 P16..17 N17..18 P18..19 | 1..12 13..18"
    );
    assert_eq!(lexed("[true,,]"), "P0..1 L1..5 P5..8 | 1..5");
}

#[test]
fn a_closer_at_depth_zero_is_harmless_and_depth_does_not_wrap_finishes() {
    assert_eq!(lexed(r#"}{"a":1}"#), "P0..2 K2..5 P5..6 N6..7 P7..8 | 2..7");
    assert_eq!(lexed("}}}[1]"), "P0..4 N4..5 P5..6 | 4..5");
}

#[test]
fn strings_end_at_the_right_quote_finishes() {
    assert_eq!(lexed(r#""a\"b""#), "S0..6 | ");
    assert_eq!(lexed(r#""a\\""#), "S0..5 | ");
    assert_eq!(lexed(r#""a\\" "b""#), "S0..5 C5..6 S6..9 | ");
    assert_eq!(lexed(r#""abc"#), "S0..4 | ");
    assert_eq!(lexed("\"abc\\"), "S0..5 | ");
    assert_eq!(lexed("\"a\nb\" 1"), "S0..5 C5..6 N6..7 | ");
}

#[test]
fn a_string_followed_by_a_colon_is_a_key_even_past_whitespace_finishes() {
    assert_eq!(lexed(r#""k" : 1"#), "K0..3 C3..4 P4..5 C5..6 N6..7 | ");
    assert_eq!(lexed(r#""k" , 1"#), "S0..3 C3..4 P4..5 C5..6 N6..7 | ");
    assert_eq!(lexed(r#""k""#), "S0..3 | ");
}

#[test]
fn numbers_and_literals_take_their_whole_run_finishes() {
    assert_eq!(lexed("1.2.3 x"), "N0..5 C5..7 | ");
    assert_eq!(lexed("-"), "N0..1 | ");
    assert_eq!(lexed("-1e+5,2"), "N0..5 P5..6 N6..7 | ");
    assert_eq!(lexed("[12]"), "P0..1 N1..3 P3..4 | 1..3");
    assert_eq!(lexed("nul"), "L0..3 | ");
    assert_eq!(lexed("tx"), "L0..2 | ");
    assert_eq!(lexed("[true]"), "P0..1 L1..5 P5..6 | 1..5");
    assert_eq!(lexed("truefalse1"), "L0..9 N9..10 | ");
}

#[test]
fn whitespace_and_nonsense_are_content_and_coalesce_finishes() {
    assert_eq!(lexed("@@ @"), "C0..4 | ");
    assert_eq!(lexed("[ ]"), "P0..1 C1..2 P2..3 | ");
    assert_eq!(lexed("[  \t\n]"), "P0..1 C1..5 P5..6 | ");
    assert_eq!(lexed("[@]"), "P0..1 C1..2 P2..3 | 1..2");
    assert_eq!(lexed("{}"), "P0..2 | ");
    assert_eq!(lexed("[[1]]"), "P0..2 N2..3 P3..5 | 1..4");
}

#[test]
fn a_multi_byte_character_is_one_unit_everywhere_finishes() {
    assert_eq!(lexed("[é]"), "P0..1 C1..3 P3..4 | 1..3");
    assert_eq!(lexed("é"), "C0..2 | ");
    assert_eq!(lexed("{é"), "P0..1 C1..3 | 1..3");
    assert_eq!(lexed(r#"{"a":é}"#), "P0..1 K1..4 P4..5 C5..7 P7..8 | 1..7");
    assert_eq!(lexed(r#""é""#), "S0..4 | ");
    assert_eq!(lexed(r#""\é""#), "S0..5 | ");
    assert_eq!(lexed("🙂[1]"), "C0..4 P4..5 N5..6 P6..7 | 5..6");
}

#[test]
fn a_region_that_ends_inside_a_character_stops_before_it_finishes() {
    assert_eq!(region("[1]é", 0, 4), "P0..1 N1..2 P2..3 | 1..2");
    assert_eq!(region("[1]é", 0, 5), "P0..1 N1..2 P2..3 C3..5 | 1..2");
    assert_eq!(region("[1]🙂", 0, 6), "P0..1 N1..2 P2..3 | 1..2");
}

#[test]
fn a_region_that_starts_inside_a_character_starts_before_it_finishes() {
    assert_eq!(region("é[1]", 1, 4), "C0..2 P2..3 N3..4 | 3..4");
    assert_eq!(region("aé[1]", 2, 6), "C1..3 P3..4 N4..5 P5..6 | 1..6");
    assert_eq!(region("a🙂[1]", 3, 8), "C1..5 P5..6 N6..7 P7..8 | 1..8");
}

#[test]
fn a_region_is_lexed_in_the_coordinates_of_the_whole_finishes() {
    assert_eq!(region("[1,2]", 3, 5), "N3..4 P4..5 | 3..4");
    assert_eq!(
        region(r#"{"a":1,"b":2}"#, 7, 13),
        "K7..10 P10..11 N11..12 P12..13 | 7..12"
    );
    assert_eq!(
        region("[1,2]", 0, 5),
        "P0..1 N1..2 P2..3 N3..4 P4..5 | 1..2 3..4"
    );
    assert_eq!(region("[1,2]", 3, 99), "N3..4 P4..5 | 3..4");
    assert_eq!(region("[1,2]", 99, 120), " | ");
}

#[test]
fn the_trait_forwards_to_the_functions_finishes() {
    let source = r#"{"a": [1, true]}"#;
    let via_trait = finishes_within(move || Json.analyze(source));
    assert_eq!(render(source, &via_trait), render(source, &analyze(source)));
    assert!(!via_trait.segments.is_empty());
    assert!(!via_trait.blocks.is_empty());

    let at = Json
        .analyze_region("[1,2]", ByteOffset::new(3))
        .expect("JSON can lex a region");
    assert_eq!(at.segments.len(), 5);

    assert_eq!(finishes_within(|| Json.validate("[1,]")).len(), 1);
    assert!(finishes_within(|| Json.validate("[1]")).is_empty());
    assert_eq!(
        finishes_within(|| Json.format(r#"{"a":1}"#)),
        Some(Ok("{\n  \"a\": 1\n}\n".to_owned()))
    );
    assert!(matches!(
        finishes_within(|| Json.format("[1,]")),
        Some(Err(_))
    ));
}

// ---- the strict check ----

fn checked(source: &str) -> Vec<mdedit_language::Diagnostic> {
    let owned = source.to_owned();
    finishes_within(move || validate(&owned))
}

fn formatted(source: &str) -> Result<String, mdedit_language::Diagnostic> {
    let owned = source.to_owned();
    finishes_within(move || format(&owned))
}

fn oracle(source: &str) -> String {
    let owned = source.to_owned();
    finishes_within(move || meaningful_bytes(&owned))
}

fn diagnosed(source: &str) -> String {
    checked(source)
        .iter()
        .map(|d| {
            format!(
                "{}..{} {}",
                d.span.start().get(),
                d.span.end().get(),
                d.message
            )
        })
        .collect::<Vec<_>>()
        .join(" ; ")
}

#[test]
fn an_opener_where_a_key_or_colon_or_comma_belongs_is_still_opened_finishes() {
    assert_eq!(
        diagnosed("{[]: 1}"),
        "1..2 an object key must be a string ; 3..4 a `:` belongs after an object key ; \
         5..6 a `,` belongs between one value and the next"
    );
    assert_eq!(
        diagnosed("{[1]:2}"),
        "1..2 an object key must be a string ; 4..5 a `:` belongs after an object key ; \
         5..6 a `,` belongs between one value and the next"
    );
    assert_eq!(
        diagnosed(r#"{"a" []}"#),
        "5..6 a `:` belongs between a key and its value"
    );
    assert_eq!(
        diagnosed("[1 []]"),
        "3..4 a `,` belongs between one value and the next"
    );
    assert_eq!(diagnosed("1 []"), "2..3 a JSON document holds one value");
    assert_eq!(diagnosed("[]"), "");
    assert_eq!(diagnosed("[[1]]"), "");
    assert_eq!(diagnosed("[{}]"), "");
}

#[test]
fn unicode_escapes_need_exactly_four_hex_digits_finishes() {
    assert_eq!(diagnosed(r#"["\u0041"]"#), "");
    assert_eq!(diagnosed(r#"["\u00e9x"]"#), "");
    assert_eq!(diagnosed(r#"["\u12345"]"#), "");
    assert_eq!(diagnosed(r#"["\uABCD \uabcd"]"#), "");
    assert_eq!(diagnosed(r#"["\u12"]"#), "2..6 `\\u` needs four hex digits");
    assert_eq!(
        diagnosed(r#"["\u12G4"]"#),
        "2..6 `\\u` needs four hex digits"
    );
    assert_eq!(
        diagnosed(r#"["\uZZZZ"]"#),
        "2..4 `\\u` needs four hex digits"
    );
}

#[test]
fn other_escapes_are_judged_where_they_sit_finishes() {
    assert_eq!(diagnosed(r#"["a\x"]"#), "3..5 not an escape JSON knows");
    assert_eq!(diagnosed(r#"["a\é"]"#), "3..6 not an escape JSON knows");
    assert_eq!(diagnosed(r#"["\" \\ \/ \b \f \n \r \t"]"#), "");
    assert_eq!(
        diagnosed(r#"["\"]"#),
        "0..1 this is never closed ; 1..5 this string is never closed"
    );
    assert_eq!(
        diagnosed("[\"\\"),
        "0..1 this is never closed ; 1..3 this string is never closed"
    );
    assert_eq!(
        diagnosed("[\"\\u"),
        "0..1 this is never closed ; 1..4 this string is never closed ; 2..4 `\\u` needs four hex digits"
    );
    assert_eq!(
        diagnosed("[\"\\u1"),
        "0..1 this is never closed ; 1..5 this string is never closed ; 2..5 `\\u` needs four hex digits"
    );
}

#[test]
fn a_raw_control_character_is_reported_where_it_sits_and_the_string_goes_on_finishes() {
    assert_eq!(
        diagnosed("[\"a\nb\"]"),
        "3..4 a control character must be escaped"
    );
    assert_eq!(
        diagnosed("[\"\u{1}\"]"),
        "2..3 a control character must be escaped"
    );
    assert_eq!(
        diagnosed("[\"\t\t\"]"),
        "2..3 a control character must be escaped ; 3..4 a control character must be escaped"
    );
    assert_eq!(
        diagnosed("[\"a\nb\", 1]"),
        "3..4 a control character must be escaped"
    );
}

#[test]
fn numbers_are_judged_whole_at_their_exact_bytes_finishes() {
    assert_eq!(diagnosed("[1.5e+3, -0, 0.5, 1e5, 12.50, 0e0, 7E-2]"), "");
    assert_eq!(
        diagnosed("[1.5e+, 01, 1., .5, +1, 1e, 1.2.3, -]"),
        "1..6 not a number JSON accepts ; 8..10 not a number JSON accepts ; \
         12..14 not a number JSON accepts ; 16..18 not a number JSON accepts ; \
         20..22 not a number JSON accepts ; 24..26 not a number JSON accepts ; \
         28..33 not a number JSON accepts ; 35..36 not a number JSON accepts"
    );
    assert_eq!(diagnosed("[10, 100, 1000]"), "");
    assert_eq!(diagnosed("[1.00, 1.05]"), "");
    assert_eq!(diagnosed("[1e10, 1e+10, 1E-10]"), "");
    assert_eq!(diagnosed("[-]"), "1..2 not a number JSON accepts");
    assert_eq!(diagnosed("[2e]"), "1..3 not a number JSON accepts");
    assert_eq!(diagnosed("[2e+]"), "1..4 not a number JSON accepts");
}

#[test]
fn bare_words_and_stray_bytes_point_at_themselves_finishes() {
    assert_eq!(
        diagnosed("[tru, nul, truex]"),
        "1..4 only `true`, `false` and `null` are bare words in JSON ; \
         6..9 only `true`, `false` and `null` are bare words in JSON ; \
         11..16 only `true`, `false` and `null` are bare words in JSON"
    );
    assert_eq!(diagnosed("[true, false, null]"), "");
    assert_eq!(diagnosed("[é]"), "1..3 not JSON");
    assert_eq!(diagnosed("[\u{a0}1]"), "1..3 not JSON");
    assert_eq!(diagnosed("[1,]"), "2..3 trailing comma");
    assert_eq!(diagnosed("{\"a\":1,}"), "6..7 trailing comma");
    assert_eq!(
        diagnosed("{\"a\":1,\n\"b\"}"),
        "11..12 this key has no value"
    );
    assert_eq!(diagnosed("[1  \t\r\n,2]"), "");
}

// ---- the oracle ----

#[test]
fn the_oracle_drops_whitespace_outside_strings_and_keeps_it_inside_finishes() {
    for (source, expected) in [
        (
            r#"{"a b" : "c  d" , "e":[ 1 , 2 ]}"#,
            r#"{"a b":"c  d","e":[1,2]}"#,
        ),
        (r#""a\"b c""#, r#""a\"b c""#),
        (r#"["a\\", "b c"]"#, r#"["a\\","b c"]"#),
        ("  x\t y\n", "xy"),
        ("\"a\"\r\n\"b\"", "\"a\"\"b\""),
        ("", ""),
    ] {
        assert_eq!(oracle(source), expected, "for {source:?}");
    }
}

#[test]
fn the_oracle_survives_a_backslash_before_a_multi_byte_character_finishes() {
    for (source, expected) in [
        ("\"\\é\"", "\"\\é\""),
        ("\"\\é\" 1", "\"\\é\"1"),
        ("é \"é\\", "é\"é\\"),
        ("\"abc\\", "\"abc\\"),
        ("\"\\🙂 x\" y", "\"\\🙂 x\"y"),
        ("\"abc", "\"abc"),
        ("\"a b", "\"a b"),
        ("é é", "éé"),
        ("🙂 🙂", "🙂🙂"),
    ] {
        assert_eq!(oracle(source), expected, "for {source:?}");
    }
}

// ---- the formatter ----

#[test]
fn containers_are_emptied_or_broken_open_by_what_is_inside_finishes() {
    for (source, expected) in [
        (
            r#"{"a":[],"b":{},"c":[1,[2]]}"#,
            "{\n  \"a\": [],\n  \"b\": {},\n  \"c\": [\n    1,\n    [\n      2\n    ]\n  ]\n}\n",
        ),
        ("[[]]", "[\n  []\n]\n"),
        ("[{}]", "[\n  {}\n]\n"),
        ("[1,[]]", "[\n  1,\n  []\n]\n"),
        ("[[],1]", "[\n  [],\n  1\n]\n"),
        (
            r#"{"a":{"b":[]}}"#,
            "{\n  \"a\": {\n    \"b\": []\n  }\n}\n",
        ),
        ("[[[]]]", "[\n  [\n    []\n  ]\n]\n"),
        ("1", "1\n"),
        (r#""x""#, "\"x\"\n"),
        ("  ", "  "),
        ("", ""),
    ] {
        assert_eq!(formatted(source).unwrap(), expected, "for {source:?}");
    }
}
