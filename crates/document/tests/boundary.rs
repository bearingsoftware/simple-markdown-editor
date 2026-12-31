//! The caret never ends inside a character (MDEDIT-255).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mdedit_document::format::{Block, Inline};
use mdedit_document::{Document, Selection};
use mdedit_offsets::{Affinity, ByteOffset};
use proptest::prelude::*;

fn selecting(text: &str, anchor: usize, head: usize) -> Document {
    let mut doc = Document::from(text);
    doc.set_selection(Selection::new(
        ByteOffset::new(anchor),
        ByteOffset::new(head),
    ));
    doc
}

fn ends(doc: &Document) -> (usize, usize) {
    let selection = doc.selection();
    (selection.anchor().get(), selection.head().get())
}

fn assert_on_boundaries(doc: &Document, context: &str) {
    let text = doc.to_string();
    let (anchor, head) = ends(doc);
    for at in [anchor, head] {
        assert!(
            text.is_char_boundary(at),
            "{context}: {at} is not a boundary of {text:?}"
        );
    }
}

#[test]
fn a_toggle_beside_a_wider_character_writes_these_bytes() {
    use Inline::{Bold, Code, Italic, Strikethrough};
    // Source, caret, construct, result.
    let cases = [
        // The character after the caret.
        ("**é\n", 2, Bold, "****é**\n"),
        ("**汉\n", 2, Bold, "****汉**\n"),
        ("**🎉\n", 2, Bold, "******🎉\n"),
        ("*é\n", 1, Italic, "**é*\n"),
        ("*汉\n", 1, Italic, "**汉*\n"),
        ("*🎉\n", 1, Italic, "***🎉\n"),
        ("~~é\n", 2, Strikethrough, "~~~~é~~\n"),
        ("~~汉\n", 2, Strikethrough, "~~~~汉~~\n"),
        ("~~🎉\n", 2, Strikethrough, "~~~~~~🎉\n"),
        ("`é\n", 1, Code, "``é`\n"),
        ("`汉\n", 1, Code, "``汉`\n"),
        ("`🎉\n", 1, Code, "```🎉\n"),
        // The character before the caret: the delimiter after it is the next "word", so the pair
        // goes in at the caret.
        ("é**\n", 2, Bold, "é******\n"),
        ("汉**\n", 3, Bold, "汉******\n"),
        ("🎉**\n", 4, Bold, "🎉******\n"),
        ("é*\n", 2, Italic, "é***\n"),
        ("汉*\n", 3, Italic, "汉***\n"),
        ("🎉*\n", 4, Italic, "🎉***\n"),
        ("é~~\n", 2, Strikethrough, "é~~~~~~\n"),
        ("汉~~\n", 3, Strikethrough, "汉~~~~~~\n"),
        ("🎉~~\n", 4, Strikethrough, "🎉~~~~~~\n"),
        ("é`\n", 2, Code, "é```\n"),
        ("汉`\n", 3, Code, "汉```\n"),
        ("🎉`\n", 4, Code, "🎉```\n"),
    ];
    for (source, caret, what, expected) in cases {
        let mut doc = selecting(source, caret, caret);
        assert!(doc.toggle_inline(what), "{source:?} {what:?}");
        assert_eq!(doc.to_string(), expected, "{source:?} {what:?}");
        assert_on_boundaries(&doc, source);
        assert!(doc.undo());
        assert_eq!(doc.to_string(), source);
    }
}

#[test]
fn a_selection_is_moved_back_to_the_start_of_its_character() {
    // `é` is 1..3, `汉` 3..6, `🎉` 6..10.
    let text = "aé汉🎉";
    for (asked, landed) in [
        (2, 1),
        (4, 3),
        (5, 3),
        (7, 6),
        (8, 6),
        (9, 6),
        (10, 10),
        (11, 10),
        (usize::MAX, 10),
    ] {
        let mut doc = Document::from(text);
        doc.set_selection(
            Selection::new(ByteOffset::new(asked), ByteOffset::new(asked))
                .with_affinity(Affinity::Upstream),
        );
        assert_eq!(ends(&doc), (landed, landed), "asked for {asked}");
        assert_eq!(doc.selection().affinity(), Affinity::Upstream);
    }
}

#[test]
fn a_move_that_lands_where_the_caret_was_does_not_split_an_undo_step() {
    let mut doc = Document::from("é");
    doc.set_selection(Selection::caret(ByteOffset::ZERO));
    doc.insert(ByteOffset::ZERO, "a").unwrap();
    // Byte 2 is inside `é`, so this is byte 1, where the caret already is.
    doc.set_selection(Selection::caret(ByteOffset::new(2)));
    doc.insert(ByteOffset::new(1), "b").unwrap();
    assert!(doc.undo());
    assert_eq!(doc.to_string(), "é");
}

#[test]
fn removing_a_fence_leaves_the_caret_where_it_was_in_the_code() {
    // Source, caret, result, caret afterwards.
    let cases = [
        // On the opening line: the start of where it stood.
        ("é\n\n```\ncode\n```\n汉\n", 5, "é\n\ncode\n汉\n", 4),
        // In the code.
        ("é\n\n```\ncode\n```\n汉\n", 10, "é\n\ncode\n汉\n", 6),
        // On the closing line: where that line stood.
        ("é\n\n```\ncode\n```\n汉\n", 15, "é\n\ncode\n汉\n", 9),
        // The same with more after it, so that the end of the buffer cannot hide a wrong answer.
        ("é\n\n```\ncode\n```\nabc\n", 15, "é\n\ncode\nabc\n", 9),
        // Unclosed: the last line is code, so nothing is taken off for it.
        ("```\nab\ncd", 9, "ab\ncd", 5),
    ];
    for (source, caret, expected, after) in cases {
        let mut doc = selecting(source, caret, caret);
        assert!(doc.toggle_fence(), "{caret}");
        assert_eq!(doc.to_string(), expected, "{caret}");
        assert_eq!(ends(&doc), (after, after), "{caret}");
    }
}

type Command = (&'static str, fn(&mut Document) -> bool);

const COMMANDS: &[Command] = &[
    ("bold", |d| d.toggle_inline(Inline::Bold)),
    ("italic", |d| d.toggle_inline(Inline::Italic)),
    ("strikethrough", |d| d.toggle_inline(Inline::Strikethrough)),
    ("code", |d| d.toggle_inline(Inline::Code)),
    ("link", |d| d.make_link(None)),
    ("link to", |d| d.make_link(Some("https://é.example"))),
    ("replace target", |d| d.replace_target("![汉](é.png)")),
    ("heading", |d| d.set_block(Block::Heading(2))),
    ("bullet", |d| d.set_block(Block::Bullet)),
    ("ordered", |d| d.set_block(Block::Ordered)),
    ("task", |d| d.set_block(Block::Task)),
    ("quote", Document::toggle_quote),
    ("tick", Document::toggle_selected_tasks),
    ("fence", Document::toggle_fence),
    ("rule", Document::insert_rule),
    ("table", |d| d.insert_table(2, 2)),
    ("row above", |d| d.insert_table_row(false)),
    ("row below", |d| d.insert_table_row(true)),
    ("column left", |d| d.insert_table_column(false)),
    ("column right", |d| d.insert_table_column(true)),
    ("delete row", Document::delete_table_row),
    ("delete column", Document::delete_table_column),
    ("delete table", Document::delete_table),
];

fn source() -> impl Strategy<Value = String> {
    let piece = prop::sample::select(vec![
        "a",
        "é",
        "汉",
        "🎉",
        " ",
        "\n",
        "\r\n",
        "*",
        "**",
        "~~",
        "`",
        "# ",
        "- ",
        "1. ",
        "> ",
        "[ ] ",
        "```\n",
        "===\n",
        "---\n",
        "    ",
        "| é | 汉 |\n| --- | --- |\n| 🎉 | b |\n",
        "|a|\na | b\n",
        "> | é |\n> | - |\n",
    ]);
    prop::collection::vec(piece, 0..12).prop_map(|pieces| pieces.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn no_command_leaves_the_caret_inside_a_character(
        source in source(),
        anchor in any::<prop::sample::Index>(),
        head in any::<prop::sample::Index>(),
    ) {
        let boundaries: Vec<usize> =
            (0..=source.len()).filter(|&at| source.is_char_boundary(at)).collect();
        let anchor = *anchor.get(&boundaries);
        let head = *head.get(&boundaries);
        for (name, command) in COMMANDS {
            // A selection, and a caret at its head: several commands only act on one of the two.
            for from in [anchor, head] {
                let mut doc = selecting(&source, from, head);
                let changed = command(&mut doc);
                let context = format!("{name} on {source:?} {from}..{head}");
                assert_on_boundaries(&doc, &context);
                if changed {
                    doc.undo();
                    prop_assert_eq!(doc.to_string(), source.clone(), "{}", context);
                    assert_on_boundaries(&doc, &context);
                    doc.redo();
                    assert_on_boundaries(&doc, &context);
                } else {
                    prop_assert_eq!(doc.to_string(), source.clone(), "{}", context);
                }
            }
        }
    }
}
