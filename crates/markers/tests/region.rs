//! MDEDIT-207: the trait method takes only the region's text, and has to say what the free function
//! said about the same region of the whole source.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use mdedit_language::Language;
use mdedit_markers::{MARKDOWN, analyze, analyze_region};

mod common;
use common::finishes_within;
use mdedit_offsets::{ByteOffset, ByteSpan};

#[test]
fn the_trait_on_a_slice_equals_the_free_function_on_the_whole_source() {
    let source =
        "# Title é\n\nSome *prose* here.\n\n- a\n- b\n\n```rust\nfn f() {}\n```\n\n> quote\n";
    let mut regions = vec![ByteSpan::new(
        ByteOffset::ZERO,
        ByteOffset::new(source.len()),
    )];
    regions.extend(
        analyze(source)
            .blocks
            .iter()
            .filter(|block| block.depth() == 0)
            .map(|block| ByteSpan::new(block.span().start(), ByteOffset::new(source.len()))),
    );
    assert!(
        regions.len() > 3,
        "the fixture should have several block starts"
    );
    for region in regions {
        assert_eq!(
            MARKDOWN.analyze_region(region.slice(source), region.start()),
            Some(analyze_region(source, region)),
            "region {region}"
        );
    }
}

fn guarded_region(source: &'static str, region: ByteSpan) -> mdedit_markers::Analysis {
    finishes_within(move || analyze_region(source, region))
}

fn guarded_analysis(source: &'static str) -> mdedit_markers::Analysis {
    finishes_within(move || analyze(source))
}

fn guarded_trait_region(
    source: &'static str,
    region: ByteSpan,
) -> Option<mdedit_markers::Analysis> {
    finishes_within(move || MARKDOWN.analyze_region(region.slice(source), region.start()))
}

fn spans(analysis: &mdedit_markers::Analysis) -> Vec<(mdedit_markers::SegmentKind, usize, usize)> {
    analysis
        .segments
        .iter()
        .map(|s| (s.kind(), s.span().start().get(), s.span().end().get()))
        .collect()
}

#[test]
fn mdedit_218_a_region_is_reported_in_the_documents_coordinates() {
    use mdedit_markers::{Marker, SegmentKind};
    let source = "# Title\n\n**bold** text\n";
    let region = ByteSpan::new(ByteOffset::new(9), ByteOffset::new(source.len()));

    let analysis = guarded_region(source, region);

    assert_eq!(
        spans(&analysis),
        vec![
            (SegmentKind::Marker(Marker::Strong), 9, 11),
            (SegmentKind::Content, 11, 15),
            (SegmentKind::Marker(Marker::Strong), 15, 17),
            (SegmentKind::Content, 17, 23),
        ]
    );
    assert_eq!(analysis.blocks[0].span(), region);
    assert_eq!(guarded_trait_region(source, region), Some(analysis));
}

#[test]
fn mdedit_218_a_region_at_the_start_is_not_shifted() {
    let source = "**bold** text\n";
    let region = ByteSpan::new(ByteOffset::ZERO, ByteOffset::new(source.len()));

    assert_eq!(guarded_region(source, region), guarded_analysis(source));
}

#[test]
fn mdedit_218_a_region_cut_inside_a_character_snaps_back_to_its_start() {
    let source = "a\u{e9} b";
    let from_middle = ByteSpan::new(ByteOffset::new(2), ByteOffset::new(5));
    let to_middle = ByteSpan::new(ByteOffset::ZERO, ByteOffset::new(2));

    assert_eq!(
        spans(&guarded_region(source, from_middle)),
        vec![(mdedit_markers::SegmentKind::Content, 1, 5)]
    );
    assert_eq!(
        spans(&guarded_region(source, to_middle)),
        vec![(mdedit_markers::SegmentKind::Content, 0, 1)]
    );
}

#[test]
fn mdedit_218_the_markdown_language_describes_itself() {
    let source = "# Title\n\nSome *prose*.\n";

    assert_eq!(MARKDOWN.name(), "Markdown");
    assert!(MARKDOWN.conceals());
    let analysis = finishes_within(move || MARKDOWN.analyze(source));
    assert_eq!(analysis, guarded_analysis(source));
    assert!(!analysis.blocks.is_empty());
}

#[cfg(feature = "bench")]
#[test]
fn mdedit_218_the_bench_seam_parses_with_what_production_parses_with() {
    use mdedit_markers::bench;
    use pulldown_cmark::Options;

    assert_eq!(
        bench::options(),
        Options::ENABLE_STRIKETHROUGH
            | Options::ENABLE_TASKLISTS
            | Options::ENABLE_FOOTNOTES
            | Options::ENABLE_DEFINITION_LIST
            | Options::ENABLE_TABLES
    );
    let source = "| a |\n|---|\n| b |\n\n~~x~~ [^1]\n\n[^1]: n\n";
    let seamed = finishes_within(move || bench::analyze_with(source, bench::options()));
    assert_eq!(seamed, guarded_analysis(source));
    assert!(!seamed.blocks.is_empty());
}
